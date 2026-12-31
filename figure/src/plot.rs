//! Lays out a figure: title and results, then the axes with the data, the fit or the curve, and the residuals.

use crate::error::{FigureError, Result};
use crate::font::Style;
use crate::lang::{in_unit, is_name, words, Command};
use crate::num::{quantity, ticks, Ticks};
use crate::page::{stroke, Anchor, Page, Rect, Spot, Stroke, BLUE, GREY, INK, LINE, OCHRE, RED};
use crate::rich::Rich;
use crate::session::{Scale, Series, Session};

/// Pieces of a curve. Its middles are checked too, so that a jump between two of them is noticed.
const PIECES: usize = 240;
/// How far the drawn line may be from the curve, as a part of the height of the plot.
const CURVE_TOLERANCE: f64 = 0.02;

pub struct Drawn {
    pub page: Page,
    pub height: f64,
    pub title: String,
    pub description: String,
    pub values: Vec<(String, String)>,
}

struct Mark {
    x: f64,
    y: f64,
    lines: Vec<Rich>,
}

struct Curve {
    points: Vec<(f64, f64)>,
    marks: Vec<Mark>,
}

/// Everything that goes on the axes, already calculated.
struct Content {
    data: Option<(Series, Series)>,
    data_label: Rich,
    fit: Option<Vec<(f64, f64)>>,
    curve: Option<Curve>,
    residuals: Option<Vec<f64>>,
    x: Axis,
    y: Axis,
}

/// What an axis measures.
struct Axis {
    words: String,
    symbol: Rich,
    unit: Rich,
}

impl Axis {
    /// The name of the axis in as many lines as it needs. `power` is the factor that the numbers leave out.
    fn lines(&self, power: i32, size: f64, width: f64) -> Vec<Rich> {
        let mut unit = self.unit.clone();
        if power != 0 {
            let factor = Rich::power(power);
            unit = if unit.is_empty() { Rich::text("×").then(factor) } else { factor.and(" ").then(unit) };
        }
        let unit = if unit.is_empty() { unit } else { Rich::text(" (").then(unit).and(")") };
        let words: Vec<&str> = self.words.split(' ').filter(|w| !w.is_empty()).collect();
        let mut parts: Vec<Rich> = words.iter().map(|w| Rich::text(*w)).collect();
        let symbol = self.symbol.clone().then(unit);
        match parts.pop() {
            Some(last) => parts.extend([last.and(","), symbol]),
            None => parts.push(symbol),
        }
        wrap(parts, size, width)
    }
}

/// Fills lines with words.
fn wrap(words: Vec<Rich>, size: f64, width: f64) -> Vec<Rich> {
    let mut out: Vec<Rich> = Vec::new();
    for w in words {
        match out.last_mut() {
            Some(line) if line.clone().and(" ").then(w.clone()).width(size) <= width => {
                *line = std::mem::take(line).and(" ").then(w);
            }
            _ => out.push(w),
        }
    }
    out
}

/// A size at which the widest line fits. Type below 9 px can't be read, so that is refused instead.
fn fitting(lines: &[Rich], size: f64, width: f64) -> Result<f64> {
    let widest = lines.iter().map(|l| l.width(size)).fold(0.0, f64::max);
    if widest <= width {
        return Ok(size);
    }
    let smaller = size * width / widest;
    if smaller < 9.0 {
        let text = lines.iter().map(Rich::plain).max_by_key(String::len).unwrap_or_default();
        return Err(
            FigureError::text(format!("\"{text}\" is too long for this width.")).hint("Use a shorter name or a wider figure.")
        );
    }
    Ok(smaller)
}

fn check_glyphs(t: &Rich) -> Result<()> {
    match t.missing() {
        Some(c) => {
            Err(FigureError::text(format!("No font of the figure has the character '{c}'.")).hint("Use Latin or Greek letters."))
        }
        None => Ok(()),
    }
}

/// The range of an axis: the values with some air, or a window around a single value.
fn range(values: impl IntoIterator<Item = f64>, air: f64, what: &str) -> Result<(f64, f64)> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let size = lo.abs().max(hi.abs());
    if hi - lo <= size * 1e-9 {
        if hi != lo {
            return Err(FigureError::data(format!("The values of {what} differ by less than one part in a thousand million."))
                .hint("Plot the difference from one of them."));
        }
        let half = if size == 0.0 { 1.0 } else { size * 0.1 };
        return Ok((lo - half, hi + half));
    }
    let pad = (hi - lo) * air;
    Ok((lo - pad, hi + pad))
}

