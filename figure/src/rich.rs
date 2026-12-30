//! Scientific type: symbols in italics, subscripts, exponents, units and short expressions.

use crate::font::{self, Style};
use crate::num::Number;

#[derive(Debug, Clone, PartialEq)]
struct Run {
    style: Style,
    text: String,
    size: f64,
    rise: f64,
}

/// One line of type.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rich(Vec<Run>);

const GREEK: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
];

fn greek(name: &str) -> Option<&'static str> {
    GREEK.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

impl Rich {
    pub fn text(t: impl Into<String>) -> Self {
        Self::styled(Style::Text, t)
    }

    pub fn styled(style: Style, t: impl Into<String>) -> Self {
        Rich(vec![Run { style, text: t.into(), size: 1.0, rise: 0.0 }])
    }

    fn sup(t: &str) -> Self {
        Rich(vec![Run { style: Style::Text, text: t.replace('-', "\u{2212}"), size: 0.66, rise: 0.36 }])
    }

    pub fn then(mut self, other: Rich) -> Self {
        self.0.extend(other.0);
        self
    }

    pub fn and(self, t: &str) -> Self {
        self.then(Rich::text(t))
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|r| r.text.is_empty())
    }

    pub fn width(&self, size: f64) -> f64 {
        self.0.iter().map(|r| font::width(r.style, &r.text, r.size * size)).sum()
    }

    pub fn draw(&self, mut x: f64, y: f64, size: f64) -> String {
        let mut out = String::new();
        for r in &self.0 {
            x += font::draw(&mut out, r.style, &r.text, x, y - r.rise * size, r.size * size);
        }
        out
    }

    /// For screen readers: exponents as `^2`, subscripts as `_out`.
    pub fn plain(&self) -> String {
        let mut out = String::new();
        for r in &self.0 {
            if r.rise > 0.0 {
                out.push('^');
            } else if r.rise < 0.0 {
                out.push('_');
            }
            out.push_str(&r.text);
        }
        out
    }

    /// The first character that no embedded font has.
    pub fn missing(&self) -> Option<char> {
        self.0.iter().find_map(|r| r.text.chars().find(|c| !font::has(r.style, *c)))
    }

    /// `V_out` -> V with subscript out; `theta` -> θ; `T0` -> T with subscript 0; `rate` stays upright.
    pub fn symbol(name: &str) -> Self {
        let (head, sub) = match name.split_once('_') {
            Some((h, s)) if !h.is_empty() && !s.is_empty() => (h, s.replace('_', ",")),
            _ => {
                let letters = name.trim_end_matches(|c: char| c.is_ascii_digit());
                (letters, name[letters.len()..].to_string())
            }
        };
        let shown = greek(head).unwrap_or(head);
        let style = if shown.chars().count() == 1 { Style::Italic } else { Style::Text };
        let mut out = Rich::styled(style, shown);
        if !sub.is_empty() {
            let text = greek(&sub).unwrap_or(&sub).to_string();
            let quantity =
                text.chars().count() == 1 && text.chars().all(|c| c.is_alphabetic() && (c.is_uppercase() || !c.is_ascii()));
            let style = if quantity { Style::Italic } else { Style::Text };
            out.0.push(Run { style, text, size: 0.68, rise: -0.2 });
        }
        out
    }

    /// `m/s^2` -> m/s², `1/min` -> min⁻¹, `kohm` -> kΩ, `degC` -> °C.
    pub fn unit(unit: &str) -> Self {
        let mut out = Rich::default();
        let mut unit: String = unit.replace("**", "^").chars().filter(|c| !c.is_whitespace()).collect();
        if matches!(unit.as_str(), "1" | "dimensionless") {
            return out;
        }
        // "7 1/min" would read as another number.
        if let Some(below) = unit.strip_prefix("1/").filter(|b| b.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '^')))
        {
            let (name, power) = below.split_once('^').unwrap_or((below, "1"));
            unit = format!("{name}^-{power}");
        }
        let chars: Vec<char> = unit.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let start = i;
            let c = chars[i];
            i += 1;
            if c == '^' {
                while i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                    i += 1;
                }
                out = out.then(Rich::sup(&chars[start + 1..i].iter().collect::<String>()));
            } else if c.is_alphabetic() || c == '°' {
                while i < chars.len() && (chars[i].is_alphabetic() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                out = out.and(&match word.as_str() {
                    "deg" => "°".into(),
                    "degC" | "delta_degC" => "°C".into(),
                    "delta_K" => "K".into(),
                    w if w.ends_with("ohm") => format!("{}Ω", &w[..w.len() - 3]),
                    w if w.len() > 1 && w.starts_with('u') && w != "u" => format!("µ{}", &w[1..]),
                    w => w.to_string(),
                });
            } else {
                out = out.and(&if c == '*' { '·' } else { c }.to_string());
            }
        }
        out
    }

    pub fn number(n: &Number) -> Self {
        let out = Rich::text(n.mantissa.clone());
        match n.power {
            Some(p) => out.and("\u{2009}×\u{2009}10").then(Rich::sup(&p.to_string())),
            None => out,
        }
    }

    pub fn power(p: i32) -> Self {
        Rich::text("10").then(Rich::sup(&p.to_string()))
    }

    /// A short expression of the engine's language: `T**2` -> T², `log(k)` -> ln(k), `q*V` -> q·V.
    pub fn expression(code: &str, name: &dyn Fn(&str) -> Rich) -> Self {
        let toks = tokens(code);
        let mut out = Rich::default();
        let mut i = 0;
        while i < toks.len() {
            let t = toks[i].as_str();
            let binary = i > 0 && !matches!(toks[i - 1].as_str(), "(" | "," | "+" | "-" | "*" | "/" | "**");
            i += 1;
            match t {
                "**" => {
                    let start = i;
                    if toks.get(i).is_some_and(|t| t == "-") {
                        i += 1;
                    }
                    if toks.get(i).is_some_and(|t| t == "(") {
                        let mut depth = 0;
                        while i < toks.len() {
                            depth += i32::from(toks[i] == "(") - i32::from(toks[i] == ")");
                            i += 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    } else {
                        i += 1;
                    }
                    let power = toks[start.min(toks.len())..i.min(toks.len())].concat();
                    let inner = power.strip_prefix('(').and_then(|p| p.strip_suffix(')')).unwrap_or(&power);
                    out = out.then(Rich::sup(&Rich::expression(inner, name).plain()));
                }
                "*" => out = out.and("·"),
                "+" | "-" => {
                    let sign = if t == "-" { "\u{2212}" } else { "+" };
                    out = out.and(&if binary { format!(" {sign} ") } else { sign.into() });
                }
                "," => out = out.and(", "),
                "log" => out = out.and("ln"),
                "log10" => {
                    out = out.and("log");
                    out.0.push(Run { style: Style::Text, text: "10".into(), size: 0.68, rise: -0.2 });
                }
                "sqrt" => out = out.and("√"),
                _ if t.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                    let call = toks.get(i).is_some_and(|t| t == "(");
                    out = out.then(if call { Rich::text(t) } else { name(t) });
                }
                _ => out = out.and(t),
            }
        }
        out
    }
}

