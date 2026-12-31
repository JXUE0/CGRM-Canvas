//! The drawing surface: shapes, type, and the placement of labels where nothing else is.

use crate::num::coord;
use crate::rich::Rich;

pub const INK: &str = "#161616";
/// What CGRM calculated.
pub const BLUE: &str = "#1d49b0";
/// The detail that decides.
pub const OCHRE: &str = "#edb32e";
/// Something is wrong.
pub const RED: &str = "#cf3520";
pub const GREY: &str = "#5a6068";
pub const LINE: &str = "#cdd1d6";

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// A place for a label: a point, and the side of it where the label goes, from -1 to 1 on each axis.
pub type Spot = (f64, f64, f64, f64);

pub struct Stroke {
    pub color: &'static str,
    pub width: f64,
    pub dash: Option<&'static str>,
}

pub fn stroke(color: &'static str, width: f64) -> Stroke {
    Stroke { color, width, dash: None }
}

pub struct Page {
    body: String,
    /// What a label must not cover.
    boxes: Vec<Rect>,
    lines: Vec<(f64, f64, f64, f64)>,
    transparent: bool,
}

/// Text inside an attribute or an element.
pub fn escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

impl Page {
    pub fn new() -> Self {
        Page { body: String::new(), boxes: Vec::new(), lines: Vec::new(), transparent: false }
    }

    pub fn set_transparent(&mut self, transparent: bool) {
        self.transparent = transparent;
    }

    pub fn line(&mut self, points: &[(f64, f64)], s: &Stroke) {
        let path: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", coord(*x), coord(*y))).collect();
        let dash = s.dash.map(|d| format!(" stroke-dasharray=\"{d}\"")).unwrap_or_default();
        self.body += &format!(
            "<path d=\"M{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{dash}/>\n",
            path.join("L"),
            s.color,
            coord(s.width)
        );
    }

    /// Labels keep away from this line.
    pub fn keep_clear(&mut self, points: &[(f64, f64)]) {
        self.lines.extend(points.windows(2).map(|p| (p[0].0, p[0].1, p[1].0, p[1].1)));
    }

    /// With no white ground behind it, a label has to keep away from the grid too.
    pub fn keep_clear_if_transparent(&mut self, points: &[(f64, f64)]) {
        if self.transparent {
            self.keep_clear(points);
        }
    }

    pub fn disc(&mut self, x: f64, y: f64, r: f64, fill: &str, edge: Option<&str>) {
        let edge = edge.map(|e| format!(" stroke=\"{e}\" stroke-width=\"1.5\"")).unwrap_or_default();
        self.body += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\"{edge}/>\n", coord(x), coord(y), coord(r));
        self.boxes.push(Rect { x0: x - r, y0: y - r, x1: x + r, y1: y + r });
    }

    /// Sets one line of type on its baseline and returns its width.
    pub fn text(&mut self, t: &Rich, x: f64, y: f64, size: f64, color: &str, anchor: Anchor) -> f64 {
        let w = t.width(size);
        let x = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - w / 2.0,
            Anchor::End => x - w,
        };
        self.body += &format!("<path aria-label=\"{}\" d=\"{}\" fill=\"{color}\"/>\n", escape(&t.plain()), t.draw(x, y, size));
        self.boxes.push(Rect { x0: x, y0: y - size * 0.78, x1: x + w, y1: y + size * 0.24 });
        w
    }

    fn cost(&self, r: Rect, bounds: Rect) -> f64 {
        let out =
            (bounds.x0 - r.x0).max(0.0) + (r.x1 - bounds.x1).max(0.0) + (bounds.y0 - r.y0).max(0.0) + (r.y1 - bounds.y1).max(0.0);
        let shared = |b: &Rect| (r.x1.min(b.x1) - r.x0.max(b.x0)).max(0.0) * (r.y1.min(b.y1) - r.y0.max(b.y0)).max(0.0);
        let covered: f64 = self.boxes.iter().map(shared).sum();
        let crossed: f64 = self.lines.iter().map(|l| inside(r, *l)).sum();
        out * 40.0 + covered + crossed * 10.0
    }

    /// The first spot where the label covers nothing.
    pub fn free_spot(&self, lines: &[Rich], size: f64, bounds: Rect, spots: &[Spot]) -> Option<(f64, f64)> {
        let (w, h) = extent(lines, size);
        spots.iter().find_map(|(x, y, ax, ay)| {
            let x0 = x - w / 2.0 + ax * w / 2.0;
            let y0 = y - h / 2.0 + ay * h / 2.0;
            let around = Rect { x0: x0 - 4.0, y0: y0 - 4.0, x1: x0 + w + 4.0, y1: y0 + h + 4.0 };
            (self.cost(around, bounds) < 0.5).then_some((x0, y0))
        })
    }

    /// Sets a label with a white ground (omitted in transparent mode), so that a grid line doesn't cross it.
    pub fn label(&mut self, lines: &[Rich], (x, y): (f64, f64), size: f64, color: &str) {
        for (k, t) in lines.iter().enumerate() {
            let base = y + size * (1.22 * k as f64 + 0.8);
            if !self.transparent {
                self.body += &format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#fff\"/>\n",
                    coord(x - 3.0),
                    coord(base - size * 0.84),
                    coord(t.width(size) + 6.0),
                    coord(size * 1.14)
                );
            }
            self.text(t, x, base, size, color, Anchor::Start);
        }
    }

    pub fn finish(self, width: f64, height: f64, title: &str, description: &str) -> String {
        let (w, h) = (coord(width), coord(height));
        let bg = if self.transparent { String::new() } else { format!("<rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/>\n") };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\">\n<title>{}</title>\n<desc>{}</desc>\n{bg}{}</svg>\n",
            escape(title), escape(description), self.body
        )
    }
}

fn extent(lines: &[Rich], size: f64) -> (f64, f64) {
    let w = lines.iter().map(|l| l.width(size)).fold(0.0, f64::max);
    (w, size * (1.22 * lines.len() as f64 - 0.2))
}

/// Length of the part of a line that is inside a box.
fn inside(r: Rect, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> f64 {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, x0 - r.x0), (dx, r.x1 - x0), (-dy, y0 - r.y0), (dy, r.y1 - y0)] {
        if p == 0.0 {
            if q < 0.0 {
                return 0.0;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    (to - from).max(0.0) * (dx * dx + dy * dy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_avoids_lines_and_boxes() {
        let mut p = Page::new();
        let bounds = Rect { x0: 0.0, y0: 0.0, x1: 200.0, y1: 200.0 };
        let label = [Rich::text("fit")];
        let spots = [(100.0, 100.0, 1.0, 1.0), (100.0, 20.0, 1.0, 0.0), (190.0, 150.0, 1.0, 0.0), (20.0, 150.0, 1.0, 0.0)];
        assert_eq!(p.free_spot(&label, 16.0, bounds, &spots).map(|s| s.0), Some(100.0));
        p.keep_clear(&[(0.0, 0.0), (200.0, 200.0)]);
        assert!(p.free_spot(&label, 16.0, bounds, &spots).is_some_and(|s| s.1 < 30.0));
        p.disc(110.0, 20.0, 10.0, INK, None);
        // The third spot leaves the page, so the last one is used.
        assert_eq!(p.free_spot(&label, 16.0, bounds, &spots).map(|s| s.0), Some(20.0));
    }
}
