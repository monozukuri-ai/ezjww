"""Check wheel reassembly and release evidence without a signing credential."""

import base64
import csv
import hashlib
import io
import json
import runpy
import struct
import sys
import zipfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
WINDOWS = runpy.run_path(str(ROOT / "scripts/windows-wheel.py"))
CORE = "ezjww/_core.pyd"
VERSION = "1.2.3"
NAME = f"ezjww-{VERSION}-cp39-abi3-win_amd64.whl"
RECORD = f"ezjww-{VERSION}.dist-info/RECORD"


def pe_image() -> bytes:
    # Minimal PE32+ header with some non-aligned payload for reassembly tests.
    data = bytearray(512)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 128)
    data[128:134] = b"PE\0\0\x64\x86"
    struct.pack_into("<HHH", data, 148, 240, 0x2022, 0x20B)
    struct.pack_into("<I", data, 152 + 108, 16)
    return bytes(data) + b"code"


def with_table(data: bytes) -> bytes:
    # A placeholder table can test byte identity, never Authenticode trust.
    result = bytearray(data + bytes(-len(data) % 8))
    struct.pack_into("<I", result, 152 + 64, 12345)
    struct.pack_into("<II", result, 152 + 144, len(result), 16)
    return bytes(result) + struct.pack("<IHH", 16, 0x0200, 2) + bytes(8)


def make_wheel(path: Path, *, corrupt=False, extra=False) -> None:
    files = {CORE: pe_image(), "ezjww/__init__.py": b"# unchanged\n"}
    if extra:
        files["ezjww/other.dll"] = b"unexpected"
    rows = io.StringIO()
    writer = csv.writer(rows)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as wheel:
        for name, data in files.items():
            digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(
                b"="
            )
            writer.writerow([name, "sha256=" + digest.decode(), len(data)])
            wheel.writestr(name, b"damaged" if corrupt else data)
        writer.writerow([RECORD, "", ""])
        wheel.writestr(RECORD, rows.getvalue())


def test_roundtrip_changes_only_core_and_its_record(tmp_path):
    wheel = tmp_path / NAME
    make_wheel(wheel)
    dll = tmp_path / "unsigned/_core.dll"
    assert WINDOWS["process"](tmp_path, extract=dll) == VERSION
    assert dll.read_bytes() == pe_image()
    replacement = with_table(dll.read_bytes())
    dll.write_bytes(replacement)
    WINDOWS["process"](tmp_path, signed=dll)
    with zipfile.ZipFile(wheel) as archive:
        assert archive.read(CORE) == replacement
        assert archive.read("ezjww/__init__.py") == b"# unchanged\n"
        rows = list(csv.reader(io.StringIO(archive.read(RECORD).decode())))
        assert len(rows) == len(archive.namelist()) == 3
        assert rows[-1] == [RECORD, "", ""]
        for name, digest, size in rows[:-1]:
            data = archive.read(name)
            assert int(size) == len(data)
            assert digest.startswith("sha256=")
            assert (
                base64.urlsafe_b64decode(digest[7:] + "=")
                == hashlib.sha256(data).digest()
            )
    with pytest.raises(ValueError, match="already"):
        WINDOWS["process"](tmp_path, extract=dll)


@pytest.mark.parametrize("damage", ["unsigned", "truncated", "different", "invalid"])
def test_failed_repack_leaves_input_intact(tmp_path, damage):
    wheel = tmp_path / NAME
    make_wheel(wheel)
    original = wheel.read_bytes()
    signed = tmp_path / "_core.dll"
    signed.write_bytes(
        {
            "unsigned": pe_image(),
            "truncated": with_table(pe_image())[:-1],
            "different": with_table(pe_image().replace(b"code", b"edit")),
            "invalid": b"not a PE file",
        }[damage]
    )
    with pytest.raises(ValueError):
        WINDOWS["process"](tmp_path, signed=signed)
    assert wheel.read_bytes() == original


@pytest.mark.parametrize("problem", ["corrupt", "extra", "ambiguous", "platform"])
def test_rejects_unexpected_signing_inputs(tmp_path, problem):
    name = NAME.replace("win_amd64", "linux_x86_64") if problem == "platform" else NAME
    make_wheel(tmp_path / name, corrupt=problem == "corrupt", extra=problem == "extra")
    if problem == "ambiguous":
        make_wheel(tmp_path / "other.whl")
    output = tmp_path / "unsigned/_core.dll"
    with pytest.raises(ValueError):
        WINDOWS["process"](tmp_path, extract=output)
    assert not output.exists()


@pytest.mark.skipif(sys.version_info < (3, 11), reason="release tooling uses tomllib")
def test_signed_release_requires_matching_windows_evidence(tmp_path):
    verify = runpy.run_path(str(ROOT / "scripts/check-release.py"))["verify_artifacts"]
    make_wheel(tmp_path / NAME)
    dll = tmp_path / "_core.dll"
    dll.write_bytes(with_table(pe_image()))
    WINDOWS["process"](tmp_path, signed=dll)
    names = [NAME, "linux.whl", "arm.whl", "mac.whl", "src.tar.gz", "pkg.tgz"]
    for index, name in enumerate(names):
        path = tmp_path / name
        if name != NAME:
            path.write_bytes(name.encode())
        key = "wheel" if name.endswith(".whl") else "archive"
        report = {
            "version": VERSION,
            key: "C:\\dist\\" + name,
            key + "_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        }
        (tmp_path / f"{index}-verification.json").write_text(json.dumps(report))
    with pytest.raises(ValueError, match="Authenticode"):
        verify(tmp_path, VERSION, require_windows_signature=True)
    windows = tmp_path / "0-verification.json"
    report = json.loads(windows.read_text())
    signature = {
        "status": "Valid",
        "publisher": "SignPath Foundation",
        "signer_thumbprint": "signer",
        "timestamp_thumbprint": "timestamp",
        "pyd_sha256": hashlib.sha256(dll.read_bytes()).hexdigest(),
    }
    report["payload"] = {"authenticode": signature}
    report["extension_sha256"] = hashlib.sha256(pe_image()).hexdigest()
    windows.write_text(json.dumps(report))
    with pytest.raises(ValueError, match="does not match Authenticode"):
        verify(tmp_path, VERSION, require_windows_signature=True)
    report["extension_sha256"] = signature["pyd_sha256"]
    windows.write_text(json.dumps(report))
    assert verify(tmp_path, VERSION, require_windows_signature=True) == sorted(names)
    for key in signature:
        report["payload"]["authenticode"] = {**signature, key: ""}
        windows.write_text(json.dumps(report))
        with pytest.raises(ValueError, match="Authenticode"):
            verify(tmp_path, VERSION, require_windows_signature=True)
    (tmp_path / NAME).rename(tmp_path / "other.whl")
    with pytest.raises(ValueError, match="Windows x64"):
        verify(tmp_path, VERSION, require_windows_signature=True)
