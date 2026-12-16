from typing import Literal, TypedDict

from typing_extensions import NotRequired, TypeAlias

class LayerHeader(TypedDict):
    state: int
    protect: int
    name: str

class LayerGroupHeader(TypedDict):
    state: int
    write_layer: int
    scale: float
    protect: int
    name: str
    layers: list[LayerHeader]

class JwwPalette(TypedDict):
    pen_colors: list[int]
    extended_colors: list[int] | None

class PrinterPen(TypedDict):
    color: int
    width: int
    point_radius: float

class JwwPens(TypedDict):
    screen_widths: list[int]
    printer: list[PrinterPen]
    extended_printer: list[PrinterPen] | None
    max_draw_width: int
    width_unit: Literal["hundredth_mm", "dot"]
    printer_dpi: int | None

class LineTypePattern(TypedDict):
    number: int
    pattern: int
    unit_dots: int
    pitch: int
    printer_pitch: int
    runs: NotRequired[list[int]]
    segments_mm: NotRequired[list[float]]

class RandomLineType(TypedDict):
    number: int
    pattern: int
    width: int
    pitch: int
    printer_width: int
    printer_pitch: int

class SxfLineType(TypedDict):
    number: int
    pattern: int
    unit_dots: int
    pitch: int
    printer_pitch: int
    name: str
    segments_mm: list[float]

class JwwLineTypes(TypedDict):
    standard: list[LineTypePattern]
    random: list[RandomLineType]
    double_length: list[LineTypePattern]
    sxf: list[SxfLineType] | None

class TextPreset(TypedDict):
    size_x: float
    size_y: float
    spacing: float
    pen_color: int

class JwwHeader(TypedDict):
    version: int
    memo: str
    paper_size: int
    write_layer_group: int
    layer_groups: list[LayerGroupHeader]
    palette: JwwPalette | None
    line_types: JwwLineTypes | None
    pens: JwwPens | None
    text_presets: list[TextPreset] | None

class EntityBase(TypedDict):
    group: int
    pen_style: int
    pen_color: int
    pen_width: int
    layer: int
    layer_group: int
    flag: int

class LinePayload(TypedDict):
    base: NotRequired[EntityBase]
    start_x: float
    start_y: float
    end_x: float
    end_y: float

class PointPayload(TypedDict):
    base: NotRequired[EntityBase]
    x: float
    y: float
    is_temporary: bool
    code: int
    angle: float
    scale: float

class ImageReference(TypedDict):
    path: str
    file_name: str
    width: float
    height: float
    extra: list[str]

class EmbeddedImage(TypedDict):
    name: str
    data: bytes
    compressed: bool

class JwwWriteImage(TypedDict):
    name: str
    data: bytes | str  # raw bytes, or base64 text as in JSON inputs
    compressed: NotRequired[bool]

class TextPayload(TypedDict):
    base: NotRequired[EntityBase]
    start_x: float
    start_y: float
    end_x: float
    end_y: float
    text_type: int
    size_x: float
    size_y: float
    spacing: float
    angle: float
    font_name: str
    content: str
    image: NotRequired[ImageReference]

class MetadataSetting(TypedDict):
    entity_index: int
    key: str
    value: str
    raw: str

class JwwEntity(TypedDict, total=False):
    type: str
    base: EntityBase
    start_x: float
    start_y: float
    end_x: float
    end_y: float
    center_x: float
    center_y: float
    radius: float
    start_angle: float
    arc_angle: float
    tilt_angle: float
    flatness: float
    is_full_circle: bool
    x: float
    y: float
    is_temporary: bool
    code: int
    angle: float
    scale: float
    text_type: int
    size_x: float
    size_y: float
    spacing: float
    font_name: str
    content: str
    image: ImageReference
    point1_x: float
    point1_y: float
    point2_x: float
    point2_y: float
    point3_x: float
    point3_y: float
    point4_x: float
    point4_y: float
    color: int | None
    solid_mode: float
    ref_x: float
    ref_y: float
    scale_x: float
    scale_y: float
    rotation: float
    def_number: int
    block_name: str | None
    line: LinePayload
    text: TextPayload
    sxf_mode: int | None
    aux_lines: list[LinePayload]
    aux_points: list[PointPayload]

