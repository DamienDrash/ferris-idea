//! SPEC-0310 AK-5, SPEC-0311 AK-6, SPEC-0312 AK-6 against real servers. Start them with
//! `nosql.sh start` of the reference environment and export what `nosql.sh env` prints:
//! `FERRIS_IDEA_TEST_MONGO` / `FERRIS_IDEA_TEST_REDIS` (URLs without password) and
//! `FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE` / `FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE`. Without a URL a
//! test says on stderr that it was skipped and why; with `FERRIS_IDEA_TEST_STORES_REQUIRED` set it
//! fails instead, so a run that is meant to reach the servers cannot pass without them.

use std::collections::BTreeSet;

use ferris_idea_database::{
    Permission, Secret, SecretError, SecretRef, SecretStore, default_permissions,
};
use ferris_idea_nosql::bson::Bson;
use ferris_idea_nosql::{
    ConsoleReply, ExportFormat, KeyValue, MongoReply, MongoSession, NamedChange, RedisEdit,
    RedisSession, Reply, SeenValue, StoreChange, StoreError, StoreProfile, StoreTarget,
    StoreWorker, ValueData, add_element, change_field, change_row, delete_key, diff_documents,
    export_documents, plan_replace, plan_update, remove_row, rename_key, set_expiry,
};

/// The URL in `var`, or `None` after saying why the test is skipped (a failure when
/// `FERRIS_IDEA_TEST_STORES_REQUIRED` is set).
fn live_url(var: &str) -> Option<String> {
    match ferris_idea_core::product_var(var) {
        Ok(url) => Some(url),
        Err(_) => {
            let reason = format!(
                "{var} not set: start the containers with `scripts/reference-env/nosql.sh start` \
                 and export what `nosql.sh env` prints"
            );
            assert!(
                ferris_idea_core::product_var_os("FERRIS_IDEA_TEST_STORES_REQUIRED").is_none(),
                "{reason}"
            );
            eprintln!("skipped: {reason}");
            None
        }
    }
}

fn password(var: &str) -> Option<Secret> {
    let path = std::env::var(var).ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    Some(Secret::new(text.trim()))
}

async fn mongo(read_only: bool) -> Option<MongoSession> {
    let url = live_url("FERRIS_IDEA_TEST_MONGO")?;
    let mut p = StoreProfile::from_url("live mongo", &url).unwrap();
    p.read_only = read_only;
    Some(
        MongoSession::connect(&p, password("FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE"))
            .await
            .unwrap(),
    )
}

async fn redis(read_only: bool) -> Option<RedisSession> {
    let url = live_url("FERRIS_IDEA_TEST_REDIS")?;
    let mut p = StoreProfile::from_url("live redis", &url).unwrap();
    p.read_only = read_only;
    Some(
        RedisSession::connect(&p, password("FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE"))
            .await
            .unwrap(),
    )
}

fn docs(reply: MongoReply) -> (Vec<ferris_idea_nosql::bson::Document>, bool) {
    match reply {
        MongoReply::Documents {
            documents, more, ..
        } => (documents, more),
        other => panic!("expected documents, got {other:?}"),
    }
}

