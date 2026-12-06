//! Canonical 14-variant structured error codes shared across Rust, TS (`OgError`),
//! CLI (`OgCliError`), and `og-probe` (Seam 4).

use crate::error::ErrorKind;

/// Structured, wire-stable error code (`#[repr(u32)]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ErrorCode {
    DeadHandle = 1,
    NotFound = 2,
    AccessDenied = 3,
    ViewBorrowConflict = 4,
    OutOfBounds = 5,
    RangeViolation = 6,
    SchemaMismatch = 7,
    ParseFailed = 8,
    IoFailed = 9,
    PlatformError = 10,
    NetError = 11,
    InvalidArgument = 12,
    /// Attempted to read non-deterministic host/presentation state during a
    /// simulation tick (e.g., `AudioLink::output_latency`, GPU presentation state).
    DeterminismViolation = 13,
    Internal = 99,
}

impl ErrorCode {
    /// SCREAMING_SNAKE_CASE identifier emitted on TS `OgError.code` and CLI envelopes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DeadHandle => "DEAD_HANDLE",
            Self::NotFound => "NOT_FOUND",
            Self::AccessDenied => "ACCESS_DENIED",
            Self::ViewBorrowConflict => "VIEW_BORROW_CONFLICT",
            Self::OutOfBounds => "OUT_OF_BOUNDS",
            Self::RangeViolation => "RANGE_VIOLATION",
            Self::SchemaMismatch => "SCHEMA_MISMATCH",
            Self::ParseFailed => "PARSE_FAILED",
            Self::IoFailed => "IO_FAILED",
            Self::PlatformError => "PLATFORM_ERROR",
            Self::NetError => "NET_ERROR",
            Self::InvalidArgument => "INVALID_ARGUMENT",
            Self::DeterminismViolation => "DETERMINISM_VIOLATION",
            Self::Internal => "INTERNAL",
        }
    }

    /// Decodes a wire `u32` discriminant back into an [`ErrorCode`].
    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            1 => Some(Self::DeadHandle),
            2 => Some(Self::NotFound),
            3 => Some(Self::AccessDenied),
            4 => Some(Self::ViewBorrowConflict),
            5 => Some(Self::OutOfBounds),
            6 => Some(Self::RangeViolation),
            7 => Some(Self::SchemaMismatch),
            8 => Some(Self::ParseFailed),
            9 => Some(Self::IoFailed),
            10 => Some(Self::PlatformError),
            11 => Some(Self::NetError),
            12 => Some(Self::InvalidArgument),
            13 => Some(Self::DeterminismViolation),
            99 => Some(Self::Internal),
            _ => None,
        }
    }

    /// Coarse Rust [`ErrorKind`] corresponding to this structured code.
    pub const fn to_kind(self) -> ErrorKind {
        match self {
            Self::DeadHandle => ErrorKind::DeadHandle,
            Self::NotFound => ErrorKind::NotFound,
            Self::AccessDenied | Self::ViewBorrowConflict | Self::DeterminismViolation => {
                ErrorKind::Access
            }
            Self::SchemaMismatch => ErrorKind::Schema,
            Self::ParseFailed => ErrorKind::Parse,
            Self::OutOfBounds
            | Self::RangeViolation
            | Self::IoFailed
            | Self::PlatformError
            | Self::NetError
            | Self::InvalidArgument
            | Self::Internal => ErrorKind::Invalid,
        }
    }
}

impl From<ErrorKind> for ErrorCode {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::DeadHandle => Self::DeadHandle,
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::Parse => Self::ParseFailed,
            ErrorKind::Schema => Self::SchemaMismatch,
            ErrorKind::Access => Self::AccessDenied,
            ErrorKind::Invalid => Self::InvalidArgument,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_14_error_codes_roundtrip_u32_and_str() {
        let all = [
            (ErrorCode::DeadHandle, 1, "DEAD_HANDLE"),
            (ErrorCode::NotFound, 2, "NOT_FOUND"),
            (ErrorCode::AccessDenied, 3, "ACCESS_DENIED"),
            (ErrorCode::ViewBorrowConflict, 4, "VIEW_BORROW_CONFLICT"),
            (ErrorCode::OutOfBounds, 5, "OUT_OF_BOUNDS"),
            (ErrorCode::RangeViolation, 6, "RANGE_VIOLATION"),
            (ErrorCode::SchemaMismatch, 7, "SCHEMA_MISMATCH"),
            (ErrorCode::ParseFailed, 8, "PARSE_FAILED"),
            (ErrorCode::IoFailed, 9, "IO_FAILED"),
            (ErrorCode::PlatformError, 10, "PLATFORM_ERROR"),
            (ErrorCode::NetError, 11, "NET_ERROR"),
            (ErrorCode::InvalidArgument, 12, "INVALID_ARGUMENT"),
            (ErrorCode::DeterminismViolation, 13, "DETERMINISM_VIOLATION"),
            (ErrorCode::Internal, 99, "INTERNAL"),
        ];
        assert_eq!(all.len(), 14);
        for (code, raw, text) in all {
            assert_eq!(code as u32, raw);
            assert_eq!(ErrorCode::from_u32(raw), Some(code));
            assert_eq!(code.as_str(), text);
        }
        assert_eq!(ErrorCode::from_u32(0), None);
        assert_eq!(ErrorCode::from_u32(14), None);
    }
}
