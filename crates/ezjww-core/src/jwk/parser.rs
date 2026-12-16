use super::{
    header::{csv_padding_offset, ARC_SIZE, LINE_SIZE, POINT_SIZE, TEXT_SIZE},
    parse_jwk_header, JwkDocument, JwkEntity, JwkEntityData, JwkEntitySource, JwkError,
    JwkLayerAddress, JwkSection, JwkStrokeAttributes, JWK_MAX_FILE_SIZE, JWK_MAX_TEXT_BYTES,
};
use crate::{
    diagnostics::{DiagnosticDetails, JWK_ATTRIBUTE_UNVERIFIED, JWK_TRAILING_DATA},
    dos::{cp932, unverified::UnverifiedCollector},
    Coord2D, Diagnostic, TextEncoding,
};
use std::{fs::File, io::Read, path::Path};

const DEGREE: i64 = 65536;
const TURN: i64 = 360 * DEGREE;

/// All record spans are checked against the file length before iteration.
struct Record<'a> {
    offset: usize,
    bytes: &'a [u8],
}

fn records(data: &[u8], section: JwkSection, size: usize) -> impl Iterator<Item = Record<'_>> {
    let start = section.byte_offset;
    data[start..start + section.byte_length]
        .chunks_exact(size)
        .enumerate()
        .map(move |(index, bytes)| Record {
            offset: start + size * index,
            bytes,
        })
}

impl Record<'_> {
    fn field<const N: usize>(&self, at: usize) -> &[u8; N] {
        self.bytes[at..at + N]
            .try_into()
            .expect("fixed-length record field")
    }

    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes(*self.field(at))
    }

    fn real(&self, at: usize) -> Result<f64, JwkError> {
        let value = f32::from_le_bytes(*self.field(at));
        if !value.is_finite() {
            return Err(JwkError::invalid(
                self.offset + at,
                "non-finite coordinate or radius",
            ));
        }
        Ok(f64::from(value))
    }

    fn xy(&self, at: usize) -> Result<Coord2D, JwkError> {
        Ok(Coord2D::new(self.real(at)?, self.real(at + 4)?))
    }

    fn entity(&self, data: JwkEntityData) -> JwkEntity {
        JwkEntity {
            source: JwkEntitySource {
                spans: vec![JwkSection {
                    byte_offset: self.offset,
                    byte_length: self.bytes.len(),
                }],
                raw_bytes: self.bytes.to_vec(),
            },
            data,
        }
    }

    fn stroke(&self, at: usize, notes: &mut UnverifiedCollector) -> JwkStrokeAttributes {
        let attributes = JwkStrokeAttributes::from_bytes(self.field(at));
        if !(1..=9).contains(&attributes.pen_style) {
            notes.note(
                JWK_ATTRIBUTE_UNVERIFIED,
                "pen_style",
                self.offset + at,
                attributes.pen_style.to_string(),
            );
        }
        check_color(notes, self.offset + at + 1, attributes.pen_color);
        attributes
    }

    fn arc(&self, notes: &mut UnverifiedCollector) -> Result<JwkEntityData, JwkError> {
        let center = self.xy(0)?;
        let radius = self.real(8)?;
        if radius <= 0. {
            return Err(JwkError::invalid(
                self.offset + 8,
                "non-positive arc radius",
            ));
        }
        let ratio = self.u16(12);
        if ratio == 0 {
            return Err(JwkError::invalid(self.offset + 12, "zero arc flatness"));
        }
        let angle = |at| i64::from(i32::from_le_bytes(*self.field(at)));
        let (start, end, tilt) = (angle(14), angle(18), angle(22));
        // A single fixed-point unit below one turn is still a partial arc.
        let sweep = (end - start).rem_euclid(TURN);
        Ok(JwkEntityData::Arc {
            center,
            radius,
            flatness: f64::from(ratio) / 10000.,
            start_angle_degrees: start as f64 / DEGREE as f64,
            end_angle_degrees: end as f64 / DEGREE as f64,
            tilt_angle_degrees: tilt as f64 / DEGREE as f64,
            sweep_angle_degrees: if sweep == 0 {
                360.
            } else {
                sweep as f64 / DEGREE as f64
            },
            is_full_circle: sweep == 0,
            attributes: self.stroke(26, notes),
        })
    }
}

fn check_color(notes: &mut UnverifiedCollector, offset: usize, color: u8) {
    if !(1..=6).contains(&color) {
        notes.note(
            JWK_ATTRIBUTE_UNVERIFIED,
            "pen_color",
            offset,
            color.to_string(),
        );
    }
}

/// A reference identifies the next string, never an arbitrary offset in the file.
struct TextPool<'a> {
    bytes: &'a [u8],
    offset: usize,
    base: Option<u32>,
    cursor: usize,
}

