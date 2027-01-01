//! A picture or a drawing shown by itself (`SPEC-0394` behaviours 17 to 19): whole at first, in any
//! size after that, on a checkerboard where it is transparent. A drawing and a picture made
//! smaller are painted anew for the size they have on the screen, off the window's thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_i18n::t;
use ferris_idea_preview::picture::{self, PICTURE_MAX_BYTES, PictureFault, PictureInfo, Pixels};
use ferris_idea_preview::svg::{SVG_MAX_SIDE, Svg, SvgFault};
use gpui::{
    AnyElement, Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point,
    RenderImage, ScrollEvent, div, point, prelude::*, px, size,
};

use super::pictures::{forget, image_of, not_loaded, picture_fault, svg_fault};
use super::rows::Fault;
use super::{PreviewPane, Shown};
use crate::palette::Palette;
use crate::workbench_view::c;

/// The smallest and the largest size: a tenth and sixteen times its own.
const SIZES: (f32, f32) = (0.1, 16.);
/// What one step makes it larger or smaller.
const STEP: f32 = 1.5;
/// How far an arrow key moves it.
const MOVE: f32 = 40.;
/// The room left around a picture that is shown whole.
const ROOM: f32 = 12.;
/// A square of the checkerboard.
const SQUARE: f32 = 8.;
/// The longest side given to the window: what every graphics system holds.
const LONGEST: u32 = 8192;
/// How often the file of a picture is looked at.
const LOOK: Duration = Duration::from_secs(2);

/// What a picture is painted from.
#[derive(Clone)]
enum Source {
    Pixels(Arc<Pixels>, PictureInfo),
    Drawing(Svg),
}

/// A picture as it is shown.
#[derive(Clone)]
pub(super) struct Picture {
    source: Source,
    /// Its own size.
    pub size: (f32, f32),
    /// The bytes of its file or text.
    bytes: u64,
    /// More frames follow, which are not shown.
    animated: bool,
    /// The longer side it was painted for, and what came out.
    painted: (u32, Arc<RenderImage>),
    /// The text has a fault now: this is the drawing from before.
    pub fault: Option<Fault>,
}

/// How a picture lies in the pane.
#[derive(Default)]
pub(super) struct Frame {
    /// How many points a pixel of it has; none shows it whole.
    scale: Option<f32>,
    /// How far its middle lies from the pane's.
    off: Point<f32>,
    /// Where it was drawn last.
    stage: std::rc::Rc<std::cell::Cell<Bounds<gpui::Pixels>>>,
    /// Where the mouse took hold of it, and where it lay then.
    held: Option<(Point<gpui::Pixels>, Point<f32>)>,
    painting: bool,
}

impl Source {
    /// The picture with a longer side of `side` pixels.
    fn paint(&self, side: u32) -> Result<Pixels, SvgFault> {
        match self {
            Source::Pixels(pixels, _) => Ok(Pixels::clone(pixels).at_most(side)),
            Source::Drawing(svg) => svg.draw(side),
        }
    }
}

impl Picture {
    fn new(
        source: Source,
        size: (f32, f32),
        bytes: usize,
        animated: bool,
    ) -> Result<Self, SvgFault> {
        let side = size.0.max(size.1).ceil() as u32;
        let side = side.clamp(1, SVG_MAX_SIDE);
        let image = image_of(source.paint(side)?);
        Ok(Self {
            source,
            size,
            bytes: bytes as u64,
            animated,
            painted: (side, image),
            fault: None,
        })
    }

    /// Reads the picture at `path`, not on the window's thread. The person opened this file
    /// itself, so it may lie anywhere, as a text file may.
    pub fn open(root: &Path, path: &str) -> Shown {
        let read = || {
            let unreadable = |e: std::io::Error| PictureFault::Unreadable(e.to_string());
            let full = root.join(path).canonicalize().map_err(unreadable)?;
            let folder = full.parent().unwrap_or(&full);
            let bytes = picture::read_inside(folder, &full, PICTURE_MAX_BYTES)?;
            let info = picture::picture_info(&bytes)?;
            let read = picture::decode_picture(&bytes)?;
            let own = (read.pixels.width as f32, read.pixels.height as f32);
            let source = Source::Pixels(Arc::new(read.pixels), info);
            Self::new(source, own, bytes.len(), read.animated).map_err(|_| PictureFault::Damaged)
        };
        match read() {
            Ok(picture) => Shown::Picture(picture),
            Err(fault) => Shown::Limit(not_loaded(picture_fault(&fault))),
        }
    }

