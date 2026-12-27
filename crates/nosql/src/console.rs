//! The console of a store (`SPEC-0310` behaviours 11 and 12): which file belongs to which store,
//! the command at the caret, and a session that keeps its database between runs.

use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use ferris_idea_database::Secret;
use mongodb::bson::Document;

use crate::change::{Planned, StoreChange};
use crate::completion::{
    MongoContext, MongoNames, StoreCandidate, complete_mongo, complete_redis, mongo_names,
    redis_key_prefix,
};
use crate::mongo_shell::{MongoCommand, parse_command};
use crate::redis_cli::{Reply, render_reply};
use crate::view::compact;
use crate::{KeyValue, MongoReply, MongoSession, RedisSession, StoreError, StoreProfile, System};

impl System {
    /// The ending of this system's console files.
    pub fn console_extension(self) -> &'static str {
        match self {
            System::Mongodb => "mongodb",
            System::Redis => "redis",
        }
    }

    /// The system whose console language `file` holds, by its ending.
    pub fn of_console(file: &Path) -> Option<Self> {
        let ending = file.extension()?.to_str()?;
        [System::Mongodb, System::Redis]
            .into_iter()
            .find(|s| ending.eq_ignore_ascii_case(s.console_extension()))
    }
}

impl StoreProfile {
    /// The database a new session starts in.
    pub fn default_database(&self) -> Option<String> {
        let e = self.endpoint().ok()?;
        Some(match self.system {
            System::Mongodb => e.database.unwrap_or_else(|| "test".into()),
            System::Redis => e.db_index.to_string(),
        })
    }
}

/// `command` as Output repeats it: its first line, without the arguments of commands that carry a
/// password.
pub fn command_echo(system: System, command: &str) -> String {
    let mut lines = command.trim().lines();
    let first = lines.next().unwrap_or_default().trim_end();
    let secret = match system {
        System::Mongodb => ["pwd", "password", "createUser", "updateUser"]
            .iter()
            .any(|w| command.contains(w)),
        System::Redis => {
            let name = first.split_whitespace().next().unwrap_or_default();
            ["AUTH", "HELLO", "ACL", "CONFIG", "MIGRATE"]
                .iter()
                .any(|c| name.trim_matches(['"', '\'']).eq_ignore_ascii_case(c))
        }
    };
    if secret {
        let end = first
            .find(|c: char| c.is_whitespace() || c == '(')
            .unwrap_or(first.len());
        return format!("{} …", &first[..end]);
    }
    if lines.next().is_some() {
        format!("{first} …")
    } else {
        first.to_owned()
    }
}

/// The store a console file runs on (behaviour 11): the one it is bound to or in whose folder it
/// lies, else the only one of its system.
pub fn console_store(root: &Path, file: &Path, stores: &[StoreProfile]) -> Option<StoreProfile> {
    let system = System::of_console(file)?;
    let mut fitting = stores.iter().filter(|s| s.system == system);
    let bound =
        ferris_idea_database::bound_id(root, file, &|id| fitting.clone().any(|s| s.id == id));
    match bound {
        Some(id) => fitting.find(|s| s.id == id).cloned(),
        None => fitting.next().filter(|_| fitting.next().is_none()).cloned(),
    }
}

/// Creates the next console file of `store` (empty) and returns its path.
pub fn create_store_console(root: &Path, store: &StoreProfile) -> io::Result<PathBuf> {
    ferris_idea_database::create_console_file(root, &store.id, store.system.console_extension())
}

/// One command of a console text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleCommand {
    /// The command.
    pub text: String,
    /// Where it stands in the console text, in characters.
    pub range: Range<usize>,
}

