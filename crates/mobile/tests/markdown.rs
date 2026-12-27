//! The Markdown preview of a local project (`SPEC-0326` v13 AK-72 and AK-73).

use std::fs;
use std::sync::Arc;

use ferris_idea_mobile::{
    HighlightKind, LocalProject, MarkdownBlock, MarkdownBlockContent, MarkdownLink, MarkdownStyle,
    MarkdownText, open_local_project,
};
use tempfile::TempDir;

/// A PNG's header with this size; enough for the core, which never decodes.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    b.extend(width.to_be_bytes());
    b.extend(height.to_be_bytes());
    b
}

fn project() -> (TempDir, Arc<LocalProject>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");
    fs::create_dir_all(root.join("docs/img")).unwrap();
    fs::write(dir.path().join("secret.png"), png(1, 1)).unwrap();
    fs::write(root.join("README.md"), "# Demo\n\n## Set up\n").unwrap();
    fs::write(root.join("docs/a b.md"), "x\n").unwrap();
    fs::write(root.join("docs/img/ok.png"), png(20, 10)).unwrap();
    let project = open_local_project(
        root.to_string_lossy().into_owned(),
        dir.path().join("state").to_string_lossy().into_owned(),
    )
    .unwrap();
    (dir, project)
}

fn blocks(p: &LocalProject, text: &str) -> Vec<MarkdownBlock> {
    p.markdown("docs/guide.md".into(), text.into())
        .unwrap()
        .blocks
}

fn links(text: &MarkdownText) -> Vec<MarkdownLink> {
    text.spans
        .iter()
        .filter_map(|s| match &s.style {
            MarkdownStyle::Link { link } => Some(link.clone()),
            _ => None,
        })
        .collect()
}

fn link(p: &LocalProject, address: &str) -> MarkdownLink {
    let blocks = blocks(
        p,
        &format!("[x](<{address}>)\n\n# Größe & *more*\n\n# One\n\n# One\n"),
    );
    let MarkdownBlockContent::Paragraph { text } = &blocks[0].content else {
        panic!("{blocks:?}")
    };
    links(text).remove(0)
}

fn file(path: &str, heading: Option<&str>) -> MarkdownLink {
    MarkdownLink::File {
        path: path.into(),
        heading: heading.map(Into::into),
    }
}

#[test]
fn ak72_an_address_is_a_heading_a_file_the_web_or_refused() {
    let (_dir, p) = project();
    assert_eq!(link(&p, "#größe--more"), MarkdownLink::Heading { line: 3 });
    assert_eq!(
        link(&p, "#Gr%C3%B6%C3%9Fe--more"),
        MarkdownLink::Heading { line: 3 }
    );
    assert_eq!(link(&p, "#one-1"), MarkdownLink::Heading { line: 7 });
    assert_eq!(link(&p, "#"), MarkdownLink::Heading { line: 1 });
    assert_eq!(link(&p, "a%20b.md"), file("docs/a b.md", None));
    assert_eq!(
        link(&p, "../README.md#set-up"),
        file("README.md", Some("set-up"))
    );
    assert_eq!(link(&p, "/docs/a%20b.md"), file("docs/a b.md", None));
    assert_eq!(
        p.markdown_heading("README.md".into(), "set-up".into()),
        Some(3)
    );
    assert_eq!(p.markdown_heading("README.md".into(), "no".into()), None);

    let web = |address: &str, host: &str, unusual_host| MarkdownLink::Outside {
        address: address.into(),
        host: Some(host.into()),
        unusual_host,
    };
    for (address, host, unusual) in [
        ("https://Example.org:8443/a?b=c#d", "example.org", false),
        ("HTTP://[::1]/x", "::1", false),
        ("https://exаmple.org/", "exаmple.org", true),
        ("https://xn--exmple-4nf.org/", "xn--exmple-4nf.org", true),
    ] {
        assert_eq!(link(&p, address), web(address, host, unusual));
    }
    assert_eq!(
        link(&p, "mailto:me@example.org"),
        MarkdownLink::Outside {
            address: "mailto:me@example.org".into(),
            host: None,
            unusual_host: false
        }
    );
}

