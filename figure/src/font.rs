//! Type as outlines. The fonts are inside the crate, so a figure looks the same where they aren't installed.

use std::sync::OnceLock;

use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::num::coord;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Text,
    Bold,
    /// Upright Greek and the signs that the text font lacks.
    Math,
    /// Quantities: *T*, *θ*.
    Italic,
    /// The italic *a*, which the math font draws exactly like an alpha.
    LatinA,
}

impl Style {
    /// GFS Neohellenic is drawn smaller than Host Grotesk at the same size.
    fn scale(self) -> f64 {
        if matches!(self, Style::Math | Style::Italic) {
            1.22
        } else {
            1.0
        }
    }
}

fn face(style: Style) -> &'static Face<'static> {
    static FACES: OnceLock<[Face<'static>; 5]> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        let load = |data: &'static [u8]| Face::parse(data, 0).expect("embedded font");
        [
            load(include_bytes!("../fonts/text.ttf")),
            load(include_bytes!("../fonts/bold.ttf")),
            load(include_bytes!("../fonts/math.ttf")),
            load(include_bytes!("../fonts/math-italic.ttf")),
            load(include_bytes!("../fonts/text-italic-a.ttf")),
        ]
    });
    &faces[style as usize]
}

/// The style that has this character: its own, or upright math.
fn holder(style: Style, c: char) -> Option<Style> {
    if style == Style::Italic && c == 'a' {
        return Some(Style::LatinA);
    }
    [style, Style::Math].into_iter().find(|s| face(*s).glyph_index(c).is_some())
}

pub fn has(style: Style, c: char) -> bool {
    holder(style, c).is_some()
}

fn kern(face: &Face, a: GlyphId, b: GlyphId) -> f64 {
    let Some(gpos) = face.tables().gpos else { return 0.0 };
    for lookup in gpos.lookups {
        for table in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(pair) = table else { continue };
            let found = match pair {
                PairAdjustment::Format1 { coverage, sets } => {
                    coverage.get(a).and_then(|i| sets.get(i)).and_then(|set| set.get(b)).map(|(first, _)| first)
                }
                PairAdjustment::Format2 { coverage, classes, matrix } => {
                    coverage.get(a).and_then(|_| matrix.get((classes.0.get(a), classes.1.get(b)))).map(|(first, _)| first)
                }
            };
            if let Some(value) = found {
                return f64::from(value.x_advance);
            }
        }
    }
    0.0
}

/// Calls `each` with every glyph, its style and its left edge, and returns the total advance.
fn walk(style: Style, text: &str, size: f64, mut each: impl FnMut(Style, GlyphId, f64)) -> f64 {
    let mut x = 0.0;
    let mut previous: Option<(Style, GlyphId)> = None;
    for c in text.chars() {
        let Some(own) = holder(style, c) else { continue };
        let face = face(own);
        let Some(glyph) = face.glyph_index(c) else { continue };
        let unit = own.scale() * size / f64::from(face.units_per_em());
        if let Some((s, p)) = previous {
            if s == own {
                x += kern(face, p, glyph) * unit;
            }
        }
        each(own, glyph, x);
        x += f64::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * unit;
        previous = Some((own, glyph));
    }
    x
}

pub fn width(style: Style, text: &str, size: f64) -> f64 {
    walk(style, text, size, |_, _, _| {})
}

struct Pen<'a> {
    out: &'a mut String,
    x: f64,
    y: f64,
    unit: f64,
}

impl Pen<'_> {
    fn point(&mut self, x: f32, y: f32, separator: &str) {
        self.out.push_str(separator);
        self.out.push_str(&coord(self.x + f64::from(x) * self.unit));
        self.out.push(' ');
        self.out.push_str(&coord(self.y - f64::from(y) * self.unit));
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.point(x, y, "M");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.point(x, y, "L");
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.point(x1, y1, "Q");
        self.point(x, y, " ");
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.point(x1, y1, "C");
        self.point(x2, y2, " ");
        self.point(x, y, " ");
    }
    fn close(&mut self) {
        self.out.push('Z');
    }
}

/// Appends the outlines of `text` to an SVG path and returns its width.
pub fn draw(out: &mut String, style: Style, text: &str, x: f64, y: f64, size: f64) -> f64 {
    walk(style, text, size, |own, glyph, dx| {
        let face = face(own);
        let unit = own.scale() * size / f64::from(face.units_per_em());
        face.outline_glyph(glyph, &mut Pen { out, x: x + dx, y, unit });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(c: char) -> String {
        let mut out = String::new();
        draw(&mut out, Style::Italic, &c.to_string(), 0.0, 0.0, 100.0);
        out
    }

    #[test]
    fn letters_that_mean_different_things_look_different() {
        for (latin, greek) in [
            ('a', 'α'),
            ('v', 'ν'),
            ('w', 'ω'),
            ('p', 'ρ'),
            ('u', 'μ'),
            ('k', 'κ'),
            ('x', 'χ'),
            ('y', 'γ'),
            ('o', 'σ'),
            ('i', 'ι'),
        ] {
            assert!(!outline(latin).is_empty() && !outline(greek).is_empty());
            assert_ne!(outline(latin), outline(greek), "{latin} and {greek}");
        }
    }

    #[test]
    fn kerning_brings_letters_together() {
        let apart = width(Style::Bold, "T", 100.0) + width(Style::Bold, "o", 100.0);
        assert!(width(Style::Bold, "To", 100.0) < apart);
    }
}
