import * as wasm from "../wasm/ezjww_wasm.js";

export interface LayerHeader {
  state: number;
  protect: number;
  name: string;
}

export interface LayerGroupHeader {
  state: number;
  write_layer: number;
  scale: number;
  protect: number;
  name: string;
  layers: LayerHeader[];
}

export interface JwwPalette {
  pen_colors: number[];
  extended_colors: number[] | null;
}

export interface PrinterPen {
  color: number;
  width: number;
  point_radius: number;
}

export interface JwwPens {
  screen_widths: number[];
  printer: PrinterPen[];
  extended_printer: PrinterPen[] | null;
  max_draw_width: number;
  width_unit: "hundredth_mm" | "dot";
  printer_dpi: number | null;
}

export interface LineTypePattern {
  number: number;
  pattern: number;
  unit_dots: number;
  pitch: number;
  printer_pitch: number;
}

export interface RandomLineType {
  number: number;
  pattern: number;
  width: number;
  pitch: number;
  printer_width: number;
  printer_pitch: number;
}

export interface SxfLineType extends LineTypePattern {
  name: string;
  segments_mm: number[];
}

export interface JwwLineTypes {
  standard: LineTypePattern[];
  random: RandomLineType[];
  double_length: LineTypePattern[];
  sxf: SxfLineType[] | null;
}

export interface TextPreset {
  size_x: number;
  size_y: number;
  spacing: number;
  pen_color: number;
}

export interface JwwHeader {
  version: number;
  memo: string;
  paper_size: number;
  write_layer_group: number;
  layer_groups: LayerGroupHeader[];
  palette: JwwPalette | null;
  line_types: JwwLineTypes | null;
  pens: JwwPens | null;
  text_presets: TextPreset[] | null;
}

export interface EntityBase {
  group: number;
  pen_style: number;
  pen_color: number;
  pen_width: number;
  layer: number;
  layer_group: number;
  flag: number;
}

export interface LinePayload {
  base?: EntityBase;
  start_x: number;
  start_y: number;
  end_x: number;
  end_y: number;
}

export interface PointPayload {
  base?: EntityBase;
  x: number;
  y: number;
  is_temporary: boolean;
  code: number;
  angle: number;
  scale: number;
}

/** Parsed `^@BM` image placement: file reference and drawn size in paper mm. */
export interface ImageReference {
  path: string;
  file_name: string;
  width: number;
  height: number;
  extra: string[];
}

/** An image file stored in a version-700 JWW archive; `data` is base64. */
export interface EmbeddedImage {
  name: string;
  data: string;
  compressed: boolean;
}

export interface TextPayload {
  base?: EntityBase;
  start_x: number;
  start_y: number;
  end_x: number;
  end_y: number;
  text_type: number;
  size_x: number;
  size_y: number;
  spacing: number;
  angle: number;
  font_name: string;
  content: string;
  image?: ImageReference;
}

export interface JwwEntity {
  type: string;
  base: EntityBase;
  start_x?: number;
  start_y?: number;
  end_x?: number;
  end_y?: number;
  center_x?: number;
  center_y?: number;
  radius?: number;
  start_angle?: number;
  arc_angle?: number;
  tilt_angle?: number;
  flatness?: number;
  is_full_circle?: boolean;
  x?: number;
  y?: number;
  is_temporary?: boolean;
  code?: number;
  angle?: number;
  scale?: number;
  text_type?: number;
  size_x?: number;
  size_y?: number;
  spacing?: number;
  font_name?: string;
  content?: string;
  image?: ImageReference;
  point1_x?: number;
  point1_y?: number;
  point2_x?: number;
  point2_y?: number;
  point3_x?: number;
  point3_y?: number;
  point4_x?: number;
  point4_y?: number;
  color?: number | null;
  ref_x?: number;
  ref_y?: number;
  scale_x?: number;
  scale_y?: number;
  rotation?: number;
  def_number?: number;
  line?: LinePayload;
  text?: TextPayload;
  sxf_mode?: number | null;
  aux_lines?: LinePayload[];
  aux_points?: PointPayload[];
}

