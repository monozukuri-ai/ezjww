from __future__ import annotations

import argparse
import copy
import gzip
import json
import math
import os
import re
import sys
import tempfile
import unicodedata
import warnings
from collections import Counter
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from ezjww import _core

if TYPE_CHECKING:
    from ezjww._core import JwwDocument, JwwWriteConversion, JwwWriteDocument
from ezjww._core import (
    detect_file_format,
    hello_from_bin,
    image_reference,
    image_reference_content,
    is_jwc_file,
    is_jwk_file,
    is_jws_file,
    is_jww_file,
    read_cad_document,
    read_document,
    read_dxf_document,
    read_dxf_string,
    read_header,
    read_jwc_document,
    read_jwc_header,
    read_jwk_document,
    read_jwk_header,
    read_jws_document,
    read_jws_header,
    write_dxf,
    write_dxf_with_report,
)
from ezjww.diagnostics import (
    ALL_ISSUE_CODES,
    BLOCK_LIST_TRUNCATED,
    CP932_DECODE_REPLACED,
    ENTITY_LIST_TRUNCATED,
    IMAGE_LIST_TRUNCATED,
    ISSUE_CODES,
    TEXT_ENCODING_DETECTED,
    UNRESOLVED_BLOCK_REFERENCES,
    UNSUPPORTED_DXF_ENTITIES,
    IssueCode,
    issue_code_details,
)
from ezjww.plot import plot_dxf_document, plot_jww

__all__ = [
    "ALL_ISSUE_CODES",
    "BLOCK_LIST_TRUNCATED",
    "Drawing",
    "JwwDrawing",
    "JwwModelspace",
    "to_jww_bytes",
    "to_write_document",
    "new_jww_document",
    "ENTITY_LIST_TRUNCATED",
    "IMAGE_LIST_TRUNCATED",
    "ISSUE_CODES",
    "TEXT_ENCODING_DETECTED",
    "compress_image",
    "decompress_image",
    "image_reference",
    "image_reference_content",
    "IssueCode",
    "Modelspace",
    "audit",
    "bbox",
    "detect_file_format",
    "hello_from_bin",
    "is_jwc_file",
    "is_jwk_file",
    "read_jwk_document",
    "read_jwk_header",
    "is_jws_file",
    "read_jws_header",
    "read_jws_document",
    "read_cad_document",
    "read_jwc_document",
    "read_jwc_header",
    "is_jww_file",
    "issue_code_details",
    "new",
    "new_dxf",
    "readfile",
    "read_header",
    "read_document",
    "read_dxf_document",
    "read_dxf_string",
    "to_dxf_string",
    "write_dxf",
    "write_dxf_with_report",
    "plot_dxf_document",
    "plot_jww",
    "report",
    "stats",
]


JwcCoordinateSpace = Literal["paper_millimeters", "model_millimeters"]


@dataclass
class Modelspace:
    entities: list[dict[str, Any]]

    def __iter__(self):
        return iter(self.entities)

    def __len__(self) -> int:
        return len(self.entities)

    def query(
        self,
        entity_type: str | None = None,
        *,
        layer: str | None = None,
        color: int | None = None,
    ) -> list[dict[str, Any]]:
        query_types, query_layer, query_color = _parse_query_selector(entity_type)
        if layer is None:
            layer = query_layer
        if color is None:
            color = query_color

        matched = self.entities
        if query_types is not None:
            matched = [
                e for e in matched if str(e.get("type", "")).upper() in query_types
            ]
        if layer is not None:
            matched = [e for e in matched if str(e.get("layer", "")) == layer]
        if color is not None:
            matched = [e for e in matched if int(e.get("color", -1)) == color]
        return matched

    def bbox(self) -> dict[str, float | int] | None:
        return _dxf_bbox({"entities": self.entities})

    def stats(self) -> dict[str, Any]:
        return _dxf_stats({"entities": self.entities})


