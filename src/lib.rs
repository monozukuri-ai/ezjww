// PyO3's proc macros can trigger this lint on `PyResult` signatures.
#![allow(clippy::useless_conversion)]

mod jwc_bindings;
mod jwk_bindings;
mod jws_bindings;
mod jww_bindings;

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read;

pub use ezjww_core::{
    block_def_name_map, collect_entity_coordinates, collect_metadata_settings, convert_document,
    convert_document_with_options, coordinates_bbox, document_to_string,
    document_to_string_with_version, entity_counts, is_jww_signature, jww_document_to_dto,
    parse_document, parse_header, read_document_from_file,
    read_document_from_file_with_diagnostics, read_header_from_file, resolve_block_name,
    validate_block_references, write_document_to_file, write_document_to_file_with_version, Arc,
    Block, BlockDef, BlockReferenceValidation, BlockReferenceValidationDto, CircleSolid,
    ConvertOptions, Coord2D, DecodeDiagnostic, DiagnosticDetails, Dimension, DxfArc, DxfBlock,
    DxfCircle, DxfDocument, DxfDocumentDto, DxfEllipse, DxfEntity, DxfFilledPolygon, DxfInsert,
    DxfLayer, DxfLine, DxfPoint, DxfSolid, DxfTargetVersion, DxfText, DxfVertex, Entity,
    EntityBase, JwwDocument, JwwDocumentDto, JwwError, JwwHeader, JwwLineTypes, JwwPalette,
    JwwPens, LayerGroupHeader, LayerHeader, Line, LineTypePattern, MetadataSetting, Point,
    PrinterPen, Solid, Text,
};
use pyo3::exceptions::{PyIOError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

#[pyfunction]
fn hello_from_bin() -> String {
    "Hello from ezjww!".to_string()
}

#[pyfunction]
fn is_jww_file(path: &str) -> PyResult<bool> {
    let mut file = File::open(path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    let mut signature = [0_u8; 8];
    match file.read_exact(&mut signature) {
        Ok(()) => Ok(is_jww_signature(&signature)),
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(err) => Err(PyIOError::new_err(err.to_string())),
    }
}

#[pyfunction]
fn read_header(py: Python<'_>, path: &str) -> PyResult<PyObject> {
    let header = read_header_from_file(path).map_err(to_py_err)?;
    Ok(header_to_pydict(py, &header)?.unbind().into())
}

#[pyfunction]
fn read_document(py: Python<'_>, path: &str) -> PyResult<PyObject> {
    let parsed = read_document_from_file_with_diagnostics(path).map_err(to_py_err)?;
    document_to_pyobject(
        py,
        &parsed.document,
        &parsed.diagnostics,
        parsed.text_encoding,
    )
}

fn document_to_pyobject(
    py: Python<'_>,
    document: &JwwDocument,
    diagnostics: &[DecodeDiagnostic],
    text_encoding: ezjww_core::TextEncoding,
) -> PyResult<PyObject> {
    document_parts_to_pyobject(
        py,
        header_to_pydict(py, &document.header)?.unbind().into(),
        &document.entities,
        &document.block_defs,
        &document.images,
        diagnostics,
        &validate_block_references(document),
        text_encoding,
    )
}
#[allow(clippy::too_many_arguments)]
fn document_parts_to_pyobject(
    py: Python<'_>,
    header: PyObject,
    entities: &[Entity],
    block_defs: &[BlockDef],
    images: &[ezjww_core::EmbeddedImage],
    decode_diagnostics: &[DecodeDiagnostic],
    validation: &BlockReferenceValidation,
    text_encoding: ezjww_core::TextEncoding,
) -> PyResult<PyObject> {
    let out = PyDict::new_bound(py);
    out.set_item("header", header)?;

    let block_name_map = block_def_name_map(block_defs);

    let py_entities = PyList::empty_bound(py);
    for entity in entities {
        py_entities.append(entity_to_pydict(py, entity, &block_name_map)?)?;
    }
    out.set_item("entities", py_entities)?;

    let metadata_settings = PyList::empty_bound(py);
    for setting in collect_metadata_settings(entities) {
        metadata_settings.append(metadata_setting_to_pydict(py, &setting)?)?;
    }
    out.set_item("metadata_settings", metadata_settings)?;

    let py_blocks = PyList::empty_bound(py);
    for block_def in block_defs {
        py_blocks.append(block_def_to_pydict(py, block_def, &block_name_map)?)?;
    }
    out.set_item("block_defs", py_blocks)?;
    out.set_item(
        "block_def_names",
        block_def_names_to_pydict(py, &block_name_map)?,
    )?;
    let py_images = PyList::empty_bound(py);
    for image in images {
        let item = PyDict::new_bound(py);
        item.set_item("name", &image.name)?;
        item.set_item("data", PyBytes::new_bound(py, &image.data))?;
        item.set_item("compressed", image.is_compressed())?;
        py_images.append(item)?;
    }
    out.set_item("images", py_images)?;

    let counts = entity_counts_to_pydict(py, entity_counts(entities))?;
    out.set_item("entity_counts", counts)?;
    out.set_item(
        "validation",
        block_reference_validation_to_pydict(py, validation)?,
    )?;

    let diagnostics = PyList::empty_bound(py);
    for diagnostic in decode_diagnostics {
        diagnostics.append(decode_diagnostic_to_pydict(py, diagnostic)?)?;
    }
    out.set_item("diagnostics", diagnostics)?;
    out.set_item("text_encoding", text_encoding.as_str())?;

    Ok(out.unbind().into())
}

/// Conversion options for the four DXF entry points, rejecting a scale that cannot divide a text height.
/// Without the check a caller gets unusable geometry instead of an error, and `Drawing`'s DXF cache -- keyed on this value -- would miss a NaN key forever.
fn convert_options(
    explode_inserts: bool,
    max_block_nesting: usize,
    text_em_scale: f64,
) -> PyResult<ConvertOptions> {
    if !text_em_scale.is_finite() || text_em_scale <= 0.0 {
        return Err(PyValueError::new_err(
            "text_em_scale must be a positive finite number",
        ));
    }
    Ok(ConvertOptions {
        explode_inserts,
        max_block_nesting,
        text_em_scale,
    })
}

#[pyfunction(signature = (path, explode_inserts=false, max_block_nesting=32, text_em_scale=1.0, *, jwc_coordinates="paper_millimeters"))]
fn read_dxf_document(
    py: Python<'_>,
    path: &str,
    explode_inserts: bool,
    max_block_nesting: usize,
    text_em_scale: f64,
    jwc_coordinates: &str,
) -> PyResult<PyObject> {
    let options = convert_options(explode_inserts, max_block_nesting, text_em_scale)?;
    let format = jwc_bindings::detect_file_format(path)?;
    if format == Some("jwc") {
        return jwc_bindings::dxf_document(py, path, options, jwc_coordinates);
    }
    if format == Some("jwk") {
        return jwc_bindings::to_python(py, &jwk_bindings::convert(path, options)?);
    }
    if format == Some("jws") {
        return jwc_bindings::to_python(py, &jws_bindings::convert(path, options)?);
    }
    let document = read_document_from_file(path).map_err(to_py_err)?;
    let dxf_document = convert_document_with_options(&document, options);
    Ok(dxf_document_to_pydict(py, &dxf_document)?.unbind().into())
}

#[pyfunction(signature = (path, explode_inserts=false, max_block_nesting=32, target_version="AC1015", text_em_scale=1.0, *, jwc_coordinates="paper_millimeters"))]
fn read_dxf_string(
    path: &str,
    explode_inserts: bool,
    max_block_nesting: usize,
    target_version: &str,
    text_em_scale: f64,
    jwc_coordinates: &str,
) -> PyResult<String> {
    let target_version = parse_dxf_target_version(target_version)?;
    let options = convert_options(explode_inserts, max_block_nesting, text_em_scale)?;
    let format = jwc_bindings::detect_file_format(path)?;
    if format == Some("jwc") {
        return Ok(
            jwc_bindings::convert(path, options, jwc_coordinates)?.to_dxf_string(target_version)
        );
    }
    if format == Some("jwk") {
        return Ok(jwk_bindings::convert(path, options)?.to_dxf_string(target_version));
    }
    if format == Some("jws") {
        return Ok(jws_bindings::convert(path, options)?.to_dxf_string(target_version));
    }
    let document = read_document_from_file(path).map_err(to_py_err)?;
    let dxf_document = convert_document_with_options(&document, options);
    Ok(document_to_string_with_version(
        &dxf_document,
        target_version,
    ))
}

#[pyfunction(signature = (path, output_path, explode_inserts=false, max_block_nesting=32, target_version="AC1015", text_em_scale=1.0, *, jwc_coordinates="paper_millimeters"))]
fn write_dxf(
    path: &str,
    output_path: &str,
    explode_inserts: bool,
    max_block_nesting: usize,
    target_version: &str,
    text_em_scale: f64,
    jwc_coordinates: &str,
) -> PyResult<()> {
    let target_version = parse_dxf_target_version(target_version)?;
    let options = convert_options(explode_inserts, max_block_nesting, text_em_scale)?;
    let format = jwc_bindings::detect_file_format(path)?;
    if format == Some("jwc") {
        return jwc_bindings::convert(path, options, jwc_coordinates)?
            .write_to_file(output_path, target_version)
            .map_err(|e| PyIOError::new_err(e.to_string()));
    }
    if format == Some("jwk") {
        return jwk_bindings::convert(path, options)?
            .write_to_file(output_path, target_version)
            .map_err(|e| PyIOError::new_err(e.to_string()));
    }
    if format == Some("jws") {
        return jws_bindings::convert(path, options)?
            .write_to_file(output_path, target_version)
            .map_err(|e| PyIOError::new_err(e.to_string()));
    }
    let document = read_document_from_file(path).map_err(to_py_err)?;
    let dxf_document = convert_document_with_options(&document, options);
    write_document_to_file_with_version(&dxf_document, output_path, target_version)
        .map_err(|err| PyIOError::new_err(err.to_string()))?;
    Ok(())
}

#[pyfunction(signature = (path, output_path, explode_inserts=false, max_block_nesting=32, target_version="AC1015", text_em_scale=1.0, *, jwc_coordinates="paper_millimeters"))]
#[allow(clippy::too_many_arguments)] // Preserve the existing Python argument positions.
fn write_dxf_with_report(
    py: Python<'_>,
    path: &str,
    output_path: &str,
    explode_inserts: bool,
    max_block_nesting: usize,
    target_version: &str,
    text_em_scale: f64,
    jwc_coordinates: &str,
) -> PyResult<PyObject> {
    let target_version = parse_dxf_target_version(target_version)?;
    let options = convert_options(explode_inserts, max_block_nesting, text_em_scale)?;
    let format = jwc_bindings::detect_file_format(path)?;
    if format == Some("jwc") {
        return jwc_bindings::write_report(
            py,
            path,
            output_path,
            options,
            jwc_coordinates,
            target_version,
        );
    }
    if format == Some("jwk") {
        return jwk_bindings::write_report(py, path, output_path, options, target_version);
    }
    if format == Some("jws") {
        return jws_bindings::write_report(py, path, output_path, options, target_version);
    }
    let parsed = read_document_from_file_with_diagnostics(path).map_err(to_py_err)?;
    let document = &parsed.document;
    let validation = validate_block_references(document);
    let dxf_document = convert_document_with_options(document, options);
    write_document_to_file_with_version(&dxf_document, output_path, target_version)
        .map_err(|err| PyIOError::new_err(err.to_string()))?;

    let out = PyDict::new_bound(py);
    out.set_item("target_version", target_version.acad_version())?;
    out.set_item("source_version", document.header.version)?;
    out.set_item("source_entities", document.entities.len())?;
    out.set_item(
        "source_entity_counts",
        entity_counts_to_pydict(py, entity_counts(&document.entities))?,
    )?;
    out.set_item("source_block_definitions", document.block_defs.len())?;
    out.set_item(
        "source_block_entities",
        document
            .block_defs
            .iter()
            .map(|block| block.entities.len())
            .sum::<usize>(),
    )?;
    out.set_item(
        "all_source_entity_counts",
        all_jww_entity_counts_to_pydict(py, document)?,
    )?;
    out.set_item("converted_entities", dxf_document.entities.len())?;
    out.set_item(
        "converted_block_entities",
        dxf_document
            .blocks
            .iter()
            .map(|block| block.entities.len())
            .sum::<usize>(),
    )?;
    out.set_item(
        "converted_entity_counts",
        dxf_entity_counts_to_pydict(py, &dxf_document)?,
    )?;
    out.set_item(
        "unsupported_entity_counts",
        unsupported_entity_counts_to_pydict(py, &dxf_document.unsupported_entities)?,
    )?;
    out.set_item(
        "normalized_layer_names",
        normalized_layer_name_count(document, &dxf_document),
    )?;
    out.set_item(
        "normalized_block_names",
        normalized_block_name_count(&document.block_defs, &dxf_document),
    )?;

    let diagnostics = PyList::empty_bound(py);
    for diagnostic in &parsed.diagnostics {
        diagnostics.append(decode_diagnostic_to_pydict(py, diagnostic)?)?;
    }
    out.set_item("diagnostics", diagnostics)?;
    out.set_item(
        "validation",
        block_reference_validation_to_pydict(py, &validation)?,
    )?;
    Ok(out.unbind().into())
}

fn parse_dxf_target_version(value: &str) -> PyResult<DxfTargetVersion> {
    match value.trim().to_ascii_uppercase().as_str() {
        "AC1015" => Ok(DxfTargetVersion::Ac1015),
        "AC1024" => Ok(DxfTargetVersion::Ac1024),
        _ => Err(PyValueError::new_err(format!(
            "unsupported DXF target version {value:?}; expected AC1015 or AC1024"
        ))),
    }
}

fn to_py_err(err: JwwError) -> PyErr {
    match err {
        JwwError::InvalidArchive(reason) => PyValueError::new_err(reason),
        JwwError::Io(io) => PyIOError::new_err(io.to_string()),
        JwwError::InvalidSignature => PyValueError::new_err("invalid JWW signature"),
        JwwError::InvalidSignatureFound(head) => PyValueError::new_err(format!(
            "invalid JWW signature: file starts with {head:?}, not \"JwwData.\" (not a Jw_cad JWW file)"
        )),
        JwwError::UnexpectedEof(ctx) => {
            PyValueError::new_err(format!("unexpected EOF while reading {ctx}"))
        }
        JwwError::EntityListNotFound => PyValueError::new_err(
            "entity list not found (empty drawing, or a JWW written by a tool other than Jw_cad)",
        ),
        JwwError::UnknownClassPid(pid) => {
            PyValueError::new_err(format!("unknown class PID: {pid}"))
        }
        JwwError::UnknownEntityClass(name) => {
            PyValueError::new_err(format!("unknown entity class: {name}"))
        }
        JwwError::UnsupportedObjectReference(tag) => {
            PyValueError::new_err(format!("unsupported object reference tag: {tag}"))
        }
    }
}

fn printer_pen_to_pydict<'py>(py: Python<'py>, pen: &PrinterPen) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("color", pen.color)?;
    out.set_item("width", pen.width)?;
    out.set_item("point_radius", pen.point_radius)?;
    Ok(out)
}

