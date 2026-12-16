# JWK registered symbols

`ezjww` reads DOS-format Jw_cad registered symbols with the ASCII signature
`jw_cad(c)sym`. Each file represents a standalone symbol. Reading one requires
only the file, with no Jw_cad installation or library index.

## Read a symbol

```python
import ezjww

drawing = ezjww.readfile("jwk_samples/native/m50.jwk")
assert drawing.source_format == "jwk"
print(drawing.header["scale_denominator"])            # 50.0
print(drawing.source_document["entities"][0]["end"]) # {"x": 1500.0, "y": 0.0}
print(drawing.modelspace().query("LINE")[0]["x2"])   # 30.0
print(drawing.audit()["jwk_conversion_report"])
drawing.save_dxf("symbol.dxf", target_version="AC1024")
```

```typescript
import { readFileSync, writeFileSync } from "node:fs";
import { readCadDocument, readDxfDocument, readDxfString } from "ezjww";

const bytes = readFileSync("jwk_samples/native/m50.jwk");
const cad = readCadDocument(bytes);
if (cad.format === "jwk") {
  console.log(cad.document.header.scale_denominator, cad.document.entity_counts);
  console.log(readDxfDocument(bytes).jwk_conversion_report);
  writeFileSync("symbol.dxf", readDxfString(bytes));
}
```

| Operation | Python (path string) | TypeScript (bytes) | Rust (bytes) |
| --- | --- | --- | --- |
| Check the signature | `is_jwk_file` | `isJwkFile` | `is_jwk_signature` |
| Read the header | `read_jwk_header` | `readJwkHeader` | `parse_jwk_header` |
| Read the source | `read_jwk_document` | `readJwkDocument` | `parse_jwk_document` |
| Detect and read any supported format | `read_cad_document` | `readCadDocument` | `parse_cad_document` |

Rust also exposes `read_jwk_header_from_file`, `read_jwk_document_from_file`,
`normalize_jwk_document`, `normalize_jwk_document_with` and `convert_jwk_document`. The shared reader returns
`CadDocument::Jwk` in Rust and the tag `format = "jwk"` in Python and TypeScript.
Use the tag to select header fields. The JWK header has no known version field,
so `source_version` is `None` in Python and `null` in TypeScript.

The CLI accepts JWK for `info`, `audit`, `stats`, `report`, `bbox`, `plot`,
`to-dxf` and `to-dxf-dir`. Directory scans match `.jwk` case-insensitively.
Single-file detection uses the content. A JSON Web Key with the same extension
has no CAD signature.

## Coordinates and conversion

Source records keep **local model millimeters** relative to the registration
point at (0, 0). The standalone view used for modelspace, bounds, rendering
and DXF uses **paper millimeters**. Divide each coordinate and radius by the
saved `scale_denominator` once for every layer group. The preview values have
no effect on geometry. `jwc_coordinates` and `jwcCoordinates` apply only to JWC.

- Lines, points, circles, circular arcs, ellipses and elliptical arcs retain
  their geometry. The source type `arc` covers all four curve forms.
  `entity_counts` counts closed curves as `CIRCLE` and partial curves as `ARC`.
  DXF uses `ELLIPSE` for both full and partial noncircular curves.
- The source preserves layer addresses, raw flags, pen numbers, text preset
  numbers and the original text baseline. The file lacks a drawing's palette,
  layer names, fonts and preset definitions. Conversion generates layer names
  and uses default pen and line-type mappings. Unknown pen numbers, styles or
  text presets are reported and drawn with number 1.
- Text uses the stored direction and reference presets measured with Jw_cad
  10.02.1. Size and pitch are paper measurements. Text ends can therefore differ
  from the stored endpoints divided by the scale. `^u` and `^d` affect estimated
  width, but the output keeps the controls literally. The reader cannot recover
  characters already replaced when the symbol was saved.
