//! The concrete engine pin, authored in og-project.json, never generated.
use serde::Deserialize;
use serde_json::Value;
use std::{fmt, fs, path::Path};

pub const FILE: &str = "og-project.json";

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{FILE}: {}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
fn invalid(message: impl Into<String>) -> Error {
    Error {
        code: "project_metadata_invalid",
        message: message.into(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub engine: String,
}

/// A release (x.y.z), optionally pinned to a full lowercase commit SHA.
pub fn version(value: &str) -> bool {
    let value = match value.split_once('+') {
        Some((base, sha))
            if sha.len() == 40 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) =>
        {
            base
        }
        Some(_) => return false,
        None => value,
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let parts: Vec<_> = value.split('.').collect();
    parts.len() == 3 && parts.iter().all(|s| digits(s))
}

impl Metadata {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
        let object = value
            .as_object()
            .ok_or_else(|| invalid("expected an object"))?;
        if !object
            .get("engine")
            .and_then(Value::as_str)
            .is_some_and(version)
        {
            return Err(Error {
                code: "no_pin",
                message: "engine must name a concrete engine version".into(),
            });
        }
        serde_json::from_value(value).map_err(|e| invalid(e.to_string()))
    }

    pub fn read(root: &Path) -> Result<Self, Error> {
        Self::parse(&fs::read(root.join(FILE)).map_err(|e| invalid(e.to_string()))?)
    }
}
