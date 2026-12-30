use std::fmt;

use serde_json::{json, Value};

/// Why there is no figure, in words that a model can act on. The engine's own errors keep their code.
#[derive(Debug, Clone, PartialEq)]
pub struct FigureError {
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
}

pub type Result<T> = std::result::Result<T, FigureError>;

impl FigureError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), hint: None }
    }

    /// The command can't be read.
    pub fn syntax(message: impl Into<String>) -> Self {
        Self::new("ERR_FIGURE_SYNTAX", message)
    }

    /// The data can't be drawn honestly.
    pub fn data(message: impl Into<String>) -> Self {
        Self::new("ERR_FIGURE_DATA", message)
    }

    /// The text can't be set, or holds a number that nobody calculated.
    pub fn text(message: impl Into<String>) -> Self {
        Self::new("ERR_FIGURE_TEXT", message)
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub(crate) fn from_engine(reply: &Value) -> Self {
        let text = reply["error"].as_str().unwrap_or("The engine gave no reason.");
        let code = reply["code"].as_str().unwrap_or("ERR_ENGINE");
        let text = text.strip_prefix(code).map_or(text, |t| t.trim_start_matches([':', ' ']));
        let (message, hint) = match text.split_once(" | HINT: ") {
            Some((m, h)) => (m, Some(h.to_string())),
            None => (text, None),
        };
        Self { code: code.into(), message: message.into(), hint }
    }

    pub fn to_json(&self) -> Value {
        json!({ "ok": false, "code": self.code, "error": self.message, "hint": self.hint })
    }
}

impl fmt::Display for FigureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)?;
        match &self.hint {
            Some(h) => write!(f, " | HINT: {h}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for FigureError {}
