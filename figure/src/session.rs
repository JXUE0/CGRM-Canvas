//! One conversation with the engine. Every number on a figure comes through here.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::error::{FigureError, Result};
use crate::lang::{call, in_unit, is_name, split};
use crate::num::{as_given, quantity, Number};
use crate::rich::{tokens, Rich};

/// Anything that runs CGRM commands: the engine of this crate, Lab's session, the website's Wasm.
pub trait Engine {
    /// Runs one command (`assert`, `eval`...) and returns the engine's reply.
    fn run(&mut self, command: &Value) -> Value;
}

impl<F: FnMut(&Value) -> Value> Engine for F {
    fn run(&mut self, command: &Value) -> Value {
        self(command)
    }
}

/// Names that the figure adds to the session.
const X: &str = "cgrmfig_x";
const UNIT: &str = "cgrmfig_u";
const FIT: &str = "cgrmfig_f";
const PLAIN: &str = "cgrmfig_v";

/// Magnitudes outside this range lose digits in the arithmetic of a plot.
const SMALLEST: f64 = 1e-250;
const LARGEST: f64 = 1e250;

/// How values are shown: `si = offset + factor * shown`.
#[derive(Debug, Clone)]
pub struct Scale {
    offset: f64,
    factor: f64,
    /// As the figure writes it.
    pub unit: String,
    /// As the engine writes it.
    pub si: String,
}

impl Scale {
    pub fn shown(&self, si: f64) -> f64 {
        (si - self.offset) / self.factor
    }
    pub fn si(&self, shown: f64) -> f64 {
        self.offset + self.factor * shown
    }
    pub fn difference(&self, si: f64) -> f64 {
        si / self.factor.abs()
    }
}

/// A list of values, already in the unit of its scale.
#[derive(Debug, Clone)]
pub struct Series {
    pub values: Vec<f64>,
    pub errs: Vec<f64>,
    pub scale: Scale,
}

struct Fit {
    function: String,
    args: Vec<String>,
}

pub struct Session<'a> {
    engine: &'a mut dyn Engine,
    given: HashMap<String, Value>,
    fits: HashMap<String, Fit>,
    /// The names that each calculated name was made from, also through other names.
    made_from: HashMap<String, HashSet<String>>,
    /// Calculated names whose data were given again afterwards, with the name that changed.
    stale: HashMap<String, String>,
    /// For each name used in a curve, the name of its copy without uncertainty, if it has one.
    plain: HashMap<String, Option<String>>,
    /// What the engine said that its results assume.
    pub notes: Vec<String>,
}

