//! SPEC-0352 v6 AK-30: the export of the boards as CSV (RFC 4180, the formula guard) and Markdown
//! (escaped ticket text), with the columns of behaviour 86.

use std::path::PathBuf;

use ferris_idea_core::tickets::board::{self, BoardSettings, Lanes};
use ferris_idea_core::tickets::cfd::cfd;
use ferris_idea_core::tickets::export::{self, Export, Format, Table, csv_field, markdown_cell};
use ferris_idea_core::tickets::plan_boards::{matrix, schedule, scrum};
use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, State, Store, StoreKind};
use serde_json::json;

fn temp(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn csv_and_markdown_are_data_not_code() {
    assert_eq!(csv_field("plain"), "plain");
    assert_eq!(csv_field("a,b"), "\"a,b\"");
    assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(csv_field("two\nlines"), "\"two\nlines\"");
    for f in ["=1+1", "+1", "-1", "@SUM(A1)", "\tx", "\rx"] {
        assert!(
            csv_field(f).trim_start_matches('"').starts_with('\''),
            "{f}"
        );
    }
    assert_eq!(csv_field("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
    assert_eq!(
        markdown_cell("[click](https://x.invalid) <b>|</b>\nnext ![i](y)"),
        "\\[click\\](https://x.invalid) \\<b\\>\\|\\</b\\> next \\!\\[i\\](y)"
    );
    assert_eq!(
        markdown_cell("`code` *a* _b_ # \\"),
        "\\`code\\` \\*a\\* \\_b\\_ \\# \\\\"
    );

    let e = Export {
        title: "Tickets — List".into(),
        context: vec![("filter".into(), "a|b".into())],
        tables: vec![
            Table {
                name: "One".into(),
                headers: vec!["key".into(), "title".into()],
                rows: vec![vec!["T-1".into(), "=cmd".into()]],
            },
            Table {
                name: "Two".into(),
                headers: vec!["n".into()],
                rows: vec![],
            },
        ],
    };
    assert_eq!(
        e.text(Format::Csv),
        "One\r\nkey,title\r\nT-1,'=cmd\r\n\r\nTwo\r\nn\r\n"
    );
    let md = e.text(Format::Markdown);
    assert!(
        md.starts_with("# Tickets — List\n\n- filter: a\\|b\n"),
        "{md}"
    );
    assert!(
        md.contains("## One\n\n| key | title |\n| --- | --- |\n| T-1 | =cmd |\n"),
        "{md}"
    );
    assert!(
        md.contains("## Two\n\n| n |\n| --- |\n\nNo rows.\n"),
        "{md}"
    );
    assert_eq!(e.rows(), 1);
    assert_eq!(Format::from_name("markdown"), Some(Format::Markdown));
    assert_eq!(Format::Csv.extension(), "csv");
}

#[test]
fn every_board_gives_its_tables() {
    let store = Store::new(temp("boards").join("store"), StoreKind::Private);
    let ada = Actor::person("ada");
    let now = 1_795_000_000;
    let mut ids = Vec::new();
    for (kind, title) in [(Kind::Bug, "=1+1, \"quoted\""), (Kind::Task, "Plain")] {
        let plan = store
            .plan_create(&store.load(), NewItem::new(kind, title), &ada, now)
            .unwrap();
        store.apply(&plan, false).unwrap();
        ids.push(plan.item.id);
    }
    for s in [State::Ready, State::InProgress] {
        let c = ItemChange {
            state: Some(s),
            ..Default::default()
        };
        let plan = store
            .plan_update(&store.load(), &ids[1], c, &ada, now + 60)
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
    let loaded = store.load();
    let shown: Vec<_> = loaded.tickets.iter().collect();
    let today = Day::parse("2026-11-20").unwrap();

    let list = export::list_tables(&shown);
    assert_eq!(list[0].headers.len(), 11);
    assert_eq!(list[0].rows.len(), 2);
    let settings = BoardSettings {
        lanes: Lanes::Kind,
        ..BoardSettings::default()
    };
    let b = board::board(&loaded.tickets, &shown, false, &settings);
    let k = export::kanban_tables(&b);
    assert_eq!(&k[0].headers[..3], ["column", "lane", "key"]);
    assert_eq!(k[0].rows[0][0], "proposed");
    assert_eq!(k[0].rows[1][0], "in_progress");
    let csv = Export {
        tables: k,
        ..Export::default()
    }
    .text(Format::Csv);
    assert!(csv.contains("\"'=1+1, \"\"quoted\"\"\""), "{csv}");

    let s = scrum(&loaded, &shown, None, today, false).unwrap();
    let names: Vec<_> = export::scrum_tables(&s)
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(
        names,
        ["Backlog", "Iteration", "Burndown and burnup", "Velocity"]
    );
    let g = export::gantt_tables(&schedule(&loaded, today), |_| true);
    assert_eq!(g[0].headers.len(), 12);
    assert_eq!(g[0].rows.len(), 2);
    let m = export::matrix_tables(&matrix(&shown, today, 3));
    assert_eq!(m[0].rows.len(), 2);
    let f = export::flow_tables(&cfd(&shown, today, 14, false));
    assert_eq!(f[0].headers[0], "day");
    assert_eq!(f[0].headers[1], "proposed");
    assert_eq!(f[0].rows.len(), 14);

    let answer = json!({
        "tiles": [
            {"id": "flow", "title": "Flow", "status": "ok",
             "values": {"throughput": 6, "wip": [{"key": "W-1"}], "wip_note": "x"},
             "definition": {"throughput": "items done"},
             "sources": [{"kind": "tickets", "path": "/Users/someone/settings", "time": 1}],
             "series": [{"week_start": 1_795_000_000, "throughput": 2}]},
            {"id": "build", "title": "Build", "status": "not_enough_data",
             "reason": "no build history", "values": {}, "definition": {}, "sources": []}
        ],
        "hints": [{"tile": "flow", "value": "wip", "actual": 1.0, "bound": "max",
                   "threshold": 0.0, "text": "Flow: wip 1 is above 0"}]
    });
    let c = export::cockpit_tables(&answer);
    let names: Vec<_> = c.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Values", "Hints", "Not enough data", "Series"]);
    assert_eq!(c[0].rows.len(), 2, "{:?}", c[0].rows);
    assert_eq!(c[0].rows[0], ["flow", "throughput", "6", "items done"]);
    assert_eq!(c[1].rows[0][4], "Flow: wip 1 is above 0");
    assert_eq!(c[2].rows[0], ["build", "no build history"]);
    assert_eq!(c[3].rows[0], ["flow", "throughput", "2026-11-18", "2"]);
    let text = Export {
        tables: c,
        ..Export::default()
    }
    .text(Format::Markdown);
    assert!(!text.contains("/Users/someone"), "no source path: {text}");
}

/// SPEC-0352 v9 AK-44: a PDF of text pages without scripts, links, forms or dates; ticket text is
/// escaped, characters outside WinAnsi are counted, long cells are cut, long tables continue with
/// their header, and too many pages are refused.
#[test]
fn pdf_is_text_only_and_the_same_twice() {
    use ferris_idea_core::tickets::pdf::{MAX_PAGES, pdf};
    let row = |key: &str, title: &str| vec![key.to_owned(), title.to_owned(), "ready".to_owned()];
    let export = |rows: Vec<Vec<String>>| Export {
        title: "Tickets — Kanban".into(),
        context: vec![
            ("store".into(), "shared".into()),
            ("day".into(), "2026-12-14".into()),
        ],
        tables: vec![Table {
            name: "Kanban".into(),
            headers: vec!["key".into(), "title".into(), "state".into()],
            rows,
        }],
    };
    let long = "x".repeat(400);
    let e = export(vec![
        row("T-1", "close (it) \\ now\nplease"),
        row("T-2", "中 and é"),
        row("T-3", &long),
    ]);
    let p = pdf(&e).unwrap();
    assert_eq!(p.pages, 1);
    assert_eq!(p.unshown, 1);
    assert_eq!(pdf(&e).unwrap().bytes, p.bytes, "the same bytes twice");
    let text = String::from_utf8_lossy(&p.bytes).into_owned();
    assert!(text.starts_with("%PDF-1.4\n"));
    assert!(text.ends_with("%%EOF\n"));
    assert!(text.contains("(close \\(it\\) \\\\ now please)"), "{text}");
    assert!(text.contains("(? and \\351)"), "{text}");
    assert!(
        text.contains("\\205)"),
        "the long title ends in an ellipsis"
    );
    assert!(!text.contains(&long));
    assert!(text.contains("(Page 1 of 1)"));
    assert!(text.contains("(1 character could not be shown)"));
    assert!(text.contains("/Title (Tickets \\227 Kanban)"));
    for word in [
        "/JavaScript",
        "/JS",
        "/URI",
        "/Launch",
        "/AcroForm",
        "/EmbeddedFile",
        "/OpenAction",
        "/AA",
        "/CreationDate",
        "/ModDate",
        "/Author",
        "/Filter",
        "/Encrypt",
    ] {
        assert!(!text.contains(word), "{word}");
    }

    // 2,000 rows continue over pages, each with the header row again.
    let many: Vec<Vec<String>> = (0..2000)
        .map(|i| row(&format!("T-{i}"), "a task"))
        .collect();
    let started = std::time::Instant::now();
    let p = pdf(&export(many)).unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
    assert!(p.pages > 20, "{}", p.pages);
    let text = String::from_utf8_lossy(&p.bytes).into_owned();
    assert_eq!(
        text.matches("/F2 8 Tf").count() / 3,
        p.pages,
        "a header row per page"
    );
    assert!(text.contains(&format!("(Page {0} of {0})", p.pages)));

    // Above the page limit the export is refused with its count.
    let huge: Vec<Vec<String>> = (0..MAX_PAGES * 70)
        .map(|i| row(&i.to_string(), "t"))
        .collect();
    let e = pdf(&export(huge)).unwrap_err();
    assert!(
        e.contains("pages") && e.contains(&MAX_PAGES.to_string()),
        "{e}"
    );
}
