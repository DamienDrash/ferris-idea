//! No setting gets lost while the dialog is rebuilt (`SPEC-0388` behaviour 5, M25.3): `kept.txt`
//! holds every setting with the page that reverts and restores it, and every label the pages
//! had before the rebuild. A setting that loses its page, or a label that goes, fails here; one
//! that moves or is renamed on purpose changes its line there, where a reviewer sees it.

use std::collections::BTreeMap;

use ferris_idea_core::{IdeSettings, changed_setting_keys};
use serde_json::Value;

use super::{Page, copy_page};

const KEPT: &str = include_str!("kept.txt");

/// The settings of `kept.txt`: key, a value that is not the default, and the page or, in
/// brackets, why there is none.
fn settings() -> Vec<(&'static str, Value, &'static str)> {
    let lines = KEPT.lines().filter_map(|l| l.strip_prefix("setting "));
    lines
        .map(|l| {
            let parts: Vec<&str> = l.splitn(3, " | ").collect();
            let [key, page, value] = parts[..] else {
                panic!("three parts: {l}")
            };
            let value = serde_json::from_str(value).unwrap_or_else(|e| panic!("{l}: {e}"));
            (key, value, page)
        })
        .collect()
}

/// The values of `v` by key, as `changed_setting_keys` names them: the indentation of a language is
/// one value.
fn flat(v: &Value, path: &str, out: &mut BTreeMap<String, Value>) {
    match v {
        Value::Object(o) if !path.starts_with("code_style.indents.") => {
            for (k, inner) in o {
                let path = match path {
                    "" => k.clone(),
                    _ => format!("{path}.{k}"),
                };
                flat(inner, &path, out);
            }
        }
        v => {
            out.insert(path.to_owned(), v.clone());
        }
    }
}

fn put(v: &mut Value, key: &str, value: Value) {
    let mut at = v;
    for part in key.split('.') {
        if at.is_null() {
            *at = Value::Object(Default::default());
        }
        at = &mut at[part];
    }
    *at = value;
}

#[test]
fn every_setting_keeps_its_page() {
    let default = IdeSettings::default();
    let mut all = serde_json::to_value(&default).unwrap();
    let mut known = BTreeMap::new();
    flat(&all, "", &mut known);
    for (key, value, _) in settings() {
        put(&mut all, key, value);
    }
    let changed: IdeSettings = serde_json::from_value(all).unwrap();
    assert_eq!(changed.clone().clamped(), changed, "values in range");
    // A setting added later is missing here until its line says where it is shown.
    let keys = changed_setting_keys(&default, &changed);
    let listed: Vec<&str> = settings().iter().map(|(k, ..)| *k).collect();
    let unlisted: Vec<_> = known
        .keys()
        .filter(|k| !listed.contains(&k.as_str()))
        .collect();
    assert!(unlisted.is_empty(), "no line in kept.txt: {unlisted:?}");

    for (key, _, page) in settings() {
        assert!(
            keys.iter().any(|k| k == key),
            "{key} is no setting any more"
        );
        let shown: Vec<String> = Page::ALL
            .into_iter()
            .filter(|p| {
                let mut one = default.clone();
                copy_page(*p, &changed, &mut one)
                    && changed_setting_keys(&default, &one)
                        .iter()
                        .any(|k| k == key)
            })
            .map(|p| format!("{p:?}"))
            .collect();
        if page.starts_with('(') {
            assert!(shown.is_empty(), "{key} has a page now: {shown:?}");
        } else {
            assert_eq!(shown.join("+"), page, "{key}");
        }
    }
}

#[test]
fn every_label_is_still_on_its_page() {
    let mut lost = Vec::new();
    let mut count = 0;
    for line in KEPT.lines().filter_map(|l| l.strip_prefix("label ")) {
        let (page, label) = line.split_once(" | ").expect("page and label");
        let page = Page::ALL
            .into_iter()
            .find(|p| format!("{p:?}") == page)
            .unwrap_or_else(|| panic!("no page {page}"));
        count += 1;
        if !page.labels().contains(&label) {
            lost.push(line);
        }
    }
    assert!(count > 100, "the list is read: {count}");
    assert!(lost.is_empty(), "{lost:#?}");
}

/// Prints the lines of `kept.txt` for the labels of today, to add those of a new page.
#[test]
#[ignore = "prints"]
fn print_labels() {
    for page in Page::ALL {
        for label in page.labels() {
            println!("label {page:?} | {label}");
        }
    }
}