/// `header["pens"]`: the pen widths of the file (screen dots, printer pens per pen
/// color with the unit they are in, and the dpi the dot widths refer to).
fn pens_to_pydict<'py>(py: Python<'py>, pens: &JwwPens) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("screen_widths", pens.screen_widths.to_vec())?;
    let printer = PyList::empty_bound(py);
    for pen in &pens.printer {
        printer.append(printer_pen_to_pydict(py, pen)?)?;
    }
    out.set_item("printer", printer)?;
    if let Some(extended) = &pens.extended_printer {
        let list = PyList::empty_bound(py);
        for pen in extended.iter() {
            list.append(printer_pen_to_pydict(py, pen)?)?;
        }
        out.set_item("extended_printer", list)?;
    } else {
        out.set_item("extended_printer", py.None())?;
    }
    out.set_item("max_draw_width", pens.max_draw_width)?;
    out.set_item("width_unit", pens.width_unit.as_str())?;
    out.set_item("printer_dpi", pens.printer_dpi)?;
    Ok(out)
}

fn header_to_pydict<'py>(py: Python<'py>, header: &JwwHeader) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("version", header.version)?;
    out.set_item("memo", &header.memo)?;
    out.set_item("paper_size", header.paper_size)?;
    out.set_item("write_layer_group", header.write_layer_group)?;

    if let Some(palette) = &header.palette {
        let palette_dict = PyDict::new_bound(py);
        palette_dict.set_item("pen_colors", palette.pen_colors.to_vec())?;
        if let Some(colors) = &palette.extended_colors {
            palette_dict.set_item("extended_colors", colors.to_vec())?;
        } else {
            palette_dict.set_item("extended_colors", py.None())?;
        }
        out.set_item("palette", palette_dict)?;
    } else {
        out.set_item("palette", py.None())?;
    }

    if let Some(pens) = &header.pens {
        out.set_item("pens", pens_to_pydict(py, pens)?)?;
    } else {
        out.set_item("pens", py.None())?;
    }

    if let Some(line_types) = &header.line_types {
        out.set_item("line_types", line_types_to_pydict(py, line_types)?)?;
    } else {
        out.set_item("line_types", py.None())?;
    }

    out.set_item(
        "text_presets",
        jwc_bindings::to_python(py, &header.text_presets)?,
    )?;

    let layer_groups = PyList::empty_bound(py);
    for group in &header.layer_groups {
        let group_dict = PyDict::new_bound(py);
        group_dict.set_item("state", group.state)?;
        group_dict.set_item("write_layer", group.write_layer)?;
        group_dict.set_item("scale", group.scale)?;
        group_dict.set_item("protect", group.protect)?;
        group_dict.set_item("name", &group.name)?;

        let layers = PyList::empty_bound(py);
        for layer in &group.layers {
            let layer_dict = PyDict::new_bound(py);
            layer_dict.set_item("state", layer.state)?;
            layer_dict.set_item("protect", layer.protect)?;
            layer_dict.set_item("name", &layer.name)?;
            layers.append(layer_dict)?;
        }
        group_dict.set_item("layers", layers)?;
        layer_groups.append(group_dict)?;
    }

    out.set_item("layer_groups", layer_groups)?;
    Ok(out)
}

