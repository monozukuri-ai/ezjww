//! JWC header support for the bounded layout established by the P0 corpus.
//!
//! Header success validates metadata and record framing. Document parsing adds
//! bounded entity validation, retaining source units and JWC attributes. Shared
//! Entity normalization and DXF conversion use a separate adapter with explicit
//! coordinate-space and rendering-default reports.

pub mod convert;
pub mod error;
pub mod header;
mod layout;
pub mod model;
pub mod normalize;
pub mod parser;
mod reader;

use crate::dos::unverified;

pub use convert::{
    convert_jwc_document, read_jwc_dxf_from_file, JwcConvertOptions, JwcDxfConversion,
};
pub use error::JwcError;
pub use header::{
    parse_jwc_header, read_jwc_header_from_file, JwcEntityCounts, JwcHeader, JwcHeaderProfile,
    JwcLayer, JwcLayerGroup, JwcLayerState, JwcName, JwcPaper, JwcTemporaryPoint, JwcTextPreset,
};
pub use layout::{JwcLayout, JwcSection};
pub use model::{
    JwcDocument, JwcDocumentProfile, JwcEntity, JwcEntityData, JwcEntitySource, JwcLayerAddress,
    JwcStrokeAttributes,
};
pub use normalize::{
    normalize_jwc_document, JwcConversionError, JwcConversionNotice, JwcConversionReport,
    JwcCoordinateSpace, JwcEntityMapping, JwcNormalizedDocument, JwcNormalizedLayer,
};
pub use parser::{parse_jwc_document, read_jwc_document_from_file, JWC_CURVE_MARKER_MASK};

pub const JWC_FAMILY_SIGNATURE: &[u8; 13] = b"jw_cad(c)data";
pub(crate) const FIXED_SIGNATURE: &[u8; 40] = b"jw_cad(c)data.......a.f.m...............";
/// Fixed header size of the `fixed2421_csv32_v1` profile (f32 layer-group scales).
pub const JWC_FIXED_HEADER_SIZE: usize = 2421;
/// Fixed header size of the `fixed2389_u16scale_v1` profile (u16 layer-group scales).
pub const JWC_FIXED_HEADER_SIZE_U16_SCALES: usize = 2389;
/// Signature byte that selects the header profile (`f` = f32 scales, `.` = u16 scales).
pub const JWC_SIGNATURE_VARIANT_OFFSET: usize = 22;
/// Second signature letter that varies between writers (`m`, or `f` with the
/// u16-scale header). It changes neither the header nor the record layout.
pub const JWC_SIGNATURE_SECOND_VARIANT_OFFSET: usize = 24;
pub const JWC_NAMES_SIZE: usize = 2304;
/// Implementation resource limits, not claims about every JWC writer.
pub const JWC_MAX_FILE_SIZE: usize = 64 * 1024 * 1024;
/// Combined record count; the 64 MiB file limit bounds it anyway (a point record is 12 bytes).
/// Real files reach 107,000 records (a 2.5 MB survey drawing).
pub const JWC_MAX_ENTITIES: usize = 4_000_000;
/// Declared text pool length; real files reach 88 KB (18,000 texts).
pub const JWC_MAX_TEXT_POOL_BYTES: usize = 16 * 1024 * 1024;
/// Bytes of one text before its NUL terminator. The reference corpus stays within
/// 256; real files hold longer strings, with CR LF between the lines of a block.
pub const JWC_MAX_TEXT_BYTES: usize = 4096;

/// Recognize the 13-byte family prefix, including unsupported or short files.
pub fn is_jwc_signature(data: &[u8]) -> bool {
    data.starts_with(JWC_FAMILY_SIGNATURE)
}