class BlockDef(TypedDict):
    number: int
    is_referenced: bool
    name: str
    base: EntityBase
    entities: list[JwwEntity]

class BlockReferenceValidation(TypedDict):
    total_references: int
    resolved_references: int
    unresolved_def_numbers: list[int]
    has_unresolved: bool

class DecodeDiagnosticDetails(TypedDict):
    encoding: str
    field: str
    byte_offset: int
    byte_length: int
    replacement_characters: int
    had_errors: bool

class TruncationDiagnosticDetails(TypedDict):
    byte_offset: int
    expected_entities: int
    parsed_entities: int
    error: str

class UnverifiedDiagnosticDetails(TypedDict):
    field: str
    byte_offset: int
    count: int
    values: list[str]

class BlockListDiagnosticDetails(TypedDict):
    byte_offset: int
    expected_blocks: int
    parsed_blocks: int
    error: str

class ImageListDiagnosticDetails(TypedDict):
    byte_offset: int
    expected_images: int
    parsed_images: int
    error: str

class EncodingDiagnosticDetails(TypedDict):
    encoding: str
    non_ascii_strings: int
    utf8_sequences: int
    cp932_anomalies: int

class DecodeDiagnostic(TypedDict):
    code: str
    severity: str
    message: str
    action: str
    details: (
        DecodeDiagnosticDetails
        | TruncationDiagnosticDetails
        | BlockListDiagnosticDetails
        | UnverifiedDiagnosticDetails
        | ImageListDiagnosticDetails
        | EncodingDiagnosticDetails
        | JwkSection
    )

class _DxfWriteFields(TypedDict):
    target_version: str
    source_entities: int
    source_entity_counts: dict[str, int]
    source_block_definitions: int
    source_block_entities: int
    all_source_entity_counts: dict[str, int]
    converted_entities: int
    converted_block_entities: int
    converted_entity_counts: dict[str, int]
    unsupported_entity_counts: dict[str, int]
    normalized_layer_names: int
    normalized_block_names: int
    diagnostics: list[DecodeDiagnostic]
    validation: BlockReferenceValidation

class DxfWriteReport(_DxfWriteFields):
    source_version: int

class JwwDxfWriteReport(DxfWriteReport):
    # The historical JWW result omits the format tag.
    source_format: NotRequired[Literal["jww"]]

class JwwDocument(TypedDict):
    header: JwwHeader
    entities: list[JwwEntity]
    metadata_settings: list[MetadataSetting]
    block_defs: list[BlockDef]
    images: list[EmbeddedImage]
    block_def_names: dict[int, str]
    entity_counts: dict[str, int]
    validation: BlockReferenceValidation
    diagnostics: list[DecodeDiagnostic]
    text_encoding: Literal["cp932", "utf-8"]

class DxfLineType(TypedDict):
    name: str
    description: str
    pattern: list[float]

class DxfLayer(TypedDict):
    name: str
    color: int
    line_type: str
    frozen: bool
    locked: bool

class DxfVertex(TypedDict):
    x: float
    y: float

class DxfEntity(TypedDict, total=False):
    type: str
    layer: str
    color: int
    line_type: str
    line_weight: int
    x1: float
    y1: float
    x2: float
    y2: float
    center_x: float
    center_y: float
    radius: float
    start_angle: float
    end_angle: float
    major_axis_x: float
    major_axis_y: float
    minor_ratio: float
    start_param: float
    end_param: float
    x: float
    y: float
    end_x: float
    end_y: float
    height: float
    width_factor: float
    rotation: float
    content: str
    style: str
    x3: float
    y3: float
    x4: float
    y4: float
    points: list[DxfVertex]
    block_name: str
    scale_x: float
    scale_y: float

class DxfBlock(TypedDict):
    name: str
    base_x: float
    base_y: float
    entities: list[DxfEntity]

class _DxfDocumentGeometry(TypedDict):
    layers: list[DxfLayer]
    line_types: list[DxfLineType]
    entities: list[DxfEntity]
    blocks: list[DxfBlock]
    unsupported_entities: list[str]

