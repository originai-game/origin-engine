//! Unified structured CLI/MCP error envelope (`OgCliError`, `SourceLocation`,
//! `CommandOutcome`) shared across all `og` commands.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Maximum fallback stderr payload kept inline inside `OgCliError.message` (8 KiB).
pub const MAX_STDERR_BYTES: usize = 8 * 1024;

/// 1-based source file location attached to CLI/checker errors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceLocation {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub col: Option<u32>,
}

/// Canonical error envelope returned on every failed `--json` CLI or MCP call.
///
/// Code namespaces: `CLI_*`, `OG91xx`, `COOK_*`, `PROBE_*`, `SIM_*`, `TEST_*`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OgCliError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<SourceLocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<Value>,
}

#[allow(dead_code)]
impl OgCliError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            location: None,
            fix: None,
            context: None,
        }
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    pub fn with_location(
        mut self,
        file: impl Into<String>,
        line: Option<u32>,
        col: Option<u32>,
    ) -> Self {
        self.location = Some(SourceLocation {
            file: file.into(),
            line,
            col,
        });
        self
    }

    pub fn with_context(mut self, context: Value) -> Self {
        self.context = Some(context);
        self
    }

    /// Wraps raw unstructured stderr into a bounded `CLI_INTERNAL_STDERR` error
    /// capped at [`MAX_STDERR_BYTES`] (8 KiB) by preserving head + tail frames.
    pub fn from_stderr(raw: &str) -> Self {
        let trimmed = raw.trim();
        let (message, truncated_bytes) = cap_stderr(trimmed, MAX_STDERR_BYTES);
        let context = (truncated_bytes > 0).then(|| {
            json!({
                "truncatedBytes": truncated_bytes,
                "originalBytes": trimmed.len(),
            })
        });
        Self {
            code: "CLI_INTERNAL_STDERR".into(),
            message,
            location: None,
            fix: None,
            context,
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("OgCliError serializes")
    }
}

/// Terminal JSON envelope for any command (success or structured failure).
#[allow(dead_code)]
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum CommandOutcome<T: Serialize> {
    Ok {
        ok: bool,
        #[serde(flatten)]
        data: T,
    },
    Err {
        ok: bool,
        error: OgCliError,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        diagnostics: Vec<OgCliError>,
    },
}

/// Caps `text` to at most `max_bytes` UTF-8 bytes, keeping head and tail frames.
pub fn cap_stderr(text: &str, max_bytes: usize) -> (String, usize) {
    if text.len() <= max_bytes {
        return (text.to_owned(), 0);
    }
    const MARKER: &str = "\n... [stderr truncated] ...\n";
    let budget = max_bytes.saturating_sub(MARKER.len());
    let head_budget = budget / 2;
    let tail_budget = budget - head_budget;

    let mut head_end = head_budget.min(text.len());
    while head_end > 0 && !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = text.len().saturating_sub(tail_budget);
    while tail_start < text.len() && !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    let omitted = tail_start.saturating_sub(head_end);
    let mut out = String::with_capacity(max_bytes);
    out.push_str(&text[..head_end]);
    out.push_str(MARKER);
    out.push_str(&text[tail_start..]);
    (out, omitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_stderr_caps_large_dumps_to_8kib_with_structured_code() {
        let huge = "x".repeat(128 * 1024);
        let err = OgCliError::from_stderr(&huge);
        assert_eq!(err.code, "CLI_INTERNAL_STDERR");
        assert!(
            err.message.len() <= MAX_STDERR_BYTES,
            "capped length {} > {}",
            err.message.len(),
            MAX_STDERR_BYTES
        );
        assert!(err.message.contains("[stderr truncated]"));
        assert_eq!(
            err.context
                .as_ref()
                .and_then(|c| c["originalBytes"].as_u64()),
            Some(128 * 1024)
        );
    }
}
