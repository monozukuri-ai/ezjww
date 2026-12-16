use ezjww_core::{
    convert_jwk_document, detect_file_format, detect_format, is_jwk_signature,
    jwk::{JwkEntityData, JwkSection, JWK_HEADER_SIZE, JWK_MAX_TEXT_BYTES, JWK_SIGNATURE},
    normalize_jwk_document, normalize_jwk_document_with, parse_cad_document, parse_document,
    parse_jwc_document, parse_jwk_document, parse_jwk_header, parse_jws_document,
    read_cad_document_from_file, read_jwk_document_from_file, read_jwk_header_from_file,
    read_jws_document_from_file, CadDocument, CadError, CadFormat, ConvertOptions, Coord2D,
    DiagnosticDetails, DxfEntity, Entity, JwkError, JwkTextSizing, TextEncoding,
};
use std::{f64::consts::PI, fs, path::Path};

const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../jwk_samples");
const MIXED: &[u8] = include_bytes!("../../../jwk_samples/native/m01.jwk");
const BASIC: &[u8] = include_bytes!("../../../jwk_samples/native/b01.jwk");
const CASES: &[&str] = &[
    "b01", "b02", "blks", "font", "free", "g50", "geom", "imag", "m01", "m025", "m50", "shp",
];

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

#[test]
fn detection_and_header_are_independent_of_body_validation() {
    assert_eq!(detect_format(b"{\"kty\":\"EC\"}"), None);
    assert!(!is_jwk_signature(b"jw_cad(c)data"));
    assert_eq!(detect_format(JWK_SIGNATURE), Some(CadFormat::Jwk));
    assert!(matches!(
        parse_cad_document(JWK_SIGNATURE),
        Err(CadError::Jwk(_))
    ));
    assert!(parse_document(MIXED).is_err());
    assert!(parse_jwc_document(MIXED).is_err());
    assert!(parse_jws_document(MIXED).is_err());
    let path = Path::new(SAMPLES).join("native/m01.jwk");
    assert_eq!(detect_file_format(&path).unwrap(), Some(CadFormat::Jwk));
    let header = parse_jwk_header(&MIXED[..JWK_HEADER_SIZE]).unwrap();
    assert_eq!(header, read_jwk_header_from_file(&path).unwrap());
    assert_eq!(header.source_version, None);
    assert_eq!(header.scale_denominator, 1.);
    assert_eq!(header.preview, [62.864697, 45.551552, 0.692526]);
    assert_eq!(header.raw_bytes, &MIXED[..400]);
    let layout = header.layout;
    assert_eq!(layout.declared_end, MIXED.len());
    let CadDocument::Jwk(doc) = read_cad_document_from_file(&path).unwrap() else {
        panic!()
    };
    assert_eq!(doc.header, header);
    assert_eq!(*doc, read_jwk_document_from_file(&path).unwrap());
    assert_eq!(doc.profile_id, "fixed400_basic_v1");
    assert_eq!(doc.text_encoding, TextEncoding::Cp932);
    assert_eq!(doc.reference_base, Some(0x4000_0000));
    assert_eq!(doc.entities.len(), 8);
    for (entity, (offset, len)) in doc.entities.iter().zip([
        (400, 22),
        (422, 22),
        (444, 22),
        (466, 32),
        (498, 32),
        (530, 12),
        (542, 24),
        (566, 24),
    ]) {
        assert_eq!(
            entity.source.spans,
            [JwkSection {
                byte_offset: offset,
                byte_length: len
            }]
        );
        assert_eq!(entity.source.raw_bytes, &MIXED[offset..offset + len]);
    }
    let JwkEntityData::Point {
        position,
        layer,
        pen_color,
        ..
    } = doc.entities[5].data
    else {
        panic!()
    };
    assert_eq!((layer.group, layer.layer, pen_color), (1, 5, 4));
    assert_eq!(position, Coord2D::new(-85., -55.));
    let JwkEntityData::Text {
        content,
        raw_content,
        string_source,
        text_preset,
        string_reference,
        ..
    } = &doc.entities[6].data
    else {
        panic!()
    };
    assert_eq!((*text_preset, *string_reference), (3, 0x4000_0000));
    assert_eq!(content, "配管A12");
    assert_eq!(raw_content, &MIXED[590..597]);
    assert_eq!(
        (string_source.byte_offset, string_source.byte_length),
        (590, 8)
    );
    assert!(matches!(&doc.entities[7].data,JwkEntityData::Text {content,..} if content=="ABCｶﾅ"));
    assert!(matches!(
        read_jwk_document_from_file(path.with_extension("missing")),
        Err(JwkError::Io(_))
    ));
}