/// The commands a run sends (behaviour 12): of the selection, else the one at the caret. Positions
/// are characters.
pub fn console_commands(
    system: System,
    text: &str,
    selection: Range<usize>,
    caret: usize,
) -> Vec<ConsoleCommand> {
    let chars: Vec<char> = text.chars().collect();
    let command = |range: Range<usize>| {
        let range = trimmed(&chars, range);
        ConsoleCommand {
            text: chars[range.clone()].iter().collect(),
            range,
        }
    };
    let selection = trimmed(&chars, selection);
    match system {
        // A selection is one command.
        System::Mongodb if !selection.is_empty() => vec![command(selection)],
        System::Mongodb => {
            let all = mongo_commands(&chars);
            let line = chars[..caret.min(chars.len())]
                .iter()
                .rposition(|c| *c == '\n')
                .map_or(0, |i| i + 1);
            all.iter()
                .find(|r| (r.start..=r.end).contains(&caret))
                // Behind the `;` or in front of the indented command: the one on this line.
                .or_else(|| all.iter().rfind(|r| r.end > line && r.start < caret))
                .or_else(|| {
                    let blank = |r: &Range<usize>| !chars[caret..r.start].contains(&'\n');
                    all.iter().find(|r| r.start >= caret && blank(r))
                })
                .cloned()
                .map(command)
                .into_iter()
                .collect()
        }
        System::Redis => {
            let mut out = Vec::new();
            let mut start = 0;
            for line in chars.split(|c| *c == '\n') {
                let whole = start..start + line.len();
                start = whole.end + 1;
                let chosen = if selection.is_empty() {
                    (whole.start..=whole.end).contains(&caret)
                } else {
                    whole.start < selection.end && whole.end > selection.start
                };
                let part = if selection.is_empty() {
                    whole
                } else {
                    whole.start.max(selection.start)..whole.end.min(selection.end)
                };
                if chosen {
                    let c = command(part);
                    if !c.text.is_empty() && !c.text.starts_with('#') {
                        out.push(c);
                    }
                }
            }
            out
        }
    }
}

fn trimmed(chars: &[char], range: Range<usize>) -> Range<usize> {
    let (mut start, mut end) = (
        range.start.min(chars.len()),
        range.end.min(chars.len()).max(range.start.min(chars.len())),
    );
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    start..end
}

/// Where the commands of a MongoDB console text stand: a command ends with `;` or with its line,
/// unless a bracket is open or the next line goes on with `.`. Strings, regular expressions and
/// comments are stepped over.
fn mongo_commands(chars: &[char]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut start: Option<usize> = None;
    let mut depth = 0_usize;
    // The last character that is neither blank nor comment.
    let mut last = '\0';
    let mut i = 0;
    let mut close = |start: &mut Option<usize>, end: usize| {
        if let Some(s) = start.take() {
            out.push(s..end);
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '/' if next == Some('/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if next == Some('*') => {
                i += 2;
                while i < chars.len() && !(chars[i - 1] == '*' && chars[i] == '/') {
                    i += 1;
                }
                i += 1;
                continue;
            }
            '\n' if depth == 0 => {
                let goes_on = chars[i..].iter().find(|c| !c.is_whitespace()) == Some(&'.');
                if !goes_on {
                    close(&mut start, i);
                }
            }
            ';' if depth == 0 => {
                close(&mut start, i + 1);
                last = '\0';
            }
            c if c.is_whitespace() => {}
            c => {
                start.get_or_insert(i);
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = depth.saturating_sub(1),
                    '"' | '\'' => i = quoted_end(chars, i, c),
                    '/' if matches!(last, '(' | ',' | ':' | '[') => i = quoted_end(chars, i, '/'),
                    _ => {}
                }
                last = c;
            }
        }
        i += 1;
    }
    close(&mut start, chars.len());
    out
}

/// The beginning of the command that is being typed at the end of `text`: what completion looks at.
fn typed_command(system: System, text: &str) -> &str {
    let chars: Vec<char> = text.chars().collect();
    let start = match system {
        System::Redis => return text.rsplit('\n').next().unwrap_or_default(),
        System::Mongodb => mongo_commands(&chars)
            .last()
            .filter(|r| r.end == chars.len() && !text.ends_with(';'))
            .map_or(chars.len(), |r| r.start),
    };
    let at = text
        .char_indices()
        .nth(start)
        .map_or(text.len(), |(i, _)| i);
    &text[at..]
}

fn complete(
    system: System,
    typed: &str,
    context: &MongoContext,
    keys: Vec<String>,
) -> (usize, Vec<StoreCandidate>) {
    let caret = typed.chars().count();
    match system {
        System::Mongodb => complete_mongo(typed, caret, context),
        System::Redis => complete_redis(typed, caret, &mut |_| keys.clone()),
    }
}

/// The command that lists every document of `collection`.
pub fn list_command(collection: &str) -> String {
    let name = serde_json::Value::from(collection);
    format!("db.getCollection({name}).find({{}})")
}

/// Completion behind `text` (the console up to the caret) without the server: commands, methods
/// and operators (behaviour 14). The number is how many characters before the caret are typed
/// already.
pub fn complete_offline(system: System, text: &str) -> (usize, Vec<StoreCandidate>) {
    let typed = typed_command(system, text);
    let (start, found) = complete(system, typed, &MongoContext::default(), Vec::new());
    (typed.chars().count() - start, found)
}