    /// Reads the drawing `text`, not on the window's thread; `old` stays while the text has a fault.
    pub fn read(text: &str, old: Option<Self>) -> Shown {
        if text.trim().is_empty() {
            return Shown::Empty;
        }
        let read = Svg::read(text).and_then(|svg| {
            let own = svg.size();
            Self::new(Source::Drawing(svg), own, text.len(), false)
        });
        match (read, old) {
            (Ok(picture), _) => Shown::Picture(picture),
            (Err(SvgFault::NotXml(line)), old) => {
                let mut fault = Fault::drawing(line);
                fault.older = old.is_some();
                match old {
                    Some(old) => Shown::Picture(Self {
                        fault: Some(fault),
                        ..old
                    }),
                    None => Shown::Broken(fault),
                }
            }
            (Err(fault), _) => Shown::Limit(not_loaded(svg_fault(fault))),
        }
    }

    /// Its kind, sizes, and what is not shown of it.
    pub fn counted(&self, scale: f32) -> String {
        let (width, height) = (self.size.0.round() as u32, self.size.1.round() as u32);
        let kind = match &self.source {
            Source::Pixels(_, info) => info.kind.name().to_owned(),
            Source::Drawing(_) => "SVG".to_owned(),
        };
        let mut parts = vec![
            format!("{kind}, {width} × {height}"),
            format!("{} %", (scale * 100.).round()),
            bytes_words(self.bytes),
        ];
        // What is missing comes before what is only good to know.
        if self.animated {
            parts.insert(0, t!("preview-picture-first"));
        }
        if let Source::Drawing(svg) = &self.source
            && svg.left_out() > 0
        {
            parts.insert(0, t!("preview-svg-left-out", count = svg.left_out()));
        }
        parts.join(" · ")
    }
}

/// The size of a file: whole numbers read the same in every language.
fn bytes_words(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..10_485_760 => format!("{} KiB", bytes.div_ceil(1024)),
        _ => format!("{} MiB", bytes >> 20),
    }
}

/// How large `own` is drawn in `stage` when it is shown whole: never larger than it is.
fn whole(own: (f32, f32), stage: gpui::Size<gpui::Pixels>) -> f32 {
    let room = |all: gpui::Pixels| (f32::from(all) - 2. * ROOM).max(1.);
    let fits = (room(stage.width) / own.0).min(room(stage.height) / own.1);
    fits.min(1.)
}

/// `off` so that a picture of `length` in `room` never leaves it: a smaller one stays in the middle.
fn kept(off: f32, length: f32, room: f32) -> f32 {
    let most = ((length - room) / 2. + ROOM).max(0.);
    let most = if length <= room { 0. } else { most };
    off.clamp(-most, most)
}

impl PreviewPane {
    fn picture(&self) -> Option<&Picture> {
        match &self.shown {
            Shown::Picture(picture) => Some(picture),
            _ => None,
        }
    }

    /// How many points a pixel of the picture has now.
    pub fn picture_scale(&self) -> Option<f32> {
        let picture = self.picture()?;
        let whole = whole(picture.size, self.frame.stage.get().size);
        Some(self.frame.scale.unwrap_or(whole))
    }

    /// Whether the picture is shown whole whatever the pane's size, and how far its middle lies from
    /// the pane's.
    pub fn picture_place(&self) -> (bool, (f32, f32)) {
        let off = self.frame.off;
        (self.frame.scale.is_none(), (off.x, off.y))
    }

