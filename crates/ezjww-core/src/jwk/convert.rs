use super::{
    JwkDocument, JwkEntityData, JwkError, JwkLayerAddress, JwkStrokeAttributes, JWK_MAX_ENTITIES,
};
use crate::{
    dxf::{char_cell_width, convert_view_with_options, ConversionLayer, ConversionView},
    Arc, ConvertOptions, Coord2D, Diagnostic, DxfDocument, DxfTargetVersion, Entity, EntityBase,
    Line, Point, Text,
};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JwkConversionReport {
    pub coordinate_space: &'static str,
    pub scale_denominator: f64,
    pub rendering_policy: &'static str,
    /// One source index per output entity, in output order.
    pub source_entity_indices: Vec<usize>,
    pub omitted_image_references: usize,
    pub omitted_empty_texts: usize,
    pub text_endpoints_adjusted: usize,
    pub max_text_endpoint_delta_mm: f64,
    pub text_markup_count: usize,
    pub diagnostics: Vec<Diagnostic>,
}

/// How a standalone view sizes text. A symbol stores a baseline and a preset
/// number for each text, never the cell size of that preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum JwkTextSizing {
    /// The Jw_cad 10.02.1 reference presets, as its batch conversion writes them.
    #[default]
    ReferencePresets,
    /// The reference preset where it spans the stored baseline. Otherwise the
    /// cell and spacing of that preset are scaled so that the text ends at the
    /// stored end.
    StoredBaseline,
}

/// A reference width within this distance of the stored baseline length keeps
/// the preset: 0.01 mm plus 0.5 % of the length, in paper millimetres.
fn spans_stored_baseline(reference: f64, stored: f64) -> bool {
    (reference - stored).abs() <= 0.01 + stored * 0.005
}

#[derive(Debug, Clone, PartialEq)]
pub struct JwkNormalizedDocument {
    pub entities: Vec<Entity>,
    pub report: JwkConversionReport,
    /// Texts whose cell was scaled to the stored baseline. Zero with
    /// [`JwkTextSizing::ReferencePresets`].
    pub texts_sized_from_baseline: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JwkDxfConversion {
    #[serde(flatten)]
    pub document: DxfDocument,
    pub jwk_conversion_report: JwkConversionReport,
}

impl JwkDxfConversion {
    pub fn to_dxf_string(&self, target: DxfTargetVersion) -> String {
        crate::dxf::document_to_string_with_adapter_metadata(&self.document, target, &[], Some(4))
    }