fn line_type_pattern_to_pydict<'py>(
    py: Python<'py>,
    pattern: &LineTypePattern,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("number", pattern.number)?;
    out.set_item("pattern", pattern.pattern)?;
    out.set_item("unit_dots", pattern.unit_dots)?;
    out.set_item("pitch", pattern.pitch)?;
    out.set_item("printer_pitch", pattern.printer_pitch)?;
    Ok(out)
}

fn line_types_to_pydict<'py>(
    py: Python<'py>,
    line_types: &JwwLineTypes,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);

    // The bit patterns come with their run lengths and printed lengths, so that
    // callers do not have to decode the bits themselves.
    let patterns_to_list = |patterns: &[LineTypePattern]| -> PyResult<Bound<'py, PyList>> {
        let list = PyList::empty_bound(py);
        for pattern in patterns {
            let item = line_type_pattern_to_pydict(py, pattern)?;
            item.set_item("runs", pattern.runs())?;
            item.set_item("segments_mm", pattern.printed_segments_mm())?;
            list.append(item)?;
        }
        Ok(list)
    };
    out.set_item("standard", patterns_to_list(&line_types.standard)?)?;
    out.set_item(
        "double_length",
        patterns_to_list(&line_types.double_length)?,
    )?;

    let random = PyList::empty_bound(py);
    for line_type in &line_types.random {
        let item = PyDict::new_bound(py);
        item.set_item("number", line_type.number)?;
        item.set_item("pattern", line_type.pattern)?;
        item.set_item("width", line_type.width)?;
        item.set_item("pitch", line_type.pitch)?;
        item.set_item("printer_width", line_type.printer_width)?;
        item.set_item("printer_pitch", line_type.printer_pitch)?;
        random.append(item)?;
    }
    out.set_item("random", random)?;

    if let Some(sxf) = &line_types.sxf {
        let list = PyList::empty_bound(py);
        for line_type in sxf {
            let item = line_type_pattern_to_pydict(py, &line_type.pattern)?;
            item.set_item("name", &line_type.name)?;
            item.set_item("segments_mm", line_type.segments_mm.clone())?;
            list.append(item)?;
        }
        out.set_item("sxf", list)?;
    } else {
        out.set_item("sxf", py.None())?;
    }
    Ok(out)
}