class Drawing:
    def __init__(
        self,
        *,
        source_path: str | None,
        jww_document: dict[str, Any] | None = None,
        dxf_document: dict[str, Any] | None = None,
        source_document: dict[str, Any] | None = None,
        source_format: Literal["jww", "jwc", "jws", "jwk"] | None = None,
        jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
    ) -> None:
        if jwc_coordinates not in {"paper_millimeters", "model_millimeters"}:
            raise ValueError(
                "jwc_coordinates must be paper_millimeters or model_millimeters"
            )
        if jww_document is not None:
            if source_document is not None or source_format not in {None, "jww"}:
                raise ValueError(
                    "jww_document conflicts with source_document/source_format"
                )
            source_document, source_format = jww_document, "jww"
        if source_format not in {None, "jww", "jwc", "jws", "jwk"}:
            raise ValueError("source_format must be jww, jwc, jws, jwk or None")
        if (source_document is None) != (source_format is None):
            raise ValueError(
                "source_document and source_format must be supplied together"
            )
        self._source_path = source_path
        self._source_document = source_document
        self._source_format = source_format
        self._jwc_coordinates = jwc_coordinates
        self._jww_document = source_document if source_format == "jww" else None
        self._dxf_cache: dict[tuple[bool, int, float], dict[str, Any]] = {}
        if dxf_document is not None:
            self._dxf_cache[(False, 32, 1.0)] = dxf_document

    @classmethod
    def from_file(
        cls,
        path: str | Path,
        *,
        jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
    ) -> "Drawing":
        source = str(path)
        cad = read_cad_document(source)
        return cls(
            source_path=source,
            source_document=cad["document"],
            source_format=cad["format"],
            jwc_coordinates=jwc_coordinates,
        )

    @classmethod
    def new(
        cls,
        *,
        version: int = 700,
        paper_size: int = 3,
        memo: str = "",
        share_bases: bool = False,
    ) -> "JwwDrawing":
        return JwwDrawing(
            version=version, paper_size=paper_size, memo=memo, share_bases=share_bases
        )

    @classmethod
    def new_dxf(cls) -> "Drawing":
        """The previous empty DXF-view constructor (no source or native writer)."""
        return Drawing(
            source_path=None,
            jww_document=None,
            dxf_document={
                "layers": [],
                "entities": [],
                "blocks": [],
                "unsupported_entities": [],
            },
        )

    @property
    def source_path(self) -> str | None:
        return self._source_path

    @property
    def header(self) -> dict[str, Any] | None:
        document = self.source_document
        return document.get("header") if document is not None else None

    @property
    def jww_document(self) -> dict[str, Any] | None:
        return self._jww_document

    @property
    def text_encoding(self) -> str | None:
        """How the ANSI strings of a JWW/JWS source were decoded: ``"cp932"``
        (Jw_cad on Windows) or ``"utf-8"`` (Jw_cad under Wine with a UTF-8
        locale, detected per file). JWK uses ``"cp932"``. JWC sources and
        new drawings return ``None``."""
        document = self.source_document
        if document is None:
            return None
        value = document.get("text_encoding")
        return value if isinstance(value, str) else None

    @property
    def source_document(self) -> dict[str, Any] | None:
        return self._source_document

    @property
    def source_format(self) -> Literal["jww", "jwc", "jws", "jwk"] | None:
        return self._source_format

    @property
    def images(self) -> list[dict[str, Any]]:
        """Embedded image files retained by the source reader."""
        if self.source_document is None:
            return []
        return list(self.source_document.get("images", []) or [])

    @property
    def jwc_coordinates(self) -> JwcCoordinateSpace:
        return self._jwc_coordinates

    def to_dxf(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        text_em_scale: float = 1.0,
    ) -> dict[str, Any]:
        nesting = _normalize_max_block_nesting(max_block_nesting)
        scale = _normalize_text_em_scale(text_em_scale)
        key = (bool(explode_inserts), nesting, scale)
        if key not in self._dxf_cache:
            if self._source_path is None:
                self._dxf_cache[key] = {
                    "layers": [],
                    "entities": [],
                    "blocks": [],
                    "unsupported_entities": [],
                }
            else:
                self._dxf_cache[key] = read_dxf_document(
                    self._source_path,
                    explode_inserts,
                    nesting,
                    scale,
                    jwc_coordinates=self._jwc_coordinates,
                )
        return self._dxf_cache[key]

    def modelspace(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        text_em_scale: float = 1.0,
    ) -> Modelspace:
        return Modelspace(
            self.to_dxf(
                explode_inserts=explode_inserts,
                max_block_nesting=max_block_nesting,
                text_em_scale=text_em_scale,
            ).get("entities", [])
        )

    def audit(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
    ) -> dict[str, Any]:
        dxf = self.to_dxf(
            explode_inserts=explode_inserts,
            max_block_nesting=max_block_nesting,
        )
        unsupported = list(dxf.get("unsupported_entities", []))

        unresolved: list[int] = []
        total_refs = 0
        resolved_refs = 0
        parser_diagnostics: list[dict[str, Any]] = []
        source_document = self.source_document
        if source_document is not None:
            validation = source_document.get("validation", {})
            unresolved = list(validation.get("unresolved_def_numbers", []))
            total_refs = int(validation.get("total_references", 0))
            resolved_refs = int(validation.get("resolved_references", 0))
            for value in source_document.get("diagnostics", []):
                if isinstance(value, dict):
                    parser_diagnostics.append(dict(value))

        diagnostics: list[dict[str, Any]] = []
        if unresolved:
            diagnostics.append(
                _make_audit_diagnostic(
                    UNRESOLVED_BLOCK_REFERENCES,
                    "unresolved block references detected",
                    {
                        "count": len(unresolved),
                        "unresolved_def_numbers": unresolved,
                    },
                )
            )
        if unsupported:
            diagnostics.append(
                _make_audit_diagnostic(
                    UNSUPPORTED_DXF_ENTITIES,
                    "unsupported entities exist for DXF conversion",
                    {
                        "count": len(unsupported),
                        "entity_types": unsupported,
                    },
                )
            )
        diagnostics.extend(parser_diagnostics)

        issue_codes: list[str] = []
        for diagnostic in diagnostics:
            code = diagnostic.get("code")
            if isinstance(code, str) and code not in issue_codes:
                issue_codes.append(code)

        warnings = [
            str(diagnostic.get("message", ""))
            for diagnostic in diagnostics
            if diagnostic.get("severity") in {"warning", "error"}
            and diagnostic.get("message")
        ]
        decode_diagnostics = [
            diagnostic
            for diagnostic in diagnostics
            if diagnostic.get("code") == CP932_DECODE_REPLACED
        ]
        decode_replacement_characters = 0
        decode_affected_fields: list[str] = []
        for diagnostic in decode_diagnostics:
            details = diagnostic.get("details", {})
            if not isinstance(details, dict):
                continue
            decode_replacement_characters += int(
                details.get("replacement_characters", 0)
            )
            field = details.get("field")
            if isinstance(field, str) and field not in decode_affected_fields:
                decode_affected_fields.append(field)

        result = {
            "source_path": self._source_path,
            "total_references": total_refs,
            "resolved_references": resolved_refs,
            "unresolved_def_numbers": unresolved,
            "unresolved_count": len(unresolved),
            "unsupported_entities": unsupported,
            "unsupported_count": len(unsupported),
            "decode_error_count": len(decode_diagnostics),
            "decode_replacement_characters": decode_replacement_characters,
            "decode_affected_fields": decode_affected_fields,
            "diagnostics": diagnostics,
            "issue_codes": issue_codes,
            "has_issues": any(
                diagnostic.get("severity") in {"warning", "error"}
                for diagnostic in diagnostics
            ),
            "warnings": warnings,
        }
        if self._source_format in {"jwc", "jws", "jwk"}:
            key = f"{self._source_format}_conversion_report"
            result["source_format"] = self._source_format
            result[key] = dxf[key]
        return result

    def bbox(
        self,
        *,
        explode_inserts: bool = True,
        max_block_nesting: int = 32,
    ) -> dict[str, float | int] | None:
        dxf = self.to_dxf(
            explode_inserts=explode_inserts,
            max_block_nesting=max_block_nesting,
        )
        return _dxf_bbox(dxf)

    def stats(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
    ) -> dict[str, Any]:
        dxf = self.to_dxf(
            explode_inserts=explode_inserts,
            max_block_nesting=max_block_nesting,
        )
        return _dxf_stats(dxf)

    def report(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
    ) -> dict[str, Any]:
        nesting = _normalize_max_block_nesting(max_block_nesting)
        dxf = self.to_dxf(
            explode_inserts=explode_inserts,
            max_block_nesting=nesting,
        )
        result = {
            "source_path": self._source_path,
            "explode_inserts": bool(explode_inserts),
            "max_block_nesting": int(nesting),
            "audit": self.audit(
                explode_inserts=explode_inserts,
                max_block_nesting=nesting,
            ),
            "bbox": _dxf_bbox(dxf),
            "stats": _dxf_stats(dxf),
        }
        if self._source_format in {"jwc", "jws", "jwk"}:
            key = f"{self._source_format}_conversion_report"
            result["source_format"] = self._source_format
            result[key] = dxf[key]
        return result

    def to_dxf_string(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        target_version: str = "AC1015",
        text_em_scale: float = 1.0,
    ) -> str:
        if self._source_path is None:
            raise ValueError(
                "to_dxf_string() requires a source-backed drawing. use readfile(path)."
            )
        nesting = _normalize_max_block_nesting(max_block_nesting)
        scale = _normalize_text_em_scale(text_em_scale)
        return read_dxf_string(
            self._source_path,
            explode_inserts,
            nesting,
            target_version,
            scale,
            jwc_coordinates=self._jwc_coordinates,
        )

    def saveas(self, output_path: str | Path) -> None:
        raise ValueError(
            "Native JWW saveas() requires a drawing created by new(); "
            "use save_dxf() for DXF export. Existing-file editing is not supported."
        )

    def save_dxf(
        self,
        output_path: str | Path,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        target_version: str = "AC1015",
        text_em_scale: float = 1.0,
    ) -> None:
        path = _output_path(output_path, ".dxf")
        content = self.to_dxf_string(
            explode_inserts=explode_inserts,
            max_block_nesting=max_block_nesting,
            target_version=target_version,
            text_em_scale=text_em_scale,
        )
        _atomic_write(path, content.encode("utf-8"))

    def plot(
        self,
        *,
        explode_inserts: bool = True,
        max_block_nesting: int = 32,
        text_em_scale: float = 1.0,
        **kwargs: Any,
    ):
        nesting = _normalize_max_block_nesting(max_block_nesting)
        return plot_dxf_document(
            self.to_dxf(
                explode_inserts=explode_inserts,
                max_block_nesting=nesting,
                text_em_scale=text_em_scale,
            ),
            text_em_scale=text_em_scale,
            **kwargs,
        )


class _EntityStream:
    """A modelspace's entities encoded as they are added (stream_entities)."""

    def __init__(self, options: dict[str, Any]) -> None:
        self.native = _core.JwwEntityStream(options)
        self.offered = 0
        self.refused: list[tuple[int, str]] = []
        # def_number of each written BLOCK entity, for is_referenced
        self.block_numbers: set[Any] = set()
        self.finished = False

    def push(self, entity: dict[str, Any]) -> None:
        if self.finished:
            raise ValueError("the drawing was written; it takes no more entities")
        reason = self.native.push(entity)
        if reason is not None:
            self.refused.append((self.offered, reason))
        elif entity.get("type") == "BLOCK":
            self.block_numbers.add(entity["def_number"])
        self.offered += 1


