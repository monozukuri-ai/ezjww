use std::collections::BTreeMap;

use serde::{ser::SerializeMap, Serialize, Serializer};

use crate::diagnostics::DecodeDiagnostic;
use crate::dxf::DxfDocument;
use crate::header::JwwHeader;
use crate::model::{collect_metadata_settings, BlockDef, JwwDocument, MetadataSetting};
use crate::parser::{
    block_def_name_map, entity_counts, validate_block_references, ParsedJwwDocument,
};
use crate::reader::TextEncoding;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockReferenceValidationDto {
    pub total_references: usize,
    pub resolved_references: usize,
    pub unresolved_def_numbers: Vec<u32>,
    pub has_unresolved: bool,
}

#[derive(Debug, Serialize)]
pub struct JwwDocumentDto<'a> {
    pub header: &'a JwwHeader,
    pub entities: &'a [crate::model::Entity],
    pub metadata_settings: Vec<MetadataSetting>,
    pub block_defs: &'a [BlockDef],
    pub images: &'a [crate::model::EmbeddedImage],
    #[serde(serialize_with = "serialize_block_def_names")]
    pub block_def_names: BTreeMap<u32, String>,
    pub entity_counts: BTreeMap<String, usize>,
    pub validation: BlockReferenceValidationDto,
    pub diagnostics: &'a [DecodeDiagnostic],
    /// `cp932` unless the file's ANSI strings were read as UTF-8.
    pub text_encoding: TextEncoding,
}

pub type DxfDocumentDto = DxfDocument;

// JSON already represents these keys as strings. Make that explicit for the
// WASM serializer, which otherwise rejects nonempty numeric-key object maps.
fn serialize_block_def_names<S: Serializer>(
    names: &BTreeMap<u32, String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(names.len()))?;
    for (number, name) in names {
        map.serialize_entry(&number.to_string(), name)?;
    }
    map.end()
}

/// Source JWC records and counts; no synthetic JWW header or block metadata.
#[derive(Debug, Serialize)]
pub struct JwcDocumentDto<'a> {
    #[serde(flatten)]
    pub document: &'a crate::JwcDocument,
    pub entity_counts: BTreeMap<&'static str, usize>,
}

pub fn jwc_document_to_dto(document: &crate::JwcDocument) -> JwcDocumentDto<'_> {
    JwcDocumentDto {
        document,
        entity_counts: document.entity_counts(),
    }
}

#[derive(Debug, Serialize)]
pub struct JwkDocumentDto<'a> {
    #[serde(flatten)]
    pub document: &'a crate::JwkDocument,
    pub entity_counts: BTreeMap<&'static str, usize>,
}

pub fn jwk_document_to_dto(document: &crate::JwkDocument) -> JwkDocumentDto<'_> {
    JwkDocumentDto {
        document,
        entity_counts: document.entity_counts(),
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "format", content = "document", rename_all = "lowercase")]
pub enum CadDocumentDto<'a> {
    Jww(JwwDocumentDto<'a>),
    Jwc(JwcDocumentDto<'a>),
    Jws(JwsDocumentDto<'a>),
    Jwk(JwkDocumentDto<'a>),
}

pub fn cad_document_to_dto(document: &crate::CadDocument) -> CadDocumentDto<'_> {
    match document {
        crate::CadDocument::Jww(parsed) => CadDocumentDto::Jww(parsed_jww_document_to_dto(parsed)),
        crate::CadDocument::Jwc(doc) => CadDocumentDto::Jwc(jwc_document_to_dto(doc)),
        crate::CadDocument::Jwk(doc) => CadDocumentDto::Jwk(jwk_document_to_dto(doc)),
        crate::CadDocument::Jws(doc) => CadDocumentDto::Jws(jws_document_to_dto(doc)),
    }
}

/// JWC-only optional metadata added to the existing DXF document shape. Keep
/// width factors available to renderers without changing the JWW entity DTO.
#[derive(Debug, Serialize)]
pub struct JwcDxfDocumentDto<'a> {
    #[serde(flatten)]
    pub document: &'a DxfDocument,
    pub jwc_conversion_report: &'a crate::jwc::JwcConversionReport,
    pub text_width_factors: &'a [f64],
}

pub fn jwc_dxf_document_to_dto(conversion: &crate::jwc::JwcDxfConversion) -> JwcDxfDocumentDto<'_> {
    JwcDxfDocumentDto {
        document: &conversion.document,
        jwc_conversion_report: &conversion.report,
        text_width_factors: &conversion.text_width_factors,
    }
}

pub fn jww_document_to_dto(document: &JwwDocument) -> JwwDocumentDto<'_> {
    jww_document_to_dto_with_diagnostics(document, &[])
}

/// The DTO of a parsed file, including which text encoding its strings used.
pub fn parsed_jww_document_to_dto(parsed: &ParsedJwwDocument) -> JwwDocumentDto<'_> {
    let mut dto = jww_document_to_dto_with_diagnostics(&parsed.document, &parsed.diagnostics);
    dto.text_encoding = parsed.text_encoding;
    dto
}

pub fn jww_document_to_dto_with_diagnostics<'a>(
    document: &'a JwwDocument,
    diagnostics: &'a [DecodeDiagnostic],
) -> JwwDocumentDto<'a> {
    let block_def_names = block_def_name_map(&document.block_defs)
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let entity_counts = entity_counts(&document.entities)
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect::<BTreeMap<_, _>>();
    let validation = validate_block_references(document);

    JwwDocumentDto {
        header: &document.header,
        entities: &document.entities,
        metadata_settings: collect_metadata_settings(&document.entities),
        block_defs: &document.block_defs,
        images: &document.images,
        block_def_names,
        entity_counts,
        validation: BlockReferenceValidationDto {
            total_references: validation.total_references,
            resolved_references: validation.resolved_references,
            has_unresolved: validation.has_unresolved(),
            unresolved_def_numbers: validation.unresolved_def_numbers,
        },
        diagnostics,
        text_encoding: TextEncoding::Cp932,
    }
}

