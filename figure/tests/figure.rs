//! Whole figures: what is drawn, what is refused, and that the SVG is the same everywhere.

use cgrm_figure::{render, Figure, FigureError};
use serde_json::{json, Value};

const WIDTHS: [f64; 4] = [280.0, 380.0, 640.0, 960.0];

fn example(name: &str) -> Value {
    let path = format!("{}/examples/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn list(name: &str, values: &[f64], unit: &str) -> Value {
    json!({"op": "assert", "s": name, "r": "x", "o": values, "unit": unit})
}

fn with_err(name: &str, values: &[f64], unit: &str, err: Value) -> Value {
    json!({"op": "assert", "s": name, "r": "x", "o": values, "unit": unit, "err": err})
}

fn eval(code: &str) -> Value {
    json!({"op": "eval", "code": code})
}

fn figure(code: &str) -> Value {
    json!({"op": "figure", "code": code})
}

/// The box of every line of type in the SVG: text, left, top, right, bottom.
fn type_boxes(svg: &str) -> Vec<(String, [f64; 4])> {
    svg.split("<path aria-label=\"")
        .skip(1)
        .filter_map(|part| {
            let (label, rest) = part.split_once('"')?;
            let d = rest.split_once("d=\"")?.1.split_once('"')?.0;
            let numbers: Vec<f64> =
                d.split(|c: char| c.is_ascii_alphabetic() || c == ' ').filter_map(|n| n.parse().ok()).collect();
            let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            for p in numbers.chunks(2) {
                b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
            }
            b[0].is_finite().then(|| (label.to_string(), b))
        })
        .collect()
}

/// Nothing that every figure must respect is broken: type inside the page, no type over other type,
/// only shapes that OIM and other editors read, and no value that isn't a number.
fn assert_sound(f: &Figure, what: &str) {
    let boxes = type_boxes(&f.svg);
    for (i, (a, p)) in boxes.iter().enumerate() {
        assert!(
            p[0] >= -0.5 && p[1] >= -0.5 && p[2] <= f.width + 0.5 && p[3] <= f.height + 1.0,
            "{what}: '{a}' leaves the page: {p:?}"
        );
        for (b, q) in &boxes[i + 1..] {
            let over = p[2].min(q[2]) - p[0].max(q[0]) > 0.5 && p[3].min(q[3]) - p[1].max(q[1]) > 0.5;
            assert!(!over, "{what}: '{a}' and '{b}' overlap at width {}", f.width);
        }
    }
    for tag in f.svg.split('<').skip(1).map(|t| t.split([' ', '>', '/']).find(|w| !w.is_empty()).unwrap_or("")) {
        assert!(["svg", "title", "desc", "rect", "path", "circle"].contains(&tag), "{what}: <{tag}>");
    }
    for bad in ["NaN", "inf", "cgrmfig_"] {
        assert!(!f.svg.contains(bad), "{what}: the SVG has {bad}");
    }
}

fn draws(what: &str, payload: Value) -> Figure {
    let mut last = None;
    for w in WIDTHS {
        let f = render(&payload, w).unwrap_or_else(|e| panic!("{what} at {w}: {e}"));
        assert_sound(&f, what);
        last = Some(f);
    }
    last.unwrap()
}

fn refuses(what: &str, payload: Value, code: &str, says: &str) -> FigureError {
    let e = render(&payload, 380.0).map(|f| f.description).expect_err(what);
    assert_eq!(e.code, code, "{what}: {e}");
    assert!(e.to_string().contains(says), "{what}: {e}");
    assert!(!e.to_string().contains("cgrmfig_"), "{what}: {e}");
    e
}

fn value<'a>(f: &'a Figure, name: &str) -> &'a str {
    &f.values.iter().find(|v| v.0 == name).unwrap_or_else(|| panic!("no {name} in {:?}", f.values)).1
}

// --- What is drawn ---

