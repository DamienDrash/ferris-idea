//! SVG as a still picture (`SPEC-0394` behaviour 19). Nothing in the file runs and no reference
//! leaves it. A few lines of SVG can ask for more work than a computer does in a year, so what a file
//! would cost is counted twice before anything is drawn: from its elements, before they are written out
//! ([`crate::svg_cost`]), and from the surfaces to paint.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use ferris_idea_languages::markdown_text::on_deep_stack;
use ferris_idea_languages::picture_header::PictureKind;
use resvg::usvg::filter::Filter;
use resvg::usvg::filtra_types::Primitive;
use resvg::usvg::{self, Group, ImageHrefResolver, ImageKind, Node, Paint, Path, Transform};
use resvg::{tiny_skia, usvg::Rect};

use crate::picture::{PICTURE_MAX_PIXELS, Pixels, picture_info};
use crate::svg_cost;

/// A larger text gets no preview.
pub const SVG_MAX_BYTES: usize = 5 << 20;
/// More elements, after repetitions are written out, get no preview.
pub const SVG_MAX_ELEMENTS: usize = 100_000;
/// Deeper nesting gets no preview.
pub const SVG_MAX_DEPTH: usize = 256;
/// The longest side of a drawing in pixels.
pub const SVG_MAX_SIDE: u32 = 4096;
/// Pixels to paint, all surfaces together.
const MAX_WORK: f64 = 4e9;
/// Pixels held at one time, a layer within a layer within a layer.
const MAX_HELD: f64 = 128e6;

/// Why an SVG is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SvgFault {
    /// Over [`SVG_MAX_BYTES`].
    #[error("the text is larger than {SVG_MAX_BYTES} bytes")]
    TooLarge,
    /// No XML; the line of the fault, from 1.
    #[error("line {0}: this is not well-formed XML")]
    NotXml(u32),
    /// XML, but no drawing.
    #[error("the file has no drawing")]
    NotSvg,
    /// Over [`SVG_MAX_ELEMENTS`].
    #[error("the drawing has more than {SVG_MAX_ELEMENTS} elements with its repetitions")]
    TooManyElements,
    /// Over [`SVG_MAX_DEPTH`].
    #[error("the drawing is nested more than {SVG_MAX_DEPTH} levels deep")]
    TooDeep,
    /// More to paint than the limit.
    #[error("the drawing takes too much work to paint")]
    TooMuchWork,
}

/// A drawing, ready to be painted in any size.
#[derive(Debug, Clone)]
pub struct Svg {
    tree: Arc<usvg::Tree>,
    left_out: usize,
}

impl Svg {
    /// Reads `text`.
    pub fn read(text: &str) -> Result<Self, SvgFault> {
        if text.len() > SVG_MAX_BYTES {
            return Err(SvgFault::TooLarge);
        }
        on_deep_stack(|| read(text)).unwrap_or(Err(SvgFault::TooMuchWork))
    }

    /// Its own size in pixels.
    pub fn size(&self) -> (f32, f32) {
        let size = self.tree.size();
        (size.width(), size.height())
    }

    /// How many pictures were left out: files, addresses and what is no picture within the limits.
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// Paints it with its longer side `side` pixels long, at most [`SVG_MAX_SIDE`].
    pub fn draw(&self, side: u32) -> Result<Pixels, SvgFault> {
        let (width, height) = self.size();
        let scale = side.clamp(1, SVG_MAX_SIDE) as f32 / width.max(height);
        let pixels = |length: f32| (length * scale).round().clamp(1., SVG_MAX_SIDE as f32) as u32;
        let (width, height) = (pixels(width), pixels(height));
        on_deep_stack(|| {
            let surface = f64::from(width) * f64::from(height);
            Work::default().group(self.tree.root(), f64::from(scale), surface, surface, 0)?;
            let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(SvgFault::TooMuchWork)?;
            let scale = Transform::from_scale(scale, scale);
            resvg::render(&self.tree, scale, &mut pixmap.as_mut());
            let plain = |p: &tiny_skia::PremultipliedColorU8| {
                let p = p.demultiply();
                [p.red(), p.green(), p.blue(), p.alpha()]
            };
            Ok(Pixels {
                width,
                height,
                rgba: pixmap.pixels().iter().flat_map(plain).collect(),
            })
        })
        .unwrap_or(Err(SvgFault::TooMuchWork))
    }
}