// Native Jw_cad batch conversion of each original JWK is the independent
// reference. Text endpoints in the input can differ from the rendered width.
#[test]
fn paper_geometry_and_styles_match_native_conversions_in_record_order() {
    let root = Path::new(SAMPLES);
    for name in CASES {
        let data = fs::read(root.join(format!("native/{name}.jwk"))).unwrap();
        let CadDocument::Jwk(doc) = parse_cad_document(&data).unwrap() else {
            panic!()
        };
        let reference =
            read_jws_document_from_file(root.join(format!("converted/{name}.jws"))).unwrap();
        assert!(doc.diagnostics.is_empty(), "{name}");
        assert_eq!(
            reference.header.group_scales,
            [doc.header.scale_denominator; 16]
        );
        assert_eq!(reference.header.origin, Coord2D::default());
        assert_eq!(reference.entities.len(), doc.entities.len());
        let norm = normalize_jwk_document(&doc).unwrap();
        let converted = convert_jwk_document(&doc, ConvertOptions::default()).unwrap();
        assert_eq!(norm.entities.len(), converted.document.entities.len());
        let indices: Vec<_> = reference
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                (!matches!(e, Entity::Text(t) if t.image_reference().is_some())).then_some(i)
            })
            .collect();
        assert_eq!(norm.report.source_entity_indices, indices);
        assert_eq!(norm.entities.len(), indices.len());
        for (a, i) in norm.entities.iter().zip(indices) {
            let b = &reference.entities[i];
            assert_eq!(a.base(), b.base(), "{name} #{i}");
            match (a, b) {
                (Entity::Arc(x), Entity::Arc(y)) => {
                    approx(x.center_x, y.center_x);
                    approx(x.center_y, y.center_y);
                    approx(x.radius, y.radius);
                    approx(x.flatness, y.flatness);
                    approx(x.start_angle, y.start_angle);
                    approx(x.arc_angle, y.arc_angle);
                    approx(x.tilt_angle, y.tilt_angle);
                    assert_eq!(x.is_full_circle, y.is_full_circle);
                }
                (Entity::Text(x), Entity::Text(y)) => {
                    approx(x.start_x, y.start_x);
                    approx(x.start_y, y.start_y);
                    approx(x.end_x, y.end_x);
                    approx(x.end_y, y.end_y);
                    approx(x.angle, y.angle);
                    assert_eq!(
                        (x.text_type, x.size_x, x.size_y, x.spacing),
                        (y.text_type, y.size_x, y.size_y, y.spacing)
                    );
                    assert_eq!(x.content, y.content);
                    assert_eq!(x.font_name, y.font_name);
                }
                _ => assert_eq!(a, b, "{name} #{i}"),
            }
        }
    }
}

#[test]
fn every_truncated_native_prefix_is_rejected() {
    let mut prefixes = 0;
    for name in CASES {
        let data = fs::read(Path::new(SAMPLES).join(format!("native/{name}.jwk"))).unwrap();
        for end in 0..data.len() {
            assert!(
                parse_jwk_document(&data[..end]).is_err(),
                "{name}: accepted {end}"
            );
            prefixes += 1;
        }
    }
    assert_eq!(prefixes, 6666);
}

fn with_csv(data: &[u8], csv: &str) -> Vec<u8> {
    let mut bytes = data.to_vec();
    bytes[200..399].fill(b' ');
    bytes[200..200 + csv.len()].copy_from_slice(csv.as_bytes());
    bytes[200 + csv.len()] = 0;
    bytes
}

fn patched(data: &[u8], offset: usize, field: &[u8]) -> Vec<u8> {
    let mut bytes = data.to_vec();
    bytes[offset..offset + field.len()].copy_from_slice(field);
    bytes
}