impl TextPool<'_> {
    fn text(
        &mut self,
        row: &Record<'_>,
        index: usize,
        diagnostics: &mut Vec<Diagnostic>,
        notes: &mut UnverifiedCollector,
    ) -> Result<JwkEntityData, JwkError> {
        let start = row.xy(0)?;
        let end = row.xy(8)?;
        let reference = u32::from_le_bytes(*row.field(16));
        if self.base.is_none() && !matches!(reference, 0 | 0x4000_0000) {
            return Err(JwkError::unsupported(
                row.offset + 16,
                "unknown text reference base",
            ));
        }
        let base = *self.base.get_or_insert(reference);
        if reference.checked_sub(base) != Some(self.cursor as u32)
            || self.cursor >= self.bytes.len()
        {
            return Err(JwkError::invalid(
                row.offset + 16,
                "out-of-range or noncontiguous text reference",
            ));
        }
        let offset = self.offset + self.cursor;
        let remaining = &self.bytes[self.cursor..];
        let end_of_string = remaining
            .iter()
            .take(JWK_MAX_TEXT_BYTES + 1)
            .position(|&b| b == 0)
            .ok_or_else(|| {
                if remaining.len() > JWK_MAX_TEXT_BYTES {
                    JwkError::limit(offset, "text length")
                } else {
                    JwkError::invalid(offset, "missing NUL in string pool")
                }
            })?;
        let raw = &remaining[..end_of_string];
        self.cursor += raw.len() + 1;
        let text_preset = row.bytes[20];
        if !(1..=10).contains(&text_preset) {
            notes.note(
                JWK_ATTRIBUTE_UNVERIFIED,
                "text_preset",
                row.offset + 20,
                text_preset.to_string(),
            );
        }
        Ok(JwkEntityData::Text {
            start,
            end,
            text_preset,
            string_reference: reference,
            layer: JwkLayerAddress::from_packed(row.bytes[21]),
            flags_raw: row.u16(22),
            content: cp932(
                raw,
                offset,
                &format!("entities[{index}].content"),
                diagnostics,
            ),
            raw_content: raw.to_vec(),
            string_source: JwkSection {
                byte_offset: offset,
                byte_length: raw.len() + 1,
            },
        })
    }
}

pub fn parse_jwk_document(data: &[u8]) -> Result<JwkDocument, JwkError> {
    if data.len() > JWK_MAX_FILE_SIZE {
        return Err(JwkError::limit(0, "file size"));
    }
    let header = parse_jwk_header(data)?;
    let layout = header.layout;
    if data.len() < layout.declared_end {
        return Err(JwkError::invalid(data.len(), "truncated declared body"));
    }
    let counts = header.counts;
    let mut entities =
        Vec::with_capacity(counts.lines + counts.arcs + counts.points + counts.texts);
    let mut diagnostics = Vec::new();
    let mut notes = UnverifiedCollector::new();
    if let Some(offset) = csv_padding_offset(&header.raw_bytes) {
        notes.note(
            JWK_ATTRIBUTE_UNVERIFIED,
            "header.csv_terminator",
            offset,
            "space",
        );
    }
    for row in records(data, layout.lines, LINE_SIZE) {
        entities.push(row.entity(JwkEntityData::Line {
            start: row.xy(0)?,
            end: row.xy(8)?,
            attributes: row.stroke(16, &mut notes),
        }));
    }
    for row in records(data, layout.arcs, ARC_SIZE) {
        entities.push(row.entity(row.arc(&mut notes)?));
    }
    // JWK points precede the text array and string pool.
    for row in records(data, layout.points, POINT_SIZE) {
        let pen_color = row.bytes[9];
        check_color(&mut notes, row.offset + 9, pen_color);
        entities.push(row.entity(JwkEntityData::Point {
            position: row.xy(0)?,
            layer: JwkLayerAddress::from_packed(row.bytes[8]),
            pen_color,
            flags_raw: row.u16(10),
        }));
    }
    let mut pool = TextPool {
        bytes: &data[layout.string_pool.byte_offset..layout.declared_end],
        offset: layout.string_pool.byte_offset,
        base: None,
        cursor: 0,
    };
    for row in records(data, layout.text_records, TEXT_SIZE) {
        let text = pool.text(&row, entities.len(), &mut diagnostics, &mut notes)?;
        entities.push(row.entity(text));
    }
    if pool.cursor != pool.bytes.len() {
        return Err(JwkError::invalid(
            pool.offset + pool.cursor,
            "unreferenced bytes in string pool",
        ));
    }
    diagnostics.extend(notes.into_diagnostics());
    let trailing_data = (data.len() > layout.declared_end).then_some(JwkSection {
        byte_offset: layout.declared_end,
        byte_length: data.len() - layout.declared_end,
    });
    if let Some(section) = trailing_data {
        diagnostics.push(Diagnostic {
            code: JWK_TRAILING_DATA.into(),
            severity: "warning".into(),
            action: "skipped".into(),
            message: format!(
                "Skipped {} bytes after the declared JWK body at byte {}.",
                section.byte_length, section.byte_offset
            ),
            details: DiagnosticDetails::TrailingData(section),
        });
    }
    Ok(JwkDocument {
        profile_id: "fixed400_basic_v1",
        header,
        entities,
        diagnostics,
        text_encoding: TextEncoding::Cp932,
        reference_base: pool.base,
        trailing_data,
    })
}

pub fn read_jwk_document_from_file(path: impl AsRef<Path>) -> Result<JwkDocument, JwkError> {
    let file = File::open(path)?;
    if file.metadata()?.len() > JWK_MAX_FILE_SIZE as u64 {
        return Err(JwkError::limit(0, "file size"));
    }
    // Also cap the read if the file grows after the metadata check.
    let mut bytes = Vec::new();
    file.take(JWK_MAX_FILE_SIZE as u64 + 1)
        .read_to_end(&mut bytes)?;
    parse_jwk_document(&bytes)
}
