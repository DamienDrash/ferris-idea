//! Writing `settings.toml` (`SPEC-0129` v9 behaviour 12): a change writes only what it changed into
//! the file as it is at that moment, one writer at a time. Other people's changes, keys this version
//! does not know and comments stay; a file that cannot be read is never replaced, and a symbolic
//! link stays one (v12).

use std::path::{Path, PathBuf};

use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};

use crate::format::{self, Envelope};
use crate::ide_settings::{IdeSettings, load_ide_settings};

/// The kind of the settings file (`SPEC-0303` behaviour 7).
pub(crate) const KIND: &str = "ide-settings";

/// Keys older versions wrote and no version reads any more: writing drops them (`SPEC-0317` v19
/// detail 19).
const RETIRED: &[&[&str]] = &[&["system", "local_projects_in_process"]];

/// Values holding the name of a theme or scheme; one saved under the product's former name is
/// written as today's (`SPEC-0356` behaviour 7).
const THEME_NAMES: [&str; 4] = ["theme", "dark_theme", "light_theme", "editor_scheme"];

/// Values that only count together and are written together: the indentation of one language
/// (`SPEC-0129` v3 behaviour 1).
fn together(path: &[String]) -> bool {
    matches!(path, [a, b, _] if a == "code_style" && b == "indents")
}

/// One changed value of the settings.
enum Change {
    /// The value, or none for a key that is no longer there.
    Set(Option<Item>),
    /// Entries of a list that came and went; what others put into it stays.
    List { added: Array, removed: Vec<String> },
}

fn document(settings: &IdeSettings) -> std::io::Result<DocumentMut> {
    toml::to_string(settings)
        .map_err(std::io::Error::other)?
        .parse()
        .map_err(std::io::Error::other)
}

/// An entry of a list, to compare it.
fn entry(value: &Value) -> String {
    value.clone().decorated("", "").to_string()
}

/// What differs between `before` and `after`, as paths and changes. A list that is not there is an
/// empty one.
fn differences(
    before: &dyn TableLike,
    after: &dyn TableLike,
    path: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, Change)>,
) {
    let gone = before.iter().filter(|(k, _)| !after.contains_key(k));
    let keys = after.iter().chain(gone).map(|(k, _)| k.to_owned());
    let none = Array::new();
    for key in keys.collect::<Vec<_>>() {
        let (old, new) = (before.get(&key), after.get(&key));
        path.push(key);
        let lists = (old.and_then(Item::as_array), new.and_then(Item::as_array));
        if lists.0.is_some() || lists.1.is_some() {
            let had: Vec<String> = lists.0.unwrap_or(&none).iter().map(entry).collect();
            let new = lists.1.unwrap_or(&none);
            let has: Vec<String> = new.iter().map(entry).collect();
            if had != has {
                let mut added = Array::new();
                for v in new.iter().filter(|v| !had.contains(&entry(v))) {
                    added.push(v.clone().decorated("", ""));
                }
                let removed = had.into_iter().filter(|v| !has.contains(v)).collect();
                out.push((path.clone(), Change::List { added, removed }));
            }
        } else if let Some(n) = new.and_then(Item::as_table_like)
            && !together(path)
        {
            let empty = Table::new();
            let o = old.and_then(Item::as_table_like).unwrap_or(&empty);
            differences(o, n, path, out);
        } else if old.map(Item::to_string) != new.map(Item::to_string) {
            out.push((path.clone(), Change::Set(new.cloned())));
        }
        path.pop();
    }
}

/// `item` without its place and its spaces in the text it comes from.
fn fresh(item: Item) -> Item {
    match item {
        Item::Table(t) => {
            let mut new = Table::new();
            for (key, value) in t {
                new.insert(&key, fresh(value));
            }
            Item::Table(new)
        }
        Item::Value(v) => toml_edit::value(v.decorated(" ", "")),
        other => other,
    }
}