#[test]
fn ak72_an_address_that_could_deceive_or_leave_the_project_is_refused() {
    let (dir, p) = project();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), dir.path().join("demo/docs/out")).unwrap();
    let long = format!("https://a.b/{}", "x".repeat(2000));
    for address in [
        "javascript:alert(1)",
        "JavaScript&#58;alert(1)",
        "file:///etc/passwd",
        "intent://x#Intent;end",
        "tel:123",
        "data:text/html,x",
        "//evil.example/x",
        "https://bank.example@evil.example/",
        "https://bank.example%40evil.example/",
        "https:evil.example",
        "https:///x",
        "https://a.b/c d",
        "https:\\\\\\\\evil.example",
        "https://a.b/\u{202e}gpj.exe",
        "java&#9;script:alert(1)",
        long.as_str(),
        "../../secret.png",
        "..%2f..%2fsecret.png",
        "/../secret.png",
        "out/secret.png",
        "missing.md",
        "/docs/img",
        ".",
        "#missing",
    ] {
        let got = link(&p, address);
        let MarkdownLink::Refused {
            address: shown,
            reason,
        } = &got
        else {
            panic!("{address}: {got:?}")
        };
        assert!(
            !reason.is_empty() && !shown.contains('\u{202e}'),
            "{address}"
        );
    }
}

#[test]
fn ak73_images_of_the_project_are_blocks_and_others_links() {
    let (_dir, p) = project();
    fs::write(_dir.path().join("demo/docs/img/v.svg"), "<svg/>").unwrap();
    let got = blocks(
        &p,
        "- [ ] before ![Plan](img/ok.png) after ![w](https://t.example/p.gif)\n\n[![i](img/ok.png)](https://x.y)\n\n![v](img/v.svg)\n",
    );
    let shown: Vec<_> = got
        .iter()
        .map(|b| (b.marker.is_some(), b.task, b.indent))
        .collect();
    assert_eq!(
        shown,
        [
            (true, Some(false), 1),
            (false, None, 1),
            (false, None, 1),
            (false, None, 0),
            (false, None, 0)
        ]
    );
    assert_eq!(
        got[1].content,
        MarkdownBlockContent::Image {
            path: "docs/img/ok.png".into(),
            description: "Plan".into(),
            link: None
        }
    );
    let MarkdownBlockContent::Paragraph { text } = &got[2].content else {
        panic!("{got:?}")
    };
    assert_eq!((text.text.as_str(), text.spans[0].start), ("after w", 6));
    assert!(
        matches!(&links(text)[..], [MarkdownLink::Outside { host: Some(h), .. }] if h == "t.example")
    );
    assert!(matches!(
        &got[3].content,
        MarkdownBlockContent::Image {
            link: Some(MarkdownLink::Outside { .. }),
            ..
        }
    ));
    let MarkdownBlockContent::Paragraph { text } = &got[4].content else {
        panic!("{got:?}")
    };
    assert_eq!(links(text), [file("docs/img/v.svg", None)]);
}

#[test]
fn code_has_the_editor_s_colours_and_offsets_count_utf16() {
    let (_dir, p) = project();
    let got = blocks(
        &p,
        "😀 **b**\n\n```python\n# 😀\ndef f(): pass\n```\n\n```nope\nx\n```\n",
    );
    let MarkdownBlockContent::Paragraph { text } = &got[0].content else {
        panic!("{got:?}")
    };
    assert_eq!((text.spans[0].start, text.spans[0].length), (3, 1));
    let MarkdownBlockContent::Code { runs, .. } = &got[1].content else {
        panic!("{got:?}")
    };
    assert!(
        runs.iter()
            .any(|r| r.kind == HighlightKind::Keyword && (r.start, r.length) == (5, 3))
    );
    assert!(matches!(&got[2].content, MarkdownBlockContent::Code { runs, .. } if runs.is_empty()));
}

#[test]
fn a_block_too_long_for_a_view_is_cut_and_says_so() {
    let (_dir, p) = project();
    let rows = "| a |\n".repeat(300);
    let code = "é\n".repeat(1200);
    let words = "é**b** ".repeat(10_000);
    let got = blocks(
        &p,
        &format!("| h |\n|---|\n{rows}\n```\n{code}```\n\n{words}\n\nshort\n"),
    );
    assert_eq!(
        got.iter().map(|b| b.cut).collect::<Vec<_>>(),
        [true, true, true, false]
    );
    assert!(
        matches!(&got[0].content, MarkdownBlockContent::Table { rows, .. } if rows.len() == 200)
    );
    assert!(
        matches!(&got[1].content, MarkdownBlockContent::Code { text, .. } if text.lines().count() == 1000)
    );
    let MarkdownBlockContent::Paragraph { text } = &got[2].content else {
        panic!()
    };
    assert_eq!(text.text.chars().count(), 20_000);
    assert!(text.spans.iter().all(|s| s.start + s.length <= 20_000));
}