export interface BlockDef {
  number: number;
  is_referenced: boolean;
  name: string;
  base: EntityBase;
  entities: JwwEntity[];
}

export interface BlockReferenceValidation {
  total_references: number;
  resolved_references: number;
  unresolved_def_numbers: number[];
  has_unresolved: boolean;
}

export interface DecodeDiagnosticDetails {
  encoding: "cp932";
  field: string;
  byte_offset: number;
  byte_length: number;
  replacement_characters: number;
  had_errors: boolean;
}

export interface TruncationDiagnosticDetails {
  byte_offset: number;
  expected_entities: number;
  parsed_entities: number;
  error: string;
}

/** JWC values outside the verified reference corpus that were retained. */
export interface UnverifiedDiagnosticDetails {
  field: string;
  byte_offset: number;
  count: number;
  values: string[];
}

export interface BlockListDiagnosticDetails {
  byte_offset: number;
  expected_blocks: number;
  parsed_blocks: number;
  error: string;
}

export interface ImageListDiagnosticDetails {
  byte_offset: number;
  expected_images: number;
  parsed_images: number;
  error: string;
}

export interface DecodeDiagnostic {
  code: string;
  severity: "info" | "warning" | "error";
  message: string;
  action: string;
  details:
    | DecodeDiagnosticDetails
    | TruncationDiagnosticDetails
    | BlockListDiagnosticDetails
    | UnverifiedDiagnosticDetails
    | ImageListDiagnosticDetails
    | JwkSection;
}

export interface JwwDocument {
  header: JwwHeader;
  entities: JwwEntity[];
  block_defs: BlockDef[];
  images: EmbeddedImage[];
  block_def_names: Record<string, string>;
  entity_counts: Record<string, number>;
  validation: BlockReferenceValidation;
  diagnostics: DecodeDiagnostic[];
}

/** Settings for a new version-700 JWW. Each group contains exactly 16 layers. */
export interface JwwWriteOptions {
  version: number;
  memo: string;
  paper_size: number;
  write_layer_group: number;
  layer_groups: LayerGroupHeader[];
  palette?: JwwPalette | null;
  line_types?: JwwLineTypes | null;
  text_presets?: TextPreset[] | null;
  pens?: JwwPens | null;
}

export interface JwwWriteLine extends LinePayload {
  color?: number;
  type: "LINE";
  base: EntityBase;
}

/** Native arc angles are radians; flatness is the minor/major radius ratio (0, 1]. */
export interface JwwWriteArcGeometry {
  color?: number;
  base: EntityBase;
  center_x: number;
  center_y: number;
  radius: number;
  start_angle: number;
  arc_angle: number;
  tilt_angle: number;
  flatness: number;
}

export interface JwwWriteCircle extends JwwWriteArcGeometry {
  type: "CIRCLE";
  is_full_circle: true;
}

export interface JwwWriteArc extends JwwWriteArcGeometry {
  type: "ARC";
  is_full_circle: false;
}

export interface JwwWritePoint extends PointPayload {
  color?: number;
  type: "POINT";
  base: EntityBase;
}

/** Explicit baseline endpoints; text angle is in degrees. */
export interface JwwWriteText extends TextPayload {
  color?: number;
  type: "TEXT";
  base: EntityBase;
}

export interface JwwWriteSolid {
  type: "SOLID";
  base: EntityBase;
  point1_x: number; point1_y: number;
  point2_x: number; point2_y: number;
  point3_x: number; point3_y: number;
  point4_x: number; point4_y: number;
  color?: number | null;
}
export interface JwwWriteCircleSolid {
  type: "CIRCLE_SOLID";
  base: EntityBase;
  center_x: number; center_y: number;
  radius: number; flatness: number; tilt_angle: number;
  start_angle: number; arc_angle: number; solid_mode: number;
  color?: number | null;
}
export interface JwwWriteBlock {
  type: "BLOCK";
  base: EntityBase;
  ref_x: number; ref_y: number;
  scale_x: number; scale_y: number; rotation: number;
  def_number: number;
}
export interface JwwWriteDimension {
  type: "DIMENSION";
  base: EntityBase;
  line: LinePayload;
  text: TextPayload;
  sxf_mode: number;
  aux_lines: LinePayload[];
  aux_points: PointPayload[];
}
export interface JwwWriteBlockDef extends Omit<BlockDef, "entities"> {
  entities: JwwWriteEntity[];
}