#[test]
fn examples_show_the_known_results() {
    let f = draws("pendulum", example("pendulum"));
    assert_eq!(value(&f, "g"), "9.71 ± 0.14 m/s^2");
    assert_eq!(value(&f, "slope"), "4.07 ± 0.06 s^2/m");
    // A separate least-squares fit in NumPy gives 212.68 ± 6.95 and 0.0641 ± 0.0083.
    let f = draws("enzyme", example("enzyme"));
    assert_eq!(value(&f, "V_max"), "213 ± 7 min^\u{2212}2");
    assert_eq!(value(&f, "K_M"), "0.064 ± 0.008");
    let f = draws("rc", example("rc"));
    assert_eq!(value(&f, "τ"), "0.470 s");
    assert_eq!(value(&f, "R"), "4.7 kΩ");
    assert!(f.description.contains("V_out/V_in = 0.632 at t = τ"), "{}", f.description);
    // NumPy gives 103.07 ± 0.53. The 1921 paper gives 24,700 calories, which is 103.3 kJ.
    let f = draws("arrhenius", example("arrhenius"));
    assert_eq!(value(&f, "E_a"), "103.1 ± 0.5 kJ/mol");
}

#[test]
fn points_are_where_their_values_say() {
    // Two points: the marks are at both ends of the range, so their distance gives the scale back.
    let f = draws("two points", json!([list("a", &[1.0, 3.0], "m"), list("b", &[10.0, 30.0], "s"), figure("plot(a, b)")]));
    let centres: Vec<(f64, f64)> = f
        .svg
        .split("<circle cx=\"")
        .skip(1)
        .map(|c| {
            (
                c.split('"').next().unwrap().parse().unwrap(),
                c.split("cy=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap(),
            )
        })
        .collect();
    assert_eq!(centres.len(), 2);
    let ticks = type_boxes(&f.svg);
    let middle = |t: &str| ticks.iter().find(|b| b.0 == t).map(|b| (b.1[1] + b.1[3]) / 2.0).unwrap();
    assert!((centres[0].1 - middle("10")).abs() < 1.0 && (centres[1].1 - middle("30")).abs() < 1.0);
    assert!(centres[0].0 < centres[1].0);
}

#[test]
fn hard_data() {
    let x: Vec<f64> = (0..512).map(|i| i as f64).collect();
    let noisy: Vec<f64> = x.iter().map(|v| (v * 0.05).sin() * 3.0 + (v * 12.9898).sin()).collect();
    draws("512 points", json!([list("t", &x, "s"), with_err("V", &noisy, "mV", json!(0.4)), figure("plot(t, V)")]));
    draws(
        "512 points and a fit",
        json!([
            list("t", &x, "s"),
            list("V", &noisy, "mV"),
            eval("f = fit_poly(t, V, 5)"),
            figure("plot(t, V, f); residuals(f)")
        ]),
    );
    draws("one point", json!([list("a", &[2.0], "m"), with_err("b", &[5.0], "s", json!(0.5)), figure("plot(a, b)")]));
    draws("one point at zero", json!([list("a", &[0.0], "m"), list("b", &[0.0], "s"), figure("plot(a, b)")]));
    draws("all the same", json!([list("a", &[1.0, 2.0, 3.0], "m"), list("b", &[7.0, 7.0, 7.0], "s"), figure("plot(a, b)")]));
    draws("negative", json!([list("a", &[-3.0, -2.0, -1.0], "m"), list("b", &[-9.0, -4.0, -1.0], "V"), figure("plot(a, b)")]));
    draws(
        "tiny",
        json!([
            list("I", &[1e-12, 2e-12, 4e-12], "A"),
            with_err("q", &[1.1e-19, 2.3e-19, 3.9e-19], "C", json!([1e-20, 2e-20, 2e-20])),
            figure("plot(I, q)")
        ]),
    );
    draws("huge", json!([list("a", &[1.0, 2.0, 4.0], "s"), list("d", &[5.8e10, 1.08e11, 1.5e11], "m"), figure("plot(a, d)")]));
    draws("extreme", json!([list("a", &[1e200, 2e200], "1"), list("d", &[-1e-200, 3e-200], "1"), figure("plot(a, d)")]));
    draws(
        "far from zero",
        json!([
            list("a", &[1.0, 2.0, 3.0], "s"),
            list("f", &[1e4 + 0.001, 1e4 + 0.002, 1e4 + 0.004], "Hz"),
            figure("plot(a, f)")
        ]),
    );
    draws(
        "huge errors",
        json!([
            list("a", &[1.0, 2.0, 3.0], "s"),
            with_err("b", &[1.0, 2.0, 3.0], "V", json!([0.0, 500.0, 0.001])),
            figure("plot(a, b)")
        ]),
    );
    draws(
        "errors on both",
        json!([
            with_err("a", &[1.0, 2.0, 3.0], "s", json!(0.2)),
            with_err("b", &[1.0, 2.0, 3.0], "V", json!(0.3)),
            figure("plot(a, b)")
        ]),
    );
    draws("same x", json!([list("a", &[2.0, 2.0, 2.0], "s"), list("b", &[1.0, 2.0, 3.0], "V"), figure("plot(a, b)")]));
    draws(
        "exact line",
        json!([
            list("a", &[1.0, 2.0, 3.0], "s"),
            list("b", &[2.0, 4.0, 6.0], "V"),
            eval("f = fit_line(a, b)"),
            figure("plot(a, b, f); residuals(f)")
        ]),
    );
    draws(
        "celsius",
        json!([
            list("t", &[0.0, 10.0, 20.0], "min"),
            list("T", &[-5.0, 20.0, 41.0], "degC"),
            eval("f = fit_line(t, T)"),
            figure("plot(t, T, f); show(f_slope in delta_degC/min)")
        ]),
    );
}

#[test]
fn long_text_wraps() {
    let words = "Concentration of dissolved oxygen in the lower part of the reservoir";
    let code =
        format!("title(\"{words} during the first week of summer\"); label(t, \"{words}\"); label(V, \"{words}\"); plot(t, V)");
    draws("long labels", json!([list("t", &[1.0, 2.0], "s"), list("V", &[1.0, 3.0], "V"), figure(&code)]));
    draws(
        "long names",
        json!([list("time_since_the_start", &[1.0, 2.0], "s"), {"op": "assert", "s": "average_oxygen_saturation", "r": "x", "o": 3.25, "unit": "kg/m^3"},
               list("V", &[1.0, 3.0], "V"), figure("plot(time_since_the_start, V); show(average_oxygen_saturation)")]),
    );
}

#[test]
fn curves() {
    let t = json!({"op": "assert", "s": "T0", "r": "x", "o": 2.0, "unit": "ms"});
    let f = draws("two marks", json!([t, figure("curve(cos(2*pi*t/T0), t, 0, 2*T0 in ms); mark(T0/2 in ms); mark(T0)")]));
    assert!(
        f.description.contains("= \u{2212}1.00 at t = T_0/2") && f.description.contains("= 1.00 at t = T_0"),
        "{}",
        f.description
    );
    draws(
        "data and theory",
        json!([list("t", &[0.0, 1.0, 2.0], "s"), list("d", &[0.1, 4.7, 19.9], "m"), {"op": "assert", "s": "tm", "r": "x", "o": 2.0, "unit": "s"}, figure("plot(t, d); curve(g_0*t**2/2, t, 0, tm)")]),
    );
    draws(
        "constant",
        json!([{"op": "assert", "s": "V0", "r": "x", "o": 5.0, "unit": "V"}, figure("curve(V0 + 0*x*V0, x, 0, 1)")]),
    );
}

#[test]
fn a_poor_fit_says_so() {
    let x: Vec<f64> = (1..9).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|v| v * v).collect();
    let f = draws(
        "poor fit",
        json!([
            list("x", &x, "1"),
            with_err("y", &y, "1", json!(0.5)),
            eval("f = fit_line(x, y)"),
            figure("plot(x, y, f); show(f_slope)")
        ]),
    );
    assert!(f.description.contains("Poor fit"), "{}", f.description);
    assert!(f.notes.iter().any(|n| n.contains("WARNING")));
    // A good fit next to a poor one isn't blamed for it.
    let z: Vec<f64> = x.iter().zip([0.3, -0.4, 0.5, -0.2, -0.6, 0.4, 0.7, -0.5]).map(|(v, e)| 2.0 * v + e).collect();
    let f = draws(
        "good fit",
        json!([
            list("x", &x, "1"),
            with_err("y", &y, "1", json!(0.5)),
            with_err("z", &z, "1", json!(0.5)),
            eval("f = fit_line(x, y); h = fit_line(x, z)"),
            figure("plot(x, z, h); show(h_slope)")
        ]),
    );
    assert!(!f.description.contains("Poor fit"), "{}", f.description);
}