fn entity_to_pydict<'py>(
    py: Python<'py>,
    entity: &Entity,
    block_name_map: &HashMap<u32, String>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("type", entity.entity_type())?;

    let base = entity.base();
    let base_dict = PyDict::new_bound(py);
    base_dict.set_item("group", base.group)?;
    base_dict.set_item("pen_style", base.pen_style)?;
    base_dict.set_item("pen_color", base.pen_color)?;
    base_dict.set_item("pen_width", base.pen_width)?;
    base_dict.set_item("layer", base.layer)?;
    base_dict.set_item("layer_group", base.layer_group)?;
    base_dict.set_item("flag", base.flag)?;
    out.set_item("base", base_dict)?;

    match entity {
        Entity::Line(v) => {
            out.set_item("start_x", v.start_x)?;
            out.set_item("start_y", v.start_y)?;
            out.set_item("end_x", v.end_x)?;
            out.set_item("end_y", v.end_y)?;
        }
        Entity::Arc(v) => {
            out.set_item("center_x", v.center_x)?;
            out.set_item("center_y", v.center_y)?;
            out.set_item("radius", v.radius)?;
            out.set_item("start_angle", v.start_angle)?;
            out.set_item("arc_angle", v.arc_angle)?;
            out.set_item("tilt_angle", v.tilt_angle)?;
            out.set_item("flatness", v.flatness)?;
            out.set_item("is_full_circle", v.is_full_circle)?;
        }
        Entity::Point(v) => {
            out.set_item("x", v.x)?;
            out.set_item("y", v.y)?;
            out.set_item("is_temporary", v.is_temporary)?;
            out.set_item("code", v.code)?;
            out.set_item("angle", v.angle)?;
            out.set_item("scale", v.scale)?;
        }
        Entity::Text(v) => {
            out.set_item("start_x", v.start_x)?;
            out.set_item("start_y", v.start_y)?;
            out.set_item("end_x", v.end_x)?;
            out.set_item("end_y", v.end_y)?;
            out.set_item("text_type", v.text_type)?;
            out.set_item("size_x", v.size_x)?;
            out.set_item("size_y", v.size_y)?;
            out.set_item("spacing", v.spacing)?;
            out.set_item("angle", v.angle)?;
            out.set_item("font_name", &v.font_name)?;
            out.set_item("content", &v.content)?;
            if let Some(reference) = v.image_reference() {
                out.set_item("image", image_reference_to_pydict(py, &reference)?)?;
            }
        }
        Entity::Solid(v) => {
            out.set_item("point1_x", v.point1_x)?;
            out.set_item("point1_y", v.point1_y)?;
            out.set_item("point2_x", v.point2_x)?;
            out.set_item("point2_y", v.point2_y)?;
            out.set_item("point3_x", v.point3_x)?;
            out.set_item("point3_y", v.point3_y)?;
            out.set_item("point4_x", v.point4_x)?;
            out.set_item("point4_y", v.point4_y)?;
            out.set_item("color", v.color)?;
        }
        Entity::CircleSolid(v) => {
            out.set_item("center_x", v.center_x)?;
            out.set_item("center_y", v.center_y)?;
            out.set_item("radius", v.radius)?;
            out.set_item("flatness", v.flatness)?;
            out.set_item("tilt_angle", v.tilt_angle)?;
            out.set_item("start_angle", v.start_angle)?;
            out.set_item("arc_angle", v.arc_angle)?;
            out.set_item("solid_mode", v.solid_mode)?;
            out.set_item("color", v.color)?;
        }
        Entity::Block(v) => {
            out.set_item("ref_x", v.ref_x)?;
            out.set_item("ref_y", v.ref_y)?;
            out.set_item("scale_x", v.scale_x)?;
            out.set_item("scale_y", v.scale_y)?;
            out.set_item("rotation", v.rotation)?;
            out.set_item("def_number", v.def_number)?;
            out.set_item("block_name", block_name_map.get(&v.def_number).cloned())?;
        }
        Entity::Dimension(v) => {
            out.set_item("line", line_to_pydict(py, &v.line)?)?;
            out.set_item("text", text_to_pydict(py, &v.text)?)?;
            out.set_item("sxf_mode", v.sxf_mode)?;

            let aux_lines = PyList::empty_bound(py);
            for line in &v.aux_lines {
                aux_lines.append(line_to_pydict(py, line)?)?;
            }
            out.set_item("aux_lines", aux_lines)?;

            let aux_points = PyList::empty_bound(py);
            for point in &v.aux_points {
                aux_points.append(point_to_pydict(py, point)?)?;
            }
            out.set_item("aux_points", aux_points)?;
        }
    }

    Ok(out)
}