/// Makes `change` at `path` in `table`, with the tables on the way there; the comments of what
/// stays are kept.
fn apply(table: &mut dyn TableLike, path: &[String], change: Change) {
    let [key, rest @ ..] = path else { return };
    if !rest.is_empty() {
        if table.get(key).is_none_or(|i| !i.is_table_like()) {
            if matches!(change, Change::Set(None)) {
                return;
            }
            let mut new = Table::new();
            // Only a table with values of its own needs a line `[…]`.
            new.set_implicit(true);
            table.insert(key, Item::Table(new));
        }
        if let Some(inner) = table.get_mut(key).and_then(Item::as_table_like_mut) {
            apply(inner, rest, change);
        }
        return;
    }
    let item = match change {
        Change::Set(None) => {
            table.remove(key);
            return;
        }
        Change::Set(Some(item)) => fresh(item),
        Change::List { added, removed } => {
            if let Some(list) = table.get_mut(key).and_then(Item::as_array_mut) {
                list.retain(|v| !removed.contains(&entry(v)));
                let there: Vec<String> = list.iter().map(entry).collect();
                for v in added.iter().filter(|v| !there.contains(&entry(v))) {
                    // Where the order puts it: the lists of the settings are sorted.
                    let at = list.iter().position(|o| entry(o) > entry(v));
                    list.insert(at.unwrap_or(list.len()), v.clone());
                }
                // An empty list says nothing.
                if list.is_empty() {
                    table.remove(key);
                }
                return;
            }
            if added.is_empty() {
                return;
            }
            toml_edit::value(added)
        }
    };
    match (table.get_mut(key), item) {
        // In place, so a comment above the key or behind the value stays.
        (Some(Item::Value(old)), Item::Value(mut new)) => {
            *new.decor_mut() = old.decor().clone();
            *old = new;
        }
        (_, item) => {
            table.insert(key, item);
        }
    }
}

/// The envelope with today's name, kind and format, before the settings (`SPEC-0303` behaviour
/// 16, `SPEC-0356` behaviour 10), today's theme names, and no retired key.
fn renew(doc: &mut DocumentMut) {
    let table = doc.as_table_mut();
    format::adopt_former_envelope_edit(table);
    let current = Envelope::current(KIND);
    if !table.contains_key(format::ENVELOPE_KEY) {
        let mut new = Table::new();
        new.insert("kind", toml_edit::value(current.kind));
        new.insert("format", toml_edit::value(i64::from(current.format)));
        new.set_position(Some(0));
        table.insert(format::ENVELOPE_KEY, Item::Table(new));
    }
    if let Some(a) = table
        .get_mut("appearance")
        .and_then(Item::as_table_like_mut)
    {
        for key in THEME_NAMES {
            let Some(value) = a.get_mut(key).and_then(Item::as_value_mut) else {
                continue;
            };
            let Some(name) = value.as_str() else { continue };
            let today = crate::takeover::current_theme_name(name).into_owned();
            if today != name {
                let decor = value.decor().clone();
                *value = today.into();
                *value.decor_mut() = decor;
            }
        }
    }
    for path in RETIRED {
        let path: Vec<String> = path.iter().map(|k| (*k).to_owned()).collect();
        apply(table, &path, Change::Set(None));
    }
}

/// The file at the end of the symbolic link `file`, over further links too; none when `file` is no
/// link. A link that leads to no file is an error that says where it leads.
fn end_of_link(file: &Path) -> Result<Option<PathBuf>, String> {
    if !std::fs::symlink_metadata(file).is_ok_and(|m| m.is_symlink()) {
        return Ok(None);
    }
    let to = std::fs::read_link(file).unwrap_or_default();
    let wrong = |what: String| format!("it is a link to {}, {what}", to.display());
    let end = file.canonicalize().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => wrong("which leads to nothing".into()),
        _ => wrong(format!("which cannot be followed: {e}")),
    })?;
    if !end.is_file() {
        return Err(wrong("which is not a file".into()));
    }
    Ok(Some(end))
}