/// The computer's fonts, found when the first text needs them.
static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

fn read(text: &str) -> Result<Svg, SvgFault> {
    use usvg::roxmltree::{Document, Error, ParsingOptions};
    let options = ParsingOptions {
        // Drawing programs declare their name spaces as entities. The parser neither reads an
        // external one nor lets them multiply.
        allow_dtd: true,
        nodes_limit: 10 * SVG_MAX_ELEMENTS as u32,
        ..ParsingOptions::default()
    };
    let xml = Document::parse_with_options(text, options).map_err(|e| match e {
        Error::NodesLimitReached => SvgFault::TooManyElements,
        // The parser gives no place for a text that ends too early.
        Error::UnexpectedEndOfStream | Error::UnclosedRootNode => {
            SvgFault::NotXml(text.trim_end().lines().count().max(1) as u32)
        }
        e => SvgFault::NotXml(e.pos().row),
    })?;
    svg_cost::check(&xml)?;

    let left_out = AtomicUsize::new(0);
    let pixels = AtomicU64::new(0);
    let leave_out = || {
        left_out.fetch_add(1, Ordering::Relaxed);
        None
    };
    // `usvg`'s own resolvers read any file an address names; neither is used.
    let image_href = ImageHrefResolver {
        resolve_data: Box::new(|_, data, _, _| {
            let Ok(info) = picture_info(&data) else {
                return leave_out();
            };
            let more = u64::from(info.width) * u64::from(info.height);
            if pixels.fetch_add(more, Ordering::Relaxed) + more > PICTURE_MAX_PIXELS {
                return leave_out();
            }
            Some(match info.kind {
                PictureKind::Png => ImageKind::PNG(data),
                PictureKind::Jpeg => ImageKind::JPEG(data),
                PictureKind::Gif => ImageKind::GIF(data),
                PictureKind::WebP => ImageKind::WEBP(data),
            })
        }),
        resolve_string: Box::new(|_, _, _| leave_out()),
    };
    let options = usvg::Options {
        resources_dir: None,
        max_depth: SVG_MAX_DEPTH as u32,
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        image_href,
        font: &*FONTS,
    };
    let tree = usvg::Tree::from_xmltree(&xml, &options, &resolvers).map_err(|e| match e {
        usvg::Error::ElementsLimitReached => SvgFault::TooManyElements,
        _ => SvgFault::NotSvg,
    })?;
    drop(resolvers);
    Ok(Svg {
        tree: Arc::new(tree),
        left_out: left_out.into_inner(),
    })
}

/// What painting costs, in pixels. Every surface is counted as often as it is painted, so what
/// refers to itself in a row of steps cannot hide behind one definition.
#[derive(Default)]
struct Work {
    elements: usize,
    pixels: f64,
    pictures: f64,
}

impl Work {
    fn add(&mut self, pixels: f64) -> Result<(), SvgFault> {
        self.pixels += pixels;
        // Not a number is refused too.
        if self.pixels <= MAX_WORK {
            Ok(())
        } else {
            Err(SvgFault::TooMuchWork)
        }
    }

    /// What is in `group`, painted `scale` times as large onto `surface` pixels while `held` pixels
    /// are held.
    fn group(
        &mut self,
        group: &Group,
        scale: f64,
        surface: f64,
        held: f64,
        depth: usize,
    ) -> Result<(), SvgFault> {
        if depth > 4 * SVG_MAX_DEPTH {
            return Err(SvgFault::TooDeep);
        }
        if held > MAX_HELD {
            return Err(SvgFault::TooMuchWork);
        }
        for node in group.children() {
            self.elements += 1;
            if self.elements > SVG_MAX_ELEMENTS {
                return Err(SvgFault::TooManyElements);
            }
            match node {
                Node::Group(g) => self.layer(g, scale, surface, held, depth + 1)?,
                Node::Text(t) => self.layer(t.flattened(), scale, surface, held, depth + 1)?,
                Node::Path(p) => self.path(p, scale, surface, held, depth + 1)?,
                Node::Image(i) => {
                    let size = i.size();
                    let own = f64::from(size.width()) * f64::from(size.height());
                    self.pictures += own;
                    if self.pictures > PICTURE_MAX_PIXELS as f64 {
                        return Err(SvgFault::TooMuchWork);
                    }
                    self.add(own + covered(Some(i.abs_bounding_box()), scale, surface))?;
                }
            }
        }
        Ok(())
    }

