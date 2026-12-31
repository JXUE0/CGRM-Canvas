//! Numbers as text and as coordinates, the same on every platform.
//!
//! `sin` or `exp` may differ in the last bit between Windows and Linux. Everything that reaches the SVG is
//! rounded twice, first to far more digits than are shown, so that such a bit can't flip a tie.

/// `10^e`, correctly rounded: `powi` may differ between platforms.
pub fn pow10(e: i32) -> f64 {
    format!("1e{e}").parse().unwrap_or(f64::NAN)
}

/// Exponent of the first digit of `v`: 3 for 4070, -2 for 0.031.
pub fn exponent(v: f64) -> i32 {
    let text = format!("{:.12e}", v.abs());
    text.split_once('e').and_then(|(_, e)| e.parse().ok()).unwrap_or(0)
}

/// A coordinate with at most two decimals.
pub fn coord(v: f64) -> String {
    let v = (v * 1e6).round() / 1e4;
    let text = format!("{:.2}", v.round() / 100.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if matches!(text, "-0" | "") {
        "0".into()
    } else {
        text.into()
    }
}

/// `v` with a fixed number of decimals and a real minus sign.
pub fn fixed(v: f64, decimals: usize) -> String {
    let v: f64 = format!("{v:.13e}").parse().unwrap_or(v);
    let text = format!("{v:.decimals$}");
    let zero = text.chars().all(|c| matches!(c, '-' | '0' | '.'));
    if zero {
        text.trim_start_matches('-').into()
    } else {
        text.replace('-', "\u{2212}")
    }
}

/// A number ready to be set: `mantissa` or `mantissa × 10^power`.
#[derive(Debug, Clone, PartialEq)]
pub struct Number {
    pub mantissa: String,
    pub power: Option<i32>,
}

/// Powers of ten are written out below 100 000 and above 0.001.
fn plain_range(e: i32) -> bool {
    (-3..5).contains(&e)
}

/// Decimals that show an uncertainty with one digit, or two when it starts with 1.
fn decimals_for(err: f64) -> i32 {
    let mut e = exponent(err);
    let mut lead = err / pow10(e);
    if lead >= 9.5 {
        lead = 1.0;
        e += 1;
    }
    if lead < 1.95 {
        1 - e
    } else {
        -e
    }
}

/// A calculated value: `2.455 ± 0.003` with an uncertainty, three significant digits without one.
pub fn quantity(v: f64, err: Option<f64>) -> Number {
    // Below this, the uncertainty of a fit is only the rounding of its arithmetic.
    match err.filter(|e| *e > v.abs() * 1e-11 && *e > 0.0) {
        Some(err) => {
            let top = exponent(v.abs().max(err));
            let power = (!plain_range(top)).then_some(top);
            let unit = pow10(power.unwrap_or(0));
            let decimals = decimals_for(err / unit).max(0) as usize;
            let body = format!("{} ± {}", fixed(v / unit, decimals), fixed(err / unit, decimals));
            Number { mantissa: if power.is_some() { format!("({body})") } else { body }, power }
        }
        None if v == 0.0 => Number { mantissa: "0".into(), power: None },
        None => {
            let rounded: f64 = format!("{v:.2e}").parse().unwrap_or(v);
            let e = exponent(rounded);
            let power = (!plain_range(e)).then_some(e);
            let decimals = (2 - e + power.unwrap_or(0)).max(0) as usize;
            Number { mantissa: fixed(rounded / pow10(power.unwrap_or(0)), decimals), power }
        }
    }
}

/// A value exactly as it was given: `0.5`, `4.7`, `6.02 × 10^23`.
pub fn as_given(v: f64) -> Number {
    if v != 0.0 && !plain_range(exponent(v)) {
        let text = format!("{v:e}");
        let (m, e) = text.split_once('e').unwrap_or((&text, "0"));
        return Number { mantissa: m.replace('-', "\u{2212}"), power: e.parse().ok() };
    }
    Number { mantissa: format!("{v}").replace('-', "\u{2212}"), power: None }
}

/// Round positions on an axis, with the text of each one.
#[derive(Debug, Clone)]
pub struct Ticks {
    pub at: Vec<f64>,
    pub text: Vec<String>,
    /// The numbers are shown divided by `10^power`.
    pub power: i32,
}

pub fn ticks(lo: f64, hi: f64, wanted: usize) -> Ticks {
    let raw = (hi - lo) / wanted as f64;
    let e = exponent(raw);
    let lead = raw / pow10(e);
    // The step is `quarters / 4 * 10^step_e`, so that its multiples are exact.
    let (quarters, step_e) =
        [(4, e), (8, e), (10, e), (20, e)].into_iter().find(|(q, _)| *q as f64 / 4.0 >= lead * 0.999).unwrap_or((4, e + 1));
    let step = quarters as f64 / 4.0 * pow10(step_e);
    let largest = exponent(lo.abs().max(hi.abs()));
    let power = if (-2..5).contains(&largest) { 0 } else { 3 * largest.div_euclid(3) };
    let decimals = (power - step_e + i32::from(quarters == 10)).max(0) as usize;
    let mut out = Ticks { at: Vec::new(), text: Vec::new(), power };
    let first = (lo / step - 1e-9).ceil() as i64;
    for i in first.. {
        let v = (i * quarters) as f64 / 4.0 * pow10(step_e);
        if v > hi + step * 1e-9 || out.at.len() > 40 {
            break;
        }
        out.at.push(v);
        out.text.push(if i == 0 { "0".into() } else { fixed((i * quarters) as f64 / 4.0 * pow10(step_e - power), decimals) });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(v: f64, err: f64) -> String {
        let n = quantity(v, (err > 0.0).then_some(err));
        n.mantissa + &n.power.map(|p| format!("e{p}")).unwrap_or_default()
    }

    #[test]
    fn uncertainty_sets_the_digits() {
        assert_eq!(shown(2.4552984, 0.0033866), "2.455 ± 0.003");
        assert_eq!(shown(9.7074, 0.14131), "9.71 ± 0.14");
        assert_eq!(shown(1.45, 0.004), "1.450 ± 0.004");
        assert_eq!(shown(12.0, 0.096), "12.00 ± 0.10");
        assert_eq!(shown(-0.2117, 0.0393), "\u{2212}0.21 ± 0.04");
        assert_eq!(shown(123456.0, 2300.0), "(1.23 ± 0.02)e5");
        assert_eq!(shown(0.02, 3.0), "0 ± 3");
        assert_eq!(shown(1.2e-9, 1.4e-11), "(1.200 ± 0.014)e-9");
        assert_eq!(shown(299792458.0, 1.0), "(2.997924580 ± 0.000000010)e8");
        assert_eq!(shown(1.2345678, 2e-7), "1.2345678 ± 0.0000002");
        assert_eq!(shown(2.0, 3e-15), "2.00");
    }

    #[test]
    fn three_digits_without_uncertainty() {
        assert_eq!(shown(0.47, 0.0), "0.470");
        assert_eq!(shown(0.99999, 0.0), "1.00");
        assert_eq!(shown(4.903325, 0.0), "4.90");
        assert_eq!(shown(299792458.0, 0.0), "3.00e8");
        assert_eq!(shown(-1.6e-19, 0.0), "\u{2212}1.60e-19");
        assert_eq!(shown(45678.0, 0.0), "45700");
    }

    #[test]
    fn a_tie_does_not_depend_on_the_last_bit() {
        for v in [0.125f64, 12.345, 1.005, -3.675] {
            let next = f64::from_bits(v.to_bits() + 1);
            let before = f64::from_bits(v.to_bits() - 1);
            assert_eq!(coord(v), coord(next));
            assert_eq!(coord(v), coord(before));
            assert_eq!(fixed(v, 2), fixed(next, 2));
            assert_eq!(fixed(v, 2), fixed(before, 2));
        }
    }

    #[test]
    fn ticks_are_round_and_inside() {
        let t = ticks(0.0, 1.1, 5);
        assert_eq!(t.text, ["0", "0.25", "0.50", "0.75", "1.00"]);
        let t = ticks(-3.2e-9, 4.1e-9, 5);
        assert_eq!((t.power, t.text.join(" ")), (-9, "\u{2212}2 0 2 4".into()));
        let t = ticks(1.0e6, 1.4e6, 5);
        assert_eq!((t.power, t.text[1].as_str()), (6, "1.1"));
        let t = ticks(1000.001, 1000.003, 4);
        assert_eq!(t.text[1], "1000.0015");
        // Any range: every number says where it is, inside, evenly spaced and at least two of them.
        for i in 0..4000 {
            let r = |k: f64| (f64::from(i) * k).fract();
            let size = pow10((r(0.618_034) * 24.0) as i32 - 12);
            let lo = (r(0.414_214) * 2.0 - 1.0) * size;
            let hi = lo + (r(0.732_051) + 0.01) * size;
            let t = ticks(lo, hi, 5);
            assert!(t.at.len() >= 2, "{lo} {hi}: {t:?}");
            for (v, text) in t.at.iter().zip(&t.text) {
                let said: f64 = text.replace('\u{2212}', "-").parse().unwrap();
                assert!((said * pow10(t.power) - v).abs() < (hi - lo) * 1e-6, "{lo} {hi}: {text} at {v}");
                assert!(*v >= lo - (hi - lo) * 1e-6 && *v <= hi + (hi - lo) * 1e-6);
            }
        }
    }
}