export type JwwWriteEntity =
  | JwwWriteLine
  | JwwWriteCircle
  | JwwWriteArc
  | JwwWritePoint
  | JwwWriteText
  | JwwWriteSolid
  | JwwWriteCircleSolid
  | JwwWriteBlock
  | JwwWriteDimension;

/** Editable new-document input, distinct from a parsed JwwDocument. */
/** Writer input for an embedded image; `data` is base64, `compressed` must match a `.gz` name. */
export interface JwwWriteImage {
  name: string;
  data: string;
  compressed?: boolean;
}

export interface JwwWriteDocument {
  options: JwwWriteOptions;
  entities: JwwWriteEntity[];
  block_defs?: JwwWriteBlockDef[];
  images?: JwwWriteImage[];
}

/** Return independent, mutable Rust writer defaults (A3, version 700). */
export function newJwwDocument(): JwwWriteDocument {
  return wasm.newJwwDocument() as JwwWriteDocument;
}

/** Validate and serialize without filesystem I/O. Returned bytes are owned. */
export function toJwwBytes(document: JwwWriteDocument): Uint8Array {
  return wasm.toJwwBytes(document);
}

export interface DxfLayer {
  name: string;
  color: number;
  line_type: string;
  frozen: boolean;
  locked: boolean;
}

export interface DxfEntity {
  type: string;
  layer: string;
  color: number;
  line_type: string;
  x1?: number;
  y1?: number;
  x2?: number;
  y2?: number;
  center_x?: number;
  center_y?: number;
  radius?: number;
  start_angle?: number;
  end_angle?: number;
  major_axis_x?: number;
  major_axis_y?: number;
  minor_ratio?: number;
  start_param?: number;
  end_param?: number;
  x?: number;
  y?: number;
  height?: number;
  width_factor?: number;
  rotation?: number;
  content?: string;
  style?: string;
  x3?: number;
  y3?: number;
  x4?: number;
  y4?: number;
  block_name?: string;
  scale_x?: number;
  scale_y?: number;
}

export interface DxfBlock {
  name: string;
  base_x: number;
  base_y: number;
  entities: DxfEntity[];
}

/** A linetype of the DXF LTYPE table: positive = dash, negative = gap, in millimetres on paper. */
export interface DxfLineType {
  name: string;
  description: string;
  pattern: number[];
}

export interface DxfDocument {
  layers: DxfLayer[];
  line_types: DxfLineType[];
  entities: DxfEntity[];
  blocks: DxfBlock[];
  unsupported_entities: string[];
  jwc_conversion_report?: JwcConversionReport;
  jws_conversion_report?: JwsConversionReport;
  jwk_conversion_report?: JwkConversionReport;
  text_width_factors?: number[];
}

export interface DxfOptions {
  explodeInserts?: boolean;
  maxBlockNesting?: number;
  textEmScale?: number;
  /** Applies only to JWC drawings. JWK symbols always use paper millimeters. */
  jwcCoordinates?: JwcCoordinateSpace;
  targetVersion?: "AC1015" | "AC1024";
}

export type JwwInput = Uint8Array | ArrayBuffer | ArrayBufferView;

export function isJwwFile(input: JwwInput): boolean {
  return wasm.isJwwFile(toUint8Array(input));
}

export function readHeader(input: JwwInput): JwwHeader {
  return wasm.readHeader(toUint8Array(input)) as JwwHeader;
}

export function readDocument(input: JwwInput): JwwDocument {
  return wasm.readDocument(toUint8Array(input)) as JwwDocument;
}