class JwwModelspace(Modelspace):
    """Editable native entities for a new JWW; angles in raw ARC dicts are radians.

    With ``share_bases=True`` the entities added with the same attributes share
    one ``base`` dict. Use it only when no entity's ``base`` is changed after the
    entity is added: a change would reach every entity that shares the dict.
    After ``JwwDrawing.stream_entities()`` the entities are written as they are
    added and ``entities`` stays empty.
    """

    def __init__(
        self,
        options: dict[str, Any],
        block_defs: list[dict[str, Any]] | None = None,
        images: list[dict[str, Any]] | None = None,
        *,
        share_bases: bool = False,
    ) -> None:
        super().__init__([])
        self._options = options
        self._block_defs = block_defs if block_defs is not None else []
        self._images = images if images is not None else []
        self.font_width_factors: dict[str, float] = {}
        # base items -> the shared base dict (a dict per line was 270 bytes, and a
        # drawing of 840,000 lines had 76 different ones)
        self._shared_bases: dict[tuple[tuple[str, Any], ...], dict[str, Any]] | None = (
            {} if share_bases else None
        )
        self._stream: _EntityStream | None = None

    def _start_stream(self) -> None:
        if self._stream is not None:
            raise ValueError("the entities are already streamed")
        self._stream = _EntityStream(self._options)
        entities = list(self.entities)
        self.entities.clear()
        for entity in entities:
            self._stream.push(entity)

    def _finish_stream(self) -> bytes:
        stream = self._stream
        assert stream is not None
        references = set(stream.block_numbers)
        references.update(
            entity["def_number"]
            for b in self._block_defs
            for entity in b["entities"]
            if entity.get("type") == "BLOCK"
        )
        definitions = [
            dict(b, is_referenced=b["number"] in references) for b in self._block_defs
        ]
        data = stream.native.finish(
            self._options, definitions, [dict(image) for image in self._images]
        )
        stream.finished = True
        return data

    def _input(self) -> dict[str, Any]:
        if self._stream is not None:
            raise ValueError(
                "the entities were streamed (stream_entities); only to_jww_bytes "
                "and saveas can write them"
            )
        references = {
            entity["def_number"]
            for entities in [self.entities, *(b["entities"] for b in self._block_defs)]
            for entity in entities
            if entity.get("type") == "BLOCK"
        }
        definitions = [
            dict(b, is_referenced=b["number"] in references) for b in self._block_defs
        ]
        return {
            "options": self._options,
            "entities": self.entities,
            "block_defs": definitions,
            "images": [dict(image) for image in self._images],
        }

    def _base(
        self, jwwattribs: Mapping[str, int | str] | None, kind: str = "LINE"
    ) -> dict[str, int]:
        group = self._options["write_layer_group"]
        base = {
            "group": 0,
            "pen_style": 1,
            "pen_color": 1,
            "pen_width": 0,
            "layer": self._options["layer_groups"][group]["write_layer"],
            "layer_group": group,
            "flag": 0,
        }
        if jwwattribs is not None:
            jwwattribs = dict(jwwattribs)
            dimension = jwwattribs.pop("dimension", None)
            if dimension is not None:
                expected = {
                    "value_text": ("TEXT", 0x4010),
                    "line": ("LINE", 0x2000),
                    "aux": (kind, 0x40 if kind == "POINT" else 0x2000),
                }
                if (
                    dimension not in expected
                    or expected[dimension][0] != kind
                    or kind not in {"LINE", "POINT", "TEXT"}
                ):
                    raise ValueError("dimension role does not match entity type")
                if (
                    "flag" in jwwattribs
                    and jwwattribs["flag"] != expected[dimension][1]
                ):
                    raise ValueError("dimension role conflicts with flag")
                base["flag"] = expected[dimension][1]
            unknown = set(jwwattribs) - base.keys()
            if unknown:
                raise ValueError(f"unsupported JWW attributes: {sorted(unknown)}")
            base.update(jwwattribs)
        return base

    def _append(
        self, entity: dict[str, Any], color: int | None = None
    ) -> dict[str, Any]:
        if color is not None:
            entity["color"] = color
        shared = self._shared_bases
        base = entity.get("base")
        if shared is not None and isinstance(base, dict):
            try:
                entity["base"] = shared.setdefault(tuple(base.items()), base)
            except TypeError:  # an attribute value that is not hashable keeps its own dict
                pass
        if self._stream is not None:
            self._stream.push(entity)
        else:
            self.entities.append(entity)
        return entity

    def add_line(
        self,
        start: tuple[float, float],
        end: tuple[float, float],
        *,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        x1, y1 = start
        x2, y2 = end
        return self._append(
            {
                "type": "LINE",
                "base": self._base(jwwattribs),
                "start_x": x1,
                "start_y": y1,
                "end_x": x2,
                "end_y": y2,
            },
            color,
        )

    def add_arc(
        self,
        center: tuple[float, float],
        radius: float,
        start_angle: float,
        sweep_angle: float,
        *,
        flatness: float = 1.0,
        tilt_angle: float = 0.0,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Angles are degrees: start [0, 360), CCW sweep (0, 360)."""
        return self._append(
            self._arc(
                center, radius, start_angle, sweep_angle, flatness, tilt_angle, jwwattribs
            ),
            color,
        )

    def _arc(
        self,
        center: tuple[float, float],
        radius: float,
        start_angle: float,
        sweep_angle: float,
        flatness: float,
        tilt_angle: float,
        jwwattribs: Mapping[str, int | str] | None,
        *,
        full: bool = False,
    ) -> dict[str, Any]:
        """The ARC dict of add_arc, or with `full` the CIRCLE one, not yet added
        (a streamed entity is written when it is added, so it is complete then)."""
        if any(isinstance(v, bool) for v in (start_angle, sweep_angle, tilt_angle)):
            raise ValueError("Arc angles must be numbers, not bool.")
        x, y = center
        return {
            "type": "CIRCLE" if full else "ARC",
            "base": self._base(jwwattribs),
            "center_x": x,
            "center_y": y,
            "radius": radius,
            "start_angle": math.radians(start_angle),
            "arc_angle": math.radians(sweep_angle),
            "tilt_angle": math.radians(tilt_angle),
            "flatness": flatness,
            "is_full_circle": full,
        }

    def add_circle(
        self,
        center: tuple[float, float],
        radius: float,
        *,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        return self._append(
            self._arc(center, radius, 0.0, 360.0, 1.0, 0.0, jwwattribs, full=True), color
        )

    def add_point(
        self,
        position: tuple[float, float],
        *,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        x, y = position
        return self._append(
            {
                "type": "POINT",
                "base": self._base(jwwattribs, "POINT"),
                "x": x,
                "y": y,
                "is_temporary": False,
                "code": 0,
                "angle": 0.0,
                "scale": 0.0,
            },
            color,
        )

    def add_text(
        self,
        content: str,
        start: tuple[float, float],
        end: tuple[float, float] | None = None,
        *,
        size_x: float | None = None,
        size_y: float | None = None,
        spacing: float | None = None,
        angle: float = 0.0,
        font_name: str = "ＭＳ ゴシック",
        text_type: int = 0,
        font_width_factor: float | None = None,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Paper-mm sizes and baseline; omitted end uses half/full-width estimates."""
        if isinstance(text_type, bool) or not isinstance(text_type, int):
            raise ValueError("text_type must be an integer")
        preset_number = text_type % 10000
        presets = self._options.get("text_presets")
        preset = (
            presets[preset_number - 1] if presets and 1 <= preset_number <= 10 else {}
        )
        size_x = preset.get("size_x", 3.0) if size_x is None else size_x
        size_y = preset.get("size_y", 3.0) if size_y is None else size_y
        spacing = preset.get("spacing", 0.0) if spacing is None else spacing
        attributes = dict(jwwattribs or {})
        if preset and "pen_color" not in attributes:
            attributes["pen_color"] = preset["pen_color"]
        if font_width_factor is None:
            font_width_factor = self.font_width_factors.get(font_name, 1.0)
        if (
            isinstance(font_width_factor, bool)
            or not math.isfinite(font_width_factor)
            or font_width_factor <= 0
        ):
            raise ValueError("font_width_factor must be finite and positive")
        x1, y1 = start
        if end is None:
            units = sum(
                1.0 if unicodedata.east_asian_width(c) in {"W", "F"} else 0.5
                for c in content
            )
            length = (
                units * size_x * font_width_factor + max(0, len(content) - 1) * spacing
            )
            end = (
                x1 + length * math.cos(math.radians(angle)),
                y1 + length * math.sin(math.radians(angle)),
            )
        x2, y2 = end
        return self._append(
            {
                "type": "TEXT",
                "base": self._base(attributes, "TEXT"),
                "content": content,
                "start_x": x1,
                "start_y": y1,
                "end_x": x2,
                "end_y": y2,
                "size_x": size_x,
                "size_y": size_y,
                "spacing": spacing,
                "angle": angle,
                "font_name": font_name,
                "text_type": text_type,
            },
            color,
        )

    def add_image(
        self,
        name: str,
        start: tuple[float, float],
        width: float,
        height: float,
        *,
        embedded: bool = True,
        angle: float = 0.0,
        extra: list[str] | None = None,
        size_x: float = 2.0,
        size_y: float = 2.0,
        font_name: str = "ＭＳ ゴシック",
        text_type: int = 0,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Place an image: lower-left corner at `start`, `width` x `height` paper mm.

        Jw_cad stores the placement as a text (`^@BM...`). With `embedded=True`,
        `name` refers to a file added with `JwwDrawing.embed_image` and the path
        becomes `%temp%<name>`; with `embedded=False`, `name` is an external path
        written verbatim. `extra` keeps Jw_cad's trailing parameters (trimming,
        transparency); omitted, the defaults of a freshly inserted image are used.
        """
        if not isinstance(name, str) or not name:
            raise ValueError("image name must be a nonempty string")
        for value, label in ((width, "width"), (height, "height")):
            if isinstance(value, bool) or not math.isfinite(value) or value <= 0:
                raise ValueError(f"image {label} must be finite and positive")
        path = name
        if embedded and not name.lower().startswith("%temp%"):
            if any(sep in name for sep in "/\\"):
                raise ValueError("embedded image names are bare file names")
            path = f"%temp%{name}"
        content = image_reference_content(path, float(width), float(height), extra)
        rad = math.radians(angle)
        end = (start[0] + width * math.cos(rad), start[1] + width * math.sin(rad))
        return self.add_text(
            content,
            start,
            end,
            size_x=size_x,
            size_y=size_y,
            angle=angle,
            font_name=font_name,
            text_type=text_type,
            color=color,
            jwwattribs=jwwattribs,
        )

    def extend(self, entities: list[dict[str, Any]]) -> None:
        """Add raw writer dictionaries in one call; serialize to validate them."""
        if not isinstance(entities, list) or any(
            not isinstance(e, dict) for e in entities
        ):
            raise ValueError("entities must be a list of dictionaries")
        if self._stream is not None:
            for entity in entities:
                self._stream.push(entity)
        else:
            self.entities.extend(entities)

    def add_ellipse(
        self,
        center: tuple[float, float],
        radius: float,
        flatness: float,
        *,
        tilt_angle: float = 0.0,
        start_angle: float = 0.0,
        sweep_angle: float = 360.0,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Angles are degrees in the rotated major/minor-axis coordinate system."""
        return self._append(
            self._arc(
                center,
                radius,
                start_angle,
                sweep_angle,
                flatness,
                tilt_angle,
                jwwattribs,
                full=sweep_angle == 360.0,
            ),
            color,
        )

    def add_solid(
        self,
        p1: tuple[float, float],
        p2: tuple[float, float],
        p3: tuple[float, float],
        p4: tuple[float, float] | None = None,
        *,
        color: int | None = None,
        degenerate: Literal["reject", "warn_skip"] = "reject",
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any] | None:
        """Boundary vertices; zero area is rejected on write or explicitly warned/skipped."""
        if degenerate not in {"reject", "warn_skip"}:
            raise ValueError("degenerate must be 'reject' or 'warn_skip'")
        points = (p1, p2, p3, p4 if p4 is not None else p3)
        if degenerate == "warn_skip":
            area = sum(
                points[i][0] * points[(i + 1) % 4][1]
                - points[i][1] * points[(i + 1) % 4][0]
                for i in range(4)
            )
            if area == 0:
                warnings.warn("Skipped zero-area SOLID", UserWarning, stacklevel=2)
                return None
        base = self._base(jwwattribs)
        if color is not None:
            base["pen_color"] = 10
        entity = {"type": "SOLID", "base": base, "color": color}
        for i, (x, y) in zip((1, 4, 2, 3), points):
            entity.update({f"point{i}_x": x, f"point{i}_y": y})
        return self._append(entity)

    def add_circle_solid(
        self,
        center: tuple[float, float],
        radius: float,
        *,
        start_angle: float = 0.0,
        sweep_angle: float = 360.0,
        inner_radius: float = 0.0,
        flatness: float = 1.0,
        tilt_angle: float = 0.0,
        ring_style: int = 105,
        color: int | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Filled disk/sector or ring; style 106 keeps the ellipse ring width constant."""
        if any(isinstance(v, bool) for v in (start_angle, sweep_angle, tilt_angle)):
            raise ValueError("Circle solid angles must be numbers, not bool.")
        if (
            isinstance(inner_radius, bool)
            or not math.isfinite(inner_radius)
            or inner_radius < 0
        ):
            raise ValueError("inner_radius must be finite and nonnegative")
        if ring_style not in (105, 106):
            raise ValueError("ring_style must be 105 or 106")
        base = self._base(jwwattribs)
        base["pen_style"] = ring_style if inner_radius else 101
        if color is not None:
            base["pen_color"] = 10
        return self._append(
            {
                "type": "CIRCLE_SOLID",
                "base": base,
                "center_x": center[0],
                "center_y": center[1],
                "radius": radius,
                "flatness": flatness,
                "tilt_angle": math.radians(tilt_angle),
                "start_angle": math.radians(start_angle),
                "arc_angle": math.radians(sweep_angle),
                "solid_mode": inner_radius
                if inner_radius
                else (100.0 if sweep_angle == 360 else 0.0),
                "color": color,
            }
        )

    def add_block_ref(
        self,
        reference: int | str,
        position: tuple[float, float],
        *,
        scale_x: float = 1.0,
        scale_y: float = 1.0,
        rotation: float = 0.0,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Insert a block by number or name; rotation is in degrees."""
        if isinstance(rotation, bool):
            raise ValueError("Block rotation must be a number, not bool.")
        if isinstance(reference, str):
            matches = [b["number"] for b in self._block_defs if b["name"] == reference]
            if len(matches) != 1:
                raise ValueError(f"unknown or ambiguous block name: {reference}")
            reference = matches[0]
        return self._append(
            {
                "type": "BLOCK",
                "base": self._base(jwwattribs),
                "ref_x": position[0],
                "ref_y": position[1],
                "scale_x": scale_x,
                "scale_y": scale_y,
                "rotation": math.radians(rotation),
                "def_number": reference,
            }
        )

    def add_dimension(
        self,
        line_start: tuple[float, float],
        line_end: tuple[float, float],
        text: str,
        text_start: tuple[float, float],
        text_end: tuple[float, float] | None = None,
        *,
        aux_lines: list[tuple[tuple[float, float], tuple[float, float]]] | None = None,
        aux_points: list[tuple[float, float]] | None = None,
        sxf_mode: int = 0,
        text_options: Mapping[str, Any] | None = None,
        jwwattribs: Mapping[str, int | str] | None = None,
    ) -> dict[str, Any]:
        """Create a native dimension, with two auxiliary lines and four point slots.

        The members take `jwwattribs`, except that the points keep pen style 1,
        the only one points support (with a dashed line they were refused). The
        value text takes `text_options["jwwattribs"]` over `jwwattribs`.
        """
        lines = list(aux_lines or [])
        points = list(aux_points or [])
        if len(lines) > 2 or len(points) > 4:
            raise ValueError(
                "dimensions have at most two auxiliary lines and four points"
            )
        if sxf_mode and (len(lines) != 2 or len(points) != 4):
            raise ValueError("SXF dimensions require two lines and four points")
        lines += [((0.0, 0.0), (0.0, 0.0))] * (2 - len(lines))
        points += [(0.0, 0.0)] * (4 - len(points))
        scratch = JwwModelspace(self._options)
        attributes = dict(jwwattribs or {})

        def member(entity: dict[str, Any]) -> dict[str, Any]:
            return {k: v for k, v in entity.items() if k != "type"}

        line = member(
            scratch.add_line(
                line_start, line_end, jwwattribs=dict(attributes, dimension="line")
            )
        )
        text_settings = dict(text_options or {})
        text_attributes = dict(attributes, **text_settings.pop("jwwattribs", {}))
        text_attributes["dimension"] = "value_text"
        value = member(
            scratch.add_text(
                text, text_start, text_end, jwwattribs=text_attributes, **text_settings
            )
        )
        return self._append(
            {
                "type": "DIMENSION",
                "base": self._base(dict(attributes, dimension="line")),
                "line": line,
                "text": value,
                "sxf_mode": sxf_mode,
                "aux_lines": [
                    member(
                        scratch.add_line(
                            a, b, jwwattribs=dict(attributes, dimension="aux")
                        )
                    )
                    for a, b in lines
                ],
                "aux_points": [
                    member(
                        scratch.add_point(
                            p, jwwattribs=dict(attributes, dimension="aux", pen_style=1)
                        )
                    )
                    for p in points
                ],
            }
        )

    def add_multiline_text(
        self,
        content: str,
        start: tuple[float, float],
        *,
        line_spacing: float,
        angle: float = 0.0,
        **text_options: Any,
    ) -> list[dict[str, Any]]:
        """Split lines with explicit baseline spacing in paper mm."""
        if (
            isinstance(line_spacing, bool)
            or not math.isfinite(line_spacing)
            or line_spacing <= 0
        ):
            raise ValueError("line_spacing must be finite and positive")
        radians = math.radians(angle)
        return [
            self.add_text(
                line,
                (
                    start[0] + i * line_spacing * math.sin(radians),
                    start[1] - i * line_spacing * math.cos(radians),
                ),
                angle=angle,
                **text_options,
            )
            for i, line in enumerate(content.splitlines())
        ]

    def query(
        self,
        entity_type: str | None = None,
        *,
        layer: str | None = None,
        color: int | None = None,
    ) -> list[dict[str, Any]]:
        """Query native pen colors and hexadecimal group-layer IDs (e.g. '2-F')."""
        types, query_layer, query_color = _parse_query_selector(entity_type)
        layer = query_layer if layer is None else layer
        color = query_color if color is None else color
        return [
            e
            for e in self.entities
            if (types is None or e["type"] in types)
            and (
                layer is None
                or f"{e['base']['layer_group']:X}-{e['base']['layer']:X}"
                == layer.upper()
            )
            and (color is None or e["base"]["pen_color"] == color)
        ]

    def bbox(self) -> dict[str, float | int] | None:
        return _dxf_bbox(_core.jww_write_document_to_dxf(self._input()))

    def stats(self) -> dict[str, Any]:
        return _dxf_stats(_core.jww_write_document_to_dxf(self._input()))


class JwwDrawing(Drawing):
    """A new writable version-700 JWW, with paper-mm coordinates and +Y up.

    Edit `options` and `modelspace().entities`; derived documents are snapshots.
    Rust validates every field on serialization, conversion or analysis.
    `share_bases` is passed to the modelspace (see `JwwModelspace`).
    For drawings too large to hold as dicts, see `stream_entities`.
    """

    def __init__(
        self,
        *,
        version: int = 700,
        paper_size: int = 3,
        memo: str = "",
        share_bases: bool = False,
    ) -> None:
        super().__init__(source_path=None, source_document={}, source_format="jww")
        document = _core.new_jww_document()
        self._options = document["options"]
        self._options.update(version=version, paper_size=paper_size, memo=memo)
        self.block_defs: list[dict[str, Any]] = []
        self._images: list[dict[str, Any]] = []
        self._modelspace = JwwModelspace(
            self._options, self.block_defs, self._images, share_bases=share_bases
        )
        self.to_jww_bytes()  # Constructor options must be valid immediately.

    @classmethod
    def from_file(
        cls,
        path: str | Path,
        *,
        jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
    ) -> "Drawing":
        raise ValueError("Existing-file editing is not supported; use readfile(path).")

    @property
    def options(self) -> dict[str, Any]:
        """Mutable writer settings; see JWW_WRITE.md for supported fields."""
        return self._options

    @property
    def images(self) -> list[dict[str, Any]]:
        """Mutable list of embedded image files ({name, data}); see embed_image."""
        return self._images

    @property
    def source_document(self) -> dict[str, Any]:
        return _core.jww_write_document_to_document(self._modelspace._input())

    @property
    def jww_document(self) -> dict[str, Any]:
        return self.source_document

    def modelspace(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        text_em_scale: float = 1.0,
    ) -> JwwModelspace:
        if explode_inserts or max_block_nesting != 32 or text_em_scale != 1.0:
            raise ValueError(
                "Use to_dxf() for conversion options; modelspace() edits native JWW values."
            )
        return self._modelspace

    def select_layer(self, group: int, layer: int) -> None:
        """Select the writable group/layer and demote previous current states to 2."""
        if any(
            isinstance(v, bool) or not isinstance(v, int) or not 0 <= v <= 15
            for v in (group, layer)
        ):
            raise ValueError("group and layer must be integers in 0..15")
        for i, settings in enumerate(self._options["layer_groups"]):
            if settings["state"] == 3:
                settings["state"] = 2
            if i == group:
                settings["state"] = 3
                settings["write_layer"] = layer
                for j, entry in enumerate(settings["layers"]):
                    if entry["state"] == 3:
                        entry["state"] = 2
                    if j == layer:
                        entry["state"] = 3
        self._options["write_layer_group"] = group

    def add_block(
        self, name: str, entities: list[dict[str, Any]], *, copy_entities: bool = True
    ) -> int:
        """Add native writer entities as a block definition, relative to (0, 0).

        By default the entities are deep-copied so the caller may keep mutating
        its own list. Pass ``copy_entities=False`` when the list is built for
        this call and will not be touched again: the deep copy dominated large
        exports (2.5 million copied objects for 253 blocks took 5 s).
        """
        if (
            not isinstance(name, str)
            or not name
            or any(b["name"] == name for b in self.block_defs)
        ):
            raise ValueError("block name must be nonempty and unique")
        if not isinstance(entities, list) or any(
            not isinstance(e, dict) for e in entities
        ):
            raise ValueError("block entities must be a list of dictionaries")
        number = max((b["number"] for b in self.block_defs), default=-1) + 1
        self.block_defs.append(
            {
                "base": self._modelspace._base(None),
                "number": number,
                "is_referenced": False,
                "name": name,
                "entities": copy.deepcopy(entities) if copy_entities else list(entities),
            }
        )
        return number

    def embed_image(self, name: str, data: bytes, *, compress: bool = True) -> str:
        """Store an image file in the drawing and return its placement name.

        Jw_cad keeps images gzip-compressed under `<name>.gz`; `compress=False`
        stores the bytes as they are (also accepted by Jw_cad). Place the image
        with `modelspace().add_image(returned_name, ...)`.
        """
        if not isinstance(name, str) or not name or any(c in name for c in "/\\\0"):
            raise ValueError("image name must be a bare, nonempty file name")
        if not isinstance(data, (bytes, bytearray)) or not data:
            raise ValueError("image data must be nonempty bytes")
        reference = name[:-3] if name.lower().endswith(".gz") else name
        stored = reference + ".gz" if compress else name
        payload = compress_image(bytes(data)) if compress else bytes(data)
        if any(
            _image_reference_name(existing["name"]).lower() == reference.lower()
            for existing in self._images
        ):
            raise ValueError(f"duplicate image name: {reference}")
        self._images.append({"name": stored, "data": payload})
        return reference

    def stream_entities(self) -> None:
        """Write the modelspace entities as they are added instead of keeping them.

        Each entity is checked and encoded when it is added, so a large drawing
        is never held as dicts (a line takes about 360 bytes as dicts and 49
        in the file); `modelspace().entities` stays empty. An entity the writer
        refuses is left out and listed in `refused_entities`, without raising.
        `to_jww_bytes()` or `saveas()` then writes the file once, with the
        options, block definitions and images as they are at that time: the
        same bytes as without streaming for the entities that were written.
        Entities can no longer be changed after they are added, and the
        conversions and analyses of the drawing are not available.
        """
        self._modelspace._start_stream()

    @property
    def refused_entities(self) -> list[tuple[int, str]]:
        """(index, reason) of each streamed entity that was left out."""
        stream = self._modelspace._stream
        return list(stream.refused) if stream is not None else []

    def to_jww_bytes(self) -> bytes:
        if self._modelspace._stream is not None:
            return self._modelspace._finish_stream()
        return _core.to_jww_bytes(self._modelspace._input())

    def saveas(self, output_path: str | Path) -> None:
        """Validate and atomically save a native JWW to a .jww path."""
        path = _output_path(output_path, ".jww")
        _atomic_write(path, self.to_jww_bytes())

    def to_dxf(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        text_em_scale: float = 1.0,
    ) -> dict[str, Any]:
        # Edits can happen through nested dictionaries/lists; don't reuse a cache.
        return _core.jww_write_document_to_dxf(
            self._modelspace._input(),
            bool(explode_inserts),
            _normalize_max_block_nesting(max_block_nesting),
            _normalize_text_em_scale(text_em_scale),
        )

    def to_dxf_string(
        self,
        *,
        explode_inserts: bool = False,
        max_block_nesting: int = 32,
        target_version: str = "AC1015",
        text_em_scale: float = 1.0,
    ) -> str:
        return _core.jww_write_document_to_dxf_string(
            self._modelspace._input(),
            bool(explode_inserts),
            _normalize_max_block_nesting(max_block_nesting),
            target_version,
            _normalize_text_em_scale(text_em_scale),
        )


def _output_path(output_path: str | Path, suffix: str) -> Path:
    path = Path(output_path)
    if path.suffix.lower() != suffix:
        raise ValueError(
            f"Expected a {suffix} path; use saveas() for JWW or save_dxf() for DXF."
        )
    return path


def _atomic_write(path: Path, content: bytes) -> None:
    # Serialize before this call. A failed write/replace keeps an existing target.
    fd, temporary = tempfile.mkstemp(
        prefix=f".{path.name}.", suffix=".tmp", dir=path.parent
    )
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def readfile(
    path: str | Path, *, jwc_coordinates: JwcCoordinateSpace = "paper_millimeters"
) -> Drawing:
    return Drawing.from_file(path, jwc_coordinates=jwc_coordinates)


def new(
    *,
    version: int = 700,
    paper_size: int = 3,
    memo: str = "",
    share_bases: bool = False,
) -> JwwDrawing:
    """Create a new native JWW drawing. Use new_dxf() for the old empty DXF view.

    ``share_bases=True`` lets entities added with the same attributes share one
    ``base`` dict, for large drawings whose entities are not changed after they
    are added (see `JwwModelspace`).
    """
    return Drawing.new(
        version=version, paper_size=paper_size, memo=memo, share_bases=share_bases
    )


def new_dxf() -> Drawing:
    """Create the legacy empty DXF view; no source-backed export is available."""
    return Drawing.new_dxf()


def _make_audit_diagnostic(
    code: str,
    message: str,
    details: dict[str, Any],
) -> dict[str, Any]:
    definition = ISSUE_CODES[code]
    diagnostic: dict[str, Any] = {
        "code": code,
        "severity": definition.severity,
        "message": message,
        "details": details,
    }
    if definition.action is not None:
        diagnostic["action"] = definition.action
    return diagnostic


def audit(
    path: str | Path,
    *,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> dict[str, Any]:
    return readfile(path, jwc_coordinates=jwc_coordinates).audit(
        explode_inserts=explode_inserts,
        max_block_nesting=max_block_nesting,
    )


def bbox(
    path: str | Path,
    *,
    explode_inserts: bool = True,
    max_block_nesting: int = 32,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> dict[str, float | int] | None:
    return readfile(path, jwc_coordinates=jwc_coordinates).bbox(
        explode_inserts=explode_inserts,
        max_block_nesting=max_block_nesting,
    )


def to_dxf_string(
    path: str | Path,
    *,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
    target_version: str = "AC1015",
    text_em_scale: float = 1.0,
) -> str:
    nesting = _normalize_max_block_nesting(max_block_nesting)
    scale = _normalize_text_em_scale(text_em_scale)
    return read_dxf_string(
        str(path),
        explode_inserts,
        nesting,
        target_version,
        scale,
        jwc_coordinates=jwc_coordinates,
    )


def stats(
    path: str | Path,
    *,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> dict[str, Any]:
    return readfile(path, jwc_coordinates=jwc_coordinates).stats(
        explode_inserts=explode_inserts,
        max_block_nesting=max_block_nesting,
    )


def report(
    path: str | Path,
    *,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> dict[str, Any]:
    return readfile(path, jwc_coordinates=jwc_coordinates).report(
        explode_inserts=explode_inserts,
        max_block_nesting=max_block_nesting,
    )


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="ezjww")
    subparsers = parser.add_subparsers(dest="command", required=True)

    audit_cmd = subparsers.add_parser(
        "audit", help="run conversion-oriented health checks"
    )
    audit_cmd.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    audit_cmd.add_argument(
        "--json", action="store_true", help="print audit result as JSON"
    )
    audit_cmd.add_argument(
        "--fail-on-issues",
        action="store_true",
        help="exit with non-zero status when issues are detected",
    )
    audit_cmd.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references before DXF-side checks",
    )
    audit_cmd.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )

    bbox_cmd = subparsers.add_parser("bbox", help="calculate drawing extents")
    bbox_cmd.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    bbox_cmd.add_argument("--json", action="store_true", help="print extents as JSON")
    bbox_cmd.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references before extents calculation",
    )
    bbox_cmd.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )

    stats_cmd = subparsers.add_parser(
        "stats", help="show entity distribution statistics"
    )
    stats_cmd.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    stats_cmd.add_argument(
        "--json", action="store_true", help="print statistics as JSON"
    )
    stats_cmd.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references before statistics calculation",
    )
    stats_cmd.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )

    report_cmd = subparsers.add_parser(
        "report", help="emit combined audit+bbox+stats report"
    )
    report_cmd.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    report_cmd.add_argument("--json", action="store_true", help="print report as JSON")
    report_cmd.add_argument(
        "--fail-on-issues",
        action="store_true",
        help="exit with non-zero status when issues are detected",
    )
    report_cmd.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references before report generation",
    )
    report_cmd.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )

    info = subparsers.add_parser("info", help="show JWW/JWC/JWS/JWK summary")
    info.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    info.add_argument("--json", action="store_true", help="print as JSON")

    to_dxf = subparsers.add_parser("to-dxf", help="convert single JWW/JWC/JWS/JWK to DXF")
    to_dxf.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    to_dxf.add_argument(
        "-o", "--output", help="output .dxf path (default: input stem + .dxf)"
    )
    to_dxf.add_argument(
        "--report",
        choices=["json"],
        help="emit conversion report in the selected format",
    )
    to_dxf.add_argument(
        "--report-path",
        help="path to write conversion report (default: stdout)",
    )
    to_dxf.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references into transformed primitive entities",
    )
    to_dxf.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )
    to_dxf.add_argument(
        "--text-em-scale",
        type=float,
        default=1.0,
        help="em box the target renderer draws per unit of text height",
    )

    to_dxf_dir = subparsers.add_parser(
        "to-dxf-dir", help="convert all .jww/.jwc/.jws/.jwk files in a directory"
    )
    to_dxf_dir.add_argument(
        "input_dir", help="directory containing .jww/.jwc/.jws/.jwk files"
    )
    to_dxf_dir.add_argument("-o", "--output-dir", help="output directory")
    to_dxf_dir.add_argument(
        "-r", "--recursive", action="store_true", help="scan subdirectories recursively"
    )
    to_dxf_dir.add_argument(
        "--fail-fast", action="store_true", help="stop at first conversion error"
    )
    to_dxf_dir.add_argument(
        "--report",
        choices=["json"],
        help="emit conversion report in the selected format",
    )
    to_dxf_dir.add_argument(
        "--report-path",
        help="path to write conversion report (default: stdout)",
    )
    to_dxf_dir.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references into transformed primitive entities",
    )
    to_dxf_dir.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )
    to_dxf_dir.add_argument(
        "--text-em-scale",
        type=float,
        default=1.0,
        help="em box the target renderer draws per unit of text height",
    )

    plot = subparsers.add_parser(
        "plot", help="render JWW/JWC/JWS/JWK to image with matplotlib"
    )
    plot.add_argument("path", help="input .jww/.jwc/.jws/.jwk file")
    plot.add_argument(
        "-o",
        "--output",
        help="output image path (default: input stem + .png, unless --show only)",
    )
    plot.add_argument(
        "--show", action="store_true", help="show interactive plot window"
    )
    plot.add_argument(
        "--layers",
        help="comma-separated layer names to draw (e.g. '0,1,2' or '#lv4,#lv5')",
    )
    plot.add_argument("--dpi", type=int, default=150, help="output image DPI")
    plot.add_argument(
        "--linewidth",
        type=float,
        default=0.18,
        help="default stroke width in points for entities without DXF line weight",
    )
    plot.add_argument(
        "--point-size",
        type=float,
        default=1.0,
        help="POINT marker area in points squared",
    )
    plot.add_argument(
        "--figsize",
        default="16,11",
        help="figure size in inches as WIDTH,HEIGHT",
    )
    plot.add_argument("--invert-y", action="store_true", help="invert Y axis")
    plot.add_argument(
        "--show-axes",
        action="store_true",
        help="show matplotlib axes, labels, and plot frame",
    )
    plot.add_argument(
        "--monochrome",
        action="store_true",
        help="render all drawing entities in black",
    )
    plot.add_argument("--no-text", action="store_true", help="hide TEXT entities")
    plot.add_argument("--no-points", action="store_true", help="hide POINT entities")
    plot.add_argument("--no-inserts", action="store_true", help="hide INSERT markers")
    plot.add_argument(
        "--explode-inserts",
        action="store_true",
        help="expand INSERT references into transformed primitive entities before plotting",
    )
    plot.add_argument(
        "--max-block-nesting",
        type=int,
        default=32,
        help="maximum block nesting depth for INSERT expansion",
    )

    for command in [
        audit_cmd,
        bbox_cmd,
        stats_cmd,
        report_cmd,
        to_dxf,
        to_dxf_dir,
        plot,
    ]:
        command.add_argument(
            "--jwc-coordinates",
            choices=["paper_millimeters", "model_millimeters"],
            default="paper_millimeters",
            help="JWC output coordinates (default: paper millimeters)",
        )
    return parser