#[test]
fn malformed_headers_and_huge_declarations_fail_before_allocation() {
    for csv in [
        "-1,1,0,0,4,4,2,0,1",
        "2,1,,0,4,4,2,0,1",
        "2,1,0,0,4,4,2,0",
        "2,1,0,0,4,4,2,0,1,9",
        "2,1,0,0,NaN,4,2,0,1",
        "2,1,0,0,4,4,2,0,inf",
        "2,1,0,0,4,4,2,0,-1",
        "2,1,0,0,4,4,2,0,0",
        "2,1,0,0,4,4,2,1,1",
        "2,1,0,2,4,4,2,1,1",
    ] {
        assert!(parse_jwk_header(&with_csv(BASIC, csv)).is_err(), "{csv}");
    }
    for csv in [
        "18446744073709551616,1,0,0,4,4,2,0,1",
        "250000,1,0,0,4,4,2,0,1",
        "2,1,0,1,4,4,2,8388609,1",
    ] {
        assert!(
            matches!(
                parse_jwk_document(&with_csv(BASIC, csv)),
                Err(JwkError::LimitExceeded { .. })
            ),
            "{csv}"
        );
    }
    for at in [0, 12, 39, 104, 199, 200, 398, 399] {
        let data = patched(BASIC, at, &[0xff]);
        assert!(parse_jwk_header(&data).is_err(), "{at}");
    }
    let mut no_nul = BASIC.to_vec();
    no_nul[200..399].fill(b'1');
    assert!(parse_jwk_header(&no_nul).is_err());
    let empty = with_csv(&BASIC[..400], "0,0,0,0,0,0,1,0,1");
    assert!(parse_jwk_document(&empty).unwrap().entities.is_empty());
}

#[test]
fn invalid_model_values_and_overflowing_paper_coordinates_fail() {
    for (at, n) in [
        (400, f32::NAN),
        (452, f32::INFINITY),
        (466, f32::NEG_INFINITY),
        (474, 0.),
        (474, -1.),
        (530, f32::NAN),
        (546, f32::NAN),
    ] {
        let data = patched(MIXED, at, &n.to_le_bytes());
        assert_eq!(
            parse_jwk_document(&data).unwrap_err().byte_offset(),
            Some(at)
        );
    }
    assert!(parse_jwk_document(&patched(MIXED, 478, &[0, 0])).is_err());
    let tiny = with_csv(BASIC, "2,1,0,0,4,4,2,0,1e-307");
    let doc = parse_jwk_document(&tiny).unwrap();
    assert!(normalize_jwk_document(&doc).is_err());
    let doc = parse_jwk_document(BASIC).unwrap();
    for n in [0., -1., f64::NAN, f64::INFINITY] {
        let opts = ConvertOptions {
            text_em_scale: n,
            ..Default::default()
        };
        assert!(convert_jwk_document(&doc, opts).is_err());
    }
}

#[test]
fn conversion_rejects_nonfinite_heights_and_invalid_edited_geometry() {
    let mut doc = parse_jwk_document(MIXED).unwrap();
    let opts = ConvertOptions {
        text_em_scale: 1e-310,
        ..Default::default()
    };
    assert!(convert_jwk_document(&doc, opts).is_err());
    let JwkEntityData::Arc {
        tilt_angle_degrees, ..
    } = &mut doc.entities[3].data
    else {
        panic!()
    };
    *tilt_angle_degrees = f64::NAN;
    assert!(normalize_jwk_document(&doc).is_err());
    let JwkEntityData::Line { attributes, .. } = &mut doc.entities[0].data else {
        panic!()
    };
    attributes.layer.group = 16;
    assert_eq!(
        normalize_jwk_document(&doc).unwrap_err().byte_offset(),
        Some(400)
    );
}

#[test]
fn pool_references_must_be_bounded_sequential_and_terminated() {
    let data = patched(
        &patched(MIXED, 558, &0u32.to_le_bytes()),
        582,
        &8u32.to_le_bytes(),
    );
    let doc = parse_jwk_document(&data).unwrap();
    assert_eq!(doc.reference_base, Some(0));
    assert_eq!(
        normalize_jwk_document(&doc).unwrap(),
        normalize_jwk_document(&parse_jwk_document(MIXED).unwrap()).unwrap()
    );
    let unknown = patched(MIXED, 558, &1u32.to_le_bytes());
    assert!(matches!(
        parse_jwk_document(&unknown),
        Err(JwkError::UnsupportedLayout {
            byte_offset: 558,
            ..
        })
    ));
    for bad in [0, 1, 7, 9, 14, 0x4000_0008, u32::MAX] {
        let err = parse_jwk_document(&patched(&data, 582, &bad.to_le_bytes())).unwrap_err();
        assert_eq!(err.byte_offset(), Some(582));
    }
    for at in [590, 597, 600, 603] {
        let mut bytes = data.clone();
        bytes[at] = if bytes[at] == 0 { b'x' } else { 0 };
        assert!(parse_jwk_document(&bytes).is_err());
    }
    for len in [JWK_MAX_TEXT_BYTES, JWK_MAX_TEXT_BYTES + 1] {
        let mut input = with_csv(&data[..566], &format!("3,2,1,1,1,1,1,{},1", len + 1));
        input.resize(input.len() + len, b'A');
        input.push(0);
        assert_eq!(
            parse_jwk_document(&input).is_ok(),
            len == JWK_MAX_TEXT_BYTES
        );
    }
}

