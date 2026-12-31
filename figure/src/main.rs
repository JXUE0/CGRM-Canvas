use std::io::Read;
use std::process::ExitCode;

const USAGE: &str = "Usage: cgrm-figure <payload.json | -> [-o figure.svg] [-w width] [--transparent]
       cgrm-figure guide

Draws the figure of a CGRM payload and prints a summary in JSON. '-' reads the payload from the standard input.
Without -o the SVG goes to the standard output and the summary to the standard error. The width is 380 unless given.
'--transparent' omits the white background rectangle so the SVG goes over a light background. Its type is dark.
'guide' prints the instructions for a model.";

struct Options {
    input: String,
    output: Option<String>,
    width: f64,
    transparent: bool,
}

fn options(args: &[String]) -> Option<Options> {
    let mut out = Options { input: String::new(), output: None, width: 380.0, transparent: false };
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" | "--output" => out.output = Some(args.next()?.clone()),
            "-w" | "--width" => out.width = args.next()?.parse().ok()?,
            "--transparent" => out.transparent = true,
            _ if out.input.is_empty() => out.input = a.clone(),
            _ => return None,
        }
    }
    (!out.input.is_empty()).then_some(out)
}

fn read(input: &str) -> std::io::Result<String> {
    if input != "-" {
        return std::fs::read_to_string(input);
    }
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["guide"] {
        print!("{}", cgrm_figure::GUIDE);
        return ExitCode::SUCCESS;
    }
    let Some(o) = options(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let refuse = |code: &str, error: String| {
        println!("{}", serde_json::json!({ "ok": false, "code": code, "error": error, "hint": null }));
        ExitCode::FAILURE
    };
    let text = match read(&o.input) {
        Ok(t) => t,
        Err(e) => return refuse("ERR_FILE", format!("Can't read {}: {e}", o.input)),
    };
    let mut payload: serde_json::Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(p) => p,
        Err(e) => return refuse("ERR_FIGURE_SYNTAX", format!("The payload is not JSON: {e}")),
    };
    if o.transparent {
        if let Some(arr) = payload.as_array_mut() {
            if let Some(last) = arr.last_mut().and_then(|v| v.as_object_mut()) {
                if last.get("op").and_then(|v| v.as_str()) == Some("figure") {
                    last.insert("transparent".into(), serde_json::Value::Bool(true));
                }
            }
        }
    }
    match cgrm_figure::render(&payload, o.width) {
        Err(e) => {
            println!("{}", e.to_json());
            ExitCode::FAILURE
        }
        Ok(figure) => match &o.output {
            Some(path) => {
                if let Err(e) = std::fs::write(path, &figure.svg) {
                    return refuse("ERR_FILE", format!("Can't write {path}: {e}"));
                }
                println!("{}", figure.summary());
                ExitCode::SUCCESS
            }
            None => {
                print!("{}", figure.svg);
                eprintln!("{}", figure.summary());
                ExitCode::SUCCESS
            }
        },
    }
}
