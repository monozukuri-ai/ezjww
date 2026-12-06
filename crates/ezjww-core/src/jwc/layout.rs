use serde::Serialize;

use super::header::JwcEntityCounts;
use super::reader::Reader;
use super::unverified::UnverifiedCollector;
use super::{JwcError, JWC_MAX_TEXT_BYTES, JWC_NAMES_SIZE};
use crate::diagnostics::JWC_ATTRIBUTE_UNVERIFIED;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct JwcSection {
    pub byte_offset: usize,
    pub byte_length: usize,
}

/// Verified framing only. These spans do not certify geometry or attributes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JwcLayout {
    pub fixed_header: JwcSection,
    /// Far pointer (`segment << 16 | offset`) declared for the string pool.
    pub string_pool_start: u32,
    /// Value text string references are relative to: the declared far pointer in
    /// the reference corpus, or 0 for writers that store pool-relative offsets.
    pub reference_base: u32,
    pub lines: JwcSection,
    pub arcs: JwcSection,
    pub text_records: JwcSection,
    pub string_pool: JwcSection,
    pub points: JwcSection,
    pub names: JwcSection,
}

/// `pool_start` is the DOS far pointer (`segment << 16 | offset`) declared in the
/// storage CSV. Text string references carry the same far-pointer form, so the
/// pool-relative offset is the wrapping difference between the two.
pub(super) fn validate_layout(
    data: &[u8],
    counts: JwcEntityCounts,
    pool_start: u32,
    pool_length: usize,
    fixed_header_size: usize,
    unverified: &mut UnverifiedCollector,
) -> Result<JwcLayout, JwcError> {
    let mut offset = fixed_header_size;
    let mut section = |count: usize, stride: usize, field: &str| -> Result<JwcSection, JwcError> {
        let length = count
            .checked_mul(stride)
            .ok_or_else(|| JwcError::limit(offset, field, "record length overflow"))?;
        let start = offset;
        offset = offset
            .checked_add(length)
            .ok_or_else(|| JwcError::limit(offset, field, "record end overflow"))?;
        Ok(JwcSection {
            byte_offset: start,
            byte_length: length,
        })
    };
    let lines = section(counts.lines as usize, 22, "lines")?;
    let arcs = section(counts.arcs as usize, 32, "arcs")?;
    let text_records = section(counts.texts as usize, 24, "text_records")?;
    let string_pool = section(pool_length, 1, "string_pool")?;
    let points = section(counts.points as usize, 12, "points")?;
    let names = section(1, JWC_NAMES_SIZE, "names")?;
    if data.len() < offset {
        return Err(JwcError::UnexpectedEof {
            offset: data.len(),
            field: "file".into(),
            needed: offset - data.len(),
            available: 0,
        });
    }
    if data.len() > offset {
        return Err(JwcError::unsupported(
            offset,
            "file",
            "unexplained trailing bytes",
        ));
    }
    let reader = Reader::new(data);
    let pool = reader.bytes(string_pool.byte_offset, pool_length, "string_pool")?;
    // Text references normally repeat the pool's far pointer plus the string's
    // offset; some DOS writers store the offset alone while declaring a nonzero
    // pool segment. The first string starts the pool in every verified file, so
    // the first reference tells the two forms apart.
    let reference_base = match counts.texts {
        0 => pool_start,
        _ => match reader.u32(text_records.byte_offset + 16, "text.string_reference")? {
            0 if pool_start != 0 => 0,
            _ => pool_start,
        },
    };
    let mut cursor = 0;
    for index in 0..counts.texts as usize {
        let reference_offset = text_records.byte_offset + 24 * index + 16;
        let reference = reader.u32(reference_offset, "text.string_reference")?;
        let relative = reference.wrapping_sub(reference_base) as usize;
        if relative >= pool_length || relative < cursor {
            return Err(JwcError::invalid(
                reference_offset,
                "text.string_reference",
                "out-of-range or overlapping string reference",
            ));
        }
        if relative != cursor {
            return Err(JwcError::unsupported(
                reference_offset,
                "text.string_reference",
                "unexplained gap in string pool",
            ));
        }
        // A scan is confined to the declared pool and the observed text limit.
        let search_end = pool_length.min(cursor + JWC_MAX_TEXT_BYTES + 1);
        let length = pool[cursor..search_end]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| {
                if search_end - cursor > JWC_MAX_TEXT_BYTES {
                    JwcError::limit(
                        string_pool.byte_offset + cursor,
                        "text.content",
                        format!("text exceeds {JWC_MAX_TEXT_BYTES} bytes"),
                    )
                } else {
                    JwcError::invalid(
                        string_pool.byte_offset + cursor,
                        "text.content",
                        "missing NUL terminator within string pool",
                    )
                }
            })?;
        cursor += length + 1;
    }
    if cursor != pool_length {
        // Some writers declare the pool longer than its strings and leave NUL
        // bytes after the last one. They hold no text; anything else is unexplained.
        if pool[cursor..].iter().any(|&b| b != 0) {
            return Err(JwcError::unsupported(
                string_pool.byte_offset + cursor,
                "string_pool",
                "unreferenced bytes in string pool",
            ));
        }
        unverified.note(
            JWC_ATTRIBUTE_UNVERIFIED,
            "string_pool.padding",
            string_pool.byte_offset + cursor,
            format!("{} NUL byte(s)", pool_length - cursor),
        );
    }
    Ok(JwcLayout {
        fixed_header: JwcSection {
            byte_offset: 0,
            byte_length: fixed_header_size,
        },
        string_pool_start: pool_start,
        reference_base,
        lines,
        arcs,
        text_records,
        string_pool,
        points,
        names,
    })
}

impl JwcLayout {
    pub fn string_pool_start(&self) -> u32 {
        self.string_pool_start
    }
}