/** Parse a `^@BM` image placement text; null when the text is not one. */
export function imageReference(content: string): ImageReference | null {
  return wasm.imageReference(content) as ImageReference | null;
}

/** Build a `^@BM` image placement text; `extra` defaults to Jw_cad's parameters. */
export function imageReferenceContent(path: string, width: number, height: number, extra?: string[]): string {
  return wasm.imageReferenceContent(path, width, height, extra ?? null);
}

export type CadInput = JwwInput;

export function isJwcFile(input: CadInput): boolean {
  return wasm.isJwcFile(toUint8Array(input));
}

export function detectFileFormat(input: CadInput): CadDocument["format"] | null {
  return wasm.detectFileFormat(toUint8Array(input)) as CadDocument["format"] | null;
}

export function readJwcHeader(input: CadInput): JwcHeader {
  return wasm.readJwcHeader(toUint8Array(input)) as JwcHeader;
}

export function readJwcDocument(input: CadInput): JwcDocument {
  return wasm.readJwcDocument(toUint8Array(input)) as JwcDocument;
}

export function isJwkFile(input: CadInput): boolean {
  return wasm.isJwkFile(toUint8Array(input));
}

export function readJwkHeader(input: CadInput): JwkHeader {
  return wasm.readJwkHeader(toUint8Array(input)) as JwkHeader;
}

export function readJwkDocument(input: CadInput): JwkDocument {
  return wasm.readJwkDocument(toUint8Array(input)) as JwkDocument;
}

export function isJwsFile(input: CadInput): boolean {
  return wasm.isJwsFile(toUint8Array(input));
}
export function readJwsHeader(input: CadInput): JwsHeader {
  return wasm.readJwsHeader(toUint8Array(input)) as JwsHeader;
}
export function readJwsDocument(input: CadInput): JwsDocument {
  return wasm.readJwsDocument(toUint8Array(input)) as JwsDocument;
}
export interface JwsHeader {
  version: number;
  origin: { x: number; y: number };
  group_scales: number[];
  bounds_min: { x: number; y: number };
  bounds_max: { x: number; y: number };
  reserved_prefix: number[];
  reserved_integers: number[];
  reserved_reals: number[];
}
export interface JwsDocument extends Omit<JwwDocument, "header"> {
  header: JwsHeader;
}
export interface JwsConversionReport {
  coordinate_space: "paper_millimeters";
  origin: { x: number; y: number };
  group_scales: number[];
  rendering_policy: string;
  omitted_image_references: number;
}

export function readCadDocument(input: CadInput): CadDocument {
  return wasm.readCadDocument(toUint8Array(input)) as CadDocument;
}

export function readDxfDocument(
  input: CadInput,
  options: DxfOptions = {},
): DxfDocument {
  const normalized = normalizeDxfOptions(options);
  return wasm.readDxfDocument(
    toUint8Array(input),
    normalized.explodeInserts,
    normalized.maxBlockNesting,
    normalized.jwcCoordinates,
    normalized.textEmScale,
  ) as DxfDocument;
}

export function readDxfString(
  input: CadInput,
  options: DxfOptions = {},
): string {
  const normalized = normalizeDxfOptions(options);
  return wasm.readDxfString(
    toUint8Array(input),
    normalized.explodeInserts,
    normalized.maxBlockNesting,
    normalized.jwcCoordinates,
    normalized.targetVersion,
    normalized.textEmScale,
  ) as string;
}

export const toDxfString = readDxfString;