#[test]
fn units_are_converted_by_the_engine() {
    let data = [list("t", &[1.0, 2.0, 3.0], "min"), list("V", &[2.0, 4.0, 6.0], "mV"), eval("f = fit_line(t, V)")];
    let with = |code: &str| {
        let mut p = data.to_vec();
        p.push(figure(code));
        render(&Value::Array(p), 380.0).unwrap()
    };
    assert_eq!(value(&with("plot(t, V, f); show(f_slope in mV/min)"), "slope").split(' ').next(), Some("2.00"));
    // The axis keeps the unit of the data, and changes only when it is asked to.
    assert!(type_boxes(&with("plot(t, V, f)").svg).iter().any(|b| b.0 == "t (min)"));
    assert!(type_boxes(&with("plot(t in h, V in uV, f)").svg).iter().any(|b| b.0 == "V (µV)"));
}

// --- What is refused ---

#[test]
fn doubtful_figures_are_refused() {
    let l = || list("L", &[1.0, 2.0, 3.0], "m");
    let t = || list("T", &[2.0, 2.8, 3.5], "s");
    let fit = || eval("f = fit_line(L, T)");
    let data = "ERR_FIGURE_DATA";
    let syntax = "ERR_FIGURE_SYNTAX";
    let text = "ERR_FIGURE_TEXT";

    refuses("unknown name", json!([l(), figure("plot(L, U)")]), "ERR_DOMAIN", "'U' is not defined");
    refuses("another case", json!([l(), t(), figure("plot(l, T)")]), "ERR_DOMAIN", "'l' is not defined");
    refuses("no data", json!([list("L", &[], "m"), figure("plot(L, L)")]), "ERR_SYNTAX", "1 to 512");
    refuses(
        "text as data",
        json!([{"op": "assert", "s": "L", "r": "x", "o": [1.0, "NaN"]}, figure("plot(L, L)")]),
        "ERR_SYNTAX",
        "",
    );
    refuses(
        "null as data",
        json!([{"op": "assert", "s": "L", "r": "x", "o": [1.0, null]}, figure("plot(L, L)")]),
        "ERR_SYNTAX",
        "",
    );
    refuses("division by zero", json!([list("L", &[0.0, 1.0], "m"), t(), figure("plot(1/L, 1/L)")]), "ERR_DOMAIN", "");
    refuses("different lengths", json!([l(), list("T", &[1.0], "s"), figure("plot(L, T)")]), data, "3 values and T has 1");
    refuses("mixed units", json!([l(), t(), figure("plot(L, L+T)")]), "ERR_DIMENSION_MISMATCH", "");
    refuses("wrong unit", json!([l(), t(), figure("plot(L in s, T)")]), data, "can't be shown in s");
    refuses("unknown unit", json!([l(), t(), figure("plot(L in furlong, T)")]), "ERR_DIMENSION_MISMATCH", "furlong");
    refuses(
        "a number is not a list",
        json!([l(), {"op": "assert", "s": "a", "r": "x", "o": 3}, figure("plot(L, a)")]),
        data,
        "not a list",
    );
    refuses("a list is not a number", json!([l(), t(), figure("plot(L, T); show(T)")]), data, "It is a list");
    refuses(
        "a fit is not a number",
        json!([l(), t(), fit(), figure("plot(L, T, f); show(f)")]),
        "ERR_DOMAIN",
        "Use one of: f_slope",
    );
    refuses("typed result", json!([l(), t(), figure("plot(L, T); show(9.81)")]), syntax, "show takes names");
    refuses("typed number in the title", json!([l(), t(), figure("title(\"g is 9.81\"); plot(L, T)")]), text, "typed number");
    refuses("typed number in a label", json!([l(), t(), figure("label(L, \"5 m\"); plot(L, T)")]), text, "typed number");
    refuses("label of nothing", json!([l(), t(), figure("label(U, \"Voltage\"); plot(L, T)")]), syntax, "names nothing");
    refuses("no font", json!([l(), t(), figure("title(\"重力\"); plot(L, T)")]), text, "'重'");
    refuses("word too long", json!([l(), t(), figure(&format!("title(\"{}\"); plot(L, T)", "W".repeat(110)))]), text, "too long");
    refuses("fit of other data", json!([l(), t(), eval("f = fit_line(T, L)"), figure("plot(L, T, f)")]), data, "fitted to T, L");
    refuses("not a fit", json!([l(), t(), eval("f = mean(T)"), figure("plot(L, T, f)")]), data, "not a fit");
    refuses(
        "data changed",
        json!([l(), t(), fit(), list("T", &[2.0, 2.8, 9.0], "s"), figure("plot(L, T, f)")]),
        data,
        "changed after f",
    );
    refuses(
        "residuals without a fit",
        json!([l(), t(), fit(), figure("plot(L, T); residuals(f)")]),
        syntax,
        "needs plot(x, y, f)",
    );
    refuses("nothing to draw", json!([l(), figure("title(\"Empty\")")]), syntax, "nothing to draw");
    refuses(
        "no difference to see",
        json!([l(), list("b", &[1.0, 1.0, 1.0 + 1e-12], "m"), figure("plot(L, b)")]),
        data,
        "differ by less",
    );
    refuses("too large", json!([list("b", &[1e300, -1e300], "1"), figure("plot(b, b)")]), data, "too far from 1");
    refuses("infinite curve", json!([figure("curve(tan(x), x, 0, 3)")]), data, "too fast");
    refuses("backwards", json!([figure("curve(x, x, 1, 0)")]), data, "smaller value");
    refuses("mark outside", json!([figure("curve(x, x, 0, 1); mark(2)")]), data, "outside");
    refuses(
        "curve in other units",
        json!([l(), t(), {"op": "assert", "s": "a", "r": "x", "o": 3, "unit": "m"}, figure("plot(L, T); curve(z, z, 0, a)")]),
        data,
        "The data are in s",
    );
    refuses("planned", json!([l(), figure("vector(W, B, down)")]), syntax, "planned");
    refuses("two figures", json!([figure("curve(x, x, 0, 1)"), figure("curve(x, x, 0, 1)")]), syntax, "got 2");
    let e = render(&json!([list("cgrmfig_x", &[1.0], "m"), figure("plot(cgrmfig_x, cgrmfig_x)")]), 380.0).unwrap_err();
    assert!(e.message.contains("reserved"), "{e}");
}

