//! The pictures inside a Markdown document (`SPEC-0394` behaviours 12 and 22): files of the project
//! only, read one by one off the window's thread, never from the web. In safe mode none is read
//! before **Show Pictures**.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ferris_idea_i18n::t;
use ferris_idea_preview::markdown::{self, DocumentPictureFault, ViewContent};
use ferris_idea_preview::picture::{PictureFault, Pixels};
use ferris_idea_preview::svg::SvgFault;
use gpui::{AnyElement, Context, RenderImage, div, img, prelude::*, px};

use super::{Mark, PreviewPane, Shown};
use crate::palette::Palette;
use crate::workbench_view::c;

/// The longer side of what is kept of a picture: twice the widest page.
const SIDE: u32 = 1600;
/// What the pictures of one document hold in memory at most.
const MOST: usize = 256 << 20;
/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(2);

/// Whether pictures inside documents are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureRule {
    /// In a trusted project.
    Shown,
    /// In safe mode: after the button.
    Ask,
    /// The files are on another computer.
    Elsewhere,
}

type Stamp = Option<(SystemTime, u64)>;

enum Loaded {
    Reading,
    Drawn(Arc<RenderImage>, (f32, f32)),
    /// Not drawn, and why.
    Not(String),
}

struct Entry {
    loaded: Loaded,
    /// The file when it was read.
    stamp: Stamp,
    /// To be read, for the first time or again.
    due: bool,
}

/// The pictures of one document.
pub(super) struct Pictures {
    rule: PictureRule,
    asked: bool,
    entries: HashMap<String, Entry>,
    reading: bool,
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            rule: PictureRule::Shown,
            asked: false,
            entries: HashMap::new(),
            reading: false,
        }
    }
}

fn stamp(root: &Path, path: &str) -> Stamp {
    let about = std::fs::metadata(root.join(path)).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// Pixels as the window draws them.
pub(super) fn image_of(pixels: Pixels) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![pixels.into_frame()]))
}

impl Pictures {
    fn allowed(&self) -> bool {
        self.rule == PictureRule::Shown || self.rule == PictureRule::Ask && self.asked
    }

    /// What the pictures hold now.
    fn held(&self) -> usize {
        let drawn = self.entries.values().filter_map(|e| match &e.loaded {
            Loaded::Drawn(image, _) => image.as_bytes(0).map(<[u8]>::len),
            _ => None,
        });
        drawn.sum()
    }
}

impl PreviewPane {
    /// Whether the pictures inside the document are drawn.
    pub fn set_picture_rule(&mut self, rule: PictureRule, cx: &mut Context<Self>) {
        if self.pictures.rule != rule {
            self.pictures.rule = rule;
            self.sync_pictures(cx);
            self.list.remeasure();
            cx.notify();
        }
    }

    /// Whether the button **Show Pictures** has something to show.
    pub(super) fn asks_for_pictures(&self) -> bool {
        let Shown::Document(doc) = &self.shown else {
            return false;
        };
        self.pictures.rule == PictureRule::Ask
            && !self.pictures.asked
            && doc.view.pictures(true).next().is_some()
    }

    pub(super) fn show_pictures(&mut self, cx: &mut Context<Self>) {
        self.pictures.asked = true;
        self.sync_pictures(cx);
        self.list.remeasure();
    }

    /// How many pictures of the document are read and drawn.
    pub fn pictures_drawn(&self) -> usize {
        let entries = self.pictures.entries.values();
        let drawn = |e: &&Entry| matches!(e.loaded, Loaded::Drawn(..));
        entries.filter(drawn).count()
    }

    /// Reads what the document names now and forgets the rest.
    pub(super) fn sync_pictures(&mut self, cx: &mut Context<Self>) {
        let allowed = self.pictures.allowed();
        let wanted: HashSet<String> = match &self.shown {
            Shown::Document(doc) => doc.view.pictures(allowed).map(str::to_owned).collect(),
            _ => HashSet::new(),
        };
        let mut gone = Vec::new();
        self.pictures.entries.retain(|path, entry| {
            let stays = wanted.contains(path);
            if let (false, Loaded::Drawn(image, _)) = (stays, &entry.loaded) {
                gone.push(image.clone());
            }
            stays
        });
        forget(gone, cx);
        for path in wanted {
            self.pictures.entries.entry(path).or_insert(Entry {
                loaded: Loaded::Reading,
                stamp: None,
                due: true,
            });
        }
        if self.pictures.reading || self.pictures.entries.is_empty() {
            return;
        }
        self.pictures.reading = true;
        cx.spawn(async move |this, cx| {
            while let Ok(Some(next)) = this.update(cx, |this, _| this.next_picture()) {
                let (root, path, held) = next;
                let Some(path) = path else {
                    // All are read: from time to time, whether one of the files changed.
                    cx.background_executor().timer(LOOK).await;
                    let _ = this.update(cx, |this, cx| this.look_at_files(cx));
                    continue;
                };
                let name = path.clone();
                let read = cx.background_executor().spawn(async move {
                    let stamp = stamp(&root, &name);
                    (stamp, read(&root, &name, held))
                });
                let (stamp, loaded) = read.await;
                let _ = this.update(cx, |this, cx| this.take_picture(path, stamp, loaded, cx));
            }
        })
        .detach();
    }