def _collect_jww_files(input_dir: Path, recursive: bool) -> list[Path]:
    """Collect supported drawing extensions, case-insensitively."""
    if recursive:
        iterator = input_dir.rglob("*")
    else:
        iterator = input_dir.iterdir()
    return sorted(
        path
        for path in iterator
        if path.is_file() and path.suffix.lower() in {".jww", ".jwc", ".jws", ".jwk"}
    )


def _default_output_path(input_path: Path) -> Path:
    return input_path.with_suffix(".dxf")


_SELECTOR_TOKEN_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
_LAYER_FILTER_RE = re.compile(
    r"""^layer\s*==\s*(?P<quote>['"])(?P<value>.*?)(?P=quote)$""", re.IGNORECASE
)
_COLOR_FILTER_RE = re.compile(r"^color\s*==\s*(?P<value>-?\d+)$", re.IGNORECASE)
_FILTER_SPLIT_RE = re.compile(r"\s*(?:,|&&|\band\b)\s*", re.IGNORECASE)


def _parse_query_selector(
    selector: str | None,
) -> tuple[set[str] | None, str | None, int | None]:
    if selector is None:
        return None, None, None
    if not isinstance(selector, str):
        raise TypeError("query selector must be a string or None")

    text = selector.strip()
    if not text:
        return None, None, None

    if "[" in text:
        if text.count("[") != 1 or not text.endswith("]"):
            raise ValueError(f"invalid query selector: {selector!r}")
        entity_part, filter_part = text.split("[", 1)
        filter_expr = filter_part[:-1].strip()
    else:
        entity_part = text
        filter_expr = ""

    query_types = _parse_selector_types(entity_part.strip(), selector)
    query_layer, query_color = _parse_selector_filters(filter_expr, selector)
    return query_types, query_layer, query_color


