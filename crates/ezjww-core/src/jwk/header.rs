use super::{JwkError, JwkSection, JWK_MAX_ENTITIES, JWK_MAX_FILE_SIZE, JWK_MAX_TEXT_POOL_BYTES};
use serde::Serialize;
use std::{fs::File, io::Read, path::Path};

pub const JWK_SIGNATURE: &[u8; 12] = b"jw_cad(c)sym";
pub const JWK_HEADER_SIZE: usize = 400;
pub(super) const LINE_SIZE: usize = 22;
pub(super) const ARC_SIZE: usize = 32;
pub(super) const POINT_SIZE: usize = 12;
pub(super) const TEXT_SIZE: usize = 24;

pub fn is_jwk_signature(data: &[u8]) -> bool {
    data.starts_with(JWK_SIGNATURE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct JwkEntityCounts {
    pub lines: usize,
    pub arcs: usize,
    pub points: usize,
    pub texts: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct JwkLayout {
    pub lines: JwkSection,
    pub arcs: JwkSection,
    pub points: JwkSection,
    pub text_records: JwkSection,
    pub string_pool: JwkSection,
    pub declared_end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JwkHeader {
    /// No version field has been identified in this layout.
    pub source_version: Option<u32>,
    pub counts: JwkEntityCounts,
    /// Three display hints. The insertion origin is already at (0, 0).
    pub preview: [f64; 3],
    pub scale_denominator: f64,
    pub layout: JwkLayout,
    /// Includes the two uninterpreted 32-byte slots at offsets 40 and 72.
    pub raw_bytes: Vec<u8>,
}

fn layout(counts: JwkEntityCounts, pool_bytes: usize) -> Result<JwkLayout, JwkError> {
    let mut offset = JWK_HEADER_SIZE;
    let mut section = |count: usize, size: usize| {
        let byte_offset = offset;
        let byte_length = count
            .checked_mul(size)
            .ok_or_else(|| JwkError::limit(200, "record length overflow"))?;
        offset = offset
            .checked_add(byte_length)
            .ok_or_else(|| JwkError::limit(200, "section end overflow"))?;
        Ok::<_, JwkError>(JwkSection {
            byte_offset,
            byte_length,
        })
    };
    let layout = JwkLayout {
        lines: section(counts.lines, LINE_SIZE)?,
        arcs: section(counts.arcs, ARC_SIZE)?,
        points: section(counts.points, POINT_SIZE)?,
        text_records: section(counts.texts, TEXT_SIZE)?,
        string_pool: section(pool_bytes, 1)?,
        declared_end: offset,
    };
    if layout.declared_end > JWK_MAX_FILE_SIZE {
        return Err(JwkError::limit(200, "declared file size"));
    }
    Ok(layout)
}

/// Length of the CSV in the second header line. The fields end at a NUL
/// followed by space padding, or at the space padding itself.
fn csv_end(csv: &[u8]) -> Result<usize, JwkError> {
    let (fields, padding) = match csv.iter().position(|&b| b == 0) {
        Some(nul) => (&csv[..nul], nul + 1),
        None => (csv, csv.len()),
    };
    if csv[padding..].iter().any(|&b| b != b' ') {
        return Err(JwkError::unsupported(
            200 + padding,
            "unexpected CSV padding",
        ));
    }
    let end = fields.len() - fields.iter().rev().take_while(|&&b| b == b' ').count();
    if end == csv.len() {
        return Err(JwkError::invalid(200, "missing CSV terminator"));
    }
    Ok(end)
}

/// File offset of the space that ends the CSV of a validated header, when no
/// NUL directly follows its last field.
pub(super) fn csv_padding_offset(header: &[u8]) -> Option<usize> {
    let csv = &header[200..399];
    let end = csv_end(csv).ok()?;
    (csv[end] != 0).then_some(200 + end)
}

/// Validate the two 200-byte header lines and compute bounded section ranges.
/// Only document reads require the corresponding body and validate its contents.
pub fn parse_jwk_header(data: &[u8]) -> Result<JwkHeader, JwkError> {
    if !is_jwk_signature(data) {
        return Err(JwkError::invalid(0, "expected jw_cad(c)sym signature"));
    }
    let bytes = data
        .get(..JWK_HEADER_SIZE)
        .ok_or_else(|| JwkError::invalid(data.len(), "truncated 400-byte header"))?;
    if bytes[12..39] != [b'.'; 27] || bytes[39] != 0 {
        return Err(JwkError::unsupported(12, "signature variant"));
    }
    if bytes[104..199] != [b' '; 95] {
        return Err(JwkError::unsupported(104, "unexpected first-line padding"));
    }
    for i in [199, 399] {
        if bytes[i] != b'\n' {
            return Err(JwkError::invalid(i, "expected LF"));
        }
    }
    let csv = &bytes[200..399];
    let end = csv_end(csv)?;
    let csv = std::str::from_utf8(&csv[..end])
        .map_err(|e| JwkError::invalid(200 + e.valid_up_to(), "invalid header CSV"))?;
    let mut fields = csv.split(',');
    let mut offset = 200;
    let mut next = || {
        let start = offset;
        let value = fields
            .next()
            .ok_or_else(|| JwkError::invalid(200, "expected nine CSV fields"))?;
        offset += value.len() + 1;
        Ok::<_, JwkError>((start, value))
    };
    let count = |(start, text): (usize, &str)| {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(JwkError::invalid(start, "expected a nonnegative integer"));
        }
        text.parse::<usize>()
            .map_err(|_| JwkError::limit(start, "count overflow"))
    };
    let number = |(start, text): (usize, &str)| {
        text.parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| JwkError::invalid(start, "expected a finite number"))
    };
    let counts = JwkEntityCounts {
        lines: count(next()?)?,
        arcs: count(next()?)?,
        points: count(next()?)?,
        texts: count(next()?)?,
    };
    let total = [counts.lines, counts.arcs, counts.points, counts.texts]
        .into_iter()
        .try_fold(0usize, usize::checked_add);
    if !matches!(total, Some(n) if n <= JWK_MAX_ENTITIES) {
        return Err(JwkError::limit(200, "entity count"));
    }
    let preview = [number(next()?)?, number(next()?)?, number(next()?)?];
    let pool_field = next()?;
    let pool_bytes = count(pool_field)?;
    if pool_bytes > JWK_MAX_TEXT_POOL_BYTES {
        return Err(JwkError::limit(pool_field.0, "string pool size"));
    }
    if pool_bytes < counts.texts || (counts.texts == 0 && pool_bytes != 0) {
        return Err(JwkError::invalid(
            pool_field.0,
            "text count and string pool size disagree",
        ));
    }
    let scale_field = next()?;
    let scale_denominator = number(scale_field)?;
    if scale_denominator <= 0. {
        return Err(JwkError::invalid(
            scale_field.0,
            "expected a positive scale denominator",
        ));
    }
    if fields.next().is_some() {
        return Err(JwkError::unsupported(offset, "extra CSV field"));
    }
    Ok(JwkHeader {
        source_version: None,
        counts,
        preview,
        scale_denominator,
        layout: layout(counts, pool_bytes)?,
        raw_bytes: bytes.to_vec(),
    })
}

pub fn read_jwk_header_from_file(path: impl AsRef<Path>) -> Result<JwkHeader, JwkError> {
    let mut bytes = Vec::with_capacity(JWK_HEADER_SIZE);
    File::open(path)?
        .take(JWK_HEADER_SIZE as u64)
        .read_to_end(&mut bytes)?;
    parse_jwk_header(&bytes)
}