    /// The next picture to read, if one is due; `None` when the document has none.
    fn next_picture(&mut self) -> Option<(PathBuf, Option<String>, usize)> {
        if self.pictures.entries.is_empty() {
            self.pictures.reading = false;
            return None;
        }
        let due = self.pictures.entries.iter().find(|(_, e)| e.due);
        let path = due.map(|(path, _)| path.clone());
        Some((self.root.clone(), path, self.pictures.held()))
    }

    fn look_at_files(&mut self, cx: &mut Context<Self>) {
        let entries = self.pictures.entries.iter();
        let known: Vec<_> = entries.map(|(p, e)| (p.clone(), e.stamp)).collect();
        let root = self.root.clone();
        let look = cx.background_executor().spawn(async move {
            let changed = known.into_iter().filter(|(p, old)| stamp(&root, p) != *old);
            changed.map(|(p, _)| p).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let changed = look.await;
            let _ = this.update(cx, |this, _| {
                for path in changed {
                    if let Some(entry) = this.pictures.entries.get_mut(&path) {
                        entry.due = true;
                    }
                }
            });
        })
        .detach();
    }

    fn take_picture(&mut self, path: String, stamp: Stamp, loaded: Loaded, cx: &mut Context<Self>) {
        let Some(entry) = self.pictures.entries.get_mut(&path) else {
            return;
        };
        entry.due = false;
        entry.stamp = stamp;
        let old = std::mem::replace(&mut entry.loaded, loaded);
        if let Loaded::Drawn(image, _) = old {
            forget(vec![image], cx);
        }
        if let Shown::Document(doc) = &self.shown {
            for (n, b) in doc.view.blocks.iter().enumerate() {
                if matches!(&b.content, ViewContent::Picture { path: p, .. } if *p == path) {
                    self.list.remeasure_items(n..n + 1);
                    // What stands above the mark has another height now.
                    if self.mark.is_some_and(|m: Mark| m.block >= n) {
                        self.reveal = self.reveal.max(1);
                    }
                }
            }
        }
        cx.notify();
    }

    /// Why the picture at `path` is not drawn, in words; `None` for one that is or will be.
    pub(super) fn picture_missing(&self, path: &str) -> Option<String> {
        if self.pictures.rule == PictureRule::Elsewhere {
            return Some(t!("preview-picture-elsewhere"));
        }
        match self.pictures.entries.get(path).map(|e| &e.loaded) {
            Some(Loaded::Not(why)) => Some(why.clone()),
            _ => None,
        }
    }

    /// The picture at `path`, no wider than the page, or its description.
    pub(super) fn picture_block(&self, path: &str, description: &str, inset: f32) -> AnyElement {
        let drawn = self.pictures.entries.get(path).map(|e| &e.loaded);
        if let Some(Loaded::Drawn(image, (width, height))) = drawn {
            let page = match self.width.get() - inset {
                room if room >= 1. => room,
                _ => *width,
            };
            let wide = width.min(page);
            return img(image.clone())
                .w(px(wide))
                .h(px(height * wide / width.max(1.)))
                .into_any_element();
        }
        let p = Palette::current();
        let words = if description.is_empty() {
            path
        } else {
            description
        };
        div()
            .text_color(c(p.ui_muted))
            .child(div().italic().child(words.to_owned()))
            .children(self.picture_missing(path).map(not_loaded))
            .into_any_element()
    }
}

/// "Not loaded" and why.
pub(super) fn not_loaded(why: String) -> String {
    t!("preview-picture-not-loaded", why = why)
}

/// Frees what the window holds of `images`.
pub(super) fn forget(images: Vec<Arc<RenderImage>>, cx: &mut Context<PreviewPane>) {
    if images.is_empty() {
        return;
    }
    // Not while a window is being drawn.
    cx.defer(|cx| {
        for image in images {
            cx.drop_image(image, None);
        }
    });
}

fn read(root: &Path, path: &str, held: usize) -> Loaded {
    match markdown::picture(root, path, SIDE) {
        Ok(picture) => {
            let pixels = picture.pixels.at_most(SIDE);
            if held + pixels.rgba.len() > MOST {
                return Loaded::Not(t!("preview-picture-too-many"));
            }
            Loaded::Drawn(image_of(pixels), picture.size)
        }
        Err(DocumentPictureFault::Picture(fault)) => Loaded::Not(picture_fault(&fault)),
        Err(DocumentPictureFault::Svg(fault)) => Loaded::Not(svg_fault(fault)),
    }
}

/// Why a picture is not drawn.
pub(super) fn picture_fault(fault: &PictureFault) -> String {
    match fault {
        PictureFault::Outside => t!("preview-picture-outside"),
        PictureFault::Unreadable(_) => t!("preview-picture-unreadable"),
        PictureFault::TooLarge(most) => t!("preview-picture-large", most = most >> 20),
        PictureFault::NotAPicture => t!("preview-picture-none"),
        PictureFault::TooManyPixels(width, height) => {
            t!("preview-picture-pixels", width = *width, height = *height)
        }
        PictureFault::Damaged => t!("preview-picture-damaged"),
    }
}

/// Why a drawing is not drawn.
pub(super) fn svg_fault(fault: SvgFault) -> String {
    match fault {
        SvgFault::TooLarge => t!("preview-picture-large", most = 5),
        SvgFault::NotXml(line) => t!("preview-svg-line", line = line),
        SvgFault::NotSvg => t!("preview-svg-none"),
        SvgFault::TooManyElements => t!("preview-svg-elements"),
        SvgFault::TooDeep => t!("preview-svg-deep"),
        SvgFault::TooMuchWork => t!("preview-svg-work"),
    }
}