#[tokio::test]
async fn mongo_tree_crud_paging_and_edit_conflict() {
    let Some(mut s) = mongo(false).await else {
        return;
    };
    let db = format!("ferris_idea_live_{}", std::process::id());
    s.run(&format!("use {db}"), 0, 50, false, None)
        .await
        .unwrap();
    let items: Vec<String> = (0..120)
        .map(|i| {
            format!(
                "{{_id: {i}, name: 'item {i}', price: {}, tags: ['t{}'], dim: {{w: {i}}}}}",
                i % 7,
                i % 3
            )
        })
        .collect();
    let insert = format!("db.items.insertMany([{}])", items.join(","));
    match s.run(&insert, 0, 50, false, None).await.unwrap() {
        MongoReply::Written(w) => assert_eq!(w.get_i64("insertedCount").unwrap(), 120),
        other => panic!("{other:?}"),
    }

    // Tree.
    assert!(s.databases().await.unwrap().iter().any(|d| d.name == db));
    let colls = s.collections(&db).await.unwrap();
    assert_eq!(colls.len(), 1);
    assert_eq!(
        (colls[0].name.as_str(), colls[0].kind, colls[0].count),
        ("items", "collection", Some(120))
    );
    s.run(
        "db.items.createIndex({price: -1}, {name: 'by_price', unique: false})",
        0,
        50,
        false,
        None,
    )
    .await
    .unwrap();
    let indexes = s.indexes(&db, "items").await.unwrap();
    assert!(
        indexes
            .iter()
            .any(|i| i.name == "by_price" && i.keys == r#"{"price":-1}"#),
        "{indexes:?}"
    );
    let fields = s.sample_fields(&db, "items").await.unwrap();
    let paths: Vec<&str> = fields.iter().map(|f| f.path.as_str()).collect();
    assert!(
        paths.contains(&"dim.w") && paths.contains(&"tags"),
        "{paths:?}"
    );

    // The browser tree (SPEC-0310 behaviour 5).
    let level = ferris_idea_nosql::browse_mongo(&s, &[]).await.unwrap();
    assert!(level.iter().any(|i| i.label == db && i.kind == "database"));
    let level = ferris_idea_nosql::browse_mongo(&s, std::slice::from_ref(&db))
        .await
        .unwrap();
    assert_eq!(level[0].label, "items");
    assert_eq!(level[0].detail, "120 documents");
    let path = vec![db.clone(), "items".to_owned(), "indexes".to_owned()];
    let level = ferris_idea_nosql::browse_mongo(&s, &path).await.unwrap();
    assert!(level.iter().any(|i| i.label == "by_price"), "{level:?}");
    let path = vec![db.clone(), "items".to_owned(), "fields".to_owned()];
    let level = ferris_idea_nosql::browse_mongo(&s, &path).await.unwrap();
    assert!(
        level
            .iter()
            .any(|i| i.label == "price" && i.detail.starts_with("int32")),
        "{level:?}"
    );

    // Paging with sort, limit and skip.
    let (page0, more) = docs(
        s.run("db.items.find({}).sort({_id: 1})", 0, 50, false, None)
            .await
            .unwrap(),
    );
    assert_eq!((page0.len(), more), (50, true));
    let (page2, more) = docs(
        s.run("db.items.find({}).sort({_id: 1})", 2, 50, false, None)
            .await
            .unwrap(),
    );
    assert_eq!((page2.len(), more), (20, false));
    assert_eq!(page2[0].get_i32("_id").unwrap(), 100);
    let (limited, more) = docs(
        s.run(
            "db.items.find({price: {$gte: 3}}, {name: 1}).sort({_id: -1}).skip(1).limit(5)",
            0,
            50,
            false,
            None,
        )
        .await
        .unwrap(),
    );
    assert_eq!((limited.len(), more), (5, false));
    assert!(limited[0].get("price").is_none(), "projection");
    let (one, _) = docs(
        s.run("db.items.findOne({_id: 7})", 0, 50, false, None)
            .await
            .unwrap(),
    );
    assert_eq!(one[0].get_str("name").unwrap(), "item 7");

    match s
        .run("db.items.countDocuments({price: 0})", 0, 50, false, None)
        .await
        .unwrap()
    {
        MongoReply::Value(Bson::Int64(n)) => assert_eq!(n, 18),
        other => panic!("{other:?}"),
    }
    match s
        .run("db.items.distinct('tags')", 0, 50, false, None)
        .await
        .unwrap()
    {
        MongoReply::Value(Bson::Array(v)) => assert_eq!(v.len(), 3),
        other => panic!("{other:?}"),
    }
    let (groups, _) = docs(
        s.run(
            "db.items.aggregate([{$group: {_id: '$price', n: {$sum: 1}}}, {$sort: {_id: 1}}])",
            0,
            50,
            false,
            None,
        )
        .await
        .unwrap(),
    );
    assert_eq!(groups.len(), 7);

    // Edit through the plan; a concurrent change is detected.
    let original = one[0].clone();
    let mut edited = original.clone();
    edited.insert("name", "pencil");
    let edit = plan_update(
        "items",
        &original,
        &diff_documents(&original, &edited).unwrap(),
    )
    .unwrap();
    s.apply_edit(&edit, None).await.unwrap();
    let err = s.apply_edit(&edit, None).await.unwrap_err().to_string();
    assert!(err.contains("changed since it was read"), "{err}");

    // Export streams every page.
    let all = s
        .read_all("db.items.find({}).sort({_id: 1})", None)
        .await
        .unwrap();
    assert_eq!(all.len(), 120);
    assert_eq!(
        export_documents(&all, ExportFormat::Jsonl).lines().count(),
        120
    );

    // Agent rights and confirmation.
    let read: BTreeSet<Permission> = default_permissions();
    let err = s
        .run("db.items.insertOne({_id: 999})", 0, 50, false, Some(&read))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            StoreError::Refused {
                needed: Permission::ModifyData,
                ..
            }
        ),
        "{err}"
    );
    let err = s
        .run("db.items.deleteMany({})", 0, 50, false, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("all 120 documents of `items`"), "{err}");
    match s
        .run("db.items.deleteMany({})", 0, 50, true, None)
        .await
        .unwrap()
    {
        MongoReply::Written(w) => assert_eq!(w.get_i64("deletedCount").unwrap(), 120),
        other => panic!("{other:?}"),
    }
    s.run("db.runCommand({dropDatabase: 1})", 0, 50, false, None)
        .await
        .unwrap();

    // Server errors keep their code; parse errors name the offset.
    let err = s
        .run("db.items.find({$bad: 1})", 0, 50, false, None)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, StoreError::Server { code: Some(_), .. }),
        "{err}"
    );
    let err = s
        .run("db.items.find({a: x})", 0, 50, false, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("at 18:"), "{err}");
}