#[test]
fn warnings_retain_raw_evidence_and_do_not_add_entities() {
    let mut bytes = MIXED.to_vec();
    bytes[602] = 0x81;
    for i in [416, 438, 460] {
        bytes[i] = 0;
    }
    bytes[562] = 99;
    bytes.extend_from_slice(&BASIC[400..422]);
    let doc = parse_jwk_document(&bytes).unwrap();
    assert_eq!(doc.entities.len(), 8);
    let tail = doc.trailing_data.unwrap();
    assert_eq!((tail.byte_offset, tail.byte_length), (604, 22));
    assert!(
        matches!(&doc.entities[7].data,JwkEntityData::Text{raw_content,content,..}
        if raw_content.last()==Some(&0x81) && content.ends_with('\u{fffd}'))
    );
    let codes: Vec<_> = doc.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(
        codes,
        [
            "CP932_DECODE_REPLACED",
            "JWK_ATTRIBUTE_UNVERIFIED",
            "JWK_ATTRIBUTE_UNVERIFIED",
            "JWK_TRAILING_DATA"
        ]
    );
    assert!(
        matches!(&doc.diagnostics[1].details,DiagnosticDetails::Unverified(d) if d.count==3 && d.byte_offset==416)
    );
    let norm = normalize_jwk_document(&doc).unwrap();
    assert_eq!(norm.report.diagnostics, doc.diagnostics);
    assert_eq!(doc.diagnostics[3].trailing_data_details(), Some(&tail));
    assert_eq!(norm.entities[0].base().pen_style, 1);
    assert!(matches!(&norm.entities[6], Entity::Text(t) if t.text_type==1));
}

