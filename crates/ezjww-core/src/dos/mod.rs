//! Fields shared by DOS drawing (JWC) and registered symbol (JWK) records.
//! Each reader owns its section order, framing and coordinate system.
pub(crate) mod unverified;

use crate::Diagnostic;
use encoding_rs::SHIFT_JIS;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Section {
    pub byte_offset: usize,
    pub byte_length: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LayerAddress {
    pub group: u8,
    pub layer: u8,
}

impl LayerAddress {
    pub(crate) fn from_packed(value: u8) -> Self {
        Self {
            group: value >> 4,
            layer: value & 15,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntitySource {
    /// Absolute fixed-record spans. Text strings have a separate source span.
    pub spans: Vec<Section>,
    /// Concatenation of the spans, including uninterpreted bytes.
    pub raw_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StrokeAttributes {
    pub pen_style: u8,
    pub pen_color: u8,
    pub layer: LayerAddress,
    pub flags_raw: u16,
}

impl StrokeAttributes {
    pub(crate) fn from_bytes(bytes: &[u8; 6]) -> Self {
        Self {
            pen_style: bytes[0],
            pen_color: bytes[1],
            layer: LayerAddress::from_packed(bytes[2]),
            flags_raw: u16::from_le_bytes([bytes[4], bytes[5]]),
        }
    }
}

pub(crate) fn cp932(
    raw: &[u8],
    offset: usize,
    field: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> String {
    let (decoded, had_errors) = SHIFT_JIS.decode_without_bom_handling(raw);
    if had_errors {
        diagnostics.push(Diagnostic::cp932_replaced(
            field,
            offset,
            raw.len(),
            decoded.matches(char::REPLACEMENT_CHARACTER).count(),
        ));
    }
    decoded.into_owned()
}