    fn layer(
        &mut self,
        group: &Group,
        scale: f64,
        surface: f64,
        held: f64,
        depth: usize,
    ) -> Result<(), SvgFault> {
        if !group.should_isolate() {
            return self.group(group, scale, surface, held, depth);
        }
        let bbox = group.abs_layer_bounding_box().map(|b| b.to_rect());
        // A filter may work on more than what is seen, up to five times each side.
        let whole = if group.filters().is_empty() {
            surface
        } else {
            25. * surface
        };
        // Each layer is a little larger than what is in it.
        let layer = covered(bbox, scale, whole) + 4096.;
        self.add(layer)?;
        self.group(group, scale, layer, held + layer, depth)?;
        for filter in group.filters() {
            self.filter(filter, scale, layer, held + 3. * layer, depth)?;
        }
        let mut clip = group.clip_path();
        let mut steps = depth;
        while let Some(this) = clip {
            steps += 1;
            self.add(layer)?;
            self.group(this.root(), scale, layer, held + 2. * layer, steps)?;
            clip = this.clip_path();
        }
        let mut mask = group.mask();
        while let Some(this) = mask {
            steps += 1;
            self.add(2. * layer)?;
            self.group(this.root(), scale, layer, held + 2. * layer, steps)?;
            mask = this.mask();
        }
        Ok(())
    }

    fn filter(
        &mut self,
        filter: &Filter,
        scale: f64,
        layer: f64,
        held: f64,
        depth: usize,
    ) -> Result<(), SvgFault> {
        for node in filter.nodes() {
            self.elements += 1;
            let passes = match &node.primitive {
                Primitive::ConvolveMatrix(m) => 1. + m.kernel.len() as f64,
                Primitive::Turbulence(_) => 32.,
                Primitive::GaussianBlur(_)
                | Primitive::DropShadow(_)
                | Primitive::Morphology(_) => 8.,
                Primitive::Image(root) => {
                    self.group(root, scale, layer, held + layer, depth + 1)?;
                    2.
                }
                _ => 2.,
            };
            self.add(passes * layer)?;
        }
        Ok(())
    }

    fn path(
        &mut self,
        path: &Path,
        scale: f64,
        surface: f64,
        held: f64,
        depth: usize,
    ) -> Result<(), SvgFault> {
        let points = path.data().points();
        let bbox = path.abs_stroke_bounding_box();
        self.add(covered(bbox, scale, surface) + 16. * points.len() as f64)?;
        let stroke = path.stroke();
        if let Some(dashes) = stroke.and_then(|s| s.dasharray()) {
            let length: f64 = points
                .windows(2)
                .map(|p| f64::from((p[0].x - p[1].x).hypot(p[0].y - p[1].y)))
                .sum();
            let period: f64 = dashes.iter().map(|d| f64::from(*d)).sum();
            // The painter itself gives up at a million dashes.
            let dashes = (length / period).min(1e6) * dashes.len() as f64;
            self.add(64. * dashes)?;
        }
        let paints = [path.fill().map(|f| f.paint()), stroke.map(|s| s.paint())];
        for paint in paints.into_iter().flatten() {
            if let Paint::Pattern(pattern) = paint {
                let scale = scale * grows(path.abs_transform()) * grows(pattern.transform());
                let rect = pattern.rect();
                // One tile, painted by itself however little of it is seen.
                let tile = f64::from(rect.width()) * f64::from(rect.height()) * scale * scale;
                self.add(tile)?;
                self.group(pattern.root(), scale, tile, held + tile, depth)?;
            }
        }
        Ok(())
    }
}

fn grows(t: Transform) -> f64 {
    let (x, y) = t.get_scale();
    f64::from(x.max(y))
}

/// The pixels of `bbox` at `scale`, at most the `surface`.
fn covered(bbox: Option<Rect>, scale: f64, surface: f64) -> f64 {
    let Some(bbox) = bbox else { return surface };
    let pixels = |length: f32| f64::from(length) * scale + 2.;
    (pixels(bbox.width()) * pixels(bbox.height())).min(surface)
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