fn line_to_pydict<'py>(py: Python<'py>, line: &Line) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("base", jwc_bindings::to_python(py, &line.base)?)?;
    out.set_item("start_x", line.start_x)?;
    out.set_item("start_y", line.start_y)?;
    out.set_item("end_x", line.end_x)?;
    out.set_item("end_y", line.end_y)?;
    Ok(out)
}

fn point_to_pydict<'py>(py: Python<'py>, point: &Point) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("base", jwc_bindings::to_python(py, &point.base)?)?;
    out.set_item("x", point.x)?;
    out.set_item("y", point.y)?;
    out.set_item("is_temporary", point.is_temporary)?;
    out.set_item("code", point.code)?;
    out.set_item("angle", point.angle)?;
    out.set_item("scale", point.scale)?;
    Ok(out)
}

fn text_to_pydict<'py>(py: Python<'py>, text: &Text) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("base", jwc_bindings::to_python(py, &text.base)?)?;
    out.set_item("start_x", text.start_x)?;
    out.set_item("start_y", text.start_y)?;
    out.set_item("end_x", text.end_x)?;
    out.set_item("end_y", text.end_y)?;
    out.set_item("text_type", text.text_type)?;
    out.set_item("size_x", text.size_x)?;
    out.set_item("size_y", text.size_y)?;
    out.set_item("spacing", text.spacing)?;
    out.set_item("angle", text.angle)?;
    out.set_item("font_name", &text.font_name)?;
    out.set_item("content", &text.content)?;
    Ok(out)
}

fn image_reference_to_pydict<'py>(
    py: Python<'py>,
    reference: &ezjww_core::ImageReference,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("path", &reference.path)?;
    out.set_item("file_name", &reference.file_name)?;
    out.set_item("width", reference.width)?;
    out.set_item("height", reference.height)?;
    out.set_item("extra", &reference.extra)?;
    Ok(out)
}

/// Parse a `^@BM` image placement text; None when the text is not one.
#[pyfunction]
fn image_reference(py: Python<'_>, content: &str) -> PyResult<PyObject> {
    match ezjww_core::parse_image_reference(content) {
        Some(reference) => Ok(image_reference_to_pydict(py, &reference)?.unbind().into()),
        None => Ok(py.None()),
    }
}

