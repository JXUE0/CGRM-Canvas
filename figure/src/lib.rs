//! Scientific figures whose numbers come from the CGRM engine.
//!
//! A payload is the array of commands that CGRM already takes (`assert`, `eval`), plus one `figure`. The figure has
//! no numbers of its own: it names what the engine holds, and the renderer draws it, places the labels and checks it.
//!
//! ```
//! # #[cfg(feature = "engine")] {
//! let payload = serde_json::json!([
//!     {"op": "assert", "s": "L", "r": "x", "o": [0.4, 0.6, 0.8, 1.0], "unit": "m"},
//!     {"op": "assert", "s": "T", "r": "y", "o": [1.2, 1.47, 1.74, 1.97], "unit": "s", "err": 0.01},
//!     {"op": "eval", "code": "f = fit_line(L, T**2); g = 4*pi**2/f_slope"},
//!     {"op": "figure", "code": "title(\"Gravity from a pendulum\"); plot(L, T**2, f); show(g)"}
//! ]);
//! let figure = cgrm_figure::render(&payload, 380.0).unwrap();
//! assert!(figure.svg.starts_with("<svg"));
//! # }
//! ```

mod error;
mod font;
mod lang;
mod num;
mod page;
mod plot;
mod rich;
mod session;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub use error::{FigureError, Result};
pub use session::Engine;

/// Widths, in pixels, at which the type stays readable. Below 600 the figure is one column.
pub const MIN_WIDTH: f64 = 280.0;
pub const MAX_WIDTH: f64 = 2000.0;

/// What a model needs to know to ask for a figure, besides the engine's own instructions.
pub const GUIDE: &str = include_str!("guide.md");

#[derive(Debug, Clone)]
pub struct Figure {
    pub svg: String,
    pub width: f64,
    pub height: f64,
    /// The figure in words, for `alt`.
    pub description: String,
    /// The results on the figure: name and text.
    pub values: Vec<(String, String)>,
    /// What the engine's results assume. Report them with the figure.
    pub notes: Vec<String>,
}

impl Figure {
    pub fn sha256(&self) -> String {
        Sha256::digest(self.svg.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Everything but the SVG.
    pub fn summary(&self) -> Value {
        let values: Vec<Value> = self.values.iter().map(|(name, text)| json!({ "name": name, "text": text })).collect();
        json!({
            "ok": true, "sha256": self.sha256(), "bytes": self.svg.len(), "width": self.width, "height": self.height,
            "description": self.description, "values": values, "notes": self.notes,
        })
    }
}

/// Draws the figure of a payload with an engine of the caller, which must start empty.
pub fn render_with(engine: &mut dyn Engine, payload: &Value, width: f64) -> Result<Figure> {
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
        return Err(FigureError::syntax(format!("The width must be between {MIN_WIDTH} and {MAX_WIDTH} pixels.")));
    }
    let Some(commands) = payload.as_array() else {
        return Err(FigureError::syntax("The payload must be an array of commands."));
    };
    let (figures, setup): (Vec<Value>, Vec<Value>) = commands.iter().cloned().partition(|c| c["op"] == "figure");
    let [figure] = figures.as_slice() else {
        return Err(FigureError::syntax(format!("A payload needs one figure command, got {}.", figures.len())));
    };
    if commands.last() != Some(figure) {
        return Err(FigureError::syntax("The figure command goes last."));
    }
    if let Some(extra) = figure.as_object().and_then(|o| o.keys().find(|k| !matches!(k.as_str(), "op" | "code" | "transparent")))
    {
        return Err(
            FigureError::syntax(format!("figure doesn't take '{extra}'.")).hint("It takes 'code' and optional 'transparent'.")
        );
    }
    let Some(code) = figure["code"].as_str() else {
        return Err(FigureError::syntax("figure needs 'code', a string."));
    };
    let transparent = match figure.get("transparent") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| FigureError::syntax("figure 'transparent' must be a boolean."))?,
    };
    let parsed = lang::parse(code)?;
    let mut session = session::Session::new(engine, &setup)?;
    let drawn = plot::draw(&mut session, &parsed, width, transparent)?;
    Ok(Figure {
        svg: drawn.page.finish(width, drawn.height, &drawn.title, &drawn.description),
        width,
        height: drawn.height.round(),
        description: format!("{}. {}", drawn.title, drawn.description),
        values: drawn.values,
        notes: session.notes,
    })
}

/// Draws the figure of a payload with a new engine.
#[cfg(feature = "engine")]
pub fn render(payload: &Value, width: f64) -> Result<Figure> {
    let mut engine = cgrm::engine::CgrmEngine::new(cgrm::model::CgrmModel::new(8));
    render_with(&mut |c: &Value| engine.execute_json(&c.to_string()), payload, width)
}