    pub fn write_to_file(
        &self,
        path: impl AsRef<std::path::Path>,
        target: DxfTargetVersion,
    ) -> std::io::Result<()> {
        std::fs::write(path, self.to_dxf_string(target))
    }
}

fn base(layer: JwkLayerAddress, style: u8, color: u8, flags: u16) -> EntityBase {
    EntityBase {
        layer_group: u16::from(layer.group),
        layer: u16::from(layer.layer),
        pen_style: if (1..=9).contains(&style) { style } else { 1 },
        pen_color: if (1..=6).contains(&color) {
            u16::from(color)
        } else {
            1
        },
        flag: flags & 0xfff0,
        ..EntityBase::default()
    }
}

fn stroke(a: &JwkStrokeAttributes) -> EntityBase {
    base(a.layer, a.pen_style, a.pen_color, a.flags_raw)
}

/// Jw_cad batch conversion keeps repeated 0x40 markers within the current
/// curve. Group numbers are assigned in array order, independent of layers.
#[derive(Default)]
struct CurveGroups {
    next: u32,
    open: bool,
}

impl CurveGroups {
    fn line(&mut self, flags: u16) -> u32 {
        let marker = flags & 0xc0;
        if marker == 0 {
            self.open = false;
            return 0;
        }
        if !self.open {
            self.next += 1;
        }
        self.open = marker != 0xc0;
        self.next
    }
}

// Measured Jw_cad 10.02.1 defaults (cell size, spacing, color). Only the
// preset index is stored in the symbol. Other drawing settings can differ.
const TEXT_PRESETS: [(f64, f64, u8); 10] = [
    (2., 0., 1),
    (2.5, 0., 1),
    (3., 0.5, 2),
    (4., 0.5, 2),
    (5., 0.5, 3),
    (6., 0.5, 3),
    (7., 1., 4),
    (8., 1., 4),
    (9., 1., 5),
    (10., 1., 5),
];

/// Jw_cad 10.02.1 counts each ^uX / ^dX as half a cell. For the
/// trailing spacing it looks up that *effective* length in the original
/// CP932 text. A prefix ending inside a full-width character counts as
/// ending with a half cell. Keep the control text intact for the caller.
fn text_width(content: &str, size: f64, spacing: f64) -> (f64, bool) {
    let mut cells = 0.;
    let mut last = 0.;
    let mut markup = false;
    let mut chars = content.chars();
    while let Some(ch) = chars.next() {
        last = char_cell_width(ch);
        if ch == '^' {
            let mut rest = chars.clone();
            if matches!(rest.next(), Some('u' | 'd')) && rest.next().is_some() {
                chars = rest;
                last = 0.5;
                markup = true;
            }
        }
        cells += last;
    }
    if markup && spacing != 0. {
        let mut remaining = cells;
        for ch in content.chars() {
            let width = char_cell_width(ch);
            if remaining <= width {
                last = remaining;
                break;
            }
            remaining -= width;
        }
    }
    ((size + spacing) * cells - spacing * last, markup)
}

/// Project local model coordinates to paper millimetres once, without a
/// drawing centre, insertion translation or per-layer scale adjustment.
/// Text uses [`JwkTextSizing::ReferencePresets`].
pub fn normalize_jwk_document(doc: &JwkDocument) -> Result<JwkNormalizedDocument, JwkError> {
    normalize_jwk_document_with(doc, JwkTextSizing::ReferencePresets)
}

/// [`normalize_jwk_document`] with a choice of text sizing.
pub fn normalize_jwk_document_with(
    doc: &JwkDocument,
    text_sizing: JwkTextSizing,
) -> Result<JwkNormalizedDocument, JwkError> {
    if doc.entities.len() > JWK_MAX_ENTITIES {
        return Err(JwkError::limit(200, "entity count"));
    }
    let denominator = doc.header.scale_denominator;
    let scale = denominator.recip();
    if !denominator.is_finite() || denominator <= 0. || !scale.is_finite() {
        return Err(JwkError::invalid(200, "invalid conversion scale"));
    }
    let mut entities = Vec::with_capacity(doc.entities.len());
    let mut report = JwkConversionReport {
        coordinate_space: "paper_millimeters",
        scale_denominator: denominator,
        rendering_policy: concat!(
            "Local model millimetres divided by the saved scale denominator. ",
            "Generated layer names, default pen colors and line types, and Jw_cad 10.02.1 reference text presets. ",
            "Unknown pens, styles and presets use 1. Text ends are estimated from the source direction and preset. ",
            "Inline text controls are retained literally. External images are never loaded."
        ),
        source_entity_indices: Vec::with_capacity(doc.entities.len()),
        omitted_image_references: 0,
        omitted_empty_texts: 0,
        text_endpoints_adjusted: 0,
        max_text_endpoint_delta_mm: 0.,
        text_markup_count: 0,
        diagnostics: doc.diagnostics.clone(),
    };
    let mut groups = CurveGroups::default();
    let mut texts_sized_from_baseline = 0;
    for (index, record) in doc.entities.iter().enumerate() {
        let offset = record.source.spans.first().map_or(0, |s| s.byte_offset);
        let xy = |point: &Coord2D| {
            let result = Coord2D::new(point.x * scale, point.y * scale);
            if !result.x.is_finite() || !result.y.is_finite() {
                return Err(JwkError::invalid(offset, "non-finite paper coordinate"));
            }
            Ok(result)
        };
        let entity = match &record.data {
            JwkEntityData::Line {
                start,
                end,
                attributes,
            } => {
                let (a, b) = (xy(start)?, xy(end)?);
                let mut base = stroke(attributes);
                base.group = groups.line(attributes.flags_raw);
                Entity::Line(Line {
                    base,
                    start_x: a.x,
                    start_y: a.y,
                    end_x: b.x,
                    end_y: b.y,
                })
            }
            JwkEntityData::Arc {
                center,
                radius,
                flatness,
                start_angle_degrees,
                tilt_angle_degrees,
                sweep_angle_degrees,
                is_full_circle,
                attributes,
                ..
            } => {
                let center = xy(center)?;
                let radius = radius * scale;
                if !radius.is_finite()
                    || radius <= 0.
                    || !(radius * flatness).is_finite()
                    || *flatness <= 0.
                {
                    return Err(JwkError::invalid(
                        offset,
                        "invalid paper radius or flatness",
                    ));
                }
                let valid_angles = start_angle_degrees.is_finite()
                    && tilt_angle_degrees.is_finite()
                    && *sweep_angle_degrees > 0.
                    && *sweep_angle_degrees <= 360.
                    && *is_full_circle == (*sweep_angle_degrees == 360.);
                if !valid_angles {
                    return Err(JwkError::invalid(offset, "invalid arc angles"));
                }
                Entity::Arc(Arc {
                    base: stroke(attributes),
                    center_x: center.x,
                    center_y: center.y,
                    radius,
                    flatness: *flatness,
                    start_angle: start_angle_degrees.rem_euclid(360.).to_radians(),
                    arc_angle: sweep_angle_degrees.to_radians(),
                    tilt_angle: tilt_angle_degrees.rem_euclid(360.).to_radians(),
                    is_full_circle: *is_full_circle,
                })
            }
            JwkEntityData::Point {
                position,
                layer,
                pen_color,
                flags_raw,
            } => {
                let p = xy(position)?;
                Entity::Point(Point {
                    base: base(*layer, 1, *pen_color, *flags_raw),
                    x: p.x,
                    y: p.y,
                    is_temporary: false,
                    code: 0,
                    angle: 0.,
                    scale: 0.,
                })
            }
            JwkEntityData::Text {
                start,
                end,
                layer,
                flags_raw,
                text_preset,
                content,
                ..
            } => {
                if crate::parse_image_reference(content).is_some() {
                    report.omitted_image_references += 1;
                    continue;
                }
                if content.is_empty() {
                    report.omitted_empty_texts += 1;
                    continue;
                }
                let (a, b) = (xy(start)?, xy(end)?);
                let direction = (end.y - start.y).atan2(end.x - start.x);
                let preset = if (1..=10).contains(text_preset) {
                    *text_preset
                } else {
                    1
                };
                let (mut size, mut spacing, color) = TEXT_PRESETS[usize::from(preset - 1)];
                let (width, markup) = text_width(content, size, spacing);
                report.text_markup_count += usize::from(markup);
                let stored = (b.x - a.x).hypot(b.y - a.y);
                let fit = text_sizing == JwkTextSizing::StoredBaseline
                    && stored > 0.
                    && width > 0.
                    && !spans_stored_baseline(width, stored);
                let (end_x, end_y) = if fit {
                    // One factor for the cell and the spacing keeps the
                    // proportions of the preset.
                    let factor = stored / width;
                    size *= factor;
                    spacing *= factor;
                    if !size.is_finite() || size <= 0. {
                        return Err(JwkError::invalid(offset, "invalid text baseline"));
                    }
                    texts_sized_from_baseline += 1;
                    (b.x, b.y)
                } else {
                    (a.x + width * direction.cos(), a.y + width * direction.sin())
                };
                let delta = (b.x - end_x).abs().max((b.y - end_y).abs());
                if !delta.is_finite() {
                    return Err(JwkError::invalid(offset, "invalid text endpoint"));
                }
                report.text_endpoints_adjusted += usize::from(delta > 1e-9);
                report.max_text_endpoint_delta_mm = report.max_text_endpoint_delta_mm.max(delta);
                Entity::Text(Text {
                    base: base(*layer, 1, color, *flags_raw),
                    start_x: a.x,
                    start_y: a.y,
                    end_x,
                    end_y,
                    text_type: u32::from(preset),
                    size_x: size,
                    size_y: size,
                    spacing,
                    angle: direction.to_degrees(),
                    font_name: "ＭＳ ゴシック".into(),
                    content: content.clone(),
                })
            }
        };
        if entity.base().layer_group > 15 || entity.base().layer > 15 {
            return Err(JwkError::invalid(offset, "invalid layer address"));
        }
        report.source_entity_indices.push(index);
        entities.push(entity);
    }
    Ok(JwkNormalizedDocument {
        entities,
        report,
        texts_sized_from_baseline,
    })
}

pub fn convert_jwk_document(
    doc: &JwkDocument,
    options: ConvertOptions,
) -> Result<JwkDxfConversion, JwkError> {
    if options.max_block_nesting == 0
        || !options.text_em_scale.is_finite()
        || options.text_em_scale <= 0.
    {
        return Err(JwkError::invalid(0, "invalid DXF conversion options"));
    }
    let normalized = normalize_jwk_document(doc)?;
    // A positive finite divisor can still overflow the DXF text height.
    if normalized.entities.iter().any(|entity| {
        matches!(entity, Entity::Text(t) if !(t.size_y / options.text_em_scale).is_finite())
    }) {
        return Err(JwkError::invalid(0, "non-finite DXF text height"));
    }
    let layers = [[ConversionLayer {
        name: "",
        frozen: false,
        locked: false,
    }; 16]; 16];
    let mut document = convert_view_with_options(
        &ConversionView {
            entities: &normalized.entities,
            block_defs: &[],
            layers: &layers,
            palette: None,
            line_types: None,
            pens: None,
            is_metadata_text: |_| false,
            include_temporary_points: false,
        },
        // No inserts in the supported layout. Keep exact ellipse parameters.
        ConvertOptions {
            explode_inserts: false,
            ..options
        },
    );
    document.unsupported_entities.extend(std::iter::repeat_n(
        "IMAGE_REFERENCE".to_string(),
        normalized.report.omitted_image_references,
    ));
    Ok(JwkDxfConversion {
        document,
        jwk_conversion_report: normalized.report,
    })
}

#[cfg(test)]
mod tests {
    use super::text_width;

    #[test]
    fn preset_three_spacing_matches_native_symbol_conversion() {
        for (s, expected, markup) in [
            ("配管A12", 12., false),
            ("A^u", 5., false),
            ("A^u２", 3.25, true),
            ("A^d２Ｂ", 6.75, true),
            ("A^u２B", 5., true),
            ("Ａ^u２^u３Ｃ", 10., true),
            ("A^u2ＢＣ", 10., true),
            ("^u２", 1.5, true),
        ] {
            assert_eq!(text_width(s, 3., 0.5), (expected, markup), "{s:?}");
        }
    }
}