struct Maker<'s, 'e> {
    session: &'s mut Session<'e>,
    commands: &'s [Command],
    labels: Vec<(String, String)>,
    warning: Option<Rich>,
}

impl Maker<'_, '_> {
    fn find(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.name == name)
    }

    fn axis(&self, expr: &str, scale: &Scale) -> Result<Axis> {
        let words = self.labels.iter().find(|(n, _)| n == expr).map(|l| l.1.clone()).unwrap_or_default();
        let axis = Axis { words, symbol: self.session.expression(expr), unit: Rich::unit(&scale.unit) };
        check_glyphs(&axis.symbol)?;
        check_glyphs(&axis.unit)?;
        Ok(axis)
    }

    fn content(&mut self) -> Result<Content> {
        let plot = self.find("plot").cloned();
        let curve = self.find("curve").cloned();
        let residuals = self.find("residuals").cloned();
        let (mut x, mut y) = (None, None);
        let mut out = (None, Rich::default(), None, None);

        if let Some(c) = &plot {
            let (xs, ys) = (self.session.list(&c.args[0])?, self.session.list(&c.args[1])?);
            let (xe, ye) = (in_unit(&c.args[0]).0, in_unit(&c.args[1]).0);
            if xs.values.len() != ys.values.len() {
                let (a, b) = (xs.values.len(), ys.values.len());
                return Err(FigureError::data(format!("{xe} has {a} values and {ye} has {b}.")));
            }
            if let Some(fit) = c.args.get(2) {
                if curve.is_some() {
                    return Err(FigureError::syntax("A figure shows a fit or a curve, not both.").hint("Make a second figure."));
                }
                self.warning = self.session.check_fit(fit, xe, ye)?;
                let (lo, hi) = xs.values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(*v), r.1.max(*v)));
                let pieces = if self.session.is_straight(fit) { 1 } else { PIECES };
                let (xsc, ysc) = (xs.scale.clone(), ys.scale.clone());
                let line = self.trace(lo, hi, pieces, &format!("The fit {fit}"), |s, at| s.fitted(fit, xe, at, &xsc, &ysc))?;
                if residuals.is_some() {
                    let at = self.session.fitted(fit, xe, &xs.values, &xs.scale, &ys.scale)?;
                    out.3 = Some(ys.values.iter().zip(at).map(|(v, f)| v - f).collect());
                }
                out.2 = Some(line);
            }
            x = Some(self.axis(xe, &xs.scale)?);
            y = Some(self.axis(ye, &ys.scale)?);
            out.1 = match self.session.given_error(ye) {
                Some(e) => Rich::text("data, ").then(e),
                None => Rich::text("data"),
            };
            out.0 = Some((xs, ys));
        }
        if let Some(c) = &residuals {
            if plot.as_ref().and_then(|p| p.args.get(2)) != Some(&c.args[0]) {
                return Err(FigureError::syntax(format!("residuals({0}) needs plot(x, y, {0}).", c.args[0])));
            }
        }
        let curve = match &curve {
            Some(c) => {
                let (made, cx, cy) = self.curve(c, out.0.as_ref())?;
                x.get_or_insert(cx);
                y.get_or_insert(cy);
                Some(made)
            }
            None if self.find("mark").is_some() => {
                return Err(FigureError::syntax("mark needs a curve.").hint("Use curve(expression, variable, from, to)."));
            }
            None => None,
        };
        let (Some(x), Some(y)) = (x, y) else {
            return Err(
                FigureError::syntax("There is nothing to draw.").hint("Use plot(x, y) or curve(expression, variable, from, to).")
            );
        };
        let (data, data_label, fit, residuals) = out;
        Ok(Content { data, data_label, fit, curve, residuals, x, y })
    }

    /// Points of a function from `lo` to `hi`, close enough for a line through them to be the function.
    fn trace(
        &mut self,
        lo: f64,
        hi: f64,
        pieces: usize,
        what: &str,
        mut f: impl FnMut(&mut Session, &[f64]) -> Result<Vec<f64>>,
    ) -> Result<Vec<(f64, f64)>> {
        let at = |k: f64| lo + (hi - lo) * (k / pieces as f64);
        let ends: Vec<f64> = (0..=pieces).map(|i| at(i as f64)).collect();
        let ys = f(self.session, &ends)?;
        if pieces == 1 || lo == hi {
            return Ok(ends.into_iter().zip(ys).collect());
        }
        let middles: Vec<f64> = (0..pieces).map(|i| at(i as f64 + 0.5)).collect();
        let mids = f(self.session, &middles)?;
        let (low, high) = ys.iter().chain(&mids).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(*v), r.1.max(*v)));
        let bend = |i: usize| (mids[i] - (ys[i] + ys[i + 1]) / 2.0).abs();
        // The points above are evenly spaced, so a wave with as many periods as there are pieces looks like a slow one.
        // One more point in each piece, at a different place each time, has to be on the line too.
        let place = |i: usize| 0.08 + 0.84 * ((i + 1) as f64 * 0.618_033_988_749_894_9).fract();
        let between: Vec<f64> = (0..pieces).map(|i| at(i as f64 + place(i))).collect();
        let extra = f(self.session, &between)?;
        let off = |i: usize| {
            let k = place(i);
            let line = ys[i] * (1.0 - k) * (1.0 - 2.0 * k) + mids[i] * 4.0 * k * (1.0 - k) + ys[i + 1] * k * (2.0 * k - 1.0);
            (extra[i] - line).abs()
        };
        let rounding = low.abs().max(high.abs()) * 1e-12;
        if (0..pieces).any(|i| bend(i).max(off(i)) > (high - low) * CURVE_TOLERANCE + rounding) {
            return Err(FigureError::data(format!("{what} changes too fast to be drawn faithfully."))
                .hint("It may jump or go to infinity: use a shorter range."));
        }
        let mut out = Vec::with_capacity(2 * pieces + 1);
        for i in 0..pieces {
            out.extend([(ends[i], ys[i]), (middles[i], mids[i])]);
        }
        out.push((ends[pieces], ys[pieces]));
        Ok(out)
    }

    fn curve(&mut self, c: &Command, data: Option<&(Series, Series)>) -> Result<(Curve, Axis, Axis)> {
        let (code, var) = (in_unit(&c.args[0]).0.to_string(), c.args[1].clone());
        if !is_name(&var) {
            return Err(FigureError::syntax(format!("The variable of a curve is one name, got '{var}'.")));
        }
        let (from, _, fs) = self.session.value(&c.args[2])?;
        let (to, _, ts) = self.session.value(&c.args[3])?;
        // `0` has no unit of its own.
        let from_si = if from == 0.0 && fs.si == "1" { None } else { Some(fs.si(from)) };
        if fs.si != ts.si && from_si.is_some() {
            return Err(FigureError::data(format!("The curve goes from {} to {}: they have different units.", fs.si, ts.si)));
        }
        let xscale = match data {
            Some((xs, _)) if xs.scale.si == ts.si => xs.scale.clone(),
            Some((xs, _)) => {
                return Err(FigureError::data(format!("The data are against {}, and the curve against {}.", xs.scale.si, ts.si)))
            }
            None => ts.clone(),
        };
        let (lo, hi) = (xscale.shown(from_si.unwrap_or(0.0)), xscale.shown(ts.si(to)));
        if lo.partial_cmp(&hi) != Some(std::cmp::Ordering::Less) {
            return Err(FigureError::data("A curve goes from a smaller value to a larger one."));
        }
        let (_, si) = self.session.curve(&code, &var, &[lo, hi], &xscale)?;
        let yscale = match data {
            Some((_, ys)) if ys.scale.si == si => ys.scale.clone(),
            Some((_, ys)) => return Err(FigureError::data(format!("The data are in {}, and the curve in {si}.", ys.scale.si))),
            None => self.session.shown_scale(&c.args[0], &si)?,
        };
        let shown = |s: &mut Session, at: &[f64]| -> Result<Vec<f64>> {
            Ok(s.curve(&code, &var, at, &xscale)?.0.into_iter().map(|v| yscale.shown(v)).collect())
        };
        let points = self.trace(lo, hi, PIECES, &format!("The curve {code}"), shown)?;

        let y_expr = c.args.get(4).cloned().unwrap_or_else(|| code.clone());
        let y = self.axis(&y_expr, &yscale)?;
        let mut marks = Vec::new();
        for m in self.commands.iter().filter(|c| c.name == "mark") {
            let (v, _, ms) = self.session.value(&m.args[0])?;
            if ms.si != ts.si {
                return Err(FigureError::data(format!(
                    "mark({}) is in {}, and the curve is against {}.",
                    m.args[0], ms.si, ts.si
                )));
            }
            let at = xscale.shown(ms.si(v));
            if at < lo || at > hi {
                return Err(FigureError::data(format!("mark({}) is outside the curve.", m.args[0])));
            }
            let height = shown(self.session, &[at])?[0];
            let unit = Rich::unit(&yscale.unit);
            let gap = if unit.is_empty() { "" } else { " " };
            let value = y.symbol.clone().and(" = ").then(Rich::number(&quantity(height, None))).and(gap).then(unit);
            let place =
                Rich::text("at ").then(self.session.symbol(&var)).and(" = ").then(self.session.expression(in_unit(&m.args[0]).0));
            check_glyphs(&place)?;
            marks.push(Mark { x: at, y: height, lines: vec![value, place] });
        }
        Ok((Curve { points, marks }, self.axis(&var, &xscale)?, y))
    }
}

