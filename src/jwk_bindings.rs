use crate::jwc_bindings::{detect_file_format, to_python};
use ezjww_core::{
    convert_jwk_document, read_jwk_document_from_file, ConvertOptions, DxfTargetVersion,
    JwkDxfConversion, JwkError,
};
use pyo3::{
    exceptions::{PyIOError, PyValueError},
    prelude::*,
};

fn error(e: JwkError) -> PyErr {
    match e {
        JwkError::Io(e) => PyIOError::new_err(e.to_string()),
        e => PyValueError::new_err(e.to_string()),
    }
}

#[pyfunction]
fn is_jwk_file(path: &str) -> PyResult<bool> {
    Ok(detect_file_format(path)? == Some("jwk"))
}

#[pyfunction]
fn read_jwk_header(py: Python<'_>, path: &str) -> PyResult<PyObject> {
    to_python(
        py,
        &ezjww_core::read_jwk_header_from_file(path).map_err(error)?,
    )
}

#[pyfunction]
pub(crate) fn read_jwk_document(py: Python<'_>, path: &str) -> PyResult<PyObject> {
    let doc = read_jwk_document_from_file(path).map_err(error)?;
    to_python(py, &ezjww_core::schema::jwk_document_to_dto(&doc))
}

pub(crate) fn convert(path: &str, options: ConvertOptions) -> PyResult<JwkDxfConversion> {
    let doc = read_jwk_document_from_file(path).map_err(error)?;
    convert_jwk_document(&doc, options).map_err(error)
}

pub(crate) fn write_report(
    py: Python<'_>,
    path: &str,
    output: &str,
    options: ConvertOptions,
    target: DxfTargetVersion,
) -> PyResult<PyObject> {
    let source = read_jwk_document_from_file(path).map_err(error)?;
    let converted = convert_jwk_document(&source, options).map_err(error)?;
    converted
        .write_to_file(output, target)
        .map_err(|e| PyIOError::new_err(e.to_string()))?;
    let out = super::flat_write_report(
        py,
        "jwk",
        &source.profile_id,
        &source.entity_counts(),
        &source.diagnostics,
        &converted.document,
        target,
    )?;
    out.set_item("normalized_layer_names", 0)?;
    out.set_item(
        "jwk_conversion_report",
        to_python(py, &converted.jwk_conversion_report)?,
    )?;
    Ok(out.unbind().into())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(is_jwk_file, m)?)?;
    m.add_function(wrap_pyfunction!(read_jwk_header, m)?)?;
    m.add_function(wrap_pyfunction!(read_jwk_document, m)?)?;
    Ok(())
}