fn refused_width(w: f64) -> bool {
    render(&example("rc"), w).is_err()
}

#[test]
fn widths_have_limits() {
    assert!(refused_width(100.0) && refused_width(5000.0) && refused_width(f64::NAN));
}

#[test]
fn text_cannot_leave_its_place_in_the_svg() {
    let title = "<script>alert('a')</script> & \u{201c}b\u{201d} ]]> <!--";
    let f = draws("markup", json!([list("a", &[1.0, 2.0], "s"), figure(&format!("title(\"{title}\"); plot(a, a)"))]));
    assert!(!f.svg.contains("<script") && !f.svg.contains("<!--") && !f.svg.contains("alert('"));
    assert!(f.svg.contains("&lt;script&gt;alert(&#39;a&#39;)&lt;/script&gt; &amp; "));
}

// --- The same everywhere ---

/// Run with UPDATE_GOLDEN=1 after a change that is meant to be seen, and look at the new figures.
#[test]
fn the_svg_is_identical_on_every_platform() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
    for name in ["pendulum", "enzyme", "rc", "arrhenius"] {
        for (width, suffix) in [(380.0, ""), (960.0, "-wide")] {
            let path = format!("{dir}/{name}{suffix}.svg");
            let made = render(&example(name), width).unwrap();
            assert_eq!(made.svg, render(&example(name), width).unwrap().svg);
            if std::env::var_os("UPDATE_GOLDEN").is_some() {
                std::fs::write(&path, &made.svg).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap();
            assert!(made.svg == kept, "{path} is not what this platform draws ({})", made.sha256());
        }
    }
}

