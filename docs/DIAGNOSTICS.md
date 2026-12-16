# Audit issue code catalog

Audit issue codes are stable machine-readable identifiers. They are part of
the public semantic-versioning contract:

- adding a code is a minor-version change;
- removing a code or changing its meaning is a major-version change;
- message wording and structured details may be clarified without changing a
  code's meaning;
- consumers should preserve unknown codes so newer producers remain usable.

The severity and action below are defaults. One code may occur in multiple
diagnostic instances with different byte offsets, fields, or entity types.
`audit()["issue_codes"]` contains each emitted code once, while
`audit()["diagnostics"]` preserves every instance.

| Code | Default severity | Action | Area | Emitted when |
|---|---|---|---|---|
| `CP932_DECODE_REPLACED` | warning | normalized | JWW/JWC/JWK/JWS parser | One or more undecodable byte sequences were replaced with U+FFFD (or, for UTF-8, an incomplete sequence at the end of a string was dropped). `details.encoding` is `cp932` for JWC and JWK strings and default JWW/JWS ANSI strings, `utf-8` for the ANSI strings of a file detected as UTF-8, or `utf-16le` for JWW Unicode strings marked with MFC `FF FE FF`. |
| `TEXT_ENCODING_DETECTED` | info | normalized | JWW/JWS parser | The ANSI strings of the file were read as UTF-8 instead of CP932: every non-ASCII ANSI string is well-formed UTF-8 and the file has at least three multi-byte sequences or one string whose CP932 reading had a replacement, C1 control or private-use character (Jw_cad under Wine with a UTF-8 locale writes such files). The document's `text_encoding` is `utf-8`; `details` carries `encoding`, `non_ascii_strings`, `utf8_sequences` and `cp932_anomalies`. A CP932 file whose few non-ASCII strings happen to be well-formed UTF-8 (e.g. only `ﾒｰ` = `D2 B0`) is not switched. Font names and SXF line type / extended color names do not count and keep CP932 unless well-formed UTF-8. |
| `ENTITY_LIST_TRUNCATED` | error | skipped | JWW parser | The main entity list could not be read to its end (truncated upload, unknown record layout, corrupt tag). Entities parsed before the error are kept, block definitions behind the list are not read, and `details` carries `byte_offset`, `expected_entities`, `parsed_entities` and `error`. A list whose first entity already fails still raises. |
| `BLOCK_LIST_TRUNCATED` | error | skipped | JWW parser | The block definition list could not be read to its end (truncated count or record, corrupt tag). Definitions read before the error are kept and the following image archive is not read; `details` carries `byte_offset`, `expected_blocks` (zero if the count could not be read), `parsed_blocks` and `error`. |
| `IMAGE_LIST_TRUNCATED` | warning | skipped | JWW parser | The version-700 image archive after the block definitions could not be read to its end (truncated upload, corrupt record). Images read before the error are kept and the drawing itself is complete; `details` carries `byte_offset`, `expected_images`, `parsed_images` and `error`. |
| `UNRESOLVED_BLOCK_REFERENCES` | warning | - | JWW validation | One or more block references could not be resolved. |
| `UNSUPPORTED_DXF_ENTITIES` | warning | skipped | DXF conversion | One or more parsed JWW entity kinds are unsupported by DXF conversion. |
| `JWC_HEADER_SETTINGS_UNVERIFIED` | info | retained | JWC parser | Header CSV settings (`header.csv0`, `header.csv1`, `header.csv2`) differ from the reference corpus. They are retained as raw text and do not affect geometry. `details` carries `field`, the first `byte_offset`, `count`, and up to eight `values` written as `[index]=text`. |
| `JWC_ATTRIBUTE_UNVERIFIED` | warning | retained | JWC parser | Record attribute or header framing values outside the reference corpus were retained: line-style high-nibble bits, line/arc/text/point flag bits, spare bytes, layer state bits, equal nonzero arc angles, text preset slot 0 or zero-size presets, layer/group name slots with no NUL terminator (`header.layer.name`, `header.layer_group.name`; the whole fixed-width slot is kept as the name), a missing fixed-position LF (`header.lf`), a CSV block with no NUL terminator (`header.csv.terminator`), pool addresses written with fewer than four hex digits (`header.pool_address`), a write-layer table that is not packed as `group << 4 \| layer` (`header.group.write_layer`; the low nibble is used), stale data in inactive temporary-point slots (`header.temporary_points.inactive`; not drawn) and text references stored as pool-relative offsets instead of far pointers (`text.string_reference`). Also: a second signature letter `f` with the u16-scale header (`signature`), pool segments of five hex digits (`header.pool_address`), NUL bytes after the last string of the pool (`string_pool.padding`), texts of preset 0, the free size (`text.free_size`; the conversion takes their width from the baseline) and empty texts with a zero-length baseline (`text.empty`; kept in the source document, not converted). Aggregated per `details.field` with `count` and sample `values`. |
| `JWC_CURVE_MARKERS_UNVERIFIED` | warning | retained | JWC parser | Line curve-marker bits (`0x40` start, `0x80` member, `0xC0` end) did not form a verified sequence; the affected lines are kept ungrouped. `values` lists the offending markers or `unterminated`. |
| `JWC_GROUP_SCALE_DEFAULTED` | warning | normalized | JWC parser | A layer group in the `fixed2389_u16scale_v1` profile stores scale 0; scale 1 was substituted. `values` lists the group indices. |
| `JWC_WRITE_SCALE_MISMATCH` | warning | retained | JWC parser | The header write scale (`csv0[9]`) differs from the selected layer group's scale; per-group scales were used for conversion. |
| `JWC_ARC_ANGLE_NORMALIZED` | info | normalized | JWC parser | An arc record stores a start, end or tilt angle outside [0, 360) degrees, or an end exactly one full turn from the start (real files store 360 for a closed curve, sweeps past 360 for arcs crossing the origin, and negative starts). The angles were wrapped into [0, 360) and a full turn is read as a closed curve; the stored values are in `details.values`. |
| `JWC_ELLIPSE_AXES_SWAPPED` | warning | normalized | JWC parser | An arc record stores a flatness above one, so the stored radius is the ellipse's minor axis. The document keeps the stored values; the conversion swaps the axes (radius × flatness, flatness 1 / f, tilt + 90°, parametric angles − 90°), which describes the same ellipse with a flatness of at most one. |
| `JWC_LINE_STYLE_DEFAULTED` | warning | normalized | JWC parser | A line or arc record stores line style 0 in the low nibble, which is not a Jw_cad style number (1–9). The record keeps the value; the conversion draws it continuous (style 1). |
| `JWK_ATTRIBUTE_UNVERIFIED` | warning | retained | JWK parser | An attribute or a header form falls outside the verified values (`pen_style`, `pen_color`, `text_preset`, or `header.csv_terminator` for header fields that end at the space padding without a NUL). The record or header retains its raw bytes. `details` gives the field, first offset, count and sample values. |
| `JWK_TRAILING_DATA` | warning | skipped | JWK parser | Data follows the complete declared symbol body. `details.byte_offset` and `details.byte_length` identify the skipped range. |
| `JWS_SCHEMA_VERSION_USED` | info | normalized | JWS parser | The JWS header version is older than the MFC class schema carried by the records (Jw_cad 6 writes header 420 with schema 600). The records were read with the schema's layout; `details.values` holds the header version and the schema. |

