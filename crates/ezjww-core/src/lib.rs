pub mod base64;
pub mod diagnostics;
mod dos;
pub mod dxf;
mod dxf_fonts;
pub mod error;
pub mod format;
pub mod header;
mod header_layout;
pub mod jwc;
pub mod jwk;
pub use jwk::{
    convert_jwk_document, is_jwk_signature, normalize_jwk_document, normalize_jwk_document_with,
    parse_jwk_document, parse_jwk_header, read_jwk_document_from_file, read_jwk_header_from_file,
    JwkDocument, JwkDxfConversion, JwkError, JwkHeader, JwkTextSizing,
};
pub mod jws;
pub use jws::{
    convert_jws_document, is_jws_signature, parse_jws_document, parse_jws_header,
    read_jws_document_from_file, read_jws_header_from_file, JwsDocument, JwsDxfConversion,
    JwsError, JwsHeader,
};
pub mod model;
pub mod parser;
pub mod reader;
pub mod schema;
pub mod writer;

pub use writer::{to_jww_bytes, JwwWriteDocument, JwwWriteError, JwwWriteOptions};

pub use cad::{detect_file_format, parse_cad_document, read_cad_document_from_file, CadDocument};
pub use diagnostics::{
    BlockListDiagnosticDetails, DecodeDiagnostic, DecodeDiagnosticDetails, Diagnostic,
    DiagnosticDetails, EncodingDiagnosticDetails, ImageListDiagnosticDetails,
    TruncationDiagnosticDetails, BLOCK_LIST_TRUNCATED, CP932_DECODE_REPLACED,
    ENTITY_LIST_TRUNCATED, IMAGE_LIST_TRUNCATED, TEXT_ENCODING_DETECTED,
};
pub use dxf::{
    convert_document, convert_document_with_options, document_to_string,
    document_to_string_with_version, text_cell_width, write_document_to_file,
    write_document_to_file_with_version, ConvertOptions, DxfArc, DxfBlock, DxfCircle, DxfDocument,
    DxfEllipse, DxfEntity, DxfFilledPolygon, DxfInsert, DxfLayer, DxfLine, DxfLineType, DxfPoint,
    DxfSolid, DxfTargetVersion, DxfText, DxfVertex,
};
pub use error::{CadError, JwwError};
pub use format::{detect_format, CadFormat};
pub use header::{
    is_jww_signature, parse_header, read_header_from_file, JwwHeader, JwwLineTypes, JwwPalette,
    JwwPens, LayerGroupHeader, LayerHeader, LineTypePattern, PrinterPen, RandomLineType,
    SxfLineType, WidthUnit, PRINTER_PITCH_UNIT_MM,
};
pub use jwc::{
    is_jwc_signature, parse_jwc_document, parse_jwc_header, read_jwc_document_from_file,
    read_jwc_header_from_file, JwcDocument, JwcError, JwcHeader,
};
pub use model::{
    collect_entity_coordinates, collect_metadata_settings, coordinates_bbox,
    image_reference_content, metadata_setting_from_text, parse_image_reference, Arc, Block,
    BlockDef, CircleSolid, Coord2D, Dimension, EmbeddedImage, Entity, EntityBase, ImageReference,
    JwwDocument, Line, MetadataSetting, Point, Solid, Text, IMAGE_DEFAULT_EXTRA, IMAGE_TEMP_PREFIX,
    IMAGE_TEXT_PREFIX,
};
pub use parser::{
    block_def_name_map, entity_counts, parse_document, parse_document_with_diagnostics,
    read_document_from_file, read_document_from_file_with_diagnostics, resolve_block_name,
    validate_block_references, BlockReferenceValidation, ParsedJwwDocument,
};
pub use reader::{EncodingEvidence, TextContext, TextEncoding};
pub use schema::{
    jww_document_to_dto, jww_document_to_dto_with_diagnostics, parsed_jww_document_to_dto,
    BlockReferenceValidationDto, DxfDocumentDto, JwwDocumentDto,
};
pub mod cad;