/// The box of the axes on the page, and the values at its edges.
#[derive(Clone, Copy)]
struct Frame {
    area: Rect,
    x: (f64, f64),
    y: (f64, f64),
}

impl Frame {
    fn px(&self, v: f64) -> f64 {
        self.area.x0 + (v - self.x.0) / (self.x.1 - self.x.0) * (self.area.x1 - self.area.x0)
    }
    fn py(&self, v: f64) -> f64 {
        self.area.y1 - (v - self.y.0) / (self.y.1 - self.y.0) * (self.area.y1 - self.area.y0)
    }
    fn at(&self, p: (f64, f64)) -> (f64, f64) {
        (self.px(p.0), self.py(p.1))
    }
}

fn marker_radius(n: usize) -> f64 {
    match n {
        0..=30 => 4.6,
        31..=120 => 3.2,
        _ => 2.2,
    }
}

fn point(p: &mut Page, f: &Frame, (x, y): (f64, f64), (ex, ey): (f64, f64), r: f64) {
    let s = stroke(INK, if r > 4.0 { 1.8 } else { 1.0 });
    let cap = r + 0.4;
    if ey > 0.0 {
        let (cx, a, b) = (f.px(x), f.py(y - ey), f.py(y + ey));
        for l in [[(cx, a), (cx, b)], [(cx - cap, a), (cx + cap, a)], [(cx - cap, b), (cx + cap, b)]] {
            p.line(&l, &s);
        }
        p.keep_clear(&[(cx, a), (cx, b)]);
    }
    if ex > 0.0 {
        let (cy, a, b) = (f.py(y), f.px(x - ex), f.px(x + ex));
        for l in [[(a, cy), (b, cy)], [(a, cy - cap), (a, cy + cap)], [(b, cy - cap), (b, cy + cap)]] {
            p.line(&l, &s);
        }
        p.keep_clear(&[(a, cy), (b, cy)]);
    }
    p.disc(f.px(x), f.py(y), r, INK, None);
}

