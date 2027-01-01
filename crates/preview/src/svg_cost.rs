//! What an SVG becomes when its repetitions are written out (`SPEC-0394` behaviour 19): `use`, patterns,
//! markers, masks and the like are copied for each element that refers to them, and what they refer to
//! with them. Counted over the elements as they stand, each once, before anything is copied. The count
//! is never lower than what is made, and for usual drawings not much higher.

use std::collections::{HashMap, HashSet};

use resvg::usvg::roxmltree::{Document, Node, NodeId};

use crate::svg::{SVG_MAX_DEPTH, SVG_MAX_ELEMENTS, SvgFault};

/// The copies all together may be worth as much as this many elements.
const MAX_COPIES: f64 = 1e6;

/// Refuses what grows beyond the limits.
pub(crate) fn check(xml: &Document) -> Result<(), SvgFault> {
    let mut counter = Counter {
        ids: xml
            .descendants()
            .filter_map(|n| Some((n.attribute("id")?, n)))
            .collect(),
        done: HashMap::new(),
        busy: HashSet::new(),
    };
    let root = xml.root_element();
    let mut all = counter.count(root, 0)?;
    // A rule of a style sheet may hold for any element.
    let sheets = xml.descendants().filter(|n| n.has_tag_name_of("style"));
    for text in sheets.flat_map(|s| s.children().filter_map(|c| c.text())) {
        for declaration in text.split(['{', '}', ';']) {
            if let Some((property, value)) = declaration.split_once(':') {
                let each = counter.referred(property.trim(), value, all, 1)?;
                // `clip-path` and the others that are not inherited hold for any element here.
                all.copies += each
                    * if repeats(property.trim()) {
                        1.
                    } else {
                        all.elements
                    };
            }
        }
    }
    if all.elements > SVG_MAX_ELEMENTS as f64 || all.copies > MAX_COPIES {
        return Err(SvgFault::TooManyElements);
    }
    Ok(())
}

/// What an element with all inside it comes to.
#[derive(Debug, Clone, Copy, Default)]
struct Count {
    /// Elements that are drawn.
    elements: f64,
    /// Points of their shapes, at most.
    points: f64,
    /// All that is made for them, in elements.
    copies: f64,
}

impl Count {
    fn add(&mut self, other: Self) {
        self.elements += other.elements;
        self.points += other.points;
        self.copies += other.copies;
    }
}

struct Counter<'a, 'i> {
    ids: HashMap<&'a str, Node<'a, 'i>>,
    done: HashMap<NodeId, Count>,
    busy: HashSet<NodeId>,
}

impl<'a, 'i> Counter<'a, 'i> {
    fn count(&mut self, node: Node<'a, 'i>, depth: usize) -> Result<Count, SvgFault> {
        if depth > SVG_MAX_DEPTH {
            return Err(SvgFault::TooDeep);
        }
        if let Some(count) = self.done.get(&node.id()) {
            return Ok(*count);
        }
        // What refers to itself is not drawn.
        if !self.busy.insert(node.id()) {
            return Ok(Count::default());
        }
        let shape = ["d", "points"]
            .into_iter()
            .filter_map(|a| node.attribute(a));
        // A number takes two characters at least.
        let points = shape.map(|s| s.len() as f64 / 2.).sum::<f64>();
        let mut count = Count {
            elements: 1.,
            points,
            copies: 1. + points / 16.,
        };
        let is_text = matches!(node.tag_name().name(), "text" | "tspan" | "textPath" | "a");
        for child in node.children() {
            if child.is_element() {
                let inside = self.count(child, depth + 1)?;
                if is_definition(child.tag_name().name()) {
                    count.copies += inside.copies;
                } else {
                    count.add(inside);
                }
            } else if is_text {
                // Each letter is a shape of its own.
                count.copies += 10. * child.text().map_or(0., |t| t.chars().count() as f64);
            }
        }
        for attribute in node.attributes() {
            let (name, value) = (attribute.name(), attribute.value());
            if name == "href" {
                let target = value.trim().strip_prefix('#');
                if let Some(target) = target.and_then(|id| self.ids.get(id).copied()) {
                    let target = self.count(target, depth + 1)?;
                    count.add(target);
                }
            } else if name == "style" {
                for declaration in value.split(';') {
                    if let Some((property, value)) = declaration.split_once(':') {
                        count.copies += self.referred(property.trim(), value, count, depth)?;
                    }
                }
            } else {
                count.copies += self.referred(name, value, count, depth)?;
            }
        }
        self.busy.remove(&node.id());
        self.done.insert(node.id(), count);
        Ok(count)
    }

    /// What `property: value` on an element that comes to `count` makes: a copy of what it refers to
    /// for each element or point it can hold for.
    fn referred(
        &mut self,
        property: &str,
        value: &str,
        count: Count,
        depth: usize,
    ) -> Result<f64, SvgFault> {
        let mut copies = 0.;
        for part in value.split("url(").skip(1) {
            let id = part.split(')').next().unwrap_or_default();
            let id = id.trim_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
            let Some(target) = id
                .strip_prefix('#')
                .and_then(|id| self.ids.get(id).copied())
            else {
                continue;
            };
            let times = match property {
                "marker" | "marker-mid" => count.points + count.elements,
                _ if repeats(property) => count.elements,
                _ => 1.,
            };
            copies += self.count(target, depth + 1)?.copies * times;
        }
        Ok(copies)
    }
}

/// Whether what is inside an element inherits `property`.
fn repeats(property: &str) -> bool {
    property == "fill" || property == "stroke" || property.starts_with("marker")
}

/// Whether an element is drawn only where something refers to it.
fn is_definition(name: &str) -> bool {
    matches!(
        name,
        "defs"
            | "symbol"
            | "marker"
            | "pattern"
            | "clipPath"
            | "mask"
            | "filter"
            | "linearGradient"
            | "radialGradient"
    )
}

trait HasTagName {
    fn has_tag_name_of(&self, name: &str) -> bool;
}

impl HasTagName for Node<'_, '_> {
    /// Whatever its name space is.
    fn has_tag_name_of(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}
