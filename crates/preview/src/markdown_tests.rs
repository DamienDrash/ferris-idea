use std::fs;

use tempfile::TempDir;

use super::*;

const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'>\
                   <rect width='20' height='10' fill='red'/></svg>";

/// `project` with pictures, and one beside it that is not its own.
fn project() -> (TempDir, std::path::PathBuf) {
    let outer = tempfile::tempdir().unwrap();
    let root = outer.path().canonicalize().unwrap().join("project");
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs/a.svg"), SVG).unwrap();
    fs::write(root.join("b.png"), "no picture").unwrap();
    fs::write(root.join("README.md"), "# One").unwrap();
    fs::write(outer.path().join("secret.svg"), SVG).unwrap();
    (outer, root)
}

fn paragraph(view: &MarkdownView, at: usize) -> &ViewText {
    match &view.blocks[at].content {
        ViewContent::Paragraph(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_document_has_its_blocks_with_their_places() {
    let (_outer, root) = project();
    let text = "# Über\n\n> - [x] done **bold** [top](#über)\n\n```rs\nfn a() {}\n```\n\n| a | b |\n|:-:|--:|\n| 1 | `2` |\n\n<div>raw</div>\n\n---\n";
    let view = read(&root, "docs/x.md", text).unwrap();
    let lines: Vec<_> = view.blocks.iter().map(|b| b.line).collect();
    assert_eq!(lines, [1, 3, 5, 9, 13, 15]);
    assert!(!view.cut && view.blocks.iter().all(|b| !b.cut));
    let task = &view.blocks[1];
    assert_eq!((task.quote, task.indent, task.task), (1, 1, Some(true)));
    let text = paragraph(&view, 1);
    assert_eq!(text.text, "done bold top");
    let heading = ViewStyle::Link(MarkdownTarget::Heading { line: 1 });
    assert_eq!(text.spans, [(5..9, ViewStyle::Bold), (10..13, heading)]);
    let ViewContent::Code { language, text, .. } = &view.blocks[2].content else {
        panic!()
    };
    assert_eq!(
        (*language, text.trim()),
        (Some((LanguageId::Rust, false)), "fn a() {}")
    );
    let ViewContent::Table { columns, rows, .. } = &view.blocks[3].content else {
        panic!()
    };
    assert_eq!(columns[..], [MarkdownAlign::Center, MarkdownAlign::Right]);
    assert_eq!(rows[0][1].spans, [(0..1, ViewStyle::Code)]);
    assert!(matches!(&view.blocks[4].content, ViewContent::Html(_)));
    assert_eq!(view.blocks[5].content, ViewContent::Rule);
}

// SPEC-0394/AK-10
#[test]
fn only_pictures_inside_the_project_are_drawn() {
    let (outer, root) = project();
    let secret = outer.path().join("secret.svg");
    let mut addresses = vec![
        "../../secret.svg".to_owned(),
        secret.display().to_string(),
        "https://example.org/a.png".to_owned(),
        "file:///a.svg".to_owned(),
        "data:image/png,x".to_owned(),
        "none.png".to_owned(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, root.join("docs/link.svg")).unwrap();
        std::os::unix::fs::symlink(outer.path(), root.join("docs/up")).unwrap();
        addresses.extend(["link.svg".to_owned(), "up/secret.svg".to_owned()]);
    }
    for address in addresses {
        let view = read(&root, "docs/x.md", &format!("![what](<{address}>)")).unwrap();
        assert_eq!(view.pictures(true).count(), 0, "{address}");
        let text = paragraph(&view, 0);
        assert_eq!(text.text, "what", "{address}");
        let [(_, ViewStyle::Picture(target))] = &text.spans[..] else {
            panic!("{address}: {:?}", text.spans)
        };
        let web = matches!(target, MarkdownTarget::Outside { .. });
        assert_eq!(web, address.starts_with("https"), "{address}");
        // Nor when somebody asks for it by its path.
        assert!(picture(&root, &format!("docs/{address}"), 100).is_err());
    }
    assert_eq!(
        picture(&root, "docs/../../secret.svg", 100),
        Err(PictureFault::Outside.into())
    );
}

// SPEC-0394/AK-13
#[test]
fn pictures_are_blocks_and_wait_until_they_are_allowed() {
    let (_outer, root) = project();
    let text = "see ![one](a.svg) and [![two](/b.png)](../README.md#one)";
    let view = read(&root, "docs/x.md", text).unwrap();
    assert_eq!(paragraph(&view, 0).text, "see");
    let two = ViewContent::Picture {
        path: "b.png".into(),
        description: "two".into(),
        link: Some(MarkdownTarget::File {
            path: "README.md".into(),
            heading: Some("one".into()),
        }),
    };
    assert_eq!(view.blocks[3].content, two);
    assert_eq!(view.pictures(false).count(), 0);
    let paths: Vec<_> = view.pictures(true).collect();
    assert_eq!(paths, ["docs/a.svg", "b.png"]);

    let drawn = picture(&root, paths[0], 40).unwrap();
    assert_eq!((drawn.pixels.width, drawn.pixels.height), (40, 20));
    assert_eq!(
        (drawn.size, &drawn.pixels.rgba[..4]),
        ((20., 10.), &[255, 0, 0, 255][..])
    );
    let none = Err(PictureFault::NotAPicture.into());
    assert_eq!(picture(&root, paths[1], 40), none);
    assert_eq!(line_of_heading("a\n\n# One", "one"), Some(3));
}

#[test]
fn pictures_past_the_limit_stay_links() {
    let (_outer, root) = project();
    let text = "![p](docs/a.svg)\n\n".repeat(MARKDOWN_MAX_PICTURES + 2);
    let view = read(&root, "x.md", &text).unwrap();
    assert_eq!(view.pictures(true).count(), MARKDOWN_MAX_PICTURES);
    let last = paragraph(&view, MARKDOWN_MAX_PICTURES);
    assert!(matches!(
        &last.spans[..],
        [(_, ViewStyle::Picture(MarkdownTarget::File { .. }))]
    ));
}

// SPEC-0394/AK-12
#[test]
fn a_line_finds_its_block_and_back() {
    let (_outer, root) = project();
    let text = "\n# a\n\ntext\nmore\nmore\nend\n\nx ![p](docs/a.svg) y\n\nlast\nline\n";
    let view = read(&root, "x.md", text).unwrap();
    let lines: Vec<_> = view.blocks.iter().map(|b| b.line).collect();
    assert_eq!(lines, [2, 4, 9, 9, 9, 11]);
    assert_eq!(view.at_line(1), Some((0, 0.)));
    assert_eq!(view.at_line(4), Some((1, 0.)));
    assert_eq!(view.at_line(5), Some((1, 0.2)));
    assert_eq!(view.at_line(9), Some((2, 0.)));
    assert_eq!(view.at_line(10), Some((3, 0.5)));
    assert_eq!(view.at_line(99), Some((5, 0.)));
    for line in 2..=11 {
        let (block, far) = view.at_line(line).unwrap();
        assert_eq!(view.line_at(block, far), Some(line));
    }
    assert_eq!(view.line_at(1, 1.), Some(9));
    assert_eq!(view.line_at(9, 0.), None);
    assert_eq!(MarkdownView::default().at_line(1), None);
}