    /// Looks from time to time whether the file of a picture changed (behaviour 2).
    pub(super) fn watch_file(&mut self, cx: &mut Context<Self>) {
        let file: PathBuf = self.root.join(&self.path);
        cx.spawn(async move |this, cx| {
            let mut last = None;
            loop {
                let at = file.clone();
                let look = cx.background_executor().spawn(async move {
                    let about = std::fs::metadata(at).ok()?;
                    Some((about.modified().ok()?, about.len()))
                });
                let now = look.await;
                let seen = last.replace(now);
                let told = this.update(cx, |this, cx| {
                    if seen.is_some_and(|seen| seen != now) {
                        this.seen = Some(this.seen.unwrap_or_default() + 1);
                        this.changed(cx);
                    }
                });
                if told.is_err() {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }

    /// Shows the picture whole (`None`) or with `scale` points for a pixel; what lies at `around`,
    /// seen from the pane's middle, stays there.
    pub(super) fn set_scale(
        &mut self,
        scale: Option<f32>,
        around: Point<f32>,
        cx: &mut Context<Self>,
    ) {
        let Some(now) = self.picture_scale() else {
            return;
        };
        let scale = scale.map(|s| s.clamp(SIZES.0, SIZES.1));
        let by = scale.map_or(0., |s| s / now);
        let off = |around: f32, off: f32| around - (around - off) * by;
        let old = self.frame.off;
        self.frame.scale = scale;
        self.move_to(match scale {
            Some(_) => point(off(around.x, old.x), off(around.y, old.y)),
            None => Point::default(),
        });
        cx.notify();
    }

    /// One step larger or smaller.
    pub(super) fn step_scale(&mut self, larger: bool, around: Point<f32>, cx: &mut Context<Self>) {
        if let Some(now) = self.picture_scale() {
            let to = if larger { now * STEP } else { now / STEP };
            self.set_scale(Some(to), around, cx);
        }
    }

    fn move_to(&mut self, off: Point<f32>) {
        let (Some(scale), Some(picture)) = (self.picture_scale(), self.picture()) else {
            return;
        };
        let room = self.frame.stage.get().size;
        let (width, height) = (picture.size.0 * scale, picture.size.1 * scale);
        self.frame.off = point(
            kept(off.x, width, f32::from(room.width)),
            kept(off.y, height, f32::from(room.height)),
        );
    }

    /// A key in the picture; false for one it does not take.
    pub(super) fn picture_key(&mut self, key: &str, command: bool, cx: &mut Context<Self>) -> bool {
        let middle = Point::default();
        let off = self.frame.off;
        match (key, command) {
            ("+" | "=", true) => self.step_scale(true, middle, cx),
            ("-", true) => self.step_scale(false, middle, cx),
            ("0", true) => self.set_scale(Some(1.), middle, cx),
            // As a page rolls: the arrow says which part is wanted.
            ("left", false) => self.move_to(point(off.x + MOVE, off.y)),
            ("right", false) => self.move_to(point(off.x - MOVE, off.y)),
            ("up", false) => self.move_to(point(off.x, off.y + MOVE)),
            ("down", false) => self.move_to(point(off.x, off.y - MOVE)),
            _ => return false,
        }
        true
    }

    fn off_middle(&self, at: Point<gpui::Pixels>) -> Point<f32> {
        let from = at - self.frame.stage.get().center();
        point(f32::from(from.x), f32::from(from.y))
    }

    fn wheel(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(px(20.));
        if e.modifiers.secondary(cx) {
            let Some(now) = self.picture_scale() else {
                return;
            };
            let to = now * (f32::from(by.y) / 200.).exp();
            self.set_scale(Some(to), self.off_middle(e.position), cx);
        } else {
            let off = self.frame.off;
            self.move_to(point(off.x + f32::from(by.x), off.y + f32::from(by.y)));
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Paints the picture again for a longer side of `side` pixels on the screen.
    fn paint_again(&mut self, side: u32, cx: &mut Context<Self>) {
        let Some(picture) = self.picture() else {
            return;
        };
        if self.frame.painting || picture.painted.0 == side {
            return;
        }
        let source = picture.source.clone();
        let was = picture.painted.1.clone();
        self.frame.painting = true;
        cx.spawn(async move |this, cx| {
            let paint = cx
                .background_executor()
                .spawn(async move { source.paint(side) });
            let new = paint.await;
            let _ = this.update(cx, |this, cx| {
                this.frame.painting = false;
                if let Shown::Picture(picture) = &mut this.shown
                    && Arc::ptr_eq(&picture.painted.1, &was)
                {
                    // One that is too much work in this size stays as it was painted before.
                    picture.painted.0 = side;
                    if let Ok(pixels) = new {
                        picture.painted.1 = image_of(pixels);
                        forget(vec![was], cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Frees the picture that `new` takes the place of.
    pub(super) fn drop_painted(&self, new: &Shown, cx: &mut Context<Self>) {
        let Some(old) = self.picture() else {
            return;
        };
        if !matches!(new, Shown::Picture(new) if Arc::ptr_eq(&new.painted.1, &old.painted.1)) {
            forget(vec![old.painted.1.clone()], cx);
        }
    }

    /// The picture in the middle of the pane.
    pub(super) fn picture_content(&self, picture: &Picture, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let (light, dark) = (c(p.island), c(p.tree_hover));
        let image = picture.painted.1.clone();
        let (own, painted) = (picture.size, picture.painted.0);
        let (scale, off, stage) = (self.frame.scale, self.frame.off, self.frame.stage.clone());
        let is_drawing = matches!(picture.source, Source::Drawing(_));
        let me = cx.entity().downgrade();
        let canvas = gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let turned = stage.replace(bounds) != bounds;
                let scale = scale.unwrap_or_else(|| whole(own, bounds.size));
                let drawn = size(px(own.0 * scale), px(own.1 * scale));
                let middle = bounds.center() + point(px(off.x), px(off.y));
                let corner = middle - point(drawn.width / 2., drawn.height / 2.);
                let at = Bounds::new(corner, drawn);
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    checkerboard(at.intersect(&bounds), at.origin, light, dark, window);
                    let corners = gpui::Corners::default();
                    if window
                        .paint_image(at, at, corners, image, 0, false)
                        .is_err()
                    {
                        // The graphics system has no room for it.
                        let me = me.clone();
                        cx.defer(move |cx| {
                            let _ = me.update(cx, |this, cx| {
                                let why = t!("preview-picture-too-many");
                                this.shown = Shown::Limit(not_loaded(why));
                                cx.notify();
                            });
                        });
                    }
                });
                let longer = own.0.max(own.1);
                let most = if is_drawing {
                    SVG_MAX_SIDE
                } else {
                    (longer as u32).min(LONGEST)
                };
                let side = (longer * scale * window.scale_factor()).ceil() as u32;
                let side = side.clamp(1, most);
                if side != painted || turned {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |this, cx| {
                            if turned {
                                // The size in per cent is another one, and it stays in the pane.
                                this.move_to(this.frame.off);
                                cx.notify();
                            }
                            this.paint_again(side, cx);
                        });
                    });
                }
            },
        );
        div()
            .id("preview-picture")
            .size_full()
            .overflow_hidden()
            .map(|d| match self.frame.held {
                Some(_) => d.cursor_grabbing(),
                None => d.cursor_grab(),
            })
            .child(canvas.size_full())
            .on_scroll(cx.listener(|this, e, _, cx| this.wheel(e, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.stop = super::Stop::Content;
                    this.frame.held = Some((e.position, this.frame.off));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let Some((from, off)) = this.frame.held else {
                    return;
                };
                if e.pressed_button != Some(MouseButton::Left) {
                    // It was let go outside the window.
                    this.frame.held = None;
                } else {
                    let by = e.position - from;
                    this.move_to(point(off.x + f32::from(by.x), off.y + f32::from(by.y)));
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::let_go))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::let_go))
            .into_any_element()
    }

    fn let_go(&mut self, _: &MouseUpEvent, _: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.frame.held.take().is_some() {
            cx.notify();
        }
    }
}

/// Squares in two shades over `seen`, counted from `from`, so that they move with the picture.
fn checkerboard(
    seen: Bounds<gpui::Pixels>,
    from: Point<gpui::Pixels>,
    light: gpui::Hsla,
    dark: gpui::Hsla,
    window: &mut gpui::Window,
) {
    if seen.size.width <= px(0.) || seen.size.height <= px(0.) {
        return;
    }
    window.paint_quad(gpui::fill(seen, light));
    // One quad for a line of squares would need a pattern; a large pane gets larger squares.
    let area = f32::from(seen.size.width) * f32::from(seen.size.height);
    let square = if area > 400_000. { 2. * SQUARE } else { SQUARE };
    let first = |seen: gpui::Pixels, from: gpui::Pixels| (f32::from(seen - from) / square) as usize;
    let last = |seen: gpui::Pixels, from: gpui::Pixels| {
        (f32::from(seen - from) / square).ceil().max(0.) as usize
    };
    for y in first(seen.top(), from.y)..last(seen.bottom(), from.y) {
        for x in first(seen.left(), from.x)..last(seen.right(), from.x) {
            if (x + y) % 2 == 1 {
                let corner = from + point(px(x as f32 * square), px(y as f32 * square));
                let one = Bounds::new(corner, size(px(square), px(square)));
                window.paint_quad(gpui::fill(one.intersect(&seen), dark));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>"#;

    fn picture(shown: Shown) -> Picture {
        match shown {
            Shown::Picture(picture) => picture,
            _ => panic!("a picture"),
        }
    }

    #[test]
    fn a_fault_keeps_the_drawing_from_before() {
        let good = picture(Picture::read(DRAWING, None));
        assert_eq!(good.size, (40., 20.));
        let cut = DRAWING.replace("</svg>", "\n<g");
        let old = picture(Picture::read(&cut, Some(good)));
        let fault = old.fault.expect("the fault is named");
        assert!(fault.older);
        assert_eq!(fault.line, 2);
        assert!(matches!(Picture::read(&cut, None), Shown::Broken(f) if !f.older));
        assert!(matches!(Picture::read(" \n", None), Shown::Empty));
        assert!(matches!(Picture::read("<a/>", None), Shown::Limit(_)));
    }

    #[test]
    fn a_picture_is_whole_and_never_larger_than_it_is() {
        let stage = size(px(424.), px(224.));
        assert_eq!(whole((40., 20.), stage), 1.);
        assert_eq!(whole((800., 100.), stage), 0.5);
        assert_eq!(kept(50., 100., 200.), 0., "a small one stays in the middle");
        assert_eq!(bytes_words(900), "900 B");
        assert_eq!(bytes_words(1025), "2 KiB");
        assert_eq!(bytes_words(50 << 20), "50 MiB");
        assert_eq!(kept(500., 300., 200.), 50. + ROOM);
        assert_eq!(kept(-500., 300., 200.), -50. - ROOM);
    }
}
