"""DOS registered symbols through the Python API and CLI."""

import hashlib
import json
import struct
import subprocess
import sys
from pathlib import Path

import pytest

import ezjww

ROOT = Path(__file__).resolve().parents[2]
SAMPLES = ROOT / "jwk_samples"


def sample(name="m01"):
    return str(SAMPLES / "native" / f"{name}.jwk")


def test_native_fixtures_and_dispatch(tmp_path):
    manifest = json.loads((SAMPLES / "manifest.json").read_text(encoding="utf-8"))
    inputs = tmp_path / "inputs"
    subprocess.run(
        [sys.executable, str(ROOT / "scripts/jwk/make_inputs.py"), str(inputs)],
        check=True,
    )
    assert len(manifest["cases"]) == 12
    for case in manifest["cases"]:
        name = case["name"]
        original = inputs / case["input"]
        if not original.exists():
            original = ROOT / "jws_samples/inputs" / case["input"]
        path = sample(name)
        reference = SAMPLES / "converted" / f"{name}.jws"
        for file, key in ((original, "input"), (Path(path), "jwk"), (reference, "jws")):
            assert (
                hashlib.sha256(file.read_bytes()).hexdigest() == case[f"{key}_sha256"]
            )
        assert ezjww.detect_file_format(path) == "jwk"
        assert ezjww.is_jwk_file(path)
        assert not any(
            test(path)
            for test in (ezjww.is_jws_file, ezjww.is_jww_file, ezjww.is_jwc_file)
        )
        doc = ezjww.read_jwk_document(path)
        assert doc["header"] == ezjww.read_jwk_header(path)
        assert doc["header"]["source_version"] is None
        assert doc["header"]["raw_bytes"] == list(Path(path).read_bytes()[:400])
        assert doc["diagnostics"] == []
        assert doc["trailing_data"] is None
        assert ezjww.read_cad_document(path) == {"format": "jwk", "document": doc}
        drawing = ezjww.readfile(Path(path))
        assert drawing.source_format == "jwk"
        assert drawing.source_document == doc
        assert drawing.jww_document is None
        assert drawing.text_encoding == "cp932"
        assert drawing.images == []
        assert drawing.modelspace() and drawing.bbox()
        assert len(doc["entities"]) == len(
            ezjww.read_jws_document(str(reference))["entities"]
        )


def test_stored_model_coordinates_and_standalone_paper_view():
    original = ezjww.readfile(sample())
    for name, scale in [("m01", 1), ("m50", 50), ("m025", 0.25)]:
        drawing = ezjww.readfile(sample(name))
        source = drawing.source_document
        assert source["header"]["scale_denominator"] == scale
        assert source["entities"][0]["end"]["x"] == 30 * scale
        assert source["entities"][5]["position"] == {"x": -85 * scale, "y": -55 * scale}
        assert source["entities"][5]["layer"] == {"group": 1, "layer": 5}
        assert source["entities"][6]["content"] == "配管A12"
        assert source["entities"][7]["raw_content"] == list("ABCｶﾅ".encode("cp932"))
        assert source["entity_counts"] == {"LINE": 3, "ARC": 2, "POINT": 1, "TEXT": 2}
        assert drawing.to_dxf()["entities"] == original.to_dxf()["entities"]
        assert drawing.bbox() == original.bbox()
        assert drawing.stats()["by_type"]["ELLIPSE"] == 1
        assert drawing.modelspace().query("TEXT")[1]["rotation"] == 90
        assert drawing.modelspace().query("LINE", layer="2-7")[0]["x1"] == -80
        report = drawing.to_dxf()["jwk_conversion_report"]
        assert report == drawing.audit()["jwk_conversion_report"]
        assert report == drawing.report()["jwk_conversion_report"]
        assert report["coordinate_space"] == "paper_millimeters"
        assert report["scale_denominator"] == scale
        assert report["source_entity_indices"] == list(range(8))
        assert not drawing.audit()["has_issues"]
    shifted = ezjww.readfile(sample("b02")).modelspace().query("CIRCLE")[0]
    assert (shifted["center_x"], shifted["center_y"], shifted["radius"]) == (-10, 10, 5)
    grouped = ezjww.readfile(sample("g50"), jwc_coordinates="model_millimeters")
    line = grouped.modelspace().query("LINE", layer="1-0")[0]
    assert (line["x1"], line["x2"], line["y1"]) == (-50, -30, -40)