/// The position of the `quote` that ends what begins at `at`, or of the last character of its line.
fn quoted_end(chars: &[char], at: usize, quote: char) -> usize {
    let mut i = at + 1;
    while i < chars.len() && chars[i] != quote {
        if chars[i] == '\n' {
            return i - 1;
        }
        i += if chars[i] == '\\' { 2 } else { 1 };
    }
    i.min(chars.len().saturating_sub(1))
}

/// The answer to one console command.
#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleReply {
    /// Documents of a `find`, `findOne` or `aggregate`.
    Documents {
        /// The page.
        documents: Vec<Document>,
        /// Its number, from 0.
        page: usize,
        /// Whether another page follows.
        more: bool,
        /// Whether the command only reads and can be sent again for another page.
        pages: bool,
        /// The database it ran in.
        database: String,
        /// The collection of a `find` without projection: its documents are whole and can be
        /// edited.
        editable: Option<String>,
    },
    /// Anything else as text.
    Text(String),
}

/// The session of one console.
pub enum StoreSession {
    /// MongoDB.
    Mongodb(MongoSession),
    /// Redis.
    Redis(Box<RedisSession>),
}

impl StoreSession {
    /// Connects; `database` is where an earlier session of the same console was.
    pub async fn connect(
        profile: &StoreProfile,
        password: Option<Secret>,
        database: Option<&str>,
    ) -> Result<Self, StoreError> {
        Ok(match profile.system {
            System::Mongodb => {
                let mut s = MongoSession::connect(profile, password).await?;
                if let Some(name) = database {
                    s.set_database(name);
                }
                StoreSession::Mongodb(s)
            }
            System::Redis => {
                let mut s = RedisSession::connect(profile, password).await?;
                if let Some(n) = database.and_then(|n| n.parse::<u8>().ok()) {
                    s.run(&format!("SELECT {n}"), None, false).await?;
                }
                StoreSession::Redis(Box::new(s))
            }
        })
    }

    /// The database the next command works in.
    pub fn database(&self) -> String {
        match self {
            StoreSession::Mongodb(s) => s.database().to_owned(),
            StoreSession::Redis(s) => s.db().to_string(),
        }
    }

    /// Runs one command of a person; `confirmed` answers the question that [`StoreError::Confirm`]
    /// asked. An error reply of Redis is an error here.
    pub async fn run(
        &mut self,
        command: &str,
        page: usize,
        page_size: usize,
        confirmed: bool,
    ) -> Result<ConsoleReply, StoreError> {
        match self {
            StoreSession::Mongodb(s) => {
                let parsed = parse_command(command)?;
                let reply = s.run(command, page, page_size, confirmed, None).await?;
                Ok(mongo_reply(&parsed, s.database(), reply))
            }
            StoreSession::Redis(s) => match s.run(command, None, confirmed).await?.pop() {
                Some((_, Reply::Error(message))) => Err(StoreError::Server {
                    code: None,
                    message,
                }),
                Some((_, reply)) => Ok(ConsoleReply::Text(render_reply(&reply))),
                None => Ok(ConsoleReply::Text(String::new())),
            },
        }
    }

    /// Completion behind `text` like [`complete_offline`], with the names of the collections, fields
    /// or keys that can stand there. It only reads.
    pub async fn complete(
        &mut self,
        text: &str,
    ) -> Result<(usize, Vec<StoreCandidate>), StoreError> {
        let mut context = MongoContext::default();
        let mut keys = Vec::new();
        let (system, typed) = match self {
            StoreSession::Mongodb(s) => {
                let typed = typed_command(System::Mongodb, text);
                match mongo_names(typed) {
                    MongoNames::None => {}
                    MongoNames::Collections => context.collections = s.collection_names().await?,
                    MongoNames::Fields(collection) => {
                        let fields = s.sample_fields(s.database(), &collection).await?;
                        let paths = fields.into_iter().map(|f| f.path).collect();
                        context.fields.insert(collection, paths);
                    }
                }
                (System::Mongodb, typed)
            }
            StoreSession::Redis(s) => {
                let typed = typed_command(System::Redis, text);
                if let Some(prefix) = redis_key_prefix(typed) {
                    keys = s.key_names(&prefix).await?;
                }
                (System::Redis, typed)
            }
        };
        let (start, mut found) = complete(system, typed, &context, keys);
        found.retain(|c| c.insert().is_some());
        Ok((typed.chars().count() - start, found))
    }

    /// Reads `key` in the database `database` for the value view (behaviour 15); the session stays
    /// there.
    pub async fn value(&mut self, database: &str, key: &[u8]) -> Result<KeyValue, StoreError> {
        self.select(database).await?.read(key).await
    }