class DxfDocument(_DxfDocumentGeometry, total=False):
    jwc_conversion_report: JwcConversionReport
    jwk_conversion_report: JwkConversionReport
    jws_conversion_report: JwsConversionReport
    text_width_factors: list[float]

JwcCoordinateSpace: TypeAlias = Literal["paper_millimeters", "model_millimeters"]

class JwcSection(TypedDict):
    byte_offset: int
    byte_length: int

class JwcLayout(TypedDict):
    fixed_header: JwcSection
    string_pool_start: int
    lines: JwcSection
    arcs: JwcSection
    text_records: JwcSection
    string_pool: JwcSection
    points: JwcSection
    names: JwcSection

class JwcName(TypedDict):
    text: str
    raw_bytes: list[int]
    byte_offset: int

class JwcLayerState(TypedDict):
    editable: bool
    visible: bool
    protected: bool

class JwcLayer(TypedDict):
    state: JwcLayerState
    name: JwcName

class JwcLayerGroup(TypedDict):
    state: JwcLayerState
    scale: float
    write_layer: int
    name: JwcName
    layers: list[JwcLayer]

class JwcTextPreset(TypedDict):
    pen_color: int
    width_tenths: int
    height_tenths: int
    spacing_tenths: int

class JwcTemporaryPoint(TypedDict):
    array_index: int
    raw_x: float
    raw_y: float
    layer_group: int
    layer: int

class JwcEntityCounts(TypedDict):
    lines: int
    arcs: int
    texts: int
    points: int
    temporary_points: int

class JwcHeader(TypedDict):
    profile_id: Literal["fixed2421_csv32_v1", "fixed2389_u16scale_v1"]
    fixed_header_size: int
    source_version: str | None
    counts: JwcEntityCounts
    paper: Literal["A0", "A1", "A2", "A3", "A4"]
    coordinate_extent: float
    write_layer_group: int
    write_layer: int
    layer_groups: list[JwcLayerGroup]
    text_presets: list[JwcTextPreset]
    temporary_points: list[JwcTemporaryPoint]
    layout: JwcLayout
    raw_fixed_header: list[int]
    diagnostics: list[DecodeDiagnostic]

class JwcLayerAddress(TypedDict):
    group: int
    layer: int

class JwcCoord(TypedDict):
    x: float
    y: float

class JwcEntitySource(TypedDict):
    spans: list[JwcSection]
    raw_bytes: list[int]

class JwcStrokeAttributes(TypedDict):
    pen_style: int
    pen_color: int
    layer: JwcLayerAddress
    flags_raw: int

class JwcLine(TypedDict):
    type: Literal["line"]
    source: JwcEntitySource
    start: JwcCoord
    end: JwcCoord
    attributes: JwcStrokeAttributes

class JwcArc(TypedDict):
    type: Literal["arc"]
    source: JwcEntitySource
    center: JwcCoord
    radius: float
    flatness: float
    start_angle_degrees: float
    end_angle_degrees: float
    tilt_angle_degrees: float
    is_full_circle: bool
    attributes: JwcStrokeAttributes

class JwcPoint(TypedDict):
    type: Literal["point"]
    source: JwcEntitySource
    position: JwcCoord
    layer: JwcLayerAddress
    pen_color: int
    flags_raw: int

class JwcTemporaryPointEntity(TypedDict):
    type: Literal["temporary_point"]
    source: JwcEntitySource
    position: JwcCoord
    layer: JwcLayerAddress
    array_index: int

class JwcText(TypedDict):
    type: Literal["text"]
    source: JwcEntitySource
    start: JwcCoord
    end: JwcCoord
    layer: JwcLayerAddress
    text_preset: int
    content: str
    raw_content: list[int]
    string_source: JwcSection

JwcEntity: TypeAlias = JwcLine | JwcArc | JwcPoint | JwcTemporaryPointEntity | JwcText

class JwcDocument(TypedDict):
    profile_id: Literal["fixed2421_basic_v1", "fixed2389_basic_v1"]
    header: JwcHeader
    entities: list[JwcEntity]
    diagnostics: list[DecodeDiagnostic]
    entity_counts: dict[str, int]

class JwcEntityMapping(TypedDict):
    source_entity_index: int
    source_spans: list[JwcSection]
    applied_group_scale: float