/// Build a `^@BM` image placement text; `extra` defaults to Jw_cad's parameters.
#[pyfunction]
#[pyo3(signature = (path, width, height, extra=None))]
fn image_reference_content(
    path: &str,
    width: f64,
    height: f64,
    extra: Option<Vec<String>>,
) -> String {
    let extra = extra.unwrap_or_default();
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    ezjww_core::image_reference_content(path, width, height, &extra)
}

fn metadata_setting_to_pydict<'py>(
    py: Python<'py>,
    setting: &MetadataSetting,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("entity_index", setting.entity_index)?;
    out.set_item("key", &setting.key)?;
    out.set_item("value", &setting.value)?;
    out.set_item("raw", &setting.raw)?;
    Ok(out)
}

fn dxf_document_to_pydict<'py>(
    py: Python<'py>,
    dxf_document: &DxfDocument,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);

    let layers = PyList::empty_bound(py);
    for layer in &dxf_document.layers {
        layers.append(dxf_layer_to_pydict(py, layer)?)?;
    }
    out.set_item("layers", layers)?;

    let line_types = PyList::empty_bound(py);
    for line_type in &dxf_document.line_types {
        let item = PyDict::new_bound(py);
        item.set_item("name", &line_type.name)?;
        item.set_item("description", &line_type.description)?;
        item.set_item("pattern", &line_type.pattern)?;
        line_types.append(item)?;
    }
    out.set_item("line_types", line_types)?;

    let entities = PyList::empty_bound(py);
    for entity in &dxf_document.entities {
        entities.append(dxf_entity_to_pydict(py, entity)?)?;
    }
    out.set_item("entities", entities)?;

    let blocks = PyList::empty_bound(py);
    for block in &dxf_document.blocks {
        blocks.append(dxf_block_to_pydict(py, block)?)?;
    }
    out.set_item("blocks", blocks)?;
    out.set_item("unsupported_entities", &dxf_document.unsupported_entities)?;

    Ok(out)
}

fn dxf_layer_to_pydict<'py>(py: Python<'py>, layer: &DxfLayer) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("name", &layer.name)?;
    out.set_item("color", layer.color)?;
    out.set_item("line_type", &layer.line_type)?;
    out.set_item("frozen", layer.frozen)?;
    out.set_item("locked", layer.locked)?;
    Ok(out)
}

fn dxf_block_to_pydict<'py>(py: Python<'py>, block: &DxfBlock) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("name", &block.name)?;
    out.set_item("base_x", block.base_x)?;
    out.set_item("base_y", block.base_y)?;

    let entities = PyList::empty_bound(py);
    for entity in &block.entities {
        entities.append(dxf_entity_to_pydict(py, entity)?)?;
    }
    out.set_item("entities", entities)?;
    Ok(out)
}

fn dxf_entity_to_pydict<'py>(py: Python<'py>, entity: &DxfEntity) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("type", entity.entity_type())?;

    match entity {
        DxfEntity::Line(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            out.set_item("x1", v.x1)?;
            out.set_item("y1", v.y1)?;
            out.set_item("x2", v.x2)?;
            out.set_item("y2", v.y2)?;
        }
        DxfEntity::Circle(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            out.set_item("center_x", v.center_x)?;
            out.set_item("center_y", v.center_y)?;
            out.set_item("radius", v.radius)?;
        }
        DxfEntity::Arc(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            out.set_item("center_x", v.center_x)?;
            out.set_item("center_y", v.center_y)?;
            out.set_item("radius", v.radius)?;
            out.set_item("start_angle", v.start_angle)?;
            out.set_item("end_angle", v.end_angle)?;
        }
        DxfEntity::Ellipse(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            out.set_item("center_x", v.center_x)?;
            out.set_item("center_y", v.center_y)?;
            out.set_item("major_axis_x", v.major_axis_x)?;
            out.set_item("major_axis_y", v.major_axis_y)?;
            out.set_item("minor_ratio", v.minor_ratio)?;
            out.set_item("start_param", v.start_param)?;
            out.set_item("end_param", v.end_param)?;
        }
        DxfEntity::Point(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("x", v.x)?;
            out.set_item("y", v.y)?;
        }
        DxfEntity::Text(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("x", v.x)?;
            out.set_item("y", v.y)?;
            out.set_item("end_x", v.end_x)?;
            out.set_item("end_y", v.end_y)?;
            out.set_item("height", v.height)?;
            out.set_item("width_factor", v.width_factor)?;
            out.set_item("rotation", v.rotation)?;
            out.set_item("content", &v.content)?;
            out.set_item("style", &v.style)?;
        }
        DxfEntity::Solid(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            out.set_item("x1", v.x1)?;
            out.set_item("y1", v.y1)?;
            out.set_item("x2", v.x2)?;
            out.set_item("y2", v.y2)?;
            out.set_item("x3", v.x3)?;
            out.set_item("y3", v.y3)?;
            out.set_item("x4", v.x4)?;
            out.set_item("y4", v.y4)?;
        }
        DxfEntity::FilledPolygon(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("line_weight", v.line_weight)?;
            let points = PyList::empty_bound(py);
            for point in &v.points {
                let point_dict = PyDict::new_bound(py);
                point_dict.set_item("x", point.x)?;
                point_dict.set_item("y", point.y)?;
                points.append(point_dict)?;
            }
            out.set_item("points", points)?;
        }
        DxfEntity::Insert(v) => {
            out.set_item("layer", &v.layer)?;
            out.set_item("color", v.color)?;
            out.set_item("line_type", &v.line_type)?;
            out.set_item("block_name", &v.block_name)?;
            out.set_item("x", v.x)?;
            out.set_item("y", v.y)?;
            out.set_item("scale_x", v.scale_x)?;
            out.set_item("scale_y", v.scale_y)?;
            out.set_item("rotation", v.rotation)?;
        }
    }

    Ok(out)
}