    /// The Redis session, in `database`.
    async fn select(&mut self, database: &str) -> Result<&mut RedisSession, StoreError> {
        let StoreSession::Redis(s) = self else {
            return Err(StoreError::Edit("only a Redis store has keys".into()));
        };
        let db: u8 = database
            .parse()
            .map_err(|_| StoreError::Edit(format!("`{database}` is not a database number")))?;
        if db != s.db() {
            s.run(&format!("SELECT {db}"), None, false).await?;
            if s.db() != db {
                return Err(StoreError::Edit(format!(
                    "database {db} cannot be selected"
                )));
            }
        }
        Ok(s)
    }

    /// Writes a change that the person saw (behaviour 16), only while the document or key is what
    /// it was planned on. A read-only store refuses.
    pub async fn write(&mut self, change: &StoreChange) -> Result<(), StoreError> {
        match (self, &change.what) {
            (StoreSession::Mongodb(s), Planned::Document(edit)) => {
                let own = s.database().to_owned();
                s.set_database(&change.database);
                let written = s.apply_edit(edit, None).await;
                s.set_database(&own);
                written
            }
            (session @ StoreSession::Redis(_), Planned::Key(edit, seen)) => {
                let s = session.select(&change.database).await?;
                s.apply(edit, seen, None).await.map(|_| ())
            }
            _ => Err(StoreError::Edit(
                "the change was made for another database system".into(),
            )),
        }
    }

    /// Reads another page of a reading `command` in the `database` it first ran in; the console
    /// stays in its own. A command that changes anything is refused.
    pub async fn page(
        &mut self,
        command: &str,
        database: &str,
        page: usize,
        page_size: usize,
    ) -> Result<ConsoleReply, StoreError> {
        let StoreSession::Mongodb(s) = self else {
            return Err(StoreError::Edit("only documents have pages".into()));
        };
        if !parse_command(command)?.class().is_read() {
            return Err(StoreError::Edit(
                "a command that writes is not run again for a page".into(),
            ));
        }
        let own = s.database().to_owned();
        s.set_database(database);
        let reply = self.run(command, page, page_size, false).await;
        if let StoreSession::Mongodb(s) = self {
            s.set_database(&own);
        }
        reply
    }
}

