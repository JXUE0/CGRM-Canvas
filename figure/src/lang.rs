//! The commands of a figure: `title("..."); plot(x, y, f); show(f_slope)`.

use crate::error::{FigureError, Result};

const COMMANDS: &[(&str, usize, usize, &str)] = &[
    ("title", 1, 1, "title(\"words\")"),
    ("label", 2, 2, "label(name, \"words\")"),
    ("plot", 2, 3, "plot(x, y) or plot(x, y, fit)"),
    ("residuals", 1, 1, "residuals(fit)"),
    ("curve", 4, 5, "curve(expression, variable, from, to) or curve(expression, variable, from, to, y_name)"),
    ("mark", 1, 1, "mark(value of the curve's variable)"),
    ("show", 1, 8, "show(name, name)"),
];

/// Drawn in the sample, not in this version.
const PLANNED: &[&str] = &["support", "line", "body", "angle", "vector", "part", "field", "point"];

const MAX_CODE: usize = 4000;
const MAX_WORDS: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub name: &'static str,
    pub args: Vec<String>,
}

/// Splits at `separators` that are outside quotes and brackets.
pub fn split(code: &str, separators: &[char]) -> Vec<String> {
    let (mut out, mut depth, mut quoted) = (vec![String::new()], 0i32, false);
    for c in code.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            _ => {}
        }
        if separators.contains(&c) && !quoted && depth <= 0 {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.iter().map(|s| s.trim().to_string()).collect()
}

/// `name(a, b)` -> the name and its arguments.
pub fn call(text: &str) -> Option<(&str, Vec<String>)> {
    let open = text.find('(')?;
    let name = text[..open].trim();
    let inner = text[open + 1..].trim_end().strip_suffix(')')?;
    let word = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    let mut depth = 0;
    let balanced = inner.chars().all(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth >= 0
    });
    (word && balanced && depth == 0).then(|| (name, split(inner, &[','])))
}

pub fn parse(code: &str) -> Result<Vec<Command>> {
    if code.len() > MAX_CODE {
        return Err(FigureError::syntax(format!("The figure's code is longer than {MAX_CODE} bytes.")));
    }
    let mut out = Vec::new();
    for text in split(code, &[';', '\n']).iter().filter(|s| !s.is_empty()) {
        let known = || COMMANDS.iter().map(|c| c.0).collect::<Vec<_>>().join(", ");
        let short: String = text.chars().take(40).collect();
        let Some((name, args)) = call(text) else {
            return Err(FigureError::syntax(format!("Can't read '{short}'."))
                .hint(format!("Write name(arguments). Commands: {}.", known())));
        };
        let Some((name, min, max, usage)) = COMMANDS.iter().find(|c| c.0 == name) else {
            let later = if PLANNED.contains(&name) { " It is planned, and not in this version." } else { "" };
            return Err(
                FigureError::syntax(format!("Unknown figure command '{name}'.{later}")).hint(format!("Commands: {}.", known()))
            );
        };
        if args.len() < *min || args.len() > *max || args.iter().any(String::is_empty) {
            return Err(FigureError::syntax(format!("{name} has the wrong arguments.")).hint(format!("Use {usage}.")));
        }
        // Only the words of a title or a label go in quotes.
        let formulas = match *name {
            "title" => &args[..0],
            "label" => &args[..1],
            _ => &args[..],
        };
        if let Some(quoted) = formulas.iter().find(|a| a.contains(['"', '\'', '“', '”', '`'])) {
            let plain: Vec<String> = args
                .iter()
                .enumerate()
                .map(|(i, a)| if i < formulas.len() { a.replace(['"', '\'', '“', '”', '`'], "") } else { a.clone() })
                .collect();
            return Err(FigureError::syntax(format!("{name} takes names and formulas without quotes, got {quoted}."))
                .hint(format!("Write {name}({}).", plain.join(", "))));
        }
        out.push(Command { name, args });
    }
    for once in ["title", "plot", "residuals", "curve"] {
        if out.iter().filter(|c| c.name == once).count() > 1 {
            return Err(FigureError::syntax(format!("A figure takes one {once}.")).hint("Make a second figure."));
        }
    }
    Ok(out)
}

/// Text in quotes. A typed number is refused, because nobody calculated it: `CO2` is a name, `9.81` is a claim.
pub fn words(arg: &str) -> Result<String> {
    let inner = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"')).filter(|t| !t.contains('"'));
    let Some(text) = inner else {
        return Err(FigureError::syntax(format!("Text goes in double quotes, got {arg}.")));
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.chars().count() > MAX_WORDS {
        return Err(FigureError::text(format!("Text needs 1 to {MAX_WORDS} characters.")));
    }
    if let Some(c) = text.chars().find(|c| c.is_control()) {
        return Err(FigureError::text(format!("Text can't hold the control character U+{:04X}.", u32::from(c))));
    }
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_numeric() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_numeric() {
            i += 1;
        }
        let part_of_name = start > 0 && chars[start - 1].is_alphabetic() && i - start <= 3;
        let decimal = matches!(chars.get(i), Some('.' | ',')) && chars.get(i + 1).is_some_and(|c| c.is_numeric());
        if !part_of_name || decimal {
            let number: String = chars[start..i].iter().collect();
            return Err(FigureError::text(format!("A figure's text can't hold a typed number, got '{number}' in \"{text}\"."))
                .hint("Calculate it and use show(name)."));
        }
    }
    Ok(text)
}

/// `K in mmol/L` -> the expression and the unit to show it in.
pub fn in_unit(arg: &str) -> (&str, Option<&str>) {
    match arg.rsplit_once(" in ") {
        Some((e, u)) => (e.trim(), Some(u.trim())),
        None => (arg.trim(), None),
    }
}

pub fn is_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commands() {
        let c = parse("title(\"a; b (c), d\"); plot(x, log(y/y0), f)\nshow(f_slope)").unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].args, ["\"a; b (c), d\""]);
        assert_eq!(c[1].args, ["x", "log(y/y0)", "f"]);
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for bad in ["plot(x)", "plot(x, )", "draw(x, y)", "vector(F, B, down)", "plot(x, y", "x = 3", "plot(x, y)); show(a"] {
            assert_eq!(parse(bad).unwrap_err().code, "ERR_FIGURE_SYNTAX", "{bad}");
        }
    }

    #[test]
    fn typed_numbers_are_not_text() {
        for good in ["CO2 uptake", "Strain U238", "T² against L", "H2SO4"] {
            assert!(words(&format!("\"{good}\"")).is_ok(), "{good}");
        }
        for bad in ["Pendulum of 1.5 m", "g=9.81", "x1.5", "Run 3", "½ life", "٣ runs", "T3000", "bell\u{7}"] {
            assert_eq!(words(&format!("\"{bad}\"")).unwrap_err().code, "ERR_FIGURE_TEXT", "{bad}");
        }
    }
}