@pytest.mark.parametrize("version", ["AC1015", "AC1024"])
def test_dxf_entry_points_and_report(version, tmp_path):
    path = sample("m50")
    target = tmp_path / f"{version}.dxf"
    drawing = ezjww.readfile(path)
    content = drawing.to_dxf_string(target_version=version)
    drawing.save_dxf(target, target_version=version)
    assert (
        target.read_text()
        == content
        == ezjww.read_dxf_string(path, target_version=version)
    )
    assert version in content and "$INSUNITS\n 70\n4\n" in content
    assert r"\U+914D\U+7BA1A12" in content
    ezjww.write_dxf(path, str(target), target_version=version)
    assert target.read_text() == content
    written = ezjww.write_dxf_with_report(path, str(target), target_version=version)
    assert target.read_text() == content
    assert written["source_format"] == "jwk"
    assert written["source_profile"] == "fixed400_basic_v1"
    assert written["source_version"] is None
    assert written["source_entities"] == written["converted_entities"] == 8
    assert written["source_entity_counts"] == drawing.source_document["entity_counts"]
    assert written["converted_entity_counts"] == drawing.stats()["by_type"]
    assert written["jwk_conversion_report"] == drawing.to_dxf()["jwk_conversion_report"]
    assert (
        ezjww.read_dxf_document(path, text_em_scale=2)["entities"][6]["height"] == 1.5
    )


def test_text_height_overflow_is_rejected_before_writing(tmp_path):
    out = tmp_path / "overflow.dxf"
    with pytest.raises(ValueError, match="text height"):
        ezjww.write_dxf(sample(), str(out), text_em_scale=1e-310)
    assert not out.exists()


def test_oversized_document_still_allows_header_inspection(tmp_path):
    path = tmp_path / "large.jwk"
    with path.open("wb") as f:
        f.write(Path(sample()).read_bytes())
        f.truncate(64 * 1024 * 1024 + 1)
    assert ezjww.read_jwk_header(str(path))["layout"]["declared_end"] == 604
    with pytest.raises(ValueError, match="JWK limit exceeded"):
        ezjww.readfile(path)


def test_image_placement_is_preserved_but_never_loaded(tmp_path):
    path = sample("imag")
    drawing = ezjww.readfile(path)
    source = drawing.source_document["entities"][-1]
    assert source["type"] == "text"
    assert source["content"].startswith("^@BM%temp%symbol.bmp")
    assert "symbol.bmp" not in drawing.to_dxf_string()
    audit = drawing.audit()
    assert audit["issue_codes"] == ["UNSUPPORTED_DXF_ENTITIES"]
    assert audit["unsupported_entities"] == ["IMAGE_REFERENCE"]
    report = ezjww.write_dxf_with_report(path, str(tmp_path / "image.dxf"))
    assert report["unsupported_entity_counts"] == {"IMAGE_REFERENCE": 1}
    assert report["jwk_conversion_report"]["omitted_image_references"] == 1
    assert report["jwk_conversion_report"]["source_entity_indices"] == [0, 1]


def test_filename_does_not_select_parser_and_headers_are_independent(tmp_path):
    p = tmp_path / "anything.bin"
    with pytest.raises(OSError):
        ezjww.read_jwk_document(str(p))
    raw = Path(sample()).read_bytes()
    p.write_bytes(raw)
    assert ezjww.readfile(p).source_format == "jwk"
    for read in (
        ezjww.read_header,
        ezjww.read_document,
        ezjww.read_jwc_document,
        ezjww.read_jws_document,
    ):
        with pytest.raises(ValueError):
            read(str(p))
    p.write_bytes(raw[:400])
    assert ezjww.read_jwk_header(str(p))["layout"]["declared_end"] == 604
    for data in [
        raw[:12],
        raw[:400],
        raw[:-1],
        raw[:582] + struct.pack("<I", 0) + raw[586:],
    ]:
        p.write_bytes(data)
        assert ezjww.is_jwk_file(str(p))
        for read in (
            ezjww.read_jwk_document,
            ezjww.read_cad_document,
            ezjww.readfile,
            ezjww.read_dxf_document,
            ezjww.read_dxf_string,
        ):
            with pytest.raises(ValueError, match="JWK at byte"):
                read(str(p))
    p = tmp_path / "key.jwk"
    p.write_bytes(b'{"kty":"EC"}')
    assert ezjww.detect_file_format(str(p)) is None
    with pytest.raises(ValueError, match="unrecognized CAD"):
        ezjww.readfile(p)