fn mongo_reply(command: &MongoCommand, database: &str, reply: MongoReply) -> ConsoleReply {
    match reply {
        MongoReply::Documents {
            documents,
            page,
            more,
        } => ConsoleReply::Documents {
            documents,
            page,
            more,
            database: database.to_owned(),
            pages: command.class().is_read()
                && !matches!(command, MongoCommand::Find { one: true, .. }),
            editable: match command {
                MongoCommand::Find {
                    collection,
                    projection: None,
                    ..
                } => Some(collection.clone()),
                _ => None,
            },
        },
        MongoReply::Value(v) => ConsoleReply::Text(compact(&v)),
        MongoReply::Written(d) => ConsoleReply::Text(compact(&d.into())),
        MongoReply::Message(m) => ConsoleReply::Text(m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(system: System, text: &str) -> Vec<String> {
        let caret = text.chars().position(|c| c == '|').unwrap();
        let text = text.replace('|', "");
        texts(console_commands(system, &text, caret..caret, caret))
    }

    fn texts(commands: Vec<ConsoleCommand>) -> Vec<String> {
        commands.into_iter().map(|c| c.text).collect()
    }

    #[test]
    fn completion_looks_at_the_command_that_is_typed() {
        let labels = |system, text: &str| {
            let (typed, found) = complete_offline(system, text);
            let names: Vec<String> = found.into_iter().map(|c| c.label).collect();
            (typed, names.join(" "))
        };
        let mongo = |text| labels(System::Mongodb, text);
        // The bracket of the command before does not count.
        let methods = (5, "findOne".to_owned());
        assert_eq!(mongo("db.a.find({});\ndb.b.findO"), methods);
        assert_eq!(mongo("db.a.find({})\ndb.b.findO"), methods);
        assert_eq!(mongo("db.a.find({\n$exi"), (4, "$exists".into()));
        assert_eq!(mongo("// db.a.f"), (0, String::new()));
        assert_eq!(mongo("db.a.find({});").1, "");
        let redis = |text| labels(System::Redis, text);
        assert_eq!(redis("GET \"open\nhgeta"), (5, "HGETALL".into()));
        assert_eq!(redis("GET us"), (2, String::new()));
        assert_eq!(redis("# GET us").1, "");
    }

    #[test]
    fn the_mongodb_command_at_the_caret() {
        let m = |t| at(System::Mongodb, t);
        assert_eq!(m("show dbs\nuse a|pp\ndb.a.find()"), ["use app"]);
        assert_eq!(m("|db.a.find(); db.b.find()"), ["db.a.find();"]);
        assert_eq!(m("db.a.find(); db.|b.find()"), ["db.b.find()"]);
        assert_eq!(m("db.a.find();  |\ndb.b.drop()"), ["db.a.find();"]);
        assert_eq!(m("  |  db.a.find()\ndb.b.drop()"), ["db.a.find()"]);
        assert_eq!(
            m("db.a.find({\n  x: 1,|\n\n  y: 2\n})\n  .sort({x: 1})\ndb.b.drop()"),
            ["db.a.find({\n  x: 1,\n\n  y: 2\n})\n  .sort({x: 1})"]
        );
        // Brackets and ends inside strings, expressions and comments count for nothing.
        assert_eq!(
            m("db.a.find({s: '};(', r: /[;)]\\/\\//, q: \"\\\"}\"}) // ; }\ndb.b.|find()"),
            ["db.b.find()"]
        );
        assert_eq!(m("/* db.x.drop();\n */ db.a.fi|nd()"), ["db.a.find()"]);
        // An empty line runs nothing, whatever stands above and below.
        assert!(m("db.a.drop()\n|\ndb.b.drop()").is_empty());
        assert!(m("|").is_empty());
        assert!(m("// db.a.dr|op()").is_empty());
    }

    #[test]
    fn a_selection_is_one_mongodb_command_and_many_redis_lines() {
        let text = "SET a 1\n\n# note\n  GET a\nDEL a";
        let all = 0..text.chars().count();
        assert_eq!(
            texts(console_commands(System::Redis, text, all, 0)),
            ["SET a 1", "GET a", "DEL a"]
        );
        let commands = console_commands(System::Redis, text, 2..5, 0);
        assert_eq!(commands[0].text, "T a");
        let commands = console_commands(System::Mongodb, " db.a.find() ", 0..13, 0);
        assert_eq!(commands[0].range, 1..12);
    }

    #[test]
    fn the_redis_line_at_the_caret() {
        let r = |t| at(System::Redis, t);
        assert_eq!(r("SET a 1\nGET| a\nDEL a"), ["GET a"]);
        assert_eq!(r("SET a 1|\nGET a"), ["SET a 1"]);
        assert!(r("SET a 1\n# D|EL a\nGET a").is_empty());
        assert!(r("SET a 1\n|\nDEL a").is_empty());
    }

    #[test]
    fn output_repeats_no_password() {
        let echo = |s, t| command_echo(s, t);
        assert_eq!(echo(System::Redis, "auth default hunter2"), "auth …");
        assert_eq!(echo(System::Redis, "CONFIG SET requirepass x"), "CONFIG …");
        assert_eq!(echo(System::Redis, "GET auth"), "GET auth");
        assert_eq!(
            echo(
                System::Mongodb,
                "db.runCommand({createUser: 'a', pwd: 'b'})"
            ),
            "db.runCommand …"
        );
        assert_eq!(echo(System::Mongodb, "db.a.find({\n})"), "db.a.find({ …");
    }

    #[test]
    fn a_console_file_belongs_to_its_store() {
        let root =
            std::env::temp_dir().join(format!("ferris-idea-store-console-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = |name: &str, url: &str| StoreProfile::from_url(name, url).unwrap();
        let docs = store("docs", "mongodb://localhost/app");
        let more = store("more", "mongodb://localhost/other");
        let cache = store("cache", "redis://localhost/0");
        let stores = [docs.clone(), more.clone(), cache.clone()];
        let first = create_store_console(&root, &more).unwrap();
        let second = create_store_console(&root, &more).unwrap();
        assert!(first.ends_with(format!(".ferris-idea/consoles/{}/console.mongodb", more.id)));
        assert!(second.ends_with("console_2.mongodb"));
        assert_eq!(console_store(&root, &first, &stores), Some(more.clone()));
        // Elsewhere: the only store of the system, else the one it is bound to.
        let loose = root.join("notes.redis");
        assert_eq!(console_store(&root, &loose, &stores), Some(cache.clone()));
        let loose = root.join("notes.mongodb");
        assert_eq!(console_store(&root, &loose, &stores), None);
        ferris_idea_database::bind_file(&root, &loose, Some(&docs.id)).unwrap();
        assert_eq!(console_store(&root, &loose, &stores), Some(docs));
        // A store of another system never runs it.
        ferris_idea_database::bind_file(&root, &loose, Some(&cache.id)).unwrap();
        assert_eq!(console_store(&root, &loose, &stores), None);
        assert_eq!(console_store(&root, &root.join("a.sql"), &stores), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