def _parse_selector_types(entity_part: str, original_selector: str) -> set[str] | None:
    if not entity_part or entity_part == "*":
        return None

    tokens = entity_part.replace(",", " ").split()
    if not tokens:
        return None

    types: set[str] = set()
    for token in tokens:
        upper = token.upper()
        if upper == "*":
            if len(tokens) > 1:
                raise ValueError(f"invalid query selector: {original_selector!r}")
            return None
        if not _SELECTOR_TOKEN_RE.fullmatch(token):
            raise ValueError(f"invalid query selector: {original_selector!r}")
        types.add(upper)
    return types


def _parse_selector_filters(
    filter_expr: str, original_selector: str
) -> tuple[str | None, int | None]:
    if not filter_expr:
        return None, None

    layer: str | None = None
    color: int | None = None
    parts = [
        part.strip() for part in _FILTER_SPLIT_RE.split(filter_expr) if part.strip()
    ]
    if not parts:
        raise ValueError(f"invalid query selector: {original_selector!r}")

    for part in parts:
        layer_match = _LAYER_FILTER_RE.fullmatch(part)
        if layer_match is not None:
            if layer is not None:
                raise ValueError(
                    f"duplicate layer filter in selector: {original_selector!r}"
                )
            layer = layer_match.group("value")
            continue

        color_match = _COLOR_FILTER_RE.fullmatch(part)
        if color_match is not None:
            if color is not None:
                raise ValueError(
                    f"duplicate color filter in selector: {original_selector!r}"
                )
            color = int(color_match.group("value"))
            continue

        raise ValueError(f"unsupported query filter in selector: {original_selector!r}")

    return layer, color