class JwcConversionNotice(TypedDict):
    entity_index: int | None
    field: str
    kind: Literal["default", "derived", "dxf_limitation"]
    detail: str

class JwcConversionReport(TypedDict):
    coordinate_space: JwcCoordinateSpace
    rendering_policy: str
    aci_colors: list[int]
    mappings: list[JwcEntityMapping]
    notices: list[JwcConversionNotice]
    diagnostics: list[DecodeDiagnostic]

JwkSection: TypeAlias = JwcSection
JwkLayerAddress: TypeAlias = JwcLayerAddress
JwkEntitySource: TypeAlias = JwcEntitySource
JwkStrokeAttributes: TypeAlias = JwcStrokeAttributes
JwkLine: TypeAlias = JwcLine
JwkPoint: TypeAlias = JwcPoint

class JwkEntityCounts(TypedDict):
    lines: int
    arcs: int
    points: int
    texts: int

class JwkLayout(TypedDict):
    lines: JwkSection
    arcs: JwkSection
    points: JwkSection
    text_records: JwkSection
    string_pool: JwkSection
    declared_end: int

class JwkHeader(TypedDict):
    source_version: None
    counts: JwkEntityCounts
    preview: list[float]
    scale_denominator: float
    layout: JwkLayout
    raw_bytes: list[int]

class JwkArc(JwcArc):
    sweep_angle_degrees: float

class JwkText(JwcText):
    string_reference: int
    flags_raw: int

JwkEntity: TypeAlias = JwkLine | JwkArc | JwkPoint | JwkText

class JwkDocument(TypedDict):
    profile_id: Literal["fixed400_basic_v1"]
    header: JwkHeader
    entities: list[JwkEntity]
    entity_counts: dict[str, int]
    text_encoding: Literal["cp932"]
    reference_base: int | None
    trailing_data: JwkSection | None
    diagnostics: list[DecodeDiagnostic]

class JwkConversionReport(TypedDict):
    coordinate_space: Literal["paper_millimeters"]
    scale_denominator: float
    rendering_policy: str
    source_entity_indices: list[int]
    omitted_image_references: int
    omitted_empty_texts: int
    text_endpoints_adjusted: int
    max_text_endpoint_delta_mm: float
    text_markup_count: int
    diagnostics: list[DecodeDiagnostic]

class JwsHeader(TypedDict):
    version: int
    origin: JwcCoord
    group_scales: list[float]
    bounds_min: JwcCoord
    bounds_max: JwcCoord
    reserved_prefix: list[int]
    reserved_integers: list[int]
    reserved_reals: list[float]

class JwsConversionReport(TypedDict):
    coordinate_space: Literal["paper_millimeters"]
    origin: JwcCoord
    group_scales: list[float]
    rendering_policy: str
    omitted_image_references: int

class JwsDocument(TypedDict):
    header: JwsHeader
    entities: list[JwwEntity]
    metadata_settings: list[MetadataSetting]
    block_defs: list[BlockDef]
    images: list[EmbeddedImage]
    block_def_names: dict[int, str]
    entity_counts: dict[str, int]
    validation: BlockReferenceValidation
    text_encoding: Literal["cp932", "utf-8"]
    diagnostics: list[DecodeDiagnostic]

class JwwCadDocument(TypedDict):
    format: Literal["jww"]
    document: JwwDocument

class JwcCadDocument(TypedDict):
    format: Literal["jwc"]
    document: JwcDocument

class JwsCadDocument(TypedDict):
    format: Literal["jws"]
    document: JwsDocument

class JwkCadDocument(TypedDict):
    format: Literal["jwk"]
    document: JwkDocument

CadDocument: TypeAlias = (
    JwwCadDocument | JwcCadDocument | JwsCadDocument | JwkCadDocument
)

class _DosDxfWriteReport(_DxfWriteFields):
    source_profile: str
    source_version: None

class JwcDxfWriteReport(_DosDxfWriteReport):
    source_format: Literal["jwc"]
    jwc_conversion_report: JwcConversionReport

class JwkDxfWriteReport(_DosDxfWriteReport):
    source_format: Literal["jwk"]
    jwk_conversion_report: JwkConversionReport