def test_header_diagnostics_and_source_report_keep_original_bytes(tmp_path, capsys):
    p = tmp_path / "warning.JWK"
    raw = bytearray(Path(sample()).read_bytes())
    raw[416] = 0
    raw[602] = 0x81
    p.write_bytes(raw + b"x" * 22)
    drawing = ezjww.readfile(p)
    source = drawing.source_document
    assert len(source["entities"]) == 8
    assert source["entities"][-1]["content"].endswith("\ufffd")
    assert source["entities"][-1]["raw_content"][-1] == 0x81
    assert source["trailing_data"] == {"byte_offset": 604, "byte_length": 22}
    audit = drawing.audit()
    assert audit["has_issues"] and audit["decode_replacement_characters"] == 1
    assert audit["issue_codes"] == [
        "CP932_DECODE_REPLACED",
        "JWK_ATTRIBUTE_UNVERIFIED",
        "JWK_TRAILING_DATA",
    ]
    assert source["diagnostics"][-1]["details"] == source["trailing_data"]
    assert audit["jwk_conversion_report"]["diagnostics"] == source["diagnostics"]
    assert ezjww._run(["info", str(p)]) == 0
    info = capsys.readouterr().out
    assert "scale_denominator: 1" in info and "JWK_TRAILING_DATA" in info
    assert ezjww._run(["audit", str(p), "--fail-on-issues"]) == 3


@pytest.mark.parametrize("command", ["info", "audit", "bbox", "stats", "report"])
def test_cli_json(command, capsys):
    assert ezjww._run([command, sample("m50"), "--json"]) == 0
    result = json.loads(capsys.readouterr().out)
    assert result
    if command in {"info", "audit", "report"}:
        assert result["source_format"] == "jwk"
    if command in {"audit", "report"}:
        assert result["jwk_conversion_report"]["scale_denominator"] == 50


def test_cli_conversion_and_collision_preflight(tmp_path, capsys):
    inputs = tmp_path / "inputs"
    inputs.mkdir()
    symbol = inputs / "a.JWK"
    symbol.write_bytes(Path(sample()).read_bytes())
    output = tmp_path / "single.dxf"
    report = tmp_path / "report.json"
    assert (
        ezjww._run(
            [
                "to-dxf",
                str(symbol),
                "-o",
                str(output),
                "--report",
                "json",
                "--report-path",
                str(report),
            ]
        )
        == 0
    )
    assert (
        json.loads(report.read_text(encoding="utf-8"))["audit"]["source_format"]
        == "jwk"
    )
    out_dir = tmp_path / "out"
    args = ["to-dxf-dir", str(inputs), "-o", str(out_dir)]
    assert ezjww._run(args) == 0
    assert (out_dir / "a.dxf").read_bytes() == output.read_bytes()
    (inputs / "a.jws").write_bytes((SAMPLES / "converted/m01.jws").read_bytes())
    (inputs / "0.jwk").write_bytes(symbol.read_bytes())
    assert ezjww._run(args) == 2
    assert "output collision" in capsys.readouterr().err
    assert not (out_dir / "0.dxf").exists()


def test_cli_plot(tmp_path):
    pytest.importorskip("matplotlib")
    out = tmp_path / "preview.png"
    assert ezjww._run(["plot", sample("shp"), "-o", str(out)]) == 0
    assert out.read_bytes().startswith(b"\x89PNG")