/// Splits an expression into names, numbers and operators.
pub fn tokens(code: &str) -> Vec<String> {
    let chars: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        if c.is_whitespace() {
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i).is_some_and(|d| d.is_ascii_digit())) {
            while i < chars.len() {
                let exponent_sign = matches!(chars[i], '+' | '-') && matches!(chars[i - 1], 'e' | 'E') && chars[start] != '0';
                if chars[i].is_ascii_alphanumeric() || chars[i] == '.' || exponent_sign {
                    i += 1;
                } else {
                    break;
                }
            }
        } else if c == '*' && chars.get(i) == Some(&'*') {
            i += 1;
        }
        out.push(chars[start..i].iter().collect());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(code: &str) -> String {
        Rich::expression(code, &Rich::symbol).plain()
    }

    #[test]
    fn expressions() {
        assert_eq!(set("T**2"), "T^2");
        assert_eq!(set("V_out/V_in"), "V_out/V_in");
        assert_eq!(set("log(k/k0)"), "ln(k/k_0)");
        assert_eq!(set("q*V-1"), "q·V \u{2212} 1");
        assert_eq!(set("r**(-2)"), "r^\u{2212}2");
        assert_eq!(set("-x"), "\u{2212}x");
    }

    #[test]
    fn units() {
        for (given, shown) in [
            ("m/s^2", "m/s^2"),
            ("kohm", "kΩ"),
            ("uF", "µF"),
            ("degC", "°C"),
            ("J/(mol*K)", "J/(mol·K)"),
            ("1/min^2", "min^\u{2212}2"),
            ("1/K", "K^\u{2212}1"),
            ("1/(m*s)", "1/(m·s)"),
        ] {
            assert_eq!(Rich::unit(given).plain(), shown);
        }
    }
}