def _dxf_bbox(dxf_document: dict[str, Any]) -> dict[str, float | int] | None:
    points: list[tuple[float, float]] = []
    counted_entities = 0
    for entity in dxf_document.get("entities", []):
        entity_points = _dxf_entity_points(entity)
        if not entity_points:
            continue
        counted_entities += 1
        points.extend(entity_points)

    if not points:
        return None

    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    min_x = min(xs)
    min_y = min(ys)
    max_x = max(xs)
    max_y = max(ys)
    return {
        "min_x": min_x,
        "min_y": min_y,
        "max_x": max_x,
        "max_y": max_y,
        "width": max_x - min_x,
        "height": max_y - min_y,
        "entity_count": counted_entities,
    }


def _dxf_stats(dxf_document: dict[str, Any]) -> dict[str, Any]:
    entities = list(dxf_document.get("entities", []))
    by_type: Counter[str] = Counter()
    by_layer: Counter[str] = Counter()
    by_color: Counter[int] = Counter()

    for entity in entities:
        entity_type = str(entity.get("type", "")).upper() or "UNKNOWN"
        by_type[entity_type] += 1

        layer = str(entity.get("layer", "0")) or "0"
        by_layer[layer] += 1

        try:
            color = int(entity.get("color", 256))
        except (TypeError, ValueError):
            color = 256
        by_color[color] += 1

    return {
        "entity_count": len(entities),
        "type_count": len(by_type),
        "layer_count": len(by_layer),
        "color_count": len(by_color),
        "by_type": dict(sorted(by_type.items())),
        "by_layer": dict(sorted(by_layer.items())),
        "by_color": dict(sorted(by_color.items())),
    }