#[test]
fn signed_fixed_point_sweeps_distinguish_a_single_unit_from_a_full_turn() {
    const DEG: i32 = 65536;
    const TURN: i32 = 360 * DEG;
    for (start, end, expected) in [
        (-30 * DEG, 30 * DEG, 60 * DEG),
        (330 * DEG, 390 * DEG, 60 * DEG),
        (TURN, 0, TURN),
        (15 * DEG, 15 * DEG, TURN),
        (0, TURN - 1, TURN - 1),
        (0, 1, 1),
        (
            i32::MIN,
            i32::MAX,
            ((u32::MAX as i64) % i64::from(TURN)) as i32,
        ),
    ] {
        let mut input = BASIC.to_vec();
        for (at, n) in [(458, start), (462, end), (466, -10 * DEG)] {
            input[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        let doc = parse_jwk_document(&input).unwrap();
        let JwkEntityData::Arc {
            start_angle_degrees,
            end_angle_degrees,
            tilt_angle_degrees,
            sweep_angle_degrees,
            is_full_circle,
            ..
        } = doc.entities[2].data
        else {
            panic!()
        };
        assert_eq!(start_angle_degrees, f64::from(start) / 65536.);
        assert_eq!(end_angle_degrees, f64::from(end) / 65536.);
        assert_eq!(tilt_angle_degrees, -10.);
        assert_eq!(sweep_angle_degrees, f64::from(expected) / 65536.);
        assert_eq!(is_full_circle, expected == TURN);
        let dxf = convert_jwk_document(&doc, ConvertOptions::default()).unwrap();
        match &dxf.document.entities[2] {
            DxfEntity::Arc(arc) => {
                approx(
                    arc.start_angle,
                    (start_angle_degrees - 10.).rem_euclid(360.),
                );
                approx(arc.end_angle, (end_angle_degrees - 10.).rem_euclid(360.));
                assert!(!is_full_circle);
            }
            DxfEntity::Circle(_) => assert!(is_full_circle),
            _ => panic!(),
        }
    }
}

#[test]
fn a_radius_ratio_above_one_swaps_ellipse_axes_once() {
    let data = patched(MIXED, 478, &20000u16.to_le_bytes());
    let doc = parse_jwk_document(&data).unwrap();
    for explode_inserts in [false, true] {
        let dxf = convert_jwk_document(
            &doc,
            ConvertOptions {
                explode_inserts,
                ..Default::default()
            },
        )
        .unwrap();
        let DxfEntity::Ellipse(ellipse) = &dxf.document.entities[3] else {
            panic!()
        };
        approx(ellipse.major_axis_x, 0.);
        approx(ellipse.major_axis_y, 16.);
        approx(ellipse.minor_ratio, 0.5);
        approx(ellipse.end_param, 240_f64.to_radians() - PI / 2.);
    }
}

#[test]
fn curve_restarts_and_persisted_flags_are_distinct() {
    for (markers, groups) in [
        ([0x40, 0x40, 0xc0], [1, 1, 1]),
        ([0x80, 0xc0, 0x80], [1, 1, 2]),
        ([0x40, 0, 0x40], [1, 0, 2]),
        ([0xc0, 0xc0, 0xc0], [1, 2, 3]),
    ] {
        let mut data = MIXED.to_vec();
        for (i, marker) in markers.iter().enumerate() {
            let at = 420 + 22 * i;
            data[at..at + 2].copy_from_slice(&(0x100au16 | marker).to_le_bytes());
        }
        let doc = parse_jwk_document(&data).unwrap();
        let norm = normalize_jwk_document(&doc).unwrap();
        for i in 0..3 {
            assert_eq!(norm.entities[i].base().group, groups[i]);
            assert_eq!(norm.entities[i].base().flag, 0x1000 | markers[i]);
            assert!(
                matches!(&doc.entities[i].data,JwkEntityData::Line{attributes,..} if attributes.flags_raw==0x100a|markers[i])
            );
        }
    }
}

#[test]
fn empty_text_is_omitted_but_an_incomplete_image_prefix_is_a_label() {
    let mut data = with_csv(&MIXED[..599], "3,2,1,2,1,1,1,9,1");
    data[590..597].copy_from_slice(b"^@BM123");
    data[598] = 0;
    let doc = parse_jwk_document(&data).unwrap();
    let norm = normalize_jwk_document(&doc).unwrap();
    assert_eq!(norm.report.omitted_image_references, 0);
    assert_eq!(norm.report.omitted_empty_texts, 1);
    assert_eq!(norm.report.source_entity_indices, [0, 1, 2, 3, 4, 5, 6]);
    assert!(matches!(&norm.entities[6],Entity::Text(t) if t.content=="^@BM123"));
}

/// The header CSV of `data` without its NUL: `fill` runs to the end of the line.
fn csv_without_nul(data: &[u8], fill: u8) -> (Vec<u8>, usize) {
    let mut bytes = data.to_vec();
    let nul = 200 + bytes[200..399].iter().position(|&b| b == 0).unwrap();
    bytes[nul..399].fill(fill);
    (bytes, nul)
}

// Symbols written by other programs pad the CSV with spaces and store no NUL.
#[test]
fn a_header_csv_may_end_at_space_padding() {
    let reference = parse_jwk_document(MIXED).unwrap();
    let (spaces, end) = csv_without_nul(MIXED, b' ');
    let doc = parse_jwk_document(&spaces).unwrap();
    assert_eq!(doc.header.counts, reference.header.counts);
    assert_eq!(doc.header.preview, reference.header.preview);
    assert_eq!(
        doc.header.scale_denominator,
        reference.header.scale_denominator
    );
    assert_eq!(doc.header.layout, reference.header.layout);
    assert_eq!(doc.header.raw_bytes, &spaces[..JWK_HEADER_SIZE]);
    assert_eq!(doc.entities, reference.entities);
    assert_eq!(doc.diagnostics.len(), 1);
    assert_eq!(doc.diagnostics[0].code, "JWK_ATTRIBUTE_UNVERIFIED");
    assert!(matches!(
        &doc.diagnostics[0].details,
        DiagnosticDetails::Unverified(d)
            if d.field == "header.csv_terminator" && d.byte_offset == end && d.count == 1
    ));
    assert_eq!(
        normalize_jwk_document(&doc).unwrap().entities,
        normalize_jwk_document(&reference).unwrap().entities
    );

    // Spaces before the NUL are padding as well.
    let mut late_nul = spaces.clone();
    late_nul[end + 3] = 0;
    let doc = parse_jwk_document(&late_nul).unwrap();
    assert_eq!(doc.entities, reference.entities);
    assert_eq!(doc.diagnostics.len(), 1);

    // The padding holds spaces only, and a line of padding has no fields.
    for at in [end + 1, 398] {
        assert!(
            parse_jwk_header(&patched(&spaces, at, b"1")).is_err(),
            "{at}"
        );
    }
    let mut after_nul = late_nul.clone();
    after_nul[end + 4] = b'1';
    assert!(parse_jwk_header(&after_nul).is_err());
    let mut blank = MIXED.to_vec();
    blank[200..399].fill(b' ');
    assert!(parse_jwk_header(&blank).is_err());
    let (unterminated, _) = csv_without_nul(MIXED, b'1');
    assert!(parse_jwk_header(&unterminated).is_err());
}

// A text keeps its preset where the preset spans the stored baseline.
#[test]
fn stored_baseline_sizing_scales_only_text_the_preset_does_not_span() {
    let root = Path::new(SAMPLES);
    for name in CASES {
        if *name == "free" {
            continue;
        }
        let data = fs::read(root.join(format!("native/{name}.jwk"))).unwrap();
        let doc = parse_jwk_document(&data).unwrap();
        let fitted = normalize_jwk_document_with(&doc, JwkTextSizing::StoredBaseline).unwrap();
        assert_eq!(fitted, normalize_jwk_document(&doc).unwrap(), "{name}");
        assert_eq!(fitted.texts_sized_from_baseline, 0, "{name}");
    }
    let doc = parse_jwk_document(MIXED).unwrap();
    assert_eq!(
        normalize_jwk_document_with(&doc, JwkTextSizing::ReferencePresets).unwrap(),
        normalize_jwk_document(&doc).unwrap()
    );

    // "配管A12" of preset 3 spans 12 mm. Store a baseline of 120 mm instead.
    let Entity::Text(reference) = &normalize_jwk_document(&doc).unwrap().entities[6] else {
        panic!()
    };
    approx(reference.end_x - reference.start_x, 12.);
    let end_x = (reference.start_x + 120.) as f32;
    let long = patched(MIXED, 542 + 8, &end_x.to_le_bytes());
    let doc = parse_jwk_document(&long).unwrap();
    let preset = normalize_jwk_document(&doc).unwrap();
    assert_eq!(preset.texts_sized_from_baseline, 0);
    assert_eq!(preset.report.text_endpoints_adjusted, 1);
    approx(preset.report.max_text_endpoint_delta_mm, 108.);
    assert_eq!(&preset.entities[6], &Entity::Text(reference.clone()));
    let fitted = normalize_jwk_document_with(&doc, JwkTextSizing::StoredBaseline).unwrap();
    assert_eq!(fitted.texts_sized_from_baseline, 1);
    assert_eq!(fitted.report.text_endpoints_adjusted, 0);
    assert_eq!(fitted.report.max_text_endpoint_delta_mm, 0.);
    assert_eq!(fitted.entities[..6], preset.entities[..6]);
    assert_eq!(fitted.entities[7], preset.entities[7]);
    let Entity::Text(text) = &fitted.entities[6] else {
        panic!()
    };
    approx(text.size_x, 30.);
    approx(text.size_y, 30.);
    approx(text.spacing, 5.);
    approx(text.end_x, reference.start_x + 120.);
    approx(text.end_y, reference.start_y);
    assert_eq!(
        (text.start_x, text.start_y, text.angle, text.text_type),
        (
            reference.start_x,
            reference.start_y,
            reference.angle,
            reference.text_type
        )
    );
    assert_eq!(text.content, reference.content);

    // A free-size text was registered wider than the preset it was given.
    let data = fs::read(root.join("native/free.jwk")).unwrap();
    let doc = parse_jwk_document(&data).unwrap();
    let preset = normalize_jwk_document(&doc).unwrap();
    let fitted = normalize_jwk_document_with(&doc, JwkTextSizing::StoredBaseline).unwrap();
    assert_eq!(preset.report.text_endpoints_adjusted, 1);
    assert_eq!(fitted.texts_sized_from_baseline, 1);
    assert_eq!(fitted.report.text_endpoints_adjusted, 0);

    // A text without a baseline keeps the preset.
    let start = MIXED[542..550].to_vec();
    let doc = parse_jwk_document(&patched(MIXED, 542 + 8, &start)).unwrap();
    let fitted = normalize_jwk_document_with(&doc, JwkTextSizing::StoredBaseline).unwrap();
    assert_eq!(fitted.texts_sized_from_baseline, 0);
    assert_eq!(&fitted.entities[6], &Entity::Text(reference.clone()));
}
