use super::{JwkEntitySource, JwkHeader, JwkLayerAddress, JwkSection, JwkStrokeAttributes};
use crate::{Coord2D, Diagnostic, TextEncoding};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JwkEntityData {
    Line {
        start: Coord2D,
        end: Coord2D,
        attributes: JwkStrokeAttributes,
    },
    /// The file stores endpoints and tilt in degrees × 65536. Preserve
    /// unwrapped values, including negative angles and explicit full turns.
    Arc {
        center: Coord2D,
        radius: f64,
        flatness: f64,
        start_angle_degrees: f64,
        end_angle_degrees: f64,
        tilt_angle_degrees: f64,
        sweep_angle_degrees: f64,
        is_full_circle: bool,
        attributes: JwkStrokeAttributes,
    },
    Point {
        position: Coord2D,
        layer: JwkLayerAddress,
        pen_color: u8,
        flags_raw: u16,
    },
    Text {
        start: Coord2D,
        end: Coord2D,
        layer: JwkLayerAddress,
        flags_raw: u16,
        text_preset: u8,
        string_reference: u32,
        content: String,
        /// Original CP932 bytes without the terminator.
        raw_content: Vec<u8>,
        /// Separate absolute span including the NUL terminator.
        string_source: JwkSection,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JwkEntity {
    pub source: JwkEntitySource,
    #[serde(flatten)]
    pub data: JwkEntityData,
}

impl JwkEntity {
    pub fn entity_type(&self) -> &'static str {
        match self.data {
            JwkEntityData::Line { .. } => "LINE",
            JwkEntityData::Arc {
                is_full_circle: true,
                ..
            } => "CIRCLE",
            JwkEntityData::Arc { .. } => "ARC",
            JwkEntityData::Point { .. } => "POINT",
            JwkEntityData::Text { .. } => "TEXT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JwkDocument {
    pub profile_id: &'static str,
    pub header: JwkHeader,
    /// Local model millimetres in the original order (lines, arcs, points, texts).
    pub entities: Vec<JwkEntity>,
    pub text_encoding: TextEncoding,
    pub reference_base: Option<u32>,
    pub trailing_data: Option<JwkSection>,
    pub diagnostics: Vec<Diagnostic>,
}

impl JwkDocument {
    pub fn entity_counts(&self) -> BTreeMap<&'static str, usize> {
        let mut counts = BTreeMap::new();
        for entity in &self.entities {
            *counts.entry(entity.entity_type()).or_default() += 1;
        }
        counts
    }
}
