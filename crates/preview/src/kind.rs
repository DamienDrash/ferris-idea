//! Which files have a preview (`SPEC-0394` behaviour 1).

use std::path::Path;

/// What the preview of a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    /// A document.
    Markdown,
    /// A tree and a table.
    Json {
        /// A value per line (`jsonl`, `ndjson`).
        per_line: bool,
    },
    /// A table.
    Csv {
        /// The tab is the usual separator (`tsv`).
        tabs: bool,
    },
    /// A picture whose text is the code.
    Svg,
    /// A picture without code; its first bytes say which.
    Picture,
}

impl PreviewKind {
    /// By the ending of the name; `None` for a file without a preview.
    pub fn of(path: &Path) -> Option<Self> {
        let ending = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match ending.as_str() {
            "md" | "markdown" => Self::Markdown,
            "json" | "jsonc" | "geojson" | "webmanifest" => Self::Json { per_line: false },
            "jsonl" | "ndjson" => Self::Json { per_line: true },
            "csv" => Self::Csv { tabs: false },
            "tsv" => Self::Csv { tabs: true },
            "svg" => Self::Svg,
            "png" | "jpg" | "jpeg" | "gif" | "webp" => Self::Picture,
            _ => return None,
        })
    }

    /// Whether there is code to show beside the preview.
    pub fn has_code(self) -> bool {
        self != Self::Picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // SPEC-0394/AK-1
    #[test]
    fn the_ending_says_the_kind_in_any_case() {
        let of = |name: &str| PreviewKind::of(Path::new(name));
        let kinds = [
            ("md markdown", PreviewKind::Markdown),
            (
                "json jsonc geojson webmanifest",
                PreviewKind::Json { per_line: false },
            ),
            ("jsonl ndjson", PreviewKind::Json { per_line: true }),
            ("csv", PreviewKind::Csv { tabs: false }),
            ("tsv", PreviewKind::Csv { tabs: true }),
            ("svg", PreviewKind::Svg),
            ("png jpg jpeg gif webp", PreviewKind::Picture),
        ];
        for (endings, kind) in kinds {
            for ending in endings.split(' ') {
                assert_eq!(of(&format!("a/b.c.{ending}")), Some(kind));
                assert_eq!(of(&format!("B.{}", ending.to_uppercase())), Some(kind));
            }
            assert_eq!(kind.has_code(), kind != PreviewKind::Picture);
        }
        for none in ["a.rs", "json", ".md", "a.svgz", "a.bmp", "a.", "a.md/b"] {
            assert_eq!(of(none), None, "{none}");
        }
    }
}