#[tokio::test]
async fn mongo_read_only_refuses_writes() {
    let Some(mut s) = mongo(true).await else {
        return;
    };
    let err = s
        .run("db.x.insertOne({a: 1})", 0, 50, false, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("read-only"), "{err}");
    let err = s
        .run("db.runCommand({dropDatabase: 1})", 0, 50, false, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("read-only"), "{err}");
    assert!(
        s.run("db.runCommand({ping: 1})", 0, 50, false, None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn redis_types_ttl_pages_and_rights() {
    let Some(mut s) = redis(false).await else {
        return;
    };
    let p = format!("ferris-idea:live:{}", std::process::id());
    let script = format!(
        "SET {p}:s \"hello world\"\nSET {p}:j '{{\"a\": 1}}'\nSET {p}:bin \"\\xff\\x00\"\n\
         HSET {p}:h f1 v1 f2 v2\nRPUSH {p}:l a b c\nSADD {p}:set x y\nZADD {p}:z 1 one 2.5 two\n\
         XADD {p}:x 1-1 k v\nEXPIRE {p}:s 100"
    );
    let replies = s.run(&script, None, false).await.unwrap();
    assert_eq!(replies.len(), 9);
    assert!(
        replies.iter().all(|(_, r)| !matches!(r, Reply::Error(_))),
        "{replies:?}"
    );

    let v = s.read(format!("{p}:s").as_bytes()).await.unwrap();
    assert_eq!((v.kind.as_str(), v.total), ("string", 11));
    assert!(
        matches!(v.ttl, Some(t) if (1..=100).contains(&t)),
        "{:?}",
        v.ttl
    );
    assert_eq!(v.data, ValueData::String(b"hello world".to_vec()));
    let v = s.read(format!("{p}:bin").as_bytes()).await.unwrap();
    assert_eq!(v.data, ValueData::String(vec![0xff, 0x00]));
    assert_eq!(
        ferris_idea_nosql::bytes_display(&[0xff, 0x00]),
        "0xff00 (2 bytes)"
    );
    let v = s.read(format!("{p}:h").as_bytes()).await.unwrap();
    assert_eq!((v.kind.as_str(), v.total, v.shown()), ("hash", 2, 2));
    let v = s.read(format!("{p}:l").as_bytes()).await.unwrap();
    assert_eq!(
        v.data,
        ValueData::Items(vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()])
    );
    let v = s.read(format!("{p}:set").as_bytes()).await.unwrap();
    assert_eq!(v.data, ValueData::Items(vec![b"x".to_vec(), b"y".to_vec()]));
    let v = s.read(format!("{p}:z").as_bytes()).await.unwrap();
    assert_eq!(
        v.data,
        ValueData::Scored(vec![(b"one".to_vec(), 1.0), (b"two".to_vec(), 2.5)])
    );
    let v = s.read(format!("{p}:x").as_bytes()).await.unwrap();
    assert_eq!(
        v.data,
        ValueData::Stream(vec![("1-1".into(), vec![(b"k".to_vec(), b"v".to_vec())])])
    );

    // Edits: TTL removed, rename refused on a clash, list element set.
    let key = format!("{p}:s").into_bytes();
    let seen = s.read(&key).await.unwrap();
    s.apply(
        &RedisEdit::Ttl {
            key: key.clone(),
            seconds: None,
        },
        &seen,
        None,
    )
    .await
    .unwrap();
    assert_eq!(s.read(&key).await.unwrap().ttl, None);
    let seen = s.read(&key).await.unwrap();
    let err = s
        .apply(
            &RedisEdit::Rename {
                key: key.clone(),
                to: format!("{p}:h").into_bytes(),
            },
            &seen,
            None,
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("exists; nothing was renamed"), "{err}");
    let seen = s.read(format!("{p}:l").as_bytes()).await.unwrap();
    s.apply(
        &RedisEdit::ListSet {
            key: format!("{p}:l").into_bytes(),
            index: 1,
            value: b"B".to_vec(),
        },
        &seen,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        s.read(format!("{p}:l").as_bytes()).await.unwrap().data,
        ValueData::Items(vec![b"a".to_vec(), b"B".to_vec(), b"c".to_vec()])
    );

    // A wrong-type reply stops the run.
    let replies = s
        .run(&format!("GET {p}:h\nGET {p}:s"), None, false)
        .await
        .unwrap();
    assert_eq!(replies.len(), 1);
    assert!(
        matches!(&replies[0].1, Reply::Error(e) if e.starts_with("WRONGTYPE")),
        "{replies:?}"
    );

    // SCAN pages with "more".
    let many: Vec<String> = (0..1200)
        .map(|i| format!("MSET {p}:page:{i} {i}"))
        .collect();
    s.run(&many.join("\n"), None, false).await.unwrap();
    let pattern = format!("{p}:page:*");
    let (mut cursor, mut seen, mut pages) = (0, 0, 0);
    loop {
        let (next, keys) = s.scan(&pattern, cursor, 500).await.unwrap();
        assert!(keys.len() <= 1200);
        seen += keys.len();
        pages += 1;
        cursor = next;
        if cursor == 0 {
            break;
        }
    }
    assert!(pages > 1, "more than one page");
    assert_eq!(seen, 1200);
    assert!(
        s.databases()
            .await
            .unwrap()
            .iter()
            .any(|(db, n)| *db == s.db() && *n >= 1200)
    );
    let names = s.key_names(&format!("{p}:page:11")).await.unwrap();
    assert!(names.iter().all(|n| n.starts_with(&format!("{p}:page:11"))));

    // The browser tree groups keys by `:` and pages with a cursor.
    let db = s.db().to_string();
    let level = ferris_idea_nosql::browse_redis(&mut s, &[db.clone(), format!("{p}:")], 0)
        .await
        .unwrap();
    assert!(
        level
            .items
            .iter()
            .any(|i| i.label == "page:" && i.kind == "group"),
        "{:?}",
        level.items
    );
    assert!(
        level
            .items
            .iter()
            .filter(|i| i.kind == "key")
            .all(|i| !i.detail.is_empty()),
        "keys show their type: {:?}",
        level.items
    );
    let level = ferris_idea_nosql::browse_redis(&mut s, &[db.clone(), format!("{p}:page:")], 0)
        .await
        .unwrap();
    assert!(level.cursor != 0, "1200 keys need more than one page");
    assert_eq!(level.items.last().unwrap().kind, "more");

    // Rights and confirmation.
    let read = default_permissions();
    let err = s
        .run(&format!("DEL {p}:s"), Some(&read), false)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            StoreError::Refused {
                needed: Permission::ModifyData,
                ..
            }
        ),
        "{err}"
    );
    let err = s.run("FLUSHDB", None, false).await.unwrap_err().to_string();
    assert!(
        err.contains("FLUSHDB deletes database") && err.contains("confirm"),
        "{err}"
    );

    // Clean up.
    let (mut cursor, mut keys) = (0, Vec::new());
    loop {
        let (next, page) = s.scan(&format!("{p}:*"), cursor, 500).await.unwrap();
        keys.extend(page.into_iter().map(|k| String::from_utf8(k.name).unwrap()));
        cursor = next;
        if cursor == 0 {
            break;
        }
    }
    for chunk in keys.chunks(200) {
        s.run(&format!("UNLINK {}", chunk.join(" ")), None, false)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn redis_read_only_refuses_writes() {
    let Some(mut s) = redis(true).await else {
        return;
    };
    let err = s.run("SET a 1", None, false).await.unwrap_err().to_string();
    assert!(err.contains("read-only"), "{err}");
    let err = s
        .run("CONFIG SET maxmemory 1", None, false)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("read-only"), "{err}");
    assert!(s.run("PING", None, false).await.is_ok());
}

#[tokio::test]
async fn test_connection_names_the_server_version() {
    for (var, pw) in [
        (
            "FERRIS_IDEA_TEST_MONGO",
            "FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE",
        ),
        (
            "FERRIS_IDEA_TEST_REDIS",
            "FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE",
        ),
    ] {
        let Some(url) = live_url(var) else {
            continue;
        };
        let p = StoreProfile::from_url("live", &url).unwrap();
        let note = ferris_idea_nosql::test_store(&p, password(pw))
            .await
            .unwrap();
        assert!(
            note.starts_with("Connected: ") && note.contains("8."),
            "{note}"
        );
        let err = ferris_idea_nosql::test_store(&p, Some(Secret::new("wrong")))
            .await
            .unwrap_err();
        assert!(matches!(err, StoreError::Connect { .. }), "{err}");
    }
}

/// Runs one console command that must succeed.
async fn mongo_run(s: &mut MongoSession, text: &str) -> MongoReply {
    s.run(text, 0, 50, true, None)
        .await
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// One edit planned from `seen` while somebody else changes the document with `theirs` first:
/// nothing may be written, and their document stays as it is. Returns what went wrong.
async fn mongo_conflict(
    s: &mut MongoSession,
    seen: &str,
    edited: &str,
    theirs: &str,
) -> Option<String> {
    mongo_run(s, "db.guard.deleteMany({})").await;
    mongo_run(s, &format!("db.guard.insertOne({seen})")).await;
    let original = docs(mongo_run(s, "db.guard.findOne({})").await).0.remove(0);
    mongo_run(s, theirs).await;
    let before = docs(mongo_run(s, "db.guard.findOne({})").await).0;
    // The edited document is read back from the server, so its types are the server's own.
    mongo_run(s, "db.edited.deleteMany({})").await;
    mongo_run(s, &format!("db.edited.insertOne({edited})")).await;
    let edited = docs(mongo_run(s, "db.edited.findOne({})").await)
        .0
        .remove(0);
    let edit = plan_update(
        "guard",
        &original,
        &diff_documents(&original, &edited).unwrap(),
    )
    .unwrap();
    let result = s.apply_edit(&edit, None).await;
    let after = docs(mongo_run(s, "db.guard.findOne({})").await).0;
    if format!("{before:?}") != format!("{after:?}") {
        return Some(format!("{theirs}: {before:?} was overwritten: {after:?}"));
    }
    match result {
        Err(e) if e.to_string().contains("changed since it was read") => None,
        other => Some(format!("{theirs}: {other:?}")),
    }
}

/// SPEC-0311 behaviour 7: an edit is written only while the stored value is exactly the one read.
#[tokio::test]
async fn mongo_edit_never_overwrites_somebody_elses_change() {
    let Some(mut s) = mongo(false).await else {
        return;
    };
    let db = format!("ferris_idea_guard_{}", std::process::id());
    mongo_run(&mut s, &format!("use {db}")).await;
    let mut wrong = Vec::new();
    for (seen, edited, theirs) in [
        // The field was null and somebody removed it.
        (
            "{_id: 1, a: null}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$unset: {a: ''}})",
        ),
        // The field became an array that contains the old value.
        (
            "{_id: 1, a: 'x'}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$set: {a: ['x', 'theirs']}})",
        ),
        (
            "{_id: 1, a: null}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$set: {a: [null, 'theirs']}})",
        ),
        // Removing a field whose value became an array.
        (
            "{_id: 1, a: 'x', b: 1}",
            "{_id: 1, b: 1}",
            "db.guard.updateOne({_id: 1}, {$set: {a: ['x', 'theirs']}})",
        ),
        // The same number in another type, at the top and inside a list and a document.
        (
            "{_id: 1, a: NumberInt(1)}",
            "{_id: 1, a: NumberInt(2)}",
            "db.guard.updateOne({_id: 1}, {$set: {a: NumberLong(1)}})",
        ),
        (
            "{_id: 1, a: [NumberInt(1), {b: 2.5}]}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$set: {a: [NumberInt(1), {b: NumberDecimal('2.5')}]}})",
        ),
        (
            "{_id: 1, a: NumberDecimal('1.0')}",
            "{_id: 1, a: 2}",
            "db.guard.updateOne({_id: 1}, {$set: {a: NumberDecimal('1.00')}})",
        ),
        // The enclosing document became a list of such documents.
        (
            "{_id: 1, d: {h: 2}}",
            "{_id: 1, d: {h: 3}}",
            "db.guard.updateOne({_id: 1}, {$set: {d: [{h: 2}]}})",
        ),
        // The enclosing document was removed while a field was added to it.
        (
            "{_id: 1, d: {h: 2}}",
            "{_id: 1, d: {h: 2, w: 1}}",
            "db.guard.updateOne({_id: 1}, {$unset: {d: ''}})",
        ),
        // A regular expression matches text; as a value it is only itself.
        (
            "{_id: 1, a: /x/}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$set: {a: 'xyz theirs'}})",
        ),
    ] {
        wrong.extend(mongo_conflict(&mut s, seen, edited, theirs).await);
    }

    // A collection that compares without case: `pen` is not `PEN`.
    mongo_run(&mut s, "db.guard.drop()").await;
    mongo_run(
        &mut s,
        "db.runCommand({create: 'guard', collation: {locale: 'en', strength: 1}})",
    )
    .await;
    wrong.extend(
        mongo_conflict(
            &mut s,
            "{_id: 1, a: 'pen'}",
            "{_id: 1, a: 'mine'}",
            "db.guard.updateOne({_id: 1}, {$set: {a: 'PEN'}})",
        )
        .await,
    );

    // Unchanged documents with every awkward value are still written.
    for (seen, edited) in [
        ("{_id: 1, a: null}", "{_id: 1, a: 2}"),
        ("{_id: 1, a: /x/i}", "{_id: 1}"),
        ("{_id: 1, a: '$b'}", "{_id: 1, a: '$c'}"),
        ("{_id: 'Pen', a: [], b: {}}", "{_id: 'Pen', a: 1, b: 2}"),
        (
            "{_id: 1, d: {l: [NumberInt(1), 0.0, -0.0, NumberDecimal('1.00'), null, {x: [{}]}], e: {}}}",
            "{_id: 1, d: {l: 'mine', e: {n: 1}}}",
        ),
    ] {
        for whole in [false, true] {
            mongo_run(&mut s, "db.guard.deleteMany({})").await;
            mongo_run(&mut s, "db.edited.deleteMany({})").await;
            mongo_run(&mut s, &format!("db.guard.insertOne({seen})")).await;
            mongo_run(&mut s, &format!("db.edited.insertOne({edited})")).await;
            let was = docs(mongo_run(&mut s, "db.guard.findOne({})").await).0;
            let new = docs(mongo_run(&mut s, "db.edited.findOne({})").await).0;
            let edit = if whole {
                plan_replace("guard", &was[0], &new[0])
            } else {
                plan_update("guard", &was[0], &diff_documents(&was[0], &new[0]).unwrap())
            };
            let result = s.apply_edit(&edit.unwrap(), None).await;
            let now = docs(mongo_run(&mut s, "db.guard.findOne({})").await).0;
            if result.is_err() || now != new {
                wrong.push(format!("{seen} was not written: {result:?}"));
            }
        }
    }

    // Replacing the whole document: a field somebody added is a change too.
    mongo_run(&mut s, "db.guard.deleteMany({})").await;
    mongo_run(&mut s, "db.guard.insertOne({_id: 1, a: 1})").await;
    let original = docs(mongo_run(&mut s, "db.guard.findOne({})").await)
        .0
        .remove(0);
    mongo_run(
        &mut s,
        "db.guard.updateOne({_id: 1}, {$set: {theirs: 'kept'}})",
    )
    .await;
    let mut replacement = original.clone();
    replacement.insert("a", "mine");
    let edit = plan_replace("guard", &original, &replacement).unwrap();
    if s.apply_edit(&edit, None).await.is_ok() {
        wrong.push("replaceOne dropped the field somebody else added".into());
    }
    mongo_run(&mut s, "db.runCommand({dropDatabase: 1})").await;
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// SPEC-0312 behaviour 4: an edit is written only while the key is what was read, type and
/// lifetime included.
#[tokio::test]
async fn redis_edit_never_overwrites_somebody_elses_change() {
    let Some(mut s) = redis(false).await else {
        return;
    };
    let k = format!("ferris-idea:guard:{}", std::process::id());
    let key = || k.clone().into_bytes();
    let b = |t: &str| t.as_bytes().to_vec();
    let set = |v: &str| RedisEdit::SetString {
        key: key(),
        value: b(v),
    };
    let ttl = |seconds| RedisEdit::Ttl {
        key: key(),
        seconds,
    };
    let field = |f: &str| RedisEdit::HashSet {
        key: key(),
        field: b(f),
        value: b("mine"),
    };
    let score = RedisEdit::ZsetAdd {
        key: key(),
        member: b("m"),
        score: 9.0,
    };
    let delete = RedisEdit::Delete { key: key() };
    let mut wrong = Vec::new();
    // What was there when the key was read, what somebody else did then, the edit, and whether it
    // may still be written.
    for (seen, theirs, edit, written) in [
        ("SET K old", "SET K theirs", set("mine"), false),
        ("SET K old", "DEL K\nHSET K f theirs", set("mine"), false),
        ("SET K old", "DEL K", set("mine"), false),
        ("SET K old PX 60000", "PEXPIRE K 0", set("mine"), false),
        ("SET K old", "PING", set("mine"), true),
        ("SET K old", "SET K old2\nSET K old", set("mine"), true),
        ("DEL K", "SET K theirs", set("mine"), false),
        ("DEL K", "PING", set("mine"), true),
        ("SET K old", "SET K theirs", delete.clone(), false),
        ("RPUSH K a", "RPUSH K theirs", delete.clone(), false),
        ("SET K old EX 100", "EXPIRE K 5000", ttl(Some(10)), false),
        ("SET K old EX 100", "PERSIST K", ttl(Some(10)), false),
        ("SET K old", "SET K theirs", ttl(Some(10)), false),
        ("SET K old EX 100", "PING", ttl(Some(10)), true),
        ("HSET K f old", "HSET K f theirs", field("f"), false),
        ("HSET K f old", "HDEL K f\nHSET K g 1", field("f"), false),
        ("HSET K f old", "HSET K g theirs", field("g"), false),
        ("HSET K f old", "HSET K g theirs", field("f"), true),
        (
            "RPUSH K a b",
            "LPUSH K theirs",
            RedisEdit::ListSet {
                key: key(),
                index: 0,
                value: b("mine"),
            },
            false,
        ),
        (
            "SADD K a b",
            "DEL K",
            RedisEdit::SetAdd {
                key: key(),
                member: b("c"),
            },
            false,
        ),
        (
            "SADD K a b",
            "SREM K a",
            RedisEdit::SetRemove {
                key: key(),
                member: b("a"),
            },
            false,
        ),
        ("ZADD K 1 m", "ZADD K 2 m", score.clone(), false),
        ("ZADD K 1.1 m", "ZADD K 2 other", score, true),
    ] {
        let theirs = theirs.replace('K', &k);
        s.run(&format!("DEL {k}\n{}", seen.replace('K', &k)), None, false)
            .await
            .unwrap();
        let was = s.read(k.as_bytes()).await.unwrap();
        s.run(&theirs, None, false).await.unwrap();
        let before = s.read(k.as_bytes()).await.unwrap();
        let result = s.apply(&edit, &was, None).await;
        let after = s.read(k.as_bytes()).await.unwrap();
        // The lifetime counts down between two reads; the moment it ends does not.
        let touched = (&before.kind, &before.data, before.expires_at)
            != (&after.kind, &after.data, after.expires_at);
        let refused =
            matches!(&result, Err(e) if e.to_string().contains("changed since it was read"));
        if touched != written || refused == written {
            wrong.push(format!(
                "{seen} / {theirs} / {}: {result:?}, {before:?} became {after:?}",
                edit.preview()
            ));
        }
    }

    // SPEC-0312 AK-8: exactly the chosen one of several equal elements goes, and the lifetime
    // stays; not when the list became another one.
    let items = |v: &KeyValue| match &v.data {
        ValueData::Items(i) => i
            .iter()
            .map(|i| String::from_utf8_lossy(i).into_owned())
            .collect(),
        other => vec![format!("{other:?}")],
    };
    let list = "a ferris-idea:removed b a a";
    let fill = format!("DEL {k}\nRPUSH {k} {list}\nEXPIRE {k} 5000");
    for index in 0..5 {
        s.run(&fill, None, false).await.unwrap();
        let was = s.read(k.as_bytes()).await.unwrap();
        let edit = RedisEdit::list_remove(&was, index).unwrap();
        assert_eq!(
            s.apply(&edit, &was, None).await.unwrap(),
            ferris_idea_nosql::Reply::Int(1)
        );
        let now = s.read(k.as_bytes()).await.unwrap();
        let mut left: Vec<String> = list.split(' ').map(str::to_owned).collect();
        left.remove(index);
        assert_eq!(items(&now), left, "element {index}");
        assert_eq!(now.expires_at, was.expires_at);
        // The list is another one now.
        let again = s.apply(&edit, &was, None).await.unwrap_err();
        assert!(again.to_string().contains("changed since"), "{again}");
        assert_eq!(items(&s.read(k.as_bytes()).await.unwrap()), left);
    }

    // A key that is not there: only an edit that writes a new one runs.
    s.run(&format!("DEL {k}"), None, false).await.unwrap();
    let absent = KeyValue::absent(k.as_bytes());
    let err = s.apply(&delete, &absent, None).await.unwrap_err();
    assert!(err.to_string().contains("does not exist"), "{err}");
    s.apply(&field("f"), &absent, None).await.unwrap();
    s.run(&format!("DEL {k}"), None, false).await.unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The key changes between the comparison and the write: the server drops the transaction.
#[tokio::test]
async fn redis_edit_loses_a_race_without_writing() {
    let (Some(mut mine), Some(mut theirs)) = (redis(false).await, redis(false).await) else {
        return;
    };
    let k = format!("ferris-idea:race:{}", std::process::id());
    mine.run(&format!("SET {k} 0"), None, false).await.unwrap();
    let count = async {
        for _ in 0..500 {
            theirs.run(&format!("INCR {k}"), None, false).await.unwrap();
        }
    };
    let edits = async {
        let (mut added, mut refused) = (0_i64, 0);
        for _ in 0..200 {
            let seen = mine.read(k.as_bytes()).await.unwrap();
            let ValueData::String(text) = &seen.data else {
                panic!("{seen:?}")
            };
            let n: i64 = String::from_utf8_lossy(text).parse().unwrap();
            let edit = RedisEdit::SetString {
                key: k.clone().into_bytes(),
                value: (n + 1000).to_string().into_bytes(),
            };
            match mine.apply(&edit, &seen, None).await {
                Ok(_) => added += 1000,
                Err(e) => {
                    assert!(e.to_string().contains("changed since it was read"), "{e}");
                    refused += 1;
                }
            }
        }
        (added, refused)
    };
    let ((), (added, refused)) = tokio::join!(count, edits);
    let end = mine.read(k.as_bytes()).await.unwrap();
    mine.run(&format!("DEL {k}"), None, false).await.unwrap();
    // Not one of the 500 increments was lost, whichever way the two interleaved.
    assert_eq!(
        end.data,
        ValueData::String((added + 500).to_string().into_bytes()),
        "{refused} edits refused"
    );
}

/// The test password of one server, as the keychain would give it.
struct Password(&'static str);

impl SecretStore for Password {
    fn get(&self, _: &SecretRef) -> Result<Option<Secret>, SecretError> {
        Ok(password(self.0))
    }
    fn set(&self, _: &SecretRef, _: &Secret) -> Result<(), SecretError> {
        Ok(())
    }
    fn delete(&self, _: &SecretRef) -> Result<(), SecretError> {
        Ok(())
    }
}

fn console(url: &str, password: &'static str) -> Option<StoreWorker> {
    let mut p = StoreProfile::from_url("console", &live_url(url)?).unwrap();
    p.secret = Some(SecretRef {
        service: "test".into(),
        account: "console".into(),
    });
    Some(StoreWorker::open(p, Box::new(Password(password))))
}

async fn send(w: &StoreWorker, command: &str, yes: bool) -> Result<ConsoleReply, StoreError> {
    let command = command.to_owned();
    let work = w.run(move |s| Box::pin(async move { s.run(&command, 0, 50, yes).await }));
    work.reply.await.expect("the worker lives")
}

fn text(reply: Result<ConsoleReply, StoreError>) -> String {
    match reply {
        Ok(ConsoleReply::Text(t)) => t,
        other => panic!("{other:?}"),
    }
}

/// Stops `command` while it runs; the reply must come at once.
async fn stopped(w: &StoreWorker, command: &str) {
    let command = command.to_owned();
    let work = w.run(move |s| Box::pin(async move { s.run(&command, 0, 50, false).await }));
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let asked = std::time::Instant::now();
    work.stop.stop();
    let reply = work.reply.await.unwrap();
    assert!(matches!(reply, Err(StoreError::Stopped)), "{reply:?}");
    assert!(asked.elapsed().as_secs() < 2, "{:?}", asked.elapsed());
}

/// The names completion offers behind `text`; `None` when the console has no session.
async fn offered(w: &StoreWorker, text: &'static str) -> Option<String> {
    let work = w.run_if_open(move |s| Box::pin(async move { s.complete(text).await }));
    match work.reply.await.expect("the worker lives") {
        Ok((_, found)) => {
            let names: Vec<String> = found.iter().filter_map(|c| c.insert()).collect();
            Some(names.join(" "))
        }
        Err(StoreError::Stopped) => None,
        Err(e) => panic!("{e}"),
    }
}

/// SPEC-0310 AK-13: a console's session lasts from run to run, asks before it empties a
/// collection, and is in the same database after a stop.
#[tokio::test]
async fn a_mongodb_console_keeps_its_database_asks_and_stops() {
    let Some(w) = console(
        "FERRIS_IDEA_TEST_MONGO",
        "FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE",
    ) else {
        return;
    };
    assert_eq!(
        w.database(),
        None,
        "nothing is connected before the first run"
    );
    assert_eq!(offered(&w, "db.").await, None, "typing never connects");
    assert_eq!(w.database(), None);
    let db = format!("ferris_idea_console_{}", std::process::id());
    text(send(&w, &format!("use {db}"), false).await);
    assert_eq!(w.database().as_deref(), Some(db.as_str()));
    let two = "db.a.insertMany([{_id: 1, dim: {w: 2}}, {_id: 2}])";
    text(send(&w, two, false).await);
    text(send(&w, "db.getCollection('b-2').insertOne({_id: 1})", false).await);
    // AK-15: names of the database the console is in.
    let names = offered(&w, "db.a.find();\ndb.").await;
    assert_eq!(
        names.as_deref(),
        Some("a getCollection(\"b-2\") getCollection")
    );
    let fields = offered(&w, "db.a.find({_id: 1, d").await;
    assert_eq!(fields.as_deref(), Some("dim \"dim.w\""));
    let asked = send(&w, "db.a.deleteMany({})", false).await;
    assert!(
        matches!(&asked, Err(StoreError::Confirm(q)) if q.contains("all 2 documents")),
        "{asked:?}"
    );
    stopped(&w, "db.a.find({$where: 'sleep(5000) || true'})").await;
    assert_eq!(offered(&w, "db.").await, None, "nor after a stop");
    match send(&w, "db.a.find()", false).await.unwrap() {
        ConsoleReply::Documents {
            documents,
            pages,
            editable,
            ..
        } => assert_eq!(
            (documents.len(), pages, editable),
            (2, true, Some("a".into()))
        ),
        other => panic!("{other:?}"),
    }
    match send(&w, "db.a.aggregate([{$out: 'b'}])", false)
        .await
        .unwrap()
    {
        ConsoleReply::Documents { pages, .. } => assert!(!pages, "a writing command has no pages"),
        other => panic!("{other:?}"),
    }
    // A page is read where the command ran; a writing command never runs again for one.
    let page = |command: &'static str, db: String| {
        w.run(move |s| Box::pin(async move { s.page(command, &db, 1, 1).await }))
            .reply
    };
    text(send(&w, "use elsewhere", false).await);
    match page("db.a.find().sort({_id: 1})", db.clone())
        .await
        .unwrap()
    {
        Ok(ConsoleReply::Documents {
            documents, page, ..
        }) => assert_eq!((documents.len(), page), (1, 1)),
        other => panic!("{other:?}"),
    }
    assert_eq!(w.database().as_deref(), Some("elsewhere"));
    let refused = page("db.a.aggregate([{$out: 'c'}])", db.clone())
        .await
        .unwrap();
    assert!(refused.unwrap_err().to_string().contains("not run again"));
    text(send(&w, &format!("use {db}"), false).await);
    let deleted = text(send(&w, "db.a.deleteMany({})", true).await);
    assert!(deleted.contains("\"deletedCount\":2"), "{deleted}");
    text(send(&w, "db.runCommand({dropDatabase: 1})", false).await);
}

#[tokio::test]
async fn a_redis_console_keeps_its_database_and_stops() {
    let Some(w) = console(
        "FERRIS_IDEA_TEST_REDIS",
        "FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE",
    ) else {
        return;
    };
    let k = format!("ferris-idea:console:{}", std::process::id());
    assert_eq!(text(send(&w, "SELECT 3", false).await), "OK");
    text(send(&w, &format!("SET {k} here"), false).await);
    let wrong = send(&w, &format!("LPUSH {k} a"), false).await;
    assert!(
        matches!(&wrong, Err(StoreError::Server { message, .. }) if message.contains("WRONGTYPE")),
        "{wrong:?}"
    );
    let key = offered(&w, "GET x\nget ferris-idea:console:")
        .await
        .unwrap();
    assert!(key.split(' ').any(|n| n == k), "{key}");
    stopped(&w, &format!("BLPOP {k}:none 30")).await;
    assert_eq!(w.database().as_deref(), Some("3"));
    assert_eq!(text(send(&w, &format!("GET {k}"), false).await), "\"here\"");
    // A connection the server closed is replaced for the next command.
    let _ = send(&w, "CLIENT KILL TYPE normal SKIPME no", false).await;
    let _ = send(&w, "PING", false).await;
    assert_eq!(
        text(send(&w, &format!("DEL {k}"), false).await),
        "(integer) 1"
    );
}

/// Reads key `k` in database 4 over the console session.
async fn key(w: &StoreWorker, k: &str) -> KeyValue {
    let k = k.to_owned();
    let work = w.run(move |s| Box::pin(async move { s.value("4", k.as_bytes()).await }));
    work.reply.await.unwrap().unwrap()
}

async fn write(w: &StoreWorker, change: &StoreChange) -> Result<(), StoreError> {
    let change = change.clone();
    let work = w.run(move |s| Box::pin(async move { s.write(&change).await }));
    work.reply.await.unwrap()
}

/// SPEC-0310 AK-17: a planned change is written once, in the database it was planned in, and not
/// again nor after somebody else's change.
#[tokio::test]
async fn a_planned_change_of_a_key_is_written_once() {
    let Some(w) = console(
        "FERRIS_IDEA_TEST_REDIS",
        "FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE",
    ) else {
        return;
    };
    let k = format!("ferris-idea:change:{}", std::process::id());
    let renamed = format!("{k}:new");
    text(send(&w, "SELECT 4", false).await);
    text(send(&w, &format!("RPUSH {k} a b a"), false).await);
    text(send(&w, "SELECT 3", false).await);
    let mut left = vec![
        vec!["b", "a"],
        vec!["b", "x y"],
        vec!["b", "x y", "end"],
        vec!["b", "x y", "end"],
    ]
    .into_iter();
    type Plan = fn(&KeyValue) -> Result<StoreChange, StoreError>;
    let plans: [Plan; 4] = [
        |v| remove_row("4", v, 0),
        |v| change_row("4", v, 1, 1, "x y"),
        |v| add_element("4", v, "end"),
        |v| set_expiry("4", v, "5000"),
    ];
    for plan in plans {
        let seen = key(&w, &k).await;
        let change = plan(&seen).unwrap();
        // The console is somewhere else when the person says yes.
        text(send(&w, "SELECT 3", false).await);
        write(&w, &change).await.unwrap();
        let now = key(&w, &k).await;
        let ValueData::Items(items) = &now.data else {
            panic!("{now:?}")
        };
        let want: Vec<Vec<u8>> = left
            .next()
            .unwrap()
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect();
        assert_eq!(*items, want, "{}", change.command());
    }
    let seen = key(&w, &k).await;
    assert!(seen.ttl.is_some_and(|t| t > 4000), "{seen:?}");
    write(&w, &rename_key("4", &seen, &renamed).unwrap())
        .await
        .unwrap();
    let seen = key(&w, &renamed).await;
    let delete = delete_key("4", &seen);
    // Somebody else adds an element: nothing is deleted.
    text(send(&w, &format!("RPUSH {renamed} theirs"), false).await);
    let late = write(&w, &delete).await.unwrap_err();
    assert!(late.to_string().contains("changed since"), "{late}");
    let seen = key(&w, &renamed).await;
    assert_eq!(seen.total, 4);
    write(&w, &delete_key("4", &seen)).await.unwrap();
    assert!(!key(&w, &renamed).await.exists());
}

/// SPEC-0310 AK-17 for a document, and the refusal of a read-only store.
#[tokio::test]
async fn a_planned_change_of_a_document_is_written_once() {
    let vars = (
        "FERRIS_IDEA_TEST_MONGO",
        "FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE",
    );
    let Some(w) = console(vars.0, vars.1) else {
        return;
    };
    let db = format!("ferris_idea_change_{}", std::process::id());
    text(send(&w, &format!("use {db}"), false).await);
    text(send(&w, "db.a.insertOne({_id: 1, n: 1, s: 'x'})", false).await);
    text(send(&w, "use elsewhere", false).await);
    let read = || async {
        let db = db.clone();
        let work =
            w.run(move |s| Box::pin(async move { s.page("db.a.find({})", &db, 0, 9).await }));
        match work.reply.await.unwrap().unwrap() {
            ConsoleReply::Documents { mut documents, .. } => documents.remove(0),
            other => panic!("{other:?}"),
        }
    };
    let seen = read().await;
    let change = change_field(&db, "a", &seen, "n", "2").unwrap();
    write(&w, &change).await.unwrap();
    assert_eq!(w.database().as_deref(), Some("elsewhere"));
    let now = read().await;
    assert_eq!(now.get_i32("n"), Ok(2));
    assert_eq!(now.get_str("s"), Ok("x"));
    let late = write(&w, &change).await.unwrap_err();
    assert!(late.to_string().contains("changed since"), "{late}");

    let mut locked = w.profile().clone();
    locked.read_only = true;
    let locked = StoreWorker::open(locked, Box::new(Password(vars.1)));
    let change = change_field(&db, "a", &now, "n", "3").unwrap();
    let no = write(&locked, &change).await.unwrap_err();
    assert!(no.to_string().contains("read-only"), "{no}");
    assert_eq!(read().await.get_i32("n"), Ok(2));
    text(send(&w, &format!("use {db}"), false).await);
    text(send(&w, "db.runCommand({dropDatabase: 1})", false).await);
}

/// Reads `target` in `database` as a named change does.
async fn seen(w: &StoreWorker, database: &str, target: &StoreTarget) -> SeenValue {
    let (database, target) = (database.to_owned(), target.clone());
    let work = w.run(move |s| Box::pin(async move { s.seen(&database, &target).await }));
    work.reply.await.unwrap().unwrap()
}

/// SPEC-0310 behaviour 17: the bytes of what was read stay the same while nothing changed, also as
/// the seconds left go by, and differ after somebody else's change; the planned change is written.
#[tokio::test]
async fn a_named_change_of_a_key_knows_what_was_read() {
    let Some(w) = console(
        "FERRIS_IDEA_TEST_REDIS",
        "FERRIS_IDEA_TEST_REDIS_PASSWORD_FILE",
    ) else {
        return;
    };
    let k = format!("ferris-idea:named:{}", std::process::id());
    let target = StoreTarget::Key(k.clone());
    text(send(&w, "SELECT 5", false).await);
    text(send(&w, &format!("HSET {k} a 1 b 2"), false).await);
    text(send(&w, &format!("EXPIRE {k} 500"), false).await);
    let first = seen(&w, "5", &target).await;
    tokio::time::sleep(std::time::Duration::from_millis(1_100)).await;
    let later = seen(&w, "5", &target).await;
    assert_eq!(first.bytes("5").unwrap(), later.bytes("5").unwrap());
    text(send(&w, &format!("HSET {k} b theirs"), false).await);
    let theirs = seen(&w, "5", &target).await;
    assert_ne!(first.bytes("5").unwrap(), theirs.bytes("5").unwrap());
    let set = NamedChange::Set {
        at: Some("b".into()),
        text: "mine".into(),
    };
    let late = write(&w, &first.plan("5", &set).unwrap())
        .await
        .unwrap_err();
    assert!(late.to_string().contains("changed since"), "{late}");
    write(&w, &theirs.plan("5", &set).unwrap()).await.unwrap();
    assert_eq!(
        text(send(&w, &format!("HGET {k} b"), false).await),
        "\"mine\""
    );
    let now = seen(&w, "5", &target).await;
    write(&w, &now.plan("5", &NamedChange::Delete).unwrap())
        .await
        .unwrap();
    let gone = seen(&w, "5", &target).await;
    let e = gone.plan("5", &set).unwrap_err();
    assert!(e.to_string().contains("does not exist"), "{e}");
}

/// SPEC-0310 behaviour 17 for a document: found by exactly its `_id`, never by an operator in it.
#[tokio::test]
async fn a_named_change_of_a_document_knows_what_was_read() {
    let Some(w) = console(
        "FERRIS_IDEA_TEST_MONGO",
        "FERRIS_IDEA_TEST_MONGO_PASSWORD_FILE",
    ) else {
        return;
    };
    let db = format!("ferris_idea_named_{}", std::process::id());
    text(send(&w, &format!("use {db}"), false).await);
    // A collection that takes `A` and `a` as equal.
    let create = "db.runCommand({create: 'c', collation: {locale: 'en', strength: 2}})";
    text(send(&w, create, false).await);
    text(send(&w, "db.c.insertOne({_id: 'a', n: 1, s: 'x'})", false).await);
    let target = |id: Bson| StoreTarget::Document("c".into(), id);
    for other in [
        Bson::from("A"),
        Bson::Document(ferris_idea_nosql::bson::doc! {"$gt": ""}),
    ] {
        let (db, target) = (db.clone(), target(other));
        let work = w.run(move |s| Box::pin(async move { s.seen(&db, &target).await }));
        let e = work.reply.await.unwrap().unwrap_err();
        assert!(e.to_string().contains("no document"), "{e}");
    }
    let target = target("a".into());
    let first = seen(&w, &db, &target).await;
    let again = seen(&w, &db, &target).await;
    assert_eq!(first.bytes(&db).unwrap(), again.bytes(&db).unwrap());
    let set = NamedChange::Set {
        at: Some("n".into()),
        text: "2".into(),
    };
    write(&w, &first.plan(&db, &set).unwrap()).await.unwrap();
    let now = seen(&w, &db, &target).await;
    assert_ne!(first.bytes(&db).unwrap(), now.bytes(&db).unwrap());
    match now {
        SeenValue::Document(_, d) => assert_eq!(d.get_i32("n"), Ok(2)),
        other => panic!("{other:?}"),
    }
    text(send(&w, "db.runCommand({dropDatabase: 1})", false).await);
}