fn replace(code: &str, name: &dyn Fn(&str) -> Option<String>) -> String {
    tokens(code).iter().map(|t| name(t).unwrap_or_else(|| t.clone())).collect::<Vec<_>>().join(" ")
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn check(values: &[f64], what: &str) -> Result<()> {
    match values.iter().find(|v| !v.is_finite() || (**v != 0.0 && !(SMALLEST..LARGEST).contains(&v.abs()))) {
        Some(v) if v.is_finite() => Err(FigureError::data(format!("{what} holds {v:e}, too far from 1 to be drawn."))
            .hint("Use a unit closer to the values.")),
        Some(_) => Err(FigureError::data(format!("{what} holds a value that is not a finite number."))),
        None => Ok(()),
    }
}

impl<'a> Session<'a> {
    pub fn new(engine: &'a mut dyn Engine, commands: &[Value]) -> Result<Self> {
        let mut s = Session {
            engine,
            given: HashMap::new(),
            fits: HashMap::new(),
            made_from: HashMap::new(),
            stale: HashMap::new(),
            plain: HashMap::new(),
            notes: Vec::new(),
        };
        for c in commands {
            if c.to_string().contains("cgrmfig_") {
                return Err(FigureError::syntax("Names that start with cgrmfig_ are reserved."));
            }
            let reply = s.ask(c)?;
            for n in reply["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !s.notes.iter().any(|m| m == n) {
                    s.notes.push(n.to_string());
                }
            }
            if c["op"] == "assert" {
                if let Some(name) = c["s"].as_str() {
                    if s.given.get(name) != Some(c) {
                        for (made, _) in s.made_from.iter().filter(|m| m.1.contains(name)) {
                            s.stale.insert(made.clone(), name.to_string());
                        }
                    }
                    s.made_from.remove(name);
                    s.stale.remove(name);
                    s.given.insert(name.to_string(), c.clone());
                }
            }
            s.remember_fits(c);
        }
        Ok(s)
    }

    fn remember_fits(&mut self, c: &Value) {
        let Some(code) = c["code"].as_str() else { return };
        let bind = c["bind"].as_str().map(|b| format!("{b} = {code}"));
        for text in split(bind.as_deref().unwrap_or(code), &[';', '\n']) {
            let Some((name, value)) = text.split_once('=') else { continue };
            let name = name.trim().to_string();
            if !is_name(&name) || value.starts_with('=') {
                continue;
            }
            let mut from = HashSet::new();
            let mut old = None;
            for t in tokens(value).iter().filter(|t| is_name(t)) {
                let source = self.source(t);
                old = old.or_else(|| self.stale.get(&source).cloned());
                from.extend(self.made_from.get(&source).into_iter().flatten().cloned());
                from.insert(source);
            }
            match old {
                Some(changed) => self.stale.insert(name.clone(), changed),
                None => self.stale.remove(&name),
            };
            self.made_from.insert(name.clone(), from);
            // A name that is assigned again stops being what it was.
            self.fits.remove(&name);
            self.given.remove(&name);
            if let Some((function @ ("fit_line" | "fit_poly" | "fit_curve"), args)) = call(value.trim()) {
                self.fits.insert(name, Fit { function: function.into(), args });
            }
        }
    }

    /// The name that holds this one: `f` for the `f_slope` of a fit.
    fn source(&self, name: &str) -> String {
        match name.split_once('_') {
            Some((fit, _)) if !self.made_from.contains_key(name) && self.fits.contains_key(fit) => fit.into(),
            _ => name.into(),
        }
    }

    /// Refuses a result that was calculated from data that were given again later.
    pub fn check_fresh(&self, code: &str) -> Result<()> {
        for t in tokens(code) {
            if let Some(changed) = self.stale.get(&self.source(&t)) {
                return Err(FigureError::data(format!("The data changed after {t} was calculated.")).hint(format!(
                    "Calculate {t} again after the last assert of {changed}, or give the new data another name."
                )));
            }
        }
        Ok(())
    }

    fn ask(&mut self, command: &Value) -> Result<Value> {
        let reply = self.engine.run(command);
        if reply["ok"] == true {
            Ok(reply)
        } else {
            Err(FigureError::from_engine(&reply))
        }
    }

    fn eval(&mut self, code: &str) -> Result<Value> {
        self.ask(&json!({ "op": "eval", "code": code }))
    }

    fn assert(&mut self, name: &str, value: Value, unit: &str) -> Result<()> {
        // Below zero, kelvins can only be a difference.
        let below = |v: &Value| v.as_f64().is_some_and(|v| v < 0.0);
        let difference = unit == "K" && (below(&value) || value.as_array().is_some_and(|l| l.iter().any(below)));
        let mut c = json!({ "op": "assert", "s": name, "r": "x", "o": value });
        if !matches!(unit, "" | "1") {
            c["unit"] = json!(if difference { "delta_K" } else { unit });
        }
        self.ask(&c).map(drop)
    }

    /// The name of a copy of `name` without its uncertainty, or None if it has none.
    ///
    /// A curve is drawn from its values alone. With the uncertainty of its names, the engine would also work out that
    /// of every point, which is slow, and would refuse the curve where a point has none that is useful.
    fn plain(&mut self, name: &str) -> Result<Option<String>> {
        if let Some(known) = self.plain.get(name) {
            return Ok(known.clone());
        }
        // Functions and names that don't exist have no value: the engine explains those in the whole expression.
        let reply = self.eval(name).unwrap_or(Value::Null);
        let copy = if reply["err_rss"].is_null() {
            None
        } else {
            let copy = format!("{PLAIN}{}x", self.plain.len());
            self.assert(&copy, reply["value"].clone(), reply["unit"].as_str().unwrap_or("1"))?;
            Some(copy)
        };
        self.plain.insert(name.into(), copy.clone());
        Ok(copy)
    }

    /// The unit to show an expression in: the one asked for, the one a name was given in, or the engine's.
    fn scale(&mut self, expr: &str, wanted: Option<&str>, si: &str) -> Result<Scale> {
        let declared = || self.given.get(expr).and_then(|g| g["unit"].as_str()).map(str::to_string);
        let unit = wanted.map(str::to_string).or_else(declared);
        let Some(unit) = unit.filter(|u| !matches!(u.as_str(), "" | "1" | "dimensionless")) else {
            if wanted.is_some() && si != "1" {
                return Err(FigureError::data(format!("{expr} is in {si}, not a plain number.")));
            }
            let unit = if si == "1" { String::new() } else { si.to_string() };
            return Ok(Scale { offset: 0.0, factor: 1.0, unit, si: si.to_string() });
        };
        self.ask(&json!({ "op": "assert", "s": UNIT, "r": "x", "o": [0.0, 1.0], "unit": unit }))?;
        let reply = self.eval(UNIT)?;
        let own = reply["unit"].as_str().unwrap_or("1");
        if own != si {
            return Err(FigureError::data(format!("{expr} is in {si}, which can't be shown in {unit}.")));
        }
        let (zero, one) = (number(&reply["value"][0]), number(&reply["value"][1]));
        Ok(Scale { offset: zero, factor: one - zero, unit, si: si.to_string() })
    }

    /// The scale of a calculated expression, such as `Q/C in mV`.
    pub fn shown_scale(&mut self, arg: &str, si: &str) -> Result<Scale> {
        let (expr, wanted) = in_unit(arg);
        self.scale(expr, wanted, si)
    }

    /// A list of data, such as `L` or `T**2 in ms^2`.
    pub fn list(&mut self, arg: &str) -> Result<Series> {
        let (expr, wanted) = in_unit(arg);
        let reply = self.eval(expr)?;
        let Some(values) = reply["value"].as_array().filter(|_| reply["kind"] == "list") else {
            return Err(FigureError::data(format!("{expr} is not a list of data.")).hint("Give a list in the 'o' of assert."));
        };
        let values: Vec<f64> = values.iter().map(number).collect();
        let errs: Vec<f64> = match &reply["err_rss"] {
            Value::Array(e) => e.iter().map(number).collect(),
            Value::Null => vec![0.0; values.len()],
            e => vec![number(e); values.len()],
        };
        check(&values, expr)?;
        check(&errs, &format!("The err of {expr}"))?;
        let scale = self.scale(expr, wanted, reply["unit"].as_str().unwrap_or("1"))?;
        let shown: Vec<f64> = values.iter().map(|v| scale.shown(*v)).collect();
        check(&shown, expr)?;
        Ok(Series { values: shown, errs: errs.iter().map(|e| scale.difference(*e)).collect(), scale })
    }

    /// One number: its value in the unit of its scale, and its uncertainty.
    pub fn value(&mut self, arg: &str) -> Result<(f64, Option<f64>, Scale)> {
        let (expr, wanted) = in_unit(arg);
        let reply = self.eval(expr)?;
        let Some(v) = reply["value"].as_f64().filter(|_| matches!(reply["kind"].as_str(), Some("scalar" | "dual"))) else {
            let hint = match reply["kind"].as_str() {
                Some("list") => format!("It is a list: use plot, or a result such as mean({expr})."),
                _ => "Use a name that holds one number.".into(),
            };
            return Err(FigureError::data(format!("{expr} is not one number.")).hint(hint));
        };
        check(&[v], expr)?;
        let scale = self.scale(expr, wanted, reply["unit"].as_str().unwrap_or("1"))?;
        Ok((scale.shown(v), reply["err_rss"].as_f64().map(|e| scale.difference(e)), scale))
    }

    /// The symbol of a name. Results of a fit drop the name of the fit: `f_slope` -> slope.
    pub fn symbol(&self, name: &str) -> Rich {
        let param = name.split_once('_').filter(|(f, p)| self.fits.contains_key(*f) && !p.is_empty()).map(|p| p.1);
        match param {
            Some(p @ ("slope" | "intercept" | "df")) => Rich::text(p),
            Some("residual_stdev") => Rich::text("scatter"),
            Some("chi2_red") => Rich::text("χ²/ν"),
            Some("r2") => Rich::symbol("R").then(Rich::text("²")),
            Some(p) => Rich::symbol(p),
            None => Rich::symbol(name),
        }
    }

    pub fn expression(&self, code: &str) -> Rich {
        Rich::expression(code, &|n| self.symbol(n))
    }

    /// `g = 9.71 ± 0.14 m/s²`, and whether CGRM calculated it or it was given.
    pub fn statement(&mut self, arg: &str) -> Result<(Rich, Rich, bool)> {
        let (name, wanted) = in_unit(arg);
        if !is_name(name) {
            return Err(FigureError::syntax(format!("show takes names, got '{name}'."))
                .hint(format!("Assign it first: q = {name}; then show(q).")));
        }
        let (v, err, scale) = self.value(arg)?;
        let given = self.given.get(name).filter(|_| wanted.is_none()).map(|g| number(&g["o"]));
        let text: Number = match (given, err) {
            (Some(v), None) => as_given(v),
            _ => quantity(v, err),
        };
        let unit = Rich::unit(&scale.unit);
        let gap = if unit.is_empty() || matches!(scale.unit.as_str(), "deg") { "" } else { " " };
        Ok((self.symbol(name), Rich::number(&text).and(gap).then(unit), !self.given.contains_key(name)))
    }

    /// `T ± 0.01 s`, when every value of a list was given with the same uncertainty.
    pub fn given_error(&self, expr: &str) -> Option<Rich> {
        let mut names: Vec<String> =
            tokens(expr).into_iter().filter(|t| self.given.get(t).is_some_and(|g| g["o"].is_array())).collect();
        names.dedup();
        let [name] = names.as_slice() else { return None };
        let g = &self.given[name];
        let err = g["err"].as_f64().filter(|e| *e > 0.0)?;
        let unit = Rich::unit(g["unit"].as_str().unwrap_or(""));
        let gap = if unit.is_empty() { "" } else { " " };
        Some(self.symbol(name).and(" ± ").then(Rich::number(&as_given(err))).and(gap).then(unit))
    }

    /// Values of `code`, in SI, where `name` takes each value of `xs`, also in SI.
    fn sweep(&mut self, code: &str, name: &str, xs: &[f64], si: &str) -> Result<(Vec<f64>, String)> {
        self.assert(X, json!(xs), si)?;
        let code = replace(code, &|t| (t == name).then(|| X.to_string()));
        let mut copies = HashMap::new();
        for t in tokens(&code).into_iter().filter(|t| is_name(t) && t != X) {
            if let Some(copy) = self.plain(&t)? {
                copies.insert(t, copy);
            }
        }
        let own = |text: &str| copies.iter().fold(text.replace(X, name), |t, (n, copy)| t.replace(copy, n));
        let reply = self.eval(&replace(&code, &|t| copies.get(t).cloned())).map_err(|e| FigureError {
            message: own(&e.message),
            hint: e.hint.as_deref().map(own),
            code: e.code,
        })?;
        let mut values = match &reply["value"] {
            Value::Array(v) => v.iter().map(number).collect(),
            Value::Number(_) => vec![number(&reply["value"]); xs.len()],
            _ => Vec::new(),
        };
        // The far tail of an exponential is zero next to the rest of its curve.
        if values.iter().any(|v: &f64| v.abs() > SMALLEST * 1e20) {
            values.iter_mut().filter(|v| v.abs() < SMALLEST).for_each(|v| *v = 0.0);
        }
        if values.len() != xs.len() {
            return Err(FigureError::data(format!("'{}' doesn't give one value for each {name}.", code.replace(X, name))));
        }
        check(&values, &format!("'{}'", code.replace(X, name)))?;
        Ok((values, reply["unit"].as_str().unwrap_or("1").to_string()))
    }

    /// An expression at values of its variable. `xs` and the result are in the units of the scales.
    pub fn curve(&mut self, code: &str, var: &str, xs: &[f64], x: &Scale) -> Result<(Vec<f64>, String)> {
        let si: Vec<f64> = xs.iter().map(|v| x.si(*v)).collect();
        self.sweep(code, var, &si, &x.si)
    }

    /// Checks that `fit` belongs to these data, and that they haven't changed since.
    /// Returns the text of a warning when the points are further from the fit than their uncertainties allow.
    pub fn check_fit(&mut self, fit: &str, x: &str, y: &str) -> Result<Option<Rich>> {
        let Some(f) = self.fits.get(fit) else {
            return Err(FigureError::data(format!("{fit} is not a fit."))
                .hint("Write f = fit_line(x, y) in an eval, then plot(x, y, f)."));
        };
        let same = |a: &str, b: &str| tokens(a) == tokens(b);
        let (function, args) = (f.function.clone(), f.args.clone());
        let (fit_x, fit_y) = if function == "fit_curve" { (None, &args[0]) } else { (Some(&args[0]), &args[1]) };
        if !same(fit_y, y) || fit_x.is_some_and(|a| !same(a, x)) {
            let of = fit_x.map_or(fit_y.clone(), |a| format!("{a}, {fit_y}"));
            return Err(FigureError::data(format!("{fit} was fitted to {of}, not to {x}, {y}."))
                .hint("Plot the same expressions that were fitted."));
        }
        if function == "fit_curve" && !(is_name(x) && tokens(&args[1]).iter().any(|t| t == x)) {
            return Err(FigureError::data(format!("The model of {fit} doesn't depend on '{x}'."))
                .hint("Plot against the list that the model uses."));
        }
        let now = self.eval(&format!("{FIT} = {function}({})", args.join(", ")))?;
        for (key, value) in now["bound_vars"].as_object().into_iter().flatten() {
            let new = value.get("value").unwrap_or(value).as_f64();
            let old = self.eval(&key.replacen(FIT, fit, 1))?["value"].as_f64();
            if new != old {
                return Err(FigureError::data(format!("The data changed after {fit} was calculated."))
                    .hint(format!("Calculate {fit} again after the last assert.")));
            }
        }
        // Other warnings of the engine, such as that of a wide err, don't say that the fit is poor.
        let poor = |n: &str| n.contains("WARNING, the points are further from the fit");
        let doubted = now["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).any(poor);
        let chi = now["bound_vars"][format!("{FIT}_chi2_red")].as_f64().filter(|_| doubted);
        let symbol = self.symbol(&format!("{fit}_chi2_red"));
        Ok(chi.map(|v| Rich::text("Poor fit: ").then(symbol).and(" = ").then(Rich::number(&quantity(v, None)))))
    }

    /// Is the fit a straight line on these axes?
    pub fn is_straight(&self, fit: &str) -> bool {
        self.fits.get(fit).is_some_and(|f| f.function == "fit_line")
    }

    /// The fitted function at `xs`, with both in the units of the scales.
    pub fn fitted(&mut self, fit: &str, x: &str, xs: &[f64], xscale: &Scale, yscale: &Scale) -> Result<Vec<f64>> {
        // The degree can be a name, and only the engine knows its value.
        let degree = match &self.fits[fit] {
            f if f.function == "fit_poly" => {
                let written = f.args.get(2).cloned().unwrap_or_default();
                let value = self.eval(&written)?["value"].as_f64().filter(|d| d.fract() == 0.0 && (0.0..=50.0).contains(d));
                value.ok_or_else(|| FigureError::data(format!("The degree of {fit} is not a whole number, got {written}.")))?
                    as usize
            }
            _ => 0,
        };
        let f = &self.fits[fit];
        let (code, var) = match f.function.as_str() {
            "fit_line" => (format!("{fit}_slope * {X} + {fit}_intercept"), X.to_string()),
            "fit_poly" => {
                ((0..=degree).map(|k| format!("{fit}_c{k} * {X} ** {k}")).collect::<Vec<_>>().join(" + "), X.to_string())
            }
            _ => {
                let params: Vec<String> =
                    f.args[2..].iter().filter_map(|a| a.split_once('=')).map(|p| p.0.trim().to_string()).collect();
                (replace(&f.args[1], &|t| params.iter().any(|p| p == t).then(|| format!("{fit}_{t}"))), x.to_string())
            }
        };
        let si: Vec<f64> = xs.iter().map(|v| xscale.si(*v)).collect();
        let (ys, _) = self.sweep(&code, &var, &si, &xscale.si)?;
        Ok(ys.iter().map(|v| yscale.shown(*v)).collect())
    }
}