def _dxf_entity_points(entity: dict[str, Any]) -> list[tuple[float, float]]:
    try:
        entity_type = str(entity.get("type", "")).upper()
        if entity_type == "LINE":
            return [
                (_as_float(entity["x1"]), _as_float(entity["y1"])),
                (_as_float(entity["x2"]), _as_float(entity["y2"])),
            ]
        if entity_type == "POINT":
            return [(_as_float(entity["x"]), _as_float(entity["y"]))]
        if entity_type == "TEXT":
            return [(_as_float(entity["x"]), _as_float(entity["y"]))]
        if entity_type == "INSERT":
            return [(_as_float(entity["x"]), _as_float(entity["y"]))]
        if entity_type == "SOLID":
            return [
                (_as_float(entity["x1"]), _as_float(entity["y1"])),
                (_as_float(entity["x2"]), _as_float(entity["y2"])),
                (_as_float(entity["x3"]), _as_float(entity["y3"])),
                (_as_float(entity["x4"]), _as_float(entity["y4"])),
            ]
        if entity_type == "FILLED_POLYGON":
            return [
                (_as_float(point["x"]), _as_float(point["y"]))
                for point in entity.get("points", [])
                if isinstance(point, dict) and "x" in point and "y" in point
            ]
        if entity_type == "CIRCLE":
            cx = _as_float(entity["center_x"])
            cy = _as_float(entity["center_y"])
            radius = abs(_as_float(entity["radius"]))
            return [
                (cx - radius, cy),
                (cx + radius, cy),
                (cx, cy - radius),
                (cx, cy + radius),
            ]
        if entity_type == "ARC":
            return _arc_bbox_points(
                _as_float(entity["center_x"]),
                _as_float(entity["center_y"]),
                abs(_as_float(entity["radius"])),
                _as_float(entity["start_angle"]),
                _as_float(entity["end_angle"]),
            )
        if entity_type == "ELLIPSE":
            return _ellipse_bbox_points(
                _as_float(entity["center_x"]),
                _as_float(entity["center_y"]),
                _as_float(entity["major_axis_x"]),
                _as_float(entity["major_axis_y"]),
                _as_float(entity["minor_ratio"]),
                _as_float(entity["start_param"]),
                _as_float(entity["end_param"]),
            )
    except (KeyError, TypeError, ValueError):
        return []
    return []


def _as_float(value: Any) -> float:
    return float(value)


def _arc_bbox_points(
    center_x: float,
    center_y: float,
    radius: float,
    start_angle_deg: float,
    end_angle_deg: float,
) -> list[tuple[float, float]]:
    if radius <= 0.0:
        return [(center_x, center_y)]

    start = start_angle_deg % 360.0
    end = end_angle_deg % 360.0
    if end < start:
        end += 360.0

    points = [
        _arc_point(center_x, center_y, radius, start),
        _arc_point(center_x, center_y, radius, end),
    ]
    for angle in (0.0, 90.0, 180.0, 270.0):
        candidate = angle
        while candidate < start:
            candidate += 360.0
        if start <= candidate <= end:
            points.append(_arc_point(center_x, center_y, radius, candidate))
    return points


def _arc_point(
    center_x: float, center_y: float, radius: float, angle_deg: float
) -> tuple[float, float]:
    rad = math.radians(angle_deg)
    return (center_x + radius * math.cos(rad), center_y + radius * math.sin(rad))


def _ellipse_bbox_points(
    center_x: float,
    center_y: float,
    major_axis_x: float,
    major_axis_y: float,
    minor_ratio: float,
    start_param: float,
    end_param: float,
) -> list[tuple[float, float]]:
    start = start_param
    end = end_param
    if end <= start:
        end += 2.0 * math.pi
    span = max(0.0, end - start)

    sample_count = max(48, int(math.ceil(128.0 * (span / (2.0 * math.pi)))))
    minor_x = -major_axis_y * minor_ratio
    minor_y = major_axis_x * minor_ratio

    points = []
    for i in range(sample_count + 1):
        t = start + span * (i / sample_count)
        cos_t = math.cos(t)
        sin_t = math.sin(t)
        x = center_x + major_axis_x * cos_t + minor_x * sin_t
        y = center_y + major_axis_y * cos_t + minor_y * sin_t
        points.append((x, y))
    return points


def _normalize_max_block_nesting(max_block_nesting: int) -> int:
    value = int(max_block_nesting)
    if value < 1:
        raise ValueError("max_block_nesting must be >= 1")
    return value


def _normalize_text_em_scale(text_em_scale: float) -> float:
    value = float(text_em_scale)
    if not math.isfinite(value) or value <= 0.0:
        raise ValueError("text_em_scale must be a positive finite number")
    return value


def _parse_figsize(value: str) -> tuple[float, float]:
    parts = [part.strip() for part in value.lower().replace("x", ",").split(",")]
    if len(parts) != 2 or not parts[0] or not parts[1]:
        raise ValueError("figsize must be WIDTH,HEIGHT")
    try:
        width = float(parts[0])
        height = float(parts[1])
    except ValueError as exc:
        raise ValueError("figsize must be WIDTH,HEIGHT") from exc
    if width <= 0.0 or height <= 0.0:
        raise ValueError("figsize values must be positive")
    return width, height


def _normalize_plot_linewidth(linewidth: float) -> float:
    value = float(linewidth)
    if value <= 0.0:
        raise ValueError("linewidth must be positive")
    return value


def _normalize_plot_point_size(point_size: float) -> float:
    value = float(point_size)
    if value < 0.0:
        raise ValueError("point_size must be non-negative")
    return value