fn entity_counts_to_pydict<'py>(
    py: Python<'py>,
    counts: HashMap<&'static str, usize>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    for (k, v) in counts {
        out.set_item(k, v)?;
    }
    Ok(out)
}

fn dxf_entity_counts_to_pydict<'py>(
    py: Python<'py>,
    document: &DxfDocument,
) -> PyResult<Bound<'py, PyDict>> {
    let mut counts = BTreeMap::<&'static str, usize>::new();
    for entity in document.entities.iter().chain(
        document
            .blocks
            .iter()
            .flat_map(|block| block.entities.iter()),
    ) {
        *counts.entry(entity.entity_type()).or_insert(0) += 1;
    }
    let out = PyDict::new_bound(py);
    for (kind, count) in counts {
        out.set_item(kind, count)?;
    }
    Ok(out)
}

fn all_jww_entity_counts_to_pydict<'py>(
    py: Python<'py>,
    document: &JwwDocument,
) -> PyResult<Bound<'py, PyDict>> {
    let mut counts = BTreeMap::<&'static str, usize>::new();
    for entity in document.entities.iter().chain(
        document
            .block_defs
            .iter()
            .flat_map(|block| block.entities.iter()),
    ) {
        *counts.entry(entity.entity_type()).or_insert(0) += 1;
    }
    let out = PyDict::new_bound(py);
    for (kind, count) in counts {
        out.set_item(kind, count)?;
    }
    Ok(out)
}

fn unsupported_entity_counts_to_pydict<'py>(
    py: Python<'py>,
    entities: &[String],
) -> PyResult<Bound<'py, PyDict>> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for entity in entities {
        *counts.entry(entity.as_str()).or_insert(0) += 1;
    }
    let out = PyDict::new_bound(py);
    for (kind, count) in counts {
        out.set_item(kind, count)?;
    }
    Ok(out)
}

fn normalized_layer_name_count(document: &JwwDocument, dxf_document: &DxfDocument) -> usize {
    let mut used_layers = BTreeMap::<(u16, u16), ()>::new();
    for entity in document.entities.iter().chain(
        document
            .block_defs
            .iter()
            .flat_map(|block| block.entities.iter()),
    ) {
        let base = entity.base();
        used_layers.insert((base.layer_group, base.layer), ());
    }
    used_layers
        .keys()
        .filter(|(group, layer)| {
            if *group >= 16 || *layer >= 16 {
                return false;
            }
            let index = *group as usize * 16 + *layer as usize;
            let Some(converted) = dxf_document.layers.get(index) else {
                return false;
            };
            let source = document.header.layer_groups[*group as usize].layers[*layer as usize]
                .name
                .trim();
            let original = if source.is_empty() {
                format!("{group:X}-{layer:X}")
            } else {
                source.to_string()
            };
            converted.name != original
        })
        .count()
}

fn normalized_block_name_count(block_defs: &[BlockDef], dxf_document: &DxfDocument) -> usize {
    if dxf_document.blocks.len() != block_defs.len() {
        return 0;
    }
    block_defs
        .iter()
        .zip(&dxf_document.blocks)
        .filter(|(source, converted)| {
            let original = if source.name.trim().is_empty() {
                format!("BLOCK_{}", source.number)
            } else {
                source.name.trim().to_string()
            };
            converted.name != original
        })
        .count()
}

fn block_def_to_pydict<'py>(
    py: Python<'py>,
    block_def: &BlockDef,
    block_name_map: &HashMap<u32, String>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("number", block_def.number)?;
    out.set_item("is_referenced", block_def.is_referenced)?;
    out.set_item("name", &block_def.name)?;

    let base = &block_def.base;
    let base_dict = PyDict::new_bound(py);
    base_dict.set_item("group", base.group)?;
    base_dict.set_item("pen_style", base.pen_style)?;
    base_dict.set_item("pen_color", base.pen_color)?;
    base_dict.set_item("pen_width", base.pen_width)?;
    base_dict.set_item("layer", base.layer)?;
    base_dict.set_item("layer_group", base.layer_group)?;
    base_dict.set_item("flag", base.flag)?;
    out.set_item("base", base_dict)?;

    let entities = PyList::empty_bound(py);
    for entity in &block_def.entities {
        entities.append(entity_to_pydict(py, entity, block_name_map)?)?;
    }
    out.set_item("entities", entities)?;
    Ok(out)
}

fn block_def_names_to_pydict<'py>(
    py: Python<'py>,
    block_name_map: &HashMap<u32, String>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    for (k, v) in block_name_map {
        out.set_item(*k, v)?;
    }
    Ok(out)
}

