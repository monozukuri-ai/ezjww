#!/usr/bin/env python3
"""Stage the single Windows extension for signing, or repackage its signed copy.

Only the PE checksum, certificate table entry, alignment and appended signature
may change. Windows verifies trust separately in check-wheel.py before import.
"""

from __future__ import annotations

import argparse
import base64
import csv
import hashlib
import io
import re
import struct
import tempfile
import zipfile
from pathlib import Path

CORE = "ezjww/_core.pyd"


def record_row(name: str, data: bytes) -> list[str]:
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
    return [name, "sha256=" + digest.decode("ascii"), str(len(data))]


def read_payload(archive: zipfile.ZipFile, record: str) -> dict[str, bytes]:
    names = archive.namelist()
    if len({n.casefold() for n in names}) != len(names):
        raise ValueError("duplicate wheel entry")
    binaries = [n for n in names if n.lower().endswith((".pyd", ".dll", ".exe"))]
    if binaries != [CORE] or record not in names:
        raise ValueError("expected only ezjww/_core.pyd and the wheel RECORD")
    files = {name: archive.read(name) for name in names if name != record}
    rows = csv.reader(io.StringIO(archive.read(record).decode("utf-8")))
    expected = [record_row(name, data) for name, data in files.items()]
    if sorted(rows) != sorted(expected + [[record, "", ""]]):
        raise ValueError("wheel RECORD does not match its contents")
    return files


def pe_fields(data: bytes) -> tuple[int, int]:
    # IMAGE_OPTIONAL_HEADER64.CheckSum and DataDirectory[SECURITY].
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError("invalid DOS header")
    pe = struct.unpack_from("<I", data, 60)[0]
    opt = pe + 24
    if (
        pe < 64
        or opt + 152 > len(data)
        or data[pe : pe + 6] != b"PE\0\0\x64\x86"
        or struct.unpack_from("<H", data, pe + 20)[0] < 152
        or struct.unpack_from("<H", data, opt)[0] != 0x20B
        or struct.unpack_from("<I", data, opt + 108)[0] < 5
    ):
        raise ValueError("expected a Windows x64 PE image")
    return opt + 64, opt + 112 + 4 * 8


def certificate_offset(data: bytes) -> int:
    """Reject missing/truncated WIN_CERTIFICATE records, without inferring trust."""
    _, security = pe_fields(data)
    start, size = struct.unpack_from("<II", data, security)
    if start < security + 8 or start % 8 or size <= 8 or start + size != len(data):
        raise ValueError("missing or invalid appended certificate table")
    length, revision, kind = struct.unpack_from("<IHH", data, start)
    if not 8 < length <= size or (revision, kind) != (0x0200, 2):
        raise ValueError("expected an embedded PKCS signed-data certificate")
    return start


def check_signed_copy(original: bytes, signed: bytes) -> None:
    checksum, security = pe_fields(original)
    if original[security : security + 8] != bytes(8):
        raise ValueError("input extension already has a certificate table")
    start = certificate_offset(signed)
    padding = -len(original) % 8
    normalized = bytearray(signed[:start])
    for pos, length in ((checksum, 4), (security, 8)):
        normalized[pos : pos + length] = original[pos : pos + length]
    if normalized != original + bytes(padding):
        raise ValueError("signed extension differs from this build")


def process(
    wheel_dir: Path, *, extract: Path | None = None, signed: Path | None = None
) -> str:
    if (extract is None) == (signed is None):
        raise ValueError("specify either extract or signed")
    wheels = list(wheel_dir.glob("*.whl"))
    if len(wheels) != 1:
        raise ValueError("expected one Windows wheel")
    wheel = wheels[0]
    match = re.fullmatch(r"ezjww-(\d+\.\d+\.\d+)-cp39-abi3-win_amd64\.whl", wheel.name)
    if not match:
        raise ValueError("unexpected Windows wheel name")
    version = match[1]
    record = f"ezjww-{version}.dist-info/RECORD"
    with zipfile.ZipFile(wheel) as archive:
        files = read_payload(archive, record)
        entries = archive.infolist()
    if signed is None:
        assert extract is not None
        _, security = pe_fields(files[CORE])
        if files[CORE][security : security + 8] != bytes(8):
            raise ValueError("input extension already has a certificate table")
        extract.parent.mkdir(parents=True, exist_ok=True)
        extract.write_bytes(files[CORE])
        return version

    replacement = signed.read_bytes()
    check_signed_copy(files[CORE], replacement)
    files[CORE] = replacement
    rows = io.StringIO()
    writer = csv.writer(rows, lineterminator="\n")
    writer.writerows(record_row(name, data) for name, data in files.items())
    writer.writerow([record, "", ""])
    with tempfile.TemporaryDirectory(dir=wheel_dir) as work:
        candidate = Path(work) / wheel.name
        with zipfile.ZipFile(candidate, "w") as out:
            for entry in entries:
                data = (
                    rows.getvalue().encode("utf-8")
                    if entry.filename == record
                    else files[entry.filename]
                )
                out.writestr(entry, data)
        with zipfile.ZipFile(candidate) as archive:
            if read_payload(archive, record) != files:
                raise ValueError("unexpected changes while repacking wheel")
        candidate.replace(wheel)
    return version


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wheel-dir", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--extract", type=Path)
    mode.add_argument("--signed", type=Path)
    print(process(**vars(parser.parse_args())))
