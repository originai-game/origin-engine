//! Errors as values: every fallible engine call returns `Result<_, Error>`.
//!
//! An [`Error`] carries a coarse [`ErrorKind`], a wire-stable 14-variant
//! [`ErrorCode`] (Seam 4), a human/agent-readable reason string, and optional
//! structured context (`hint`, `entity`, `component`, `system`).

use crate::error_code::ErrorCode;

/// What went wrong, coarsely; [`ErrorCode`] gives the exact 14-variant wire code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// A handle or entity whose slot has been freed (or never existed).
    DeadHandle,
    /// A name, type, resource, component or field that is not there.
    NotFound,
    /// Text or bytes that do not follow their format (binary blob, snapshot, JSON).
    Parse,
    /// A schema that is invalid, or two layouts that do not match.
    Schema,
    /// An access a system did not declare (read or write).
    Access,
    /// An argument outside what the call accepts.
    Invalid,
}

/// A structured error value: kind + canonical [`ErrorCode`] + reason + optional context.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct Error {
    kind: ErrorKind,
    code: ErrorCode,
    reason: String,
    hint: Option<String>,
    entity: Option<u64>,
    component: Option<String>,
    system: Option<String>,
}

impl Error {
    pub fn new(kind: ErrorKind, reason: impl Into<String>) -> Self {
        Self {
            kind,
            code: ErrorCode::from(kind),
            reason: reason.into(),
            hint: None,
            entity: None,
            component: None,
            system: None,
        }
    }

    /// Creates an error with an exact 14-variant [`ErrorCode`].
    pub fn with_code(code: ErrorCode, reason: impl Into<String>) -> Self {
        Self {
            kind: code.to_kind(),
            code,
            reason: reason.into(),
            hint: None,
            entity: None,
            component: None,
            system: None,
        }
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }

    pub fn entity(&self) -> Option<u64> {
        self.entity
    }

    pub fn component(&self) -> Option<&str> {
        self.component.as_deref()
    }

    pub fn system(&self) -> Option<&str> {
        self.system.as_deref()
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn with_entity(mut self, entity: u64) -> Self {
        self.entity = Some(entity);
        self
    }

    pub fn with_component(mut self, component: impl Into<String>) -> Self {
        self.component = Some(component.into());
        self
    }

    pub fn with_system(mut self, system: impl Into<String>) -> Self {
        self.system = Some(system.into());
        self
    }

    /// The same error with `context` prepended to its reason (`"context: reason"`).
    pub fn context(mut self, context: impl std::fmt::Display) -> Self {
        self.reason = format!("{context}: {}", self.reason);
        self
    }
}

/// `Result` with the engine's [`Error`].
pub type Result<T> = core::result::Result<T, Error>;