/// Names what is drawn, in a row above the axes, when there is no free place next to it.
enum Key {
    Data(Rich),
    Line(Rich),
    Mark(Rich),
}

struct Layout<'c> {
    c: &'c Content,
    x: f64,
    width: f64,
    size: f64,
    narrow: bool,
}

impl Layout<'_> {
    fn grid(&self, p: &mut Page, f: &Frame, t: &Ticks, zero: Option<Stroke>) {
        for (v, text) in t.at.iter().zip(&t.text) {
            let y = f.py(*v);
            let s = match &zero {
                Some(z) if *v == 0.0 => stroke(z.color, z.width),
                _ => stroke(LINE, 1.0),
            };
            p.line(&[(f.area.x0, y), (f.area.x1, y)], &s);
            p.keep_clear_if_transparent(&[(f.area.x0, y), (f.area.x1, y)]);
            p.text(&Rich::text(text.as_str()), f.area.x0 - 9.0, y + self.size * 0.33, self.size, GREY, Anchor::End);
        }
    }

    /// Fewer numbers under the axis when they would touch, and never fewer than two: one number gives no scale.
    fn x_ticks(&self, range: (f64, f64), width: f64) -> Ticks {
        for gap in [14.0, 8.5] {
            for wanted in [6, 5, 4, 3, 2] {
                let t = ticks(range.0, range.1, wanted);
                let widest = t.text.iter().map(|s| Rich::text(s.as_str()).width(self.size)).fold(0.0, f64::max);
                if t.at.len() > 1 && (t.at[1] - t.at[0]) / (range.1 - range.0) * width > widest + gap {
                    return t;
                }
            }
        }
        let mut t =
            (2..=10).map(|n| ticks(range.0, range.1, n)).find(|t| t.at.len() > 1).unwrap_or_else(|| ticks(range.0, range.1, 10));
        let last = t.at.len() - 1;
        t.at = vec![t.at[0], t.at[last]];
        t.text = vec![t.text[0].clone(), t.text[last].clone()];
        t
    }

    fn x_axis(&self, p: &mut Page, f: &Frame, t: &Ticks) -> Result<f64> {
        let y = f.area.y1;
        p.line(&[(f.area.x0, y), (f.area.x1, y)], &stroke(INK, 1.5));
        let mut free = f64::NEG_INFINITY;
        for (v, text) in t.at.iter().zip(&t.text) {
            p.line(&[(f.px(*v), y), (f.px(*v), y + 5.0)], &stroke(INK, 1.5));
            let text = Rich::text(text.as_str());
            let half = text.width(self.size) / 2.0;
            // The last number moves inside the page, unless it would touch the one before.
            let centre = f.px(*v).min(self.x + self.width - half);
            if centre - half > free + 8.0 {
                p.text(&text, centre, y + 8.0 + self.size, self.size, GREY, Anchor::Middle);
                free = centre + half;
            }
        }
        let lines = self.c.x.lines(t.power, self.size, self.width);
        let size = fitting(&lines, self.size, self.width)?;
        let mut base = y + 11.0 + self.size * 1.35;
        for l in &lines {
            base += size * 1.25;
            p.text(l, f.area.x1, base, size, INK, Anchor::End);
        }
        Ok(base)
    }

    fn heading(&self, p: &mut Page, lines: &[Rich], mut y: f64) -> Result<f64> {
        let size = fitting(lines, self.size, self.width)?;
        for l in lines {
            p.text(l, self.x, y + size, size, INK, Anchor::Start);
            y += size * 1.25;
        }
        Ok(y)
    }

    /// Draws the axes. With `key`, every name goes in a row above them. Otherwise names go next to what they name,
    /// and the result is `None` when one of them finds no free place.
    fn draw(&self, p: &mut Page, top: f64, key: bool) -> Result<Option<f64>> {
        let c = self.c;
        let size = self.size;
        let xs = c.data.iter().flat_map(|d| d.0.values.iter().zip(&d.0.errs).flat_map(|(v, e)| [v - e, v + e]));
        let ys = c.data.iter().flat_map(|d| d.1.values.iter().zip(&d.1.errs).flat_map(|(v, e)| [v - e, v + e]));
        let line = c.curve.as_ref().map(|k| &k.points).or(c.fit.as_ref()).into_iter().flatten();
        let xrange = range(xs.chain(line.clone().map(|q| q.0)), if c.data.is_some() { 0.06 } else { 0.0 }, "x")?;
        let mut yrange = range(ys.chain(line.map(|q| q.1)), 0.07, "y")?;
        if c.data.is_none() {
            // A curve that starts near zero stands on the axis.
            let lowest = c.curve.iter().flat_map(|k| &k.points).map(|q| q.1).fold(f64::INFINITY, f64::min);
            if lowest >= 0.0 && lowest < 0.3 * yrange.1 {
                yrange.0 = 0.0;
            }
        }

        let height = (self.width * if self.narrow { 0.72 } else { 0.62 }).min(380.0);
        let yticks = ticks(yrange.0, yrange.1, 5);
        let residual = c.residuals.as_ref().zip(c.data.as_ref()).map(|(r, d)| {
            let most = r.iter().zip(&d.1.errs).map(|(v, e)| v.abs() + e).fold(0.0, f64::max);
            // Residuals that are only rounding are drawn as zero, against the size of the data.
            let most = if most <= yrange.0.abs().max(yrange.1.abs()) * 1e-9 { yrange.1 - yrange.0 } else { most * 1.2 };
            // At least one number on each side of zero.
            let t = (3..=10).map(|n| ticks(-most, most, n)).find(|t| t.at.len() >= 3).unwrap_or_else(|| ticks(-most, most, 10));
            (r, d, most, t)
        });
        let numbers = yticks.text.iter().chain(residual.iter().flat_map(|r| &r.3.text));
        let margin = numbers.map(|t| Rich::text(t.as_str()).width(size)).fold(0.0, f64::max) + 14.0;
        if margin > self.width * 0.5 {
            return Err(FigureError::data("The numbers of the y axis need too many digits.")
                .hint("Plot the difference from a fixed value, or use a wider figure."));
        }

        let mut y = self.heading(p, &c.y.lines(yticks.power, size, self.width), top)?;
        if key {
            y = self.key(p, y + size * 0.3)?;
        }
        let y0 = y + size * 0.7;
        let area = Rect { x0: self.x + margin, y0, x1: self.x + self.width - 4.0, y1: y0 + height };
        let f = Frame { area, x: xrange, y: yrange };
        self.grid(p, &f, &yticks, None);

        let xticks = self.x_ticks(xrange, area.x1 - area.x0);
        let mut named: Vec<(Vec<Rich>, &str, Vec<Spot>)> = Vec::new();
        for (points, name) in [(c.fit.as_ref(), Rich::text("fit")), (c.curve.as_ref().map(|k| &k.points), Rich::text("curve"))] {
            let Some(points) = points else { continue };
            let path: Vec<(f64, f64)> = points.iter().map(|q| f.at(*q)).collect();
            p.line(&path, &stroke(BLUE, 3.0));
            p.keep_clear(&path);
            if c.data.is_some() {
                named.push((vec![name], BLUE, beside(&path)));
            }
        }
        for m in c.curve.iter().flat_map(|k| &k.marks) {
            let (u, v) = f.at((m.x, m.y));
            p.line(&[(u, area.y1), (u, v), (area.x0, v)], &Stroke { color: INK, width: 1.5, dash: Some("2 4") });
            p.keep_clear(&[(u, area.y1), (u, v), (area.x0, v)]);
        }
        for m in c.curve.iter().flat_map(|k| &k.marks) {
            let (u, v) = f.at((m.x, m.y));
            p.disc(u, v, 7.5, OCHRE, Some(INK));
            let near = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];
            let spots = [14.0, 26.0, 44.0, 70.0].iter().flat_map(|d| near.map(|(a, b)| (u + a * d, v + b * d * 0.6, a, b)));
            named.push((m.lines.clone(), BLUE, spots.collect()));
        }
        if let Some((xs, ys)) = &c.data {
            let r = marker_radius(xs.values.len());
            for i in 0..xs.values.len() {
                point(p, &f, (xs.values[i], ys.values[i]), (xs.errs[i], ys.errs[i]), r);
            }
            let places: Vec<(f64, f64)> = xs.values.iter().zip(&ys.values).map(|(a, b)| f.at((*a, *b))).collect();
            named.push((vec![c.data_label.clone()], INK, around(&places)));
        }
        if !key {
            for (lines, color, spots) in &named {
                match p.free_spot(lines, size, area, spots) {
                    Some(at) => p.label(lines, at, size, color),
                    None => return Ok(None),
                }
            }
        }

        let bottom = match residual {
            None => self.x_axis(p, &f, &xticks)?,
            Some((r, d, most, t)) => {
                p.line(&[(area.x0, area.y1), (area.x1, area.y1)], &stroke(INK, 1.5));
                let axis = Axis { words: String::new(), symbol: c.y.symbol.clone().and(" \u{2212} fit"), unit: c.y.unit.clone() };
                let y0 = self.heading(p, &axis.lines(t.power, size, self.width), area.y1 + size * 0.9)? + size * 0.6;
                let area = Rect { y0, y1: y0 + (height * 0.3).max(84.0), ..area };
                let f = Frame { area, x: xrange, y: (-most, most) };
                self.grid(p, &f, &t, Some(stroke(BLUE, 2.0)));
                let radius = marker_radius(r.len());
                for (i, v) in r.iter().enumerate() {
                    point(p, &f, (d.0.values[i], *v), (0.0, d.1.errs[i]), radius);
                }
                self.x_axis(p, &f, &xticks)?
            }
        };
        Ok(Some(bottom))
    }

    fn key(&self, p: &mut Page, mut y: f64) -> Result<f64> {
        let c = self.c;
        let mut items = Vec::new();
        if c.data.is_some() {
            items.push(Key::Data(c.data_label.clone()));
            items.extend(c.fit.as_ref().map(|_| Key::Line(Rich::text("fit"))));
            items.extend(c.curve.as_ref().map(|_| Key::Line(Rich::text("curve"))));
        }
        for m in c.curve.iter().flat_map(|k| &k.marks) {
            items.push(Key::Mark(m.lines[0].clone().and(" ").then(m.lines[1].clone())));
        }
        let size = self.size;
        let mut x = self.x;
        for item in items {
            let (Key::Data(text) | Key::Line(text) | Key::Mark(text)) = &item;
            let fitted = fitting(std::slice::from_ref(text), size, self.width - 26.0)?;
            let w = 26.0 + text.width(fitted);
            if x > self.x && x + w > self.x + self.width {
                x = self.x;
                y += size * 1.4;
            }
            let middle = y + size * 0.68;
            let color = match &item {
                Key::Data(_) => {
                    p.disc(x + 8.0, middle, 4.6, INK, None);
                    INK
                }
                Key::Line(_) => {
                    p.line(&[(x, middle), (x + 18.0, middle)], &stroke(BLUE, 3.0));
                    BLUE
                }
                Key::Mark(_) => {
                    p.disc(x + 8.0, middle, 6.5, OCHRE, Some(INK));
                    BLUE
                }
            };
            p.text(text, x + 26.0, y + size, fitted, color, Anchor::Start);
            x += w + 22.0;
        }
        Ok(y + size * 1.4)
    }
}