#[test]
fn transparent_figure_omits_white_background() {
    let mut payload = example("rc");
    payload.as_array_mut().unwrap().last_mut().unwrap().as_object_mut().unwrap().insert("transparent".into(), Value::Bool(true));
    let f = draws("rc transparent", payload);
    assert!(!f.svg.contains("fill=\"#fff\""), "Transparent SVG must not contain white #fff background rects.");
}

#[test]
fn a_fast_wave_is_not_drawn_as_a_slow_one() {
    // The curve is calculated at evenly spaced points, where these look like one wave, or like none.
    for n in [240, 480, 481, 961, 1441] {
        refuses("fast wave", json!([figure(&format!("curve(sin(2*pi*{n}*t), t, 0, 1)"))]), "ERR_FIGURE_DATA", "changes too fast");
    }
    draws("five waves", json!([figure("curve(sin(2*pi*5*t), t, 0, 1)")]));
    draws("a tail that ends in zero", json!([figure("curve(exp(-(t/0.1)**2), t, 0, 3)")]));
}

#[test]
fn a_result_from_old_data_is_refused() {
    let (x, y) = (list("x", &[1.0, 2.0, 3.0, 4.0], ""), list("y", &[2.1, 3.9, 6.2, 7.8], ""));
    let new = list("y", &[20.0, 40.0, 61.0, 80.0], "");
    let fit = eval("f = fit_line(x, y); g = 2*f_slope; h = g + 1");
    for name in ["f_slope", "g", "h"] {
        let show = figure(&format!("plot(x, y); show({name})"));
        refuses("old data", json!([x, y, fit, new, show]), "ERR_FIGURE_DATA", "The data changed after");
        draws("new results", json!([x, y, fit, new, fit, show]));
        draws("the same data again", json!([x, y, fit, y, show]));
    }
}