#[derive(Debug, Serialize)]
pub struct JwsDocumentDto<'a> {
    #[serde(flatten)]
    pub document: &'a crate::JwsDocument,
    pub entity_counts: BTreeMap<String, usize>,
    #[serde(serialize_with = "serialize_block_def_names")]
    pub block_def_names: BTreeMap<u32, String>,
    pub validation: BlockReferenceValidationDto,
    pub metadata_settings: Vec<MetadataSetting>,
}
pub fn jws_document_to_dto(doc: &crate::JwsDocument) -> JwsDocumentDto<'_> {
    let v = doc.validate_block_references();
    JwsDocumentDto {
        document: doc,
        entity_counts: entity_counts(&doc.entities)
            .into_iter()
            .map(|(k, v)| (k.into(), v))
            .collect(),
        block_def_names: block_def_name_map(&doc.block_defs).into_iter().collect(),
        validation: BlockReferenceValidationDto {
            total_references: v.total_references,
            resolved_references: v.resolved_references,
            has_unresolved: v.has_unresolved(),
            unresolved_def_numbers: v.unresolved_def_numbers,
        },
        metadata_settings: collect_metadata_settings(&doc.entities),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::dxf::{DxfEntity, DxfInsert};
    use crate::header::{JwwHeader, LayerGroupHeader, LayerHeader};
    use crate::model::{Dimension, Entity, EntityBase, JwwDocument, Line, Point, Text};

    use super::jww_document_to_dto;

    #[test]
    fn serializes_jww_entity_as_flat_tagged_object() {
        let entity = Entity::Line(Line {
            base: EntityBase::default(),
            start_x: 1.0,
            start_y: 2.0,
            end_x: 3.0,
            end_y: 4.0,
        });

        let value = serde_json::to_value(entity).unwrap();

        assert_eq!(value["type"], "LINE");
        assert_eq!(value["start_x"], 1.0);
        assert!(value.get("Line").is_none());
        assert!(value["base"].is_object());
    }

    #[test]
    fn serializes_dimension_nested_payloads_with_base() {
        let base = EntityBase::default();
        let line = Line {
            base,
            start_x: 1.0,
            start_y: 2.0,
            end_x: 3.0,
            end_y: 4.0,
        };
        let text = Text {
            base,
            start_x: 5.0,
            start_y: 6.0,
            end_x: 7.0,
            end_y: 8.0,
            text_type: 1,
            size_x: 2.5,
            size_y: 3.5,
            spacing: 0.5,
            angle: 0.0,
            font_name: "Gothic".to_string(),
            content: "1000".to_string(),
        };
        let point = Point {
            base,
            x: 9.0,
            y: 10.0,
            is_temporary: false,
            code: 0,
            angle: 0.0,
            scale: 0.0,
        };
        let entity = Entity::Dimension(Dimension {
            base,
            line: line.clone(),
            text,
            sxf_mode: Some(2),
            aux_lines: vec![line],
            aux_points: vec![point],
        });

        let value = serde_json::to_value(entity).unwrap();

        assert_eq!(value["type"], "DIMENSION");
        assert_eq!(value["sxf_mode"], 2);
        assert!(value["line"].get("base").is_some());
        assert!(value["text"].get("base").is_some());
        assert!(value["aux_lines"][0].get("base").is_some());
        assert!(value["aux_points"][0].get("base").is_some());
    }

    #[test]
    fn jww_document_dto_includes_python_metadata_fields() {
        let doc = JwwDocument {
            header: empty_header(),
            entities: vec![Entity::Line(Line {
                base: EntityBase::default(),
                start_x: 1.0,
                start_y: 2.0,
                end_x: 3.0,
                end_y: 4.0,
            })],
            block_defs: Vec::new(),
            images: Vec::new(),
        };

        let value = serde_json::to_value(jww_document_to_dto(&doc)).unwrap();

        assert!(value["header"].is_object());
        assert_eq!(value["entities"][0]["type"], "LINE");
        assert_eq!(value["metadata_settings"], json!([]));
        assert_eq!(value["block_defs"], json!([]));
        assert_eq!(value["entity_counts"]["LINE"], 1);
        assert_eq!(value["validation"]["has_unresolved"], false);
        assert!(value["block_def_names"].is_object());
        assert_eq!(value["diagnostics"], json!([]));
        assert_eq!(value["text_encoding"], "cp932");
    }

    #[test]
    fn serializes_dxf_entity_as_flat_tagged_object() {
        let entity = DxfEntity::Insert(DxfInsert {
            layer: "#lv0".to_string(),
            color: 7,
            line_type: "CONTINUOUS".to_string(),
            block_name: "BLK".to_string(),
            x: 1.0,
            y: 2.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
        });

        let value = serde_json::to_value(entity).unwrap();

        assert_eq!(value["type"], "INSERT");
        assert_eq!(value["block_name"], "BLK");
        assert!(value.get("Insert").is_none());
    }

    fn empty_header() -> JwwHeader {
        JwwHeader {
            version: 600,
            memo: String::new(),
            paper_size: 0,
            write_layer_group: 0,
            layer_groups: std::array::from_fn(|_| LayerGroupHeader {
                layers: std::array::from_fn(|_| LayerHeader::default()),
                ..LayerGroupHeader::default()
            }),
            palette: None,
            line_types: None,
            pens: None,
            text_presets: None,
        }
    }
}