## Structured diagnostics

`read_document(path)["diagnostics"]` and
`read_jwc_document(path)["diagnostics"]` contain parser diagnostics for JWW and
JWC respectively. The common reader exposes them at
`read_cad_document(path)["document"]["diagnostics"]`. Python `audit(path)` and
`report(path)["audit"]` include parser diagnostics together with validation and
conversion diagnostics. A diagnostic has the following structure (the offset and
field below are illustrative):

```json
{
  "code": "CP932_DECODE_REPLACED",
  "severity": "warning",
  "message": "CP932 decoding replaced 1 undecodable character sequence(s) in entity.text.content.",
  "action": "normalized",
  "details": {
    "encoding": "cp932",
    "field": "entity.text.content",
    "byte_offset": 1234,
    "byte_length": 8,
    "replacement_characters": 1,
    "had_errors": true
  }
}
```

`byte_offset` is a zero-based absolute file offset to the first byte of the
affected encoded string. For JWW, this is the CString payload after its length
prefix. For JWC and JWK it points to the start of the encoded content. `byte_length`
is the encoded content length. The parser continues with replacement decoding,
so the affected parsed string contains U+FFFD. JWC and JWK also retain the raw bytes.

The audit result also includes aggregate fields:

- `decode_error_count`: number of affected string fields;
- `decode_replacement_characters`: total U+FFFD characters inserted by the
  decoder;
- `decode_affected_fields`: unique parser field paths in encounter order.

## Structural errors and conversion notices

`ENTITY_LIST_TRUNCATED` applies to JWW's partial-read behavior. A malformed or
unsupported JWC document raises an error with a byte offset instead of returning
a partial document. Python uses `ValueError` for these parse failures and
`OSError` subclasses for file I/O failures.

JWC conversion defaults, derived values, and DXF representation limits are
reported separately in `jwc_conversion_report.notices`. Notices such as font
substitution are not audit issue codes and alone do not set `has_issues` or
trigger the CLI's `--fail-on-issues`. See the [API reference](JWC_API.md) for the
conversion report fields.

## Python access

Use `ezjww.ALL_ISSUE_CODES` for exhaustive CI checks,
`ezjww.ISSUE_CODES` for catalog metadata, and
`ezjww.issue_code_details(code)` for JSON-friendly metadata.