fn decode_diagnostic_to_pydict<'py>(
    py: Python<'py>,
    diagnostic: &DecodeDiagnostic,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("code", &diagnostic.code)?;
    out.set_item("severity", &diagnostic.severity)?;
    out.set_item("message", &diagnostic.message)?;
    out.set_item("action", &diagnostic.action)?;

    let details = PyDict::new_bound(py);
    match &diagnostic.details {
        DiagnosticDetails::Decode(decode) => {
            details.set_item("encoding", &decode.encoding)?;
            details.set_item("field", &decode.field)?;
            details.set_item("byte_offset", decode.byte_offset)?;
            details.set_item("byte_length", decode.byte_length)?;
            details.set_item("replacement_characters", decode.replacement_characters)?;
            details.set_item("had_errors", decode.had_errors)?;
        }
        DiagnosticDetails::Encoding(encoding) => {
            details.set_item("encoding", &encoding.encoding)?;
            details.set_item("non_ascii_strings", encoding.non_ascii_strings)?;
            details.set_item("utf8_sequences", encoding.utf8_sequences)?;
            details.set_item("cp932_anomalies", encoding.cp932_anomalies)?;
        }
        DiagnosticDetails::Truncation(truncation) => {
            details.set_item("byte_offset", truncation.byte_offset)?;
            details.set_item("expected_entities", truncation.expected_entities)?;
            details.set_item("parsed_entities", truncation.parsed_entities)?;
            details.set_item("error", &truncation.error)?;
        }
        DiagnosticDetails::BlockList(blocks) => {
            details.set_item("byte_offset", blocks.byte_offset)?;
            details.set_item("expected_blocks", blocks.expected_blocks)?;
            details.set_item("parsed_blocks", blocks.parsed_blocks)?;
            details.set_item("error", &blocks.error)?;
        }
        DiagnosticDetails::TrailingData(span) => {
            details.set_item("byte_offset", span.byte_offset)?;
            details.set_item("byte_length", span.byte_length)?;
        }
        DiagnosticDetails::Unverified(unverified) => {
            details.set_item("field", &unverified.field)?;
            details.set_item("byte_offset", unverified.byte_offset)?;
            details.set_item("count", unverified.count)?;
            details.set_item("values", &unverified.values)?;
        }
        DiagnosticDetails::ImageList(images) => {
            details.set_item("byte_offset", images.byte_offset)?;
            details.set_item("expected_images", images.expected_images)?;
            details.set_item("parsed_images", images.parsed_images)?;
            details.set_item("error", &images.error)?;
        }
    }
    out.set_item("details", details)?;
    Ok(out)
}

/// DOS drawings and symbols have neither a version field nor block definitions.
fn flat_write_report<'py>(
    py: Python<'py>,
    format: &str,
    profile: &impl serde::Serialize,
    counts: &BTreeMap<&'static str, usize>,
    diagnostics: &[ezjww_core::Diagnostic],
    converted: &DxfDocument,
    target: DxfTargetVersion,
) -> PyResult<Bound<'py, PyDict>> {
    use jwc_bindings::to_python;
    let out = PyDict::new_bound(py);
    out.set_item("source_format", format)?;
    out.set_item("source_profile", to_python(py, profile)?)?;
    out.set_item("source_version", py.None())?;
    out.set_item("target_version", target.acad_version())?;
    out.set_item("source_entities", counts.values().sum::<usize>())?;
    out.set_item("source_entity_counts", to_python(py, counts)?)?;
    out.set_item("all_source_entity_counts", to_python(py, counts)?)?;
    out.set_item("source_block_definitions", 0)?;
    out.set_item("source_block_entities", 0)?;
    out.set_item("converted_entities", converted.entities.len())?;
    out.set_item("converted_block_entities", 0)?;
    out.set_item(
        "converted_entity_counts",
        dxf_entity_counts_to_pydict(py, converted)?,
    )?;
    out.set_item(
        "unsupported_entity_counts",
        unsupported_entity_counts_to_pydict(py, &converted.unsupported_entities)?,
    )?;
    out.set_item("normalized_block_names", 0)?;
    out.set_item("diagnostics", to_python(py, &diagnostics)?)?;
    out.set_item(
        "validation",
        to_python(
            py,
            &ezjww_core::BlockReferenceValidationDto {
                total_references: 0,
                resolved_references: 0,
                unresolved_def_numbers: vec![],
                has_unresolved: false,
            },
        )?,
    )?;
    Ok(out)
}

fn block_reference_validation_to_pydict<'py>(
    py: Python<'py>,
    validation: &BlockReferenceValidation,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new_bound(py);
    out.set_item("total_references", validation.total_references)?;
    out.set_item("resolved_references", validation.resolved_references)?;
    out.set_item("unresolved_def_numbers", &validation.unresolved_def_numbers)?;
    out.set_item("has_unresolved", validation.has_unresolved())?;
    Ok(out)
}

/// A Python module implemented in Rust. The name of this function must match
/// the `lib.name` setting in the `Cargo.toml`, else Python will not be able to
/// import the module.
#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    jwc_bindings::register(m)?;
    jwk_bindings::register(m)?;
    jww_bindings::register(m)?;
    jws_bindings::register(m)?;
    m.add_function(wrap_pyfunction!(hello_from_bin, m)?)?;
    m.add_function(wrap_pyfunction!(is_jww_file, m)?)?;
    m.add_function(wrap_pyfunction!(read_header, m)?)?;
    m.add_function(wrap_pyfunction!(read_document, m)?)?;
    m.add_function(wrap_pyfunction!(read_dxf_document, m)?)?;
    m.add_function(wrap_pyfunction!(read_dxf_string, m)?)?;
    m.add_function(wrap_pyfunction!(write_dxf, m)?)?;
    m.add_function(wrap_pyfunction!(write_dxf_with_report, m)?)?;
    m.add_function(wrap_pyfunction!(image_reference, m)?)?;
    m.add_function(wrap_pyfunction!(image_reference_content, m)?)?;
    Ok(())
}