/// Changes `file` under its lock: `change` gets the settings the file holds, none without a file,
/// and returns the settings before and after the change; only the difference is written, in one step.
fn change(
    file: &Path,
    change: impl FnOnce(Option<IdeSettings>) -> (IdeSettings, IdeSettings),
) -> std::io::Result<IdeSettings> {
    let failed = |what: String| {
        std::io::Error::other(format!(
            "{}: {what}; the file was left as it is",
            file.display()
        ))
    };
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let _held = crate::file_lock::beside(file).map_err(failed)?;
    let link = end_of_link(file).map_err(failed)?;
    let (text, there) = match std::fs::read_to_string(link.as_deref().unwrap_or(file)) {
        Ok(text) => (text, true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), false),
        Err(e) => return Err(failed(e.to_string())),
    };
    if let Err(e) = toml::from_str::<toml::Table>(&text) {
        return Err(failed(format::syntax_problem(&text, &e).message));
    }
    let mut doc: DocumentMut = text.parse().map_err(|e| failed(format!("{e}")))?;
    // Another kind or a newer format is refused; a file without envelope is kept once.
    format::prepare_write(file, KIND)?;
    let (before, after) = change(there.then(|| load_ide_settings(file)));
    let mut changes = Vec::new();
    differences(
        document(&before)?.as_table(),
        document(&after)?.as_table(),
        &mut Vec::new(),
        &mut changes,
    );
    renew(&mut doc);
    for (path, change) in changes {
        apply(doc.as_table_mut(), &path, change);
    }
    let new = doc.to_string();
    if new != text {
        // The text is read again before it replaces anything.
        toml::from_str::<toml::Table>(&new).map_err(|e| failed(e.to_string()))?;
        match &link {
            // The person's own file, in a folder of their own: as private as it was.
            Some(end) => crate::file_properties::write_atomic_keeping_mode(end, new.as_bytes())
                .map_err(|e| failed(format!("{} cannot be written: {e}", end.display())))?,
            None => crate::write_atomic(file, &new)?,
        }
    }
    Ok(load_ide_settings(file))
}

/// Writes what differs between `before` and `after` into `file` and nothing else (behaviour 12);
/// returns the settings the file then holds. `before` is what the one who changes something saw. A
/// file that is not there, or no longer, gets every value of `after` that is not the default.
pub fn save_ide_changes(
    file: &Path,
    before: &IdeSettings,
    after: &IdeSettings,
) -> std::io::Result<IdeSettings> {
    change(file, |now| {
        let before = now.map_or_else(IdeSettings::default, |_| before.clone());
        (before, after.clone())
    })
}

/// Makes `file` hold exactly `settings`, whatever it held before; only keys this version does not
/// know stay. A change of single settings goes through [`save_ide_changes`]: this one takes back
/// what others changed since `settings` were read.
pub fn save_ide_settings(file: &Path, settings: &IdeSettings) -> std::io::Result<()> {
    change(file, |now| (now.unwrap_or_default(), settings.clone())).map(drop)
}

/// `onto` with what differs between `before` and `after`: a change made elsewhere, taken into
/// settings that have changes of their own.
pub fn with_changes(
    onto: &IdeSettings,
    before: &IdeSettings,
    after: &IdeSettings,
) -> std::io::Result<IdeSettings> {
    let mut changes = Vec::new();
    differences(
        document(before)?.as_table(),
        document(after)?.as_table(),
        &mut Vec::new(),
        &mut changes,
    );
    let mut doc = document(onto)?;
    for (path, change) in changes {
        apply(doc.as_table_mut(), &path, change);
    }
    toml::from_str(&doc.to_string()).map_err(std::io::Error::other)
}

/// The keys (`editor.font_size`) of what differs between `before` and `after`.
pub(crate) fn changed_keys(
    before: &IdeSettings,
    after: &IdeSettings,
) -> std::io::Result<Vec<String>> {
    let mut changes = Vec::new();
    differences(
        document(before)?.as_table(),
        document(after)?.as_table(),
        &mut Vec::new(),
        &mut changes,
    );
    Ok(changes
        .into_iter()
        .map(|(path, _)| path.join("."))
        .collect())
}

#[cfg(test)]
mod tests;