#[test]
fn the_degree_of_a_fit_can_be_a_name() {
    let data = [list("x", &[0.0, 1.0, 2.0, 3.0, 4.0], ""), list("y", &[0.1, 0.9, 4.1, 9.0, 15.9], "")];
    let draw = |code: &str| draws("degree", json!([data[0], data[1], eval(code), figure("plot(x, y, f); residuals(f)")])).svg;
    assert_eq!(draw("n = 2; f = fit_poly(x, y, n)"), draw("f = fit_poly(x, y, 2)"));
}

#[test]
fn a_precise_value_keeps_its_digits() {
    let c = json!({"op": "assert", "s": "c", "r": "x", "o": 299792458, "unit": "m/s", "err": 1});
    let f = draws("precise", json!([list("x", &[1.0, 2.0], ""), c, figure("plot(x, x); show(c)")]));
    assert_eq!(value(&f, "c"), "(2.997924580 ± 0.000000010)\u{2009}×\u{2009}10^8 m/s");
}

#[test]
fn an_axis_has_at_least_two_numbers() {
    for (lo, hi) in [(4464.6, 75547.9), (-40225.5, 33773.2), (1000.001, 1000.0044), (-80000.0, 12.0)] {
        let f = render(
            &json!([list("x", &[lo, (lo + hi) / 2.0, hi], ""), list("y", &[1.0, 2.0, 3.0], ""), figure("plot(x, y)")]),
            300.0,
        );
        let f = f.unwrap();
        assert_sound(&f, "numbers of the axis");
        let boxes = type_boxes(&f.svg);
        let lowest = boxes.iter().filter(|b| b.0.contains('0')).map(|b| b.1[3]).fold(0.0, f64::max);
        let row = boxes.iter().filter(|b| (b.1[3] - lowest).abs() < 1.0 && b.0.chars().any(|c| c.is_numeric())).count();
        assert!(row >= 2, "{lo} to {hi}: {row} numbers");
    }
}

#[test]
fn one_name_has_one_label() {
    let data = [list("x", &[1.0, 2.0], ""), list("y", &[1.0, 2.0], "")];
    let code = figure("label(x, \"Time\"); label(x, \"Length\"); plot(x, y)");
    refuses("two labels", json!([data[0], data[1], code]), "ERR_FIGURE_SYNTAX", "two labels");
}