/// Places next to a line, on both sides.
fn beside(path: &[(f64, f64)]) -> Vec<Spot> {
    let along = |t: f64| {
        let i = (t * (path.len() - 1) as f64).floor() as usize;
        let (a, b) = (path[i.min(path.len() - 2)], path[(i + 1).min(path.len() - 1)]);
        let k = if path.len() == 2 { t } else { 0.0 };
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    };
    [0.62, 0.74, 0.42, 0.3, 0.86, 0.16]
        .into_iter()
        .flat_map(|t| {
            let (x, y) = along(t);
            [
                (x + 10.0, y + 8.0, 1.0, 1.0),
                (x + 10.0, y - 8.0, 1.0, -1.0),
                (x - 10.0, y - 8.0, -1.0, -1.0),
                (x - 10.0, y + 8.0, -1.0, 1.0),
            ]
        })
        .collect()
}

/// Places next to the points, starting with those in the middle.
fn around(points: &[(f64, f64)]) -> Vec<Spot> {
    let n = points.len();
    let mut order: Vec<usize> = [4, 5, 3, 6, 2, 1, 7, 0].iter().map(|k| k * n.saturating_sub(1) / 7).collect();
    order.dedup();
    order
        .iter()
        .flat_map(|i| {
            let (x, y) = points[*i];
            [(-1.0, -1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)].map(|(a, b)| (x + a * 12.0, y + b * 6.0, a, b))
        })
        .collect()
}