def _emit_report(
    report: dict[str, Any], report_format: str | None, report_path: str | None
) -> None:
    if report_format != "json":
        return
    if report_path:
        body = json.dumps(report, ensure_ascii=False, indent=2)
        out = Path(report_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(body + "\n", encoding="utf-8")
    else:
        _print_json(report)


def _print_json(value: Any) -> None:
    body = json.dumps(value, ensure_ascii=False, indent=2)
    try:
        sys.stdout.write(body + "\n")
    except UnicodeEncodeError:
        fallback = json.dumps(value, ensure_ascii=True, indent=2)
        sys.stdout.write(fallback + "\n")


def _run(argv: list[str] | None = None) -> int:
    parser = _build_parser()
    args = parser.parse_args(argv)

    if args.command == "audit":
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        try:
            result = audit(
                args.path,
                jwc_coordinates=args.jwc_coordinates,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
            )
        except Exception as exc:
            print(f"failed audit: {args.path}: {exc}", file=sys.stderr)
            return 2

        if args.json:
            _print_json(result)
        else:
            print(f"file: {args.path}")
            print(f"has_issues: {result['has_issues']}")
            print(f"issue_codes: {result['issue_codes']}")
            print(f"unresolved_count: {result['unresolved_count']}")
            print(f"unsupported_count: {result['unsupported_count']}")
            print(f"decode_error_count: {result.get('decode_error_count', 0)}")
            print(
                "decode_replacement_characters: "
                f"{result.get('decode_replacement_characters', 0)}"
            )

        if args.fail_on_issues and result["has_issues"]:
            return 3
        return 0

    if args.command == "bbox":
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        try:
            result = bbox(
                args.path,
                jwc_coordinates=args.jwc_coordinates,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
            )
        except Exception as exc:
            print(f"failed bbox: {args.path}: {exc}", file=sys.stderr)
            return 2

        if args.json:
            _print_json(result)
        else:
            print(f"file: {args.path}")
            if result is None:
                print("bbox: none")
            else:
                print(
                    "bbox: "
                    f"min=({result['min_x']:.6f}, {result['min_y']:.6f}) "
                    f"max=({result['max_x']:.6f}, {result['max_y']:.6f}) "
                    f"size=({result['width']:.6f}, {result['height']:.6f}) "
                    f"entities={result['entity_count']}"
                )
        return 0

    if args.command == "stats":
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        try:
            result = stats(
                args.path,
                jwc_coordinates=args.jwc_coordinates,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
            )
        except Exception as exc:
            print(f"failed stats: {args.path}: {exc}", file=sys.stderr)
            return 2

        if args.json:
            _print_json(result)
        else:
            print(f"file: {args.path}")
            print(f"entity_count: {result['entity_count']}")
            print(f"type_count: {result['type_count']}")
            print(f"layer_count: {result['layer_count']}")
            print(f"color_count: {result['color_count']}")
            print(f"by_type: {result['by_type']}")
        return 0

    if args.command == "report":
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        try:
            result = report(
                args.path,
                jwc_coordinates=args.jwc_coordinates,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
            )
        except Exception as exc:
            print(f"failed report: {args.path}: {exc}", file=sys.stderr)
            return 2

        if args.json:
            _print_json(result)
        else:
            audit_result = result["audit"]
            stats_result = result["stats"]
            bbox_result = result["bbox"]
            print(f"file: {args.path}")
            print(f"has_issues: {audit_result['has_issues']}")
            print(f"entity_count: {stats_result['entity_count']}")
            if bbox_result is None:
                print("bbox: none")
            else:
                print(
                    "bbox: "
                    f"min=({bbox_result['min_x']:.6f}, {bbox_result['min_y']:.6f}) "
                    f"max=({bbox_result['max_x']:.6f}, {bbox_result['max_y']:.6f})"
                )

        if args.fail_on_issues and result["audit"]["has_issues"]:
            return 3
        return 0

    if args.command == "info":
        try:
            cad = read_cad_document(args.path)
            doc = cad["document"]
            if args.json:
                _print_json(
                    doc if cad["format"] == "jww" else {**doc, "source_format": cad["format"]}
                )
                return 0
            print(f"file: {args.path}")
            print(f"format: {cad['format']}")
            if cad["format"] in {"jww", "jws"}:
                print(f"version: {doc['header']['version']}")
            else:
                print(f"source_version: {doc['header']['source_version'] or 'unknown'}")
                print(f"profile: {doc['profile_id']}")
            if cad["format"] == "jwk":
                print(f"scale_denominator: {doc['header']['scale_denominator']:g}")
                for diagnostic in doc["diagnostics"]:
                    print(f"{diagnostic['code']}: {diagnostic['message']}")
            print(f"entities: {sum(doc['entity_counts'].values())}")
            print(f"block_defs: {len(doc.get('block_defs', []))}")
            print(
                f"unresolved_block_refs: {doc.get('validation', {}).get('unresolved_def_numbers', [])}"
            )
            print(
                f"unsupported_for_dxf: {len(read_dxf_document(args.path)['unsupported_entities'])}"
            )
            return 0
        except (ValueError, OSError) as exc:
            print(f"failed info: {args.path}: {exc}", file=sys.stderr)
            return 2

    if args.command == "to-dxf":
        input_path = Path(args.path)
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
            text_em_scale = _normalize_text_em_scale(args.text_em_scale)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        output = Path(args.output) if args.output else _default_output_path(input_path)
        output.parent.mkdir(parents=True, exist_ok=True)
        drawing: Drawing | None = None
        error: str | None = None
        try:
            drawing = readfile(str(input_path), jwc_coordinates=args.jwc_coordinates)
            drawing.save_dxf(
                output,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
                text_em_scale=text_em_scale,
            )
            print(f"wrote: {output}")
            exit_code = 0
        except Exception as exc:
            error = str(exc)
            print(f"failed: {input_path} -> {output}: {error}", file=sys.stderr)
            exit_code = 2

        report_payload = {
            "source": str(input_path),
            "output": str(output),
            "ok": error is None,
            "error": error,
            "explode_inserts": bool(args.explode_inserts),
            "max_block_nesting": int(max_block_nesting),
            "text_em_scale": float(text_em_scale),
            "audit": (
                drawing.audit(
                    explode_inserts=args.explode_inserts,
                    max_block_nesting=max_block_nesting,
                )
                if drawing is not None
                else None
            ),
        }
        _emit_report(report_payload, args.report, args.report_path)
        return exit_code

    if args.command == "plot":
        input_path = Path(args.path)
        try:
            max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
            linewidth = _normalize_plot_linewidth(args.linewidth)
            point_size = _normalize_plot_point_size(args.point_size)
            figsize = _parse_figsize(args.figsize)
        except ValueError as exc:
            print(str(exc), file=sys.stderr)
            return 2
        save_path: Path | None = None
        if args.output:
            save_path = Path(args.output)
        elif not args.show:
            save_path = input_path.with_suffix(".png")

        if save_path is not None:
            save_path.parent.mkdir(parents=True, exist_ok=True)

        layers = None
        if args.layers:
            layers = [
                layer.strip() for layer in args.layers.split(",") if layer.strip()
            ]

        try:
            plot_jww(
                str(input_path),
                jwc_coordinates=args.jwc_coordinates,
                layers=layers,
                show=args.show,
                save_path=str(save_path) if save_path is not None else None,
                dpi=args.dpi,
                linewidth=linewidth,
                point_size=point_size,
                figsize=figsize,
                draw_text=not args.no_text,
                draw_points=not args.no_points,
                draw_inserts=not args.no_inserts,
                show_axes=args.show_axes,
                monochrome=args.monochrome,
                invert_y=args.invert_y,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
            )
        except (ImportError, ValueError, OSError) as exc:
            print(str(exc), file=sys.stderr)
            return 2

        if save_path is not None:
            print(f"wrote: {save_path}")
        elif args.show:
            print("plotted")
        return 0

    input_dir = Path(args.input_dir)
    if not input_dir.exists() or not input_dir.is_dir():
        print(f"input_dir is not a directory: {input_dir}", file=sys.stderr)
        return 2

    files = _collect_jww_files(input_dir, args.recursive)
    if not files:
        print(f"no .jww/.jwc/.jws/.jwk files found in {input_dir}", file=sys.stderr)
        return 1

    output_dir = Path(args.output_dir) if args.output_dir else input_dir
    try:
        max_block_nesting = _normalize_max_block_nesting(args.max_block_nesting)
        text_em_scale = _normalize_text_em_scale(args.text_em_scale)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 2
    success = 0
    failed = 0
    report_items: list[dict[str, Any]] = []

    destinations: list[tuple[Path, Path]] = []
    claimed: dict[str, Path] = {}
    for src in files:
        dst = (
            (output_dir / src.relative_to(input_dir)).with_suffix(".dxf")
            if args.output_dir
            else _default_output_path(src)
        )
        key = str(dst.resolve()).casefold()
        if key in claimed:
            print(
                f"output collision: {claimed[key]} and {src} -> {dst}", file=sys.stderr
            )
            return 2
        claimed[key] = src
        destinations.append((src, dst))

    for src, dst in destinations:
        dst.parent.mkdir(parents=True, exist_ok=True)

        try:
            drawing = readfile(str(src), jwc_coordinates=args.jwc_coordinates)
            drawing.save_dxf(
                dst,
                explode_inserts=args.explode_inserts,
                max_block_nesting=max_block_nesting,
                text_em_scale=text_em_scale,
            )
            success += 1
            report_items.append(
                {
                    "source": str(src),
                    "output": str(dst),
                    "ok": True,
                    "error": None,
                    "explode_inserts": bool(args.explode_inserts),
                    "max_block_nesting": int(max_block_nesting),
                    "text_em_scale": float(text_em_scale),
                    "audit": drawing.audit(
                        explode_inserts=args.explode_inserts,
                        max_block_nesting=max_block_nesting,
                    ),
                }
            )
        except Exception as exc:
            failed += 1
            err_text = str(exc)
            print(f"failed: {src} -> {dst}: {err_text}", file=sys.stderr)
            report_items.append(
                {
                    "source": str(src),
                    "output": str(dst),
                    "ok": False,
                    "error": err_text,
                    "explode_inserts": bool(args.explode_inserts),
                    "max_block_nesting": int(max_block_nesting),
                    "text_em_scale": float(text_em_scale),
                    "audit": None,
                }
            )
            if args.fail_fast:
                report_payload = {
                    "input_dir": str(input_dir),
                    "output_dir": str(output_dir),
                    "recursive": bool(args.recursive),
                    "explode_inserts": bool(args.explode_inserts),
                    "max_block_nesting": int(max_block_nesting),
                    "text_em_scale": float(text_em_scale),
                    "converted": success,
                    "failed": failed,
                    "items": report_items,
                }
                _emit_report(report_payload, args.report, args.report_path)
                return 2

    print(f"converted={success} failed={failed} output_dir={output_dir}")
    report_payload = {
        "input_dir": str(input_dir),
        "output_dir": str(output_dir),
        "recursive": bool(args.recursive),
        "explode_inserts": bool(args.explode_inserts),
        "max_block_nesting": int(max_block_nesting),
        "text_em_scale": float(text_em_scale),
        "converted": success,
        "failed": failed,
        "items": report_items,
    }
    _emit_report(report_payload, args.report, args.report_path)
    return 0 if failed == 0 else 2


def main() -> None:
    raise SystemExit(_run())


def _image_reference_name(name: str) -> str:
    return name[:-3] if name.lower().endswith(".gz") else name


def compress_image(data: bytes) -> bytes:
    """gzip an image file the way Jw_cad stores it (deterministic header)."""
    return gzip.compress(bytes(data), mtime=0)


def decompress_image(image: Mapping[str, Any]) -> bytes:
    """The file bytes of an `images` entry (gunzipped when `compressed`)."""
    data = bytes(image["data"])
    compressed = image.get("compressed")
    if compressed is None:
        compressed = str(image.get("name", "")).lower().endswith(".gz")
    return gzip.decompress(data) if compressed else data


def new_jww_document() -> JwwWriteDocument:
    """Return the public low-level writer document with editable template defaults."""
    return _core.new_jww_document()


def to_jww_bytes(document: JwwWriteDocument) -> bytes:
    """Validate and encode a low-level JWW writer document in one native call."""
    return _core.to_jww_bytes(document)


def to_write_document(
    document: JwwDocument, *, skip_unsupported: bool = False
) -> JwwWriteConversion:
    """Return {document, diagnostics}; document is None when conversion is rejected.

    Unsupported entities are listed individually. Explicit skip_unsupported=True
    permits their omission. Unresolved/cyclic block references still reject output.
    Unexposed header fields use template defaults and are always reported.
    """
    return _core.to_write_document(document, skip_unsupported)