#[test]
fn a_transparent_label_keeps_away_from_the_grid() {
    let lines = |svg: &str| -> Vec<f64> {
        svg.split("<path d=\"M")
            .skip(1)
            .filter(|p| p.contains("stroke=\"#cdd1d6\""))
            .filter_map(|p| p.split('L').next()?.split(' ').nth(1)?.parse().ok())
            .collect()
    };
    for name in ["pendulum", "enzyme", "rc"] {
        let mut payload = example(name);
        let last = payload.as_array().unwrap().len() - 1;
        payload[last]["transparent"] = json!(true);
        let f = render(&payload, 640.0).unwrap();
        for (text, b) in type_boxes(&f.svg).iter().filter(|b| b.0 == "fit" || b.0.starts_with("data")) {
            assert!(lines(&f.svg).iter().all(|y| *y < b[1] || *y > b[3]), "{name}: the grid crosses '{text}'");
        }
    }
}

#[test]
fn a_formula_in_quotes_is_told_how_to_be_written() {
    for code in ["curve('x*exp(-x)', 'x', 0, 8)", "curve(\"x*exp(-x)\", \"x\", 0, 8)"] {
        let e = refuses("quotes", json!([figure(code)]), "ERR_FIGURE_SYNTAX", "without quotes");
        assert_eq!(e.hint.as_deref(), Some("Write curve(x*exp(-x), x, 0, 8)."));
    }
    let data = [list("x", &[1.0, 2.0], ""), list("y", &[1.0, 2.0], "")];
    let label = figure("label(\"x\", \"Time\"); plot(x, y)");
    let e = refuses("quoted name", json!([data[0], data[1], label]), "ERR_FIGURE_SYNTAX", "without quotes");
    assert_eq!(e.hint.as_deref(), Some("Write label(x, \"Time\")."));
    draws("words in quotes", json!([data[0], data[1], figure("title(\"Newton's law\"); label(x, \"Time\"); plot(x, y)")]));
}

/// Near zero a square bends within the err of its input, and the derivative alone says that the result is exact.
#[test]
fn a_formula_that_bends_keeps_its_uncertainty() {
    let a = json!({"op": "assert", "s": "a", "r": "x", "o": 0, "err": 0.5});
    let points = [list("x", &[1.0, 2.0, 3.0], "1"), list("y", &[2.0, 4.0, 6.1], "1")];
    let [x, y] = points;
    let f = draws("bends", json!([x, y, a, eval("q = a**2"), figure("plot(x, y); show(q)")]));
    assert_eq!(value(&f, "q"), "0.0 ± 0.4");
}

/// A curve shows values and no uncertainty, so one that would have no useful err is still drawn, and just the same.
#[test]
fn a_curve_does_not_depend_on_the_uncertainty_of_its_names() {
    let k = |err: f64| json!({"op": "assert", "s": "k", "r": "x", "o": 1.5, "err": err, "unit": "s"});
    let curve = || figure("curve(exp(-t/k)/k, t, 0*k, 3*k)");
    let exact = json!({"op": "assert", "s": "k", "r": "x", "o": 1.5, "unit": "s"});
    let want = draws("exact", json!([exact, curve()])).svg;
    assert!(draws("small err", json!([k(0.01), curve()])).svg == want);
    assert!(draws("large err", json!([k(0.9), curve()])).svg == want);
    // Its copies without uncertainty don't show in what the engine explains.
    let e = refuses("units", json!([k(0.9), figure("curve(exp(-t*k), t, 0*k, 3*k)")]), "ERR_DIMENSION_MISMATCH", "dimensionless");
    assert!(!e.to_string().contains("cgrmfig_"), "{e}");
}

/// The engine also warns when an err is wide, and that is no reason to call the fit poor.
#[test]
fn a_wide_err_is_not_a_poor_fit() {
    let x = list("x", &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "1");
    let y = [0.5, 0.25, 0.167, 0.125, 0.1, 0.083];
    let y = with_err("y", &y, "1", json!([0.2, 0.02, 0.01, 0.01, 0.008, 0.006]));
    let f = draws("wide err", json!([x, y, eval("f = fit_line(x, 1/y)"), figure("plot(x, 1/y, f)")]));
    assert!(f.notes.iter().any(|n| n.contains("WARNING")), "{:?}", f.notes);
    assert!(!f.svg.contains("Poor fit"));
}