pub fn draw(session: &mut Session, commands: &[Command], width: f64, transparent: bool) -> Result<Drawn> {
    let mut labels = Vec::new();
    for c in commands.iter().filter(|c| c.name == "label") {
        let text = words(&c.args[1])?;
        check_glyphs(&Rich::text(text.as_str()))?;
        if labels.iter().any(|(name, _)| *name == c.args[0]) {
            return Err(FigureError::syntax(format!("{} has two labels.", c.args[0])).hint("Keep one."));
        }
        labels.push((c.args[0].clone(), text));
    }
    let title = match commands.iter().find(|c| c.name == "title") {
        Some(c) => words(&c.args[0])?,
        None => String::new(),
    };
    check_glyphs(&Rich::styled(Style::Bold, title.as_str()))?;

    for c in commands.iter().filter(|c| matches!(c.name, "plot" | "curve" | "mark" | "show")) {
        for arg in &c.args {
            session.check_fresh(in_unit(arg).0)?;
        }
    }
    let mut shown = Vec::new();
    for arg in commands.iter().filter(|c| c.name == "show").flat_map(|c| &c.args) {
        let (symbol, value, calculated) = session.statement(arg)?;
        check_glyphs(&symbol)?;
        shown.push((symbol, value, if calculated { BLUE } else { INK }));
    }
    let mut maker = Maker { session, commands, labels, warning: None };
    let content = maker.content()?;
    let warning = maker.warning.take();
    for (name, _) in &maker.labels {
        let used = |c: &Command| c.args.iter().any(|a| in_unit(a).0 == name);
        if !commands.iter().filter(|c| matches!(c.name, "plot" | "curve")).any(used) {
            return Err(FigureError::syntax(format!("label({name}, ...) names nothing on the axes."))
                .hint("Write it exactly as in plot or curve."));
        }
    }

    let narrow = width < 600.0;
    let pad = if narrow { 18.0 } else { 28.0 };
    let head = if narrow { width - 2.0 * pad } else { width * 0.31 };
    let render = |key: bool| -> Result<Option<(Page, f64)>> {
        let mut p = Page::new();
        p.set_transparent(transparent);
        let after = header(&mut p, &title, &shown, warning.as_ref(), pad, head, narrow)?;
        let (x, top) = if narrow { (pad, if after > pad { after + 16.0 } else { pad }) } else { (pad + head + 34.0, pad) };
        let x = if !narrow && after <= pad { pad } else { x };
        let layout = Layout { c: &content, x, width: width - pad - x, size: if narrow { 15.5 } else { 17.0 }, narrow };
        Ok(layout.draw(&mut p, top, key)?.map(|bottom| (p, bottom.max(after) + pad)))
    };
    let (page, height) = match render(false)? {
        Some(done) => done,
        None => render(true)?.ok_or_else(|| FigureError::data("The labels don't fit."))?,
    };

    let values: Vec<(String, String)> = shown.iter().map(|s| (s.0.plain(), s.1.plain())).collect();
    let mut description: Vec<String> = values.iter().map(|(n, v)| format!("{n} = {v}")).collect();
    if let Some((xs, _)) = &content.data {
        let n = xs.values.len();
        description.push(format!(
            "{n} data point{} of {} against {}",
            if n == 1 { "" } else { "s" },
            content.y.symbol.plain(),
            content.x.symbol.plain()
        ));
    }
    if content.curve.is_some() {
        description.push(format!("a curve of {} against {}", content.y.symbol.plain(), content.x.symbol.plain()));
    }
    for m in content.curve.iter().flat_map(|c| &c.marks) {
        description.push(m.lines.iter().map(Rich::plain).collect::<Vec<_>>().join(" "));
    }
    description.extend(warning.iter().map(Rich::plain));
    let title =
        if title.is_empty() { format!("{} against {}", content.y.symbol.plain(), content.x.symbol.plain()) } else { title };
    Ok(Drawn { page, height, title, description: description.join("; "), values })
}