function normalizeDxfOptions(options: DxfOptions): Required<DxfOptions> {
  const maxBlockNesting = options.maxBlockNesting ?? 32;
  if (!Number.isInteger(maxBlockNesting) || maxBlockNesting < 1) {
    throw new RangeError("maxBlockNesting must be an integer >= 1");
  }
  const textEmScale = options.textEmScale ?? 1;
  if (!Number.isFinite(textEmScale) || textEmScale <= 0) {
    throw new RangeError("textEmScale must be a positive finite number");
  }
  const jwcCoordinates = options.jwcCoordinates ?? "paper_millimeters";
  if (!["paper_millimeters", "model_millimeters"].includes(jwcCoordinates)) {
    throw new RangeError("jwcCoordinates must be paper_millimeters or model_millimeters");
  }
  const targetVersion = options.targetVersion ?? "AC1015";
  if (!["AC1015", "AC1024"].includes(targetVersion)) {
    throw new RangeError("targetVersion must be AC1015 or AC1024");
  }
  return {
    explodeInserts: options.explodeInserts ?? false,
    maxBlockNesting,
    textEmScale,
    jwcCoordinates,
    targetVersion,
  };
}

function toUint8Array(input: JwwInput): Uint8Array {
  if (input instanceof Uint8Array) {
    return input;
  }
  if (input instanceof ArrayBuffer) {
    return new Uint8Array(input);
  }
  return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
}


export type JwcCoordinateSpace = "paper_millimeters" | "model_millimeters";

export interface JwcSection {
  byte_offset: number;
  byte_length: number;
}

export interface JwcLayout {
  fixed_header: JwcSection;
  string_pool_start: number;
  lines: JwcSection;
  arcs: JwcSection;
  text_records: JwcSection;
  string_pool: JwcSection;
  points: JwcSection;
  names: JwcSection;
}

export interface JwcName {
  text: string;
  raw_bytes: number[];
  byte_offset: number;
}

export interface JwcLayerState {
  editable: boolean;
  visible: boolean;
  protected: boolean;
}

export interface JwcLayer {
  state: JwcLayerState;
  name: JwcName;
}

export interface JwcLayerGroup {
  state: JwcLayerState;
  scale: number;
  write_layer: number;
  name: JwcName;
  layers: JwcLayer[];
}

export interface JwcTextPreset {
  pen_color: number;
  width_tenths: number;
  height_tenths: number;
  spacing_tenths: number;
}

export interface JwcTemporaryPoint {
  array_index: number;
  raw_x: number;
  raw_y: number;
  layer_group: number;
  layer: number;
}

export interface JwcEntityCounts {
  lines: number;
  arcs: number;
  texts: number;
  points: number;
  temporary_points: number;
}

export interface JwcHeader {
  profile_id: "fixed2421_csv32_v1" | "fixed2389_u16scale_v1";
  fixed_header_size: number;
  source_version: string | null;
  counts: JwcEntityCounts;
  paper: "A0" | "A1" | "A2" | "A3" | "A4";
  coordinate_extent: number;
  write_layer_group: number;
  write_layer: number;
  layer_groups: JwcLayerGroup[];
  text_presets: JwcTextPreset[];
  temporary_points: JwcTemporaryPoint[];
  layout: JwcLayout;
  raw_fixed_header: number[];
  diagnostics: DecodeDiagnostic[];
}

export interface JwcLayerAddress {
  group: number;
  layer: number;
}

export interface JwcCoord {
  x: number;
  y: number;
}

export interface JwcEntitySource {
  spans: JwcSection[];
  raw_bytes: number[];
}

export interface JwcStrokeAttributes {
  pen_style: number;
  pen_color: number;
  layer: JwcLayerAddress;
  flags_raw: number;
}

export interface JwcLine {
  type: "line";
  source: JwcEntitySource;
  start: JwcCoord;
  end: JwcCoord;
  attributes: JwcStrokeAttributes;
}

export interface JwcArc {
  type: "arc";
  source: JwcEntitySource;
  center: JwcCoord;
  radius: number;
  flatness: number;
  start_angle_degrees: number;
  end_angle_degrees: number;
  tilt_angle_degrees: number;
  is_full_circle: boolean;
  attributes: JwcStrokeAttributes;
}

export interface JwcPoint {
  type: "point";
  source: JwcEntitySource;
  position: JwcCoord;
  layer: JwcLayerAddress;
  pen_color: number;
  flags_raw: number;
}

export interface JwcTemporaryPointEntity {
  type: "temporary_point";
  source: JwcEntitySource;
  position: JwcCoord;
  layer: JwcLayerAddress;
  array_index: number;
}