class JwsDxfWriteReport(DxfWriteReport):
    source_format: Literal["jws"]
    jws_conversion_report: JwsConversionReport

def is_jwk_file(path: str) -> bool: ...
def read_jwk_header(path: str) -> JwkHeader: ...
def read_jwk_document(path: str) -> JwkDocument: ...
def is_jws_file(path: str) -> bool: ...
def read_jws_header(path: str) -> JwsHeader: ...
def read_jws_document(path: str) -> JwsDocument: ...
def hello_from_bin() -> str: ...
def image_reference(content: str) -> ImageReference | None: ...
def image_reference_content(
    path: str, width: float, height: float, extra: list[str] | None = None
) -> str: ...
def is_jww_file(path: str) -> bool: ...
def read_header(path: str) -> JwwHeader: ...
def read_document(path: str) -> JwwDocument: ...
def is_jwc_file(path: str) -> bool: ...
def detect_file_format(path: str) -> Literal["jww", "jwc", "jws", "jwk"] | None: ...
def read_jwc_header(path: str) -> JwcHeader: ...
def read_jwc_document(path: str) -> JwcDocument: ...
def read_cad_document(path: str) -> CadDocument: ...
def read_dxf_document(
    path: str,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    text_em_scale: float = 1.0,
    *,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> DxfDocument: ...
def read_dxf_string(
    path: str,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    target_version: str = "AC1015",
    text_em_scale: float = 1.0,
    *,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> str: ...
def write_dxf(
    path: str,
    output_path: str,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    target_version: str = "AC1015",
    text_em_scale: float = 1.0,
    *,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> None: ...
def write_dxf_with_report(
    path: str,
    output_path: str,
    explode_inserts: bool = False,
    max_block_nesting: int = 32,
    target_version: str = "AC1015",
    text_em_scale: float = 1.0,
    *,
    jwc_coordinates: JwcCoordinateSpace = "paper_millimeters",
) -> JwwDxfWriteReport | JwcDxfWriteReport | JwsDxfWriteReport | JwkDxfWriteReport: ...

class JwwWriteOptions(TypedDict):
    version: int
    memo: str
    paper_size: int
    write_layer_group: int
    layer_groups: list[LayerGroupHeader]

    palette: NotRequired[JwwPalette | None]
    line_types: NotRequired[JwwLineTypes | None]
    text_presets: NotRequired[list[TextPreset] | None]

class JwwWriteDocument(TypedDict):
    options: JwwWriteOptions
    entities: list[JwwEntity]
    block_defs: NotRequired[list[BlockDef]]
    images: NotRequired[list[JwwWriteImage]]

# Only the bounded new-document input is accepted, not parsed JwwDocument values.
def new_jww_document() -> JwwWriteDocument: ...
def to_jww_bytes(document: JwwWriteDocument) -> bytes: ...

class JwwEntityStream:
    """Entities encoded as they are added; see JwwDrawing.stream_entities."""

    def __init__(self, options: JwwWriteOptions) -> None: ...
    def push(self, entity: JwwEntity) -> str | None: ...
    def finish(
        self, options: JwwWriteOptions, block_defs: list[BlockDef], images: list[JwwWriteImage]
    ) -> bytes: ...

def jww_write_document_to_document(document: JwwWriteDocument) -> JwwDocument: ...
def jww_write_document_to_dxf(
    document: JwwWriteDocument, explode_inserts: bool = False,
    max_block_nesting: int = 32, text_em_scale: float = 1.0,
) -> DxfDocument: ...
def jww_write_document_to_dxf_string(
    document: JwwWriteDocument, explode_inserts: bool = False,
    max_block_nesting: int = 32, target_version: str = "AC1015",
    text_em_scale: float = 1.0,
) -> str: ...

class JwwWriteConversionDiagnostic(TypedDict):
    code: str
    severity: Literal["info", "warning", "error"]
    path: str
    message: str
    action: str

class JwwWriteConversion(TypedDict):
    document: JwwWriteDocument | None
    diagnostics: list[JwwWriteConversionDiagnostic]

def to_write_document(document: JwwDocument, skip_unsupported: bool = False) -> JwwWriteConversion: ...