- A symbol registered with other text settings, or at another scale than the
  one saved in its header, stores a baseline the reference presets do not span.
  Its text is then far smaller or larger than the geometry around it. In Rust,
  `normalize_jwk_document_with(&doc, JwkTextSizing::StoredBaseline)` keeps the
  preset where its width is within 0.01 mm plus 0.5 % of the stored baseline
  length. Otherwise it scales the cell and the spacing of the preset by one
  factor so that the text ends at the stored end.
  `texts_sized_from_baseline` counts those texts. `normalize_jwk_document`,
  DXF conversion, Python and TypeScript use the reference presets.
- `^@BM` image references remain in the source text. Conversion skips the
  placement and reports `IMAGE_REFERENCE` without opening the referenced path.
  Empty text is also omitted.

`read_dxf_document` and `readDxfDocument` include a `jwk_conversion_report`.
It records the coordinate space, denominator, rendering policy, diagnostics,
counts of omitted images and empty labels, text adjustments and inline controls.
For DXF entity `i`, `source_entity_indices[i]` identifies its zero-based source
record. `max_text_endpoint_delta_mm` is the largest absolute X or Y change from
the scaled source endpoint. Python also exposes the report through `audit()`,
`report()` and `write_dxf_with_report`.

## Accepted binary layout

`fixed400_basic_v1` names the reader's tested layout. Other JWK variants may
exist. The examples in [jwk_samples](../jwk_samples/) include matching JWS
conversions produced by Jw_cad.

A signature check tests the first 12 bytes. A header read validates two
200-byte lines ending in LF and computes bounded offsets for the body. The
first line starts with `jw_cad(c)sym`, 27 dots and a NUL. Bytes 40–103 are
opaque. The second line carries nine comma-separated fields followed by a NUL
and space padding. A line whose fields are followed directly by the space
padding is read the same way; a document read reports it as
`JWK_ATTRIBUTE_UNVERIFIED` with the field `header.csv_terminator`, because
that form has not been compared with a Jw_cad conversion. Its fields give the
four record counts in the order below,
three preview values, the string pool length in bytes and the positive scale
denominator. `header.raw_bytes` retains all 400 bytes. Only a document read
validates the body.

| Array, in file order | Bytes per record | Little-endian fields |
| --- | ---: | --- |
| Lines | 22 | Start and end XY as four `f32` values, then six stroke bytes |
| Arcs | 32 | Center XY and radius as three `f32` values, ratio as `u16` × 0.0001, start, end and tilt as signed `i32` in 1/65,536 degree units, then six stroke bytes |
| Points | 12 | XY as two `f32` values, layer byte, color byte, `u16` flags |
| Text | 24 | Baseline endpoints as four `f32` values, `u32` string reference, preset byte, layer byte, `u16` flags |

The stroke bytes are style, color, layer, an uninterpreted byte and `u16`
flags. The upper and lower nibbles of a layer byte encode the group and layer.
The original angles are unwrapped. The positive sweep is computed modulo one
turn in integer units. Only an exact multiple of a turn denotes a full curve.

The CP932 string pool immediately follows the text array. References must
address successive NUL-terminated strings using a common base of 0 or
`0x40000000` and consume the pool exactly. `reference_base` is absent as a
value (`None` or `null`) when the symbol has no text. `source.spans` and
`source.raw_bytes` cover the fixed record. Text also has `raw_content` without
the NUL and `string_source` covering the string including its NUL.

A truncated body, invalid geometry, unknown reference base, invalid reference
or oversized declaration fails the read. Implementation limits are 64 MiB per
file, 250,000 records total, an 8 MiB pool and 4,096 bytes per label excluding
the NUL. Undecodable CP932 sequences produce U+FFFD and a warning. Bytes after
a complete declared body produce `JWK_TRAILING_DATA` and a `trailing_data`
range. They are excluded from geometry. See [diagnostics](DIAGNOSTICS.md).

The current API reads standalone symbols. JWK writing, placement into a target
drawing and reconstruction of pre-registration blocks or dimensions are outside
its scope. [JWS](JWS_FORMAT.md) uses a separate binary format.