export interface JwcText {
  type: "text";
  source: JwcEntitySource;
  start: JwcCoord;
  end: JwcCoord;
  layer: JwcLayerAddress;
  text_preset: number;
  content: string;
  raw_content: number[];
  string_source: JwcSection;
}


export type JwcEntity = JwcLine | JwcArc | JwcPoint | JwcTemporaryPointEntity | JwcText;

export interface JwcDocument {
  profile_id: "fixed2421_basic_v1" | "fixed2389_basic_v1";
  header: JwcHeader;
  entities: JwcEntity[];
  diagnostics: DecodeDiagnostic[];
  entity_counts: Record<string, number>;
}

export interface JwcEntityMapping {
  source_entity_index: number;
  source_spans: JwcSection[];
  applied_group_scale: number;
}

export interface JwcConversionNotice {
  entity_index: number | null;
  field: string;
  kind: "default" | "derived" | "dxf_limitation";
  detail: string;
}

export interface JwcConversionReport {
  coordinate_space: JwcCoordinateSpace;
  rendering_policy: string;
  aci_colors: number[];
  mappings: JwcEntityMapping[];
  notices: JwcConversionNotice[];
  diagnostics: DecodeDiagnostic[];
}

export type JwkSection = JwcSection;
export type JwkLayerAddress = JwcLayerAddress;
export type JwkEntitySource = JwcEntitySource;
export type JwkStrokeAttributes = JwcStrokeAttributes;
export type JwkLine = JwcLine;
export type JwkPoint = JwcPoint;

export interface JwkEntityCounts {
  lines: number;
  arcs: number;
  points: number;
  texts: number;
}

export interface JwkLayout {
  lines: JwkSection;
  arcs: JwkSection;
  points: JwkSection;
  text_records: JwkSection;
  string_pool: JwkSection;
  declared_end: number;
}

export interface JwkHeader {
  source_version: null;
  counts: JwkEntityCounts;
  preview: [number, number, number];
  scale_denominator: number;
  layout: JwkLayout;
  raw_bytes: number[];
}

export interface JwkArc extends JwcArc {
  sweep_angle_degrees: number;
}

export interface JwkText extends JwcText {
  string_reference: number;
  flags_raw: number;
}

export type JwkEntity = JwkLine | JwkArc | JwkPoint | JwkText;

export interface JwkDocument {
  profile_id: "fixed400_basic_v1";
  header: JwkHeader;
  entities: JwkEntity[];
  entity_counts: Record<string, number>;
  text_encoding: "cp932";
  reference_base: number | null;
  trailing_data: JwkSection | null;
  diagnostics: DecodeDiagnostic[];
}

export interface JwkConversionReport {
  coordinate_space: "paper_millimeters";
  scale_denominator: number;
  rendering_policy: string;
  source_entity_indices: number[];
  omitted_image_references: number;
  omitted_empty_texts: number;
  text_endpoints_adjusted: number;
  max_text_endpoint_delta_mm: number;
  text_markup_count: number;
  diagnostics: DecodeDiagnostic[];
}

export interface JwwCadDocument {
  format: "jww";
  document: JwwDocument;
}

export interface JwcCadDocument {
  format: "jwc";
  document: JwcDocument;
}

export interface JwsCadDocument {
  format: "jws";
  document: JwsDocument;
}

export interface JwkCadDocument {
  format: "jwk";
  document: JwkDocument;
}

export type CadDocument = JwwCadDocument | JwcCadDocument | JwsCadDocument | JwkCadDocument;

export interface JwwWriteConversion {
  document: JwwWriteDocument | null;
  diagnostics: {code: string; severity: "info" | "warning" | "error"; path: string; message: string; action: string}[];
}
/** Explicit bounded conversion; inspect diagnostics even when a document is returned. */
export function toWriteDocument(document: JwwDocument, skipUnsupported = false): JwwWriteConversion {
  return wasm.toWriteDocument(document, skipUnsupported) as JwwWriteConversion;
}