/// The title and the results. Returns the height where they end.
fn header(
    p: &mut Page,
    title: &str,
    shown: &[(Rich, Rich, &str)],
    warning: Option<&Rich>,
    x: f64,
    width: f64,
    narrow: bool,
) -> Result<f64> {
    let mut y = x;
    if !title.is_empty() {
        let size = if narrow { 23.0 } else { 27.0 };
        let words = title.split(' ').map(|w| Rich::styled(Style::Bold, w)).collect();
        let lines = wrap(words, size, width);
        let size = fitting(&lines, size, width)?;
        for l in &lines {
            y += size * 1.1;
            p.text(l, x, y - size * 0.25, size, INK, Anchor::Start);
        }
    }
    let size = if narrow { 19.0 } else { 21.0 };
    if !shown.is_empty() {
        y += size * 0.5;
        for (symbol, value, color) in shown {
            let whole = symbol.clone().and(" = ").then(value.clone());
            let lines = if whole.width(size) <= width { vec![whole] } else { vec![symbol.clone().and(" ="), value.clone()] };
            let fitted = fitting(&lines, size, width)?;
            for l in &lines {
                p.text(l, x, y + size * 0.85, fitted, color, Anchor::Start);
                y += size * 1.45;
            }
        }
    }
    if let Some(w) = warning {
        y += size * 0.2;
        let small = size * 0.85;
        p.text(w, x, y + small, fitting(std::slice::from_ref(w), small, width)?, RED, Anchor::Start);
        y += size * 1.3;
    }
    Ok(y)
}
