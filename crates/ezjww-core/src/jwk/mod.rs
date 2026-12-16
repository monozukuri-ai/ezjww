//! DOS Jw_cad registered symbols. The reader retains local model millimetres.
//! Standalone conversion uses the symbol's saved scale denominator.
mod convert;
mod header;
mod model;
mod parser;

pub use crate::dos::{
    EntitySource as JwkEntitySource, LayerAddress as JwkLayerAddress, Section as JwkSection,
    StrokeAttributes as JwkStrokeAttributes,
};
pub use convert::{
    convert_jwk_document, normalize_jwk_document, normalize_jwk_document_with, JwkConversionReport,
    JwkDxfConversion, JwkNormalizedDocument, JwkTextSizing,
};
pub use header::{
    is_jwk_signature, parse_jwk_header, read_jwk_header_from_file, JwkEntityCounts, JwkHeader,
    JwkLayout, JWK_HEADER_SIZE, JWK_SIGNATURE,
};
pub use model::{JwkDocument, JwkEntity, JwkEntityData};
pub use parser::{parse_jwk_document, read_jwk_document_from_file};

use std::fmt;

/// Resource limits for a standalone registered symbol, including WASM inputs.
pub const JWK_MAX_FILE_SIZE: usize = 64 * 1024 * 1024;
pub const JWK_MAX_ENTITIES: usize = 250_000;
pub const JWK_MAX_TEXT_POOL_BYTES: usize = 8 * 1024 * 1024;
pub const JWK_MAX_TEXT_BYTES: usize = 4096;

#[derive(Debug)]
#[non_exhaustive]
pub enum JwkError {
    Io(std::io::Error),
    Invalid {
        byte_offset: usize,
        reason: &'static str,
    },
    UnsupportedLayout {
        byte_offset: usize,
        reason: &'static str,
    },
    LimitExceeded {
        byte_offset: usize,
        reason: &'static str,
    },
}

impl JwkError {
    pub fn byte_offset(&self) -> Option<usize> {
        match self {
            Self::Io(_) => None,
            Self::Invalid { byte_offset, .. }
            | Self::UnsupportedLayout { byte_offset, .. }
            | Self::LimitExceeded { byte_offset, .. } => Some(*byte_offset),
        }
    }

    fn invalid(byte_offset: usize, reason: &'static str) -> Self {
        Self::Invalid {
            byte_offset,
            reason,
        }
    }

    fn unsupported(byte_offset: usize, reason: &'static str) -> Self {
        Self::UnsupportedLayout {
            byte_offset,
            reason,
        }
    }

    fn limit(byte_offset: usize, reason: &'static str) -> Self {
        Self::LimitExceeded {
            byte_offset,
            reason,
        }
    }
}

impl fmt::Display for JwkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "JWK I/O error: {e}"),
            Self::Invalid {
                byte_offset,
                reason,
            } => write!(f, "invalid JWK at byte {byte_offset}: {reason}"),
            Self::UnsupportedLayout {
                byte_offset,
                reason,
            } => write!(f, "unsupported JWK layout at byte {byte_offset}: {reason}"),
            Self::LimitExceeded {
                byte_offset,
                reason,
            } => write!(f, "JWK limit exceeded at byte {byte_offset}: {reason}"),
        }
    }
}

impl std::error::Error for JwkError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Io(e) = self {
            Some(e)
        } else {
            None
        }
    }
}

impl From<std::io::Error> for JwkError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
