import "./style.css";
import init, {
  add_glyph,
  add_master,
  current_font_summary,
  encode_current_font,
  glyph_detail,
  load_project,
  add_contour,
  add_ellipse,
  cut_contour,
  delete_point,
  delta_op,
  glyph_diagnostics,
  insert_point,
  move_point,
  slice_line,
  vector_op,
  project_schema_version,
  validation_issue_count,
  validation_issues,
  reset_font,
  search_glyphs,
  set_active_master,
  version,
} from "./wasm-pkg/sigma_wasm.js";
import { exportFontInWorker, importFontInWorker } from "./font-worker-client";
import {
  buildFontCss,
  buildPublishMetadata,
  buildPublishedEntry,
  DEFAULT_CDN_BASE,
  type PublishedFontEntry,
} from "./publish";

interface Bounds {
  x_min: number;
  y_min: number;
  x_max: number;
  y_max: number;
}

interface MasterSummary {
  id: number;
  name: string;
}

interface DeltaLayer {
  id: number;
  kind: string;
  scale_x: number;
  scale_y: number;
  degrees: number;
  skew_x_degrees: number;
  skew_y_degrees: number;
  stem_compensation: number;
  horizontal_correction: number;
  enabled: boolean;
}

interface DeltaStack {
  master: number;
  layers: Array<DeltaLayer>;
  preview_enabled: boolean;
}

interface StemMeasurements {
  vertical: number | null;
  horizontal: number | null;
  vertical_samples: number;
  horizontal_samples: number;
}

interface DeltaHistoryEntry {
  sequence: number;
  master: number;
  action: unknown;
  layers: Array<DeltaLayer>;
  stem_before: StemMeasurements;
  stem_after: StemMeasurements;
}

interface FontSummary {
  family: string;
  style: string;
  designer: string;
  license: string;
  version: string;
  units_per_em: number;
  ascender: number;
  descender: number;
  line_gap: number;
  glyph_count: number;
  mapped_codepoints: number;
  outline_kind: string;
  source_format: string;
  warnings: Array<string>;
  active_master: number;
  masters: Array<MasterSummary>;
}

interface GlyphSummary {
  id: number;
  name: string;
  unicodes: Array<number>;
  codepoint_label: string;
  advance: number;
  lsb: number;
  contour_count: number;
  point_count: number;
  bounds: Bounds | null;
}

interface GlyphPoint {
  x: number;
  y: number;
  kind: string;
}

interface Contour {
  points: Array<GlyphPoint>;
  closed: boolean;
}

interface GlyphDetail extends GlyphSummary {
  contours: Array<Contour>;
  source_contours: Array<Contour>;
  transformed_contours: Array<Contour>;
  own_contour_count: number;
  component_count: number;
  active_master: number;
  delta_stack: DeltaStack;
  delta_history: Array<DeltaHistoryEntry>;
  stem_before: StemMeasurements;
  stem_after: StemMeasurements;
}

interface TangentBreak {
  contour_index: number;
  point_index: number;
  angle_degrees: number;
}

interface HandleRatio {
  contour_index: number;
  point_index: number;
  ratio: number;
}

interface CombSample {
  x: number;
  y: number;
  normal_x: number;
  normal_y: number;
  curvature: number;
}

interface GlyphDiagnostics {
  extrema_count: number;
  inflection_count: number;
  tangent_breaks: Array<TangentBreak>;
  handle_ratios: Array<HandleRatio>;
  max_handle_ratio: number;
  comb: Array<CombSample>;
}

interface SigmaTypeAgent {
  call(method: string, params?: Record<string, unknown>): Promise<unknown>;
}

interface ProjectRecord {
  id: string;
  name: string;
  family: string;
  style: string;
  schemaVersion: number;
  selectedGlyphId: number;
  updatedAt: number;
  bytes: Uint8Array;
}

declare global {
  interface Window {
    SigmaTypeAgent?: SigmaTypeAgent;
  }
}

function byId<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) {
    throw new Error("missing element " + id);
  }
  return element as T;
}

const canvas = byId<HTMLCanvasElement>("editor-canvas");
const contextElement = canvas.getContext("2d");
if (!contextElement) {
  throw new Error("2d canvas context not available");
}
const context: CanvasRenderingContext2D = contextElement;

const fileInput = byId<HTMLInputElement>("font-file");
const searchInput = byId<HTMLInputElement>("glyph-search");
const codepointInput = byId<HTMLInputElement>("new-codepoint");
const glyphNameInput = byId<HTMLInputElement>("new-glyph-name");
const cloneInput = byId<HTMLInputElement>("clone-selected");
const projectNameInput = byId<HTMLInputElement>("project-name");

let summary: FontSummary | null = null;
let glyphs: Array<GlyphSummary> = new Array<GlyphSummary>();
let selectedId = 1;
let detail: GlyphDetail | null = null;

type Tool = "edit" | "pen" | "knife" | "scissors" | "measure" | "text" | "ellipse" | "hand";

interface PointRef {
  contourIndex: number;
  pointIndex: number;
}

interface FontPoint {
  x: number;
  y: number;
}

interface MoveCommand {
  glyphId: number;
  contourIndex: number;
  pointIndex: number;
  from: FontPoint;
  to: FontPoint;
}

interface ViewTransform {
  scale: number;
  originX: number;
  baselineY: number;
  width: number;
  height: number;
  contentWidth: number;
  contentLeft: number;
}

let activeTool: Tool = "edit";
let previousTool: Tool = "edit";
let selectedPoint: PointRef | null = null;
let selectedPoints: Array<PointRef> = new Array<PointRef>();
let marqueeDrag: { start: FontPoint; current: FontPoint; additive: boolean } | null = null;
interface SelectionBounds { xMin: number; yMin: number; xMax: number; yMax: number }
let transformDrag: {
  handle: string;
  start: FontPoint;
  current: FontPoint;
  bounds: SelectionBounds;
} | null = null;
let showComb = false;
let diagnosticsCache: GlyphDiagnostics | null = null;
let selectedDeltaLayerId: number | null = null;
let hoverPoint: PointRef | null = null;
let dragPoint: (PointRef & { from: FontPoint; moved: boolean }) | null = null;
let panDrag: { startX: number; startY: number; panX: number; panY: number } | null = null;
let measureStart: FontPoint | null = null;
let measureEnd: FontPoint | null = null;
let panX = 0;
let panY = 0;
let zoom = 1;
let transform: ViewTransform | null = null;
const undoStack: Array<MoveCommand> = new Array<MoveCommand>();
const redoStack: Array<MoveCommand> = new Array<MoveCommand>();

interface Backdrop {
  image: HTMLImageElement;
  name: string;
  opacity: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  visible: boolean;
  invert: boolean;
  locked: boolean;
}

const backdrops = new Map<number, Backdrop>();
let backdrop: Backdrop | null = null;
let backdropDrag: { start: FontPoint; offsetX: number; offsetY: number } | null = null;
let backdropFileInput: HTMLInputElement | null = null;
let glyphFillOpacity = 1;
let outlineOnly = false;
let penPoints: Array<FontPoint> = new Array<FontPoint>();
let penHover: FontPoint | null = null;
let ellipseDrag: { start: FontPoint; current: FontPoint } | null = null;
type KnifeMode = "add" | "break" | "slice";
let knifeMode: KnifeMode = "add";
let knifeDrag: { start: FontPoint; current: FontPoint } | null = null;
let textProof = "HOH";
let textOrigin: FontPoint = { x: 0, y: 0 };
const proofCache = new Map<string, GlyphDetail | null>();

function setText(id: string, value: string): void {
  byId<HTMLElement>(id).textContent = value;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function plural(count: number, singular: string, pluralForm: string): string {
  return count === 1 ? singular : pluralForm;
}

function deltaEnabledCount(): number {
  return detail ? detail.delta_stack.layers.filter((layer) => layer.enabled).length : 0;
}

function deltaPreviewActive(): boolean {
  return detail !== null && detail.delta_stack.preview_enabled && deltaEnabledCount() > 0;
}

function guardSourceEdit(action: string): boolean {
  if (!deltaPreviewActive()) {
    return false;
  }
  setHint(
    action + " edits source points. Turn Delta preview off to edit the source, "
      + "or Apply or Revert Delta first.",
  );
  return true;
}

function formatStem(value: number | null): string {
  return value === null ? "n/a" : value.toFixed(1);
}

function deltaKindLabel(kind: string): string {
  if (kind === "Scale" || kind === "scale") return "Scale";
  if (kind === "Rotate" || kind === "rotate") return "Rotate";
  if (kind === "Skew" || kind === "skew") return "Skew";
  if (kind === "Condense" || kind === "condense") return "Condense";
  if (kind === "Expand" || kind === "expand") return "Expand";
  if (kind === "OpticalOblique" || kind === "optical_oblique") return "Optical oblique";
  return kind;
}

function deltaKindValue(kind: string): string {
  if (kind === "Scale") return "scale";
  if (kind === "Rotate") return "rotate";
  if (kind === "Skew") return "skew";
  if (kind === "Condense") return "condense";
  if (kind === "Expand") return "expand";
  if (kind === "OpticalOblique") return "optical_oblique";
  return kind;
}

function deltaActionLabel(action: unknown): string {
  if (typeof action === "string") {
    return action;
  }
  if (typeof action === "object" && action !== null) {
    const keys = Object.keys(action);
    return keys.at(0) ?? "Delta";
  }
  return "Delta";
}

function refreshValidation(): void {
  const count = validation_issue_count();
  setText(
    "validation-count",
    String(count) + " " + plural(count, "issue", "issues"),
  );
}

function updateSelectedInfo(): void {
  if (!detail) {
    setText("selected-glyph-info", "No glyph selected");
    return;
  }
  let text = detail.name
    + (detail.codepoint_label ? " · " + detail.codepoint_label : "")
    + " · glyph " + String(detail.id)
    + " · advance " + String(detail.advance)
    + " · " + String(detail.contour_count) + " "
    + plural(detail.contour_count, "contour", "contours")
    + " · " + String(detail.point_count) + " "
    + plural(detail.point_count, "point", "points");
  if (selectedPoint) {
    const point = detail.contours.at(selectedPoint.contourIndex)
      ?.points.at(selectedPoint.pointIndex);
    if (point) {
      text += " · point " + String(selectedPoint.contourIndex)
        + ":" + String(selectedPoint.pointIndex)
        + " " + point.kind
        + " (" + String(Math.round(point.x)) + ", " + String(Math.round(point.y)) + ")";
    }
  }
  if (selectionRefs().length > 1) {
    text += " · " + String(selectionRefs().length) + " points selected";
  }
  if (detail.delta_stack.layers.length > 0) {
    text += " · Delta " + String(deltaEnabledCount())
      + "/" + String(detail.delta_stack.layers.length)
      + (detail.delta_stack.preview_enabled ? " preview" : " source");
  }
  setText("selected-glyph-info", text);
  updateVectorPanel();
  updateDeltaPanel();
}

function refreshSummary(summaryJson?: string): FontSummary {
  summary = JSON.parse(summaryJson ?? current_font_summary()) as FontSummary;
  setText("font-family", summary.family);
  setText("font-style", summary.style);
  setText("units-per-em", String(summary.units_per_em));
  setText("glyph-count", String(summary.glyph_count));
  refreshValidation();
  setText("mapped-count", String(summary.mapped_codepoints));
  setText("font-source", summary.source_format);
  const warnings = byId<HTMLUListElement>("import-warnings");
  warnings.replaceChildren();
  for (const warning of summary.warnings) {
    const item = document.createElement("li");
    item.textContent = warning;
    warnings.append(item);
  }
  const project = encode_current_font();
  const magic = new TextDecoder().decode(project.slice(0, 4));
  setText(
    "wasm-note",
    "sigma-wasm " + version()
      + " · schema " + String(project_schema_version())
      + " · " + summary.outline_kind + " outlines"
      + " · project " + magic + " " + String(project.length) + " bytes",
  );
  updateDeltaPanel();
  return summary;
}

function refreshGlyphs(query: string): Array<GlyphSummary> {
  glyphs = JSON.parse(search_glyphs(query, 200)) as Array<GlyphSummary>;
  const list = byId<HTMLDivElement>("glyph-list");
  list.replaceChildren();
  for (const glyph of glyphs) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = glyph.id === selectedId ? "glyph-button active" : "glyph-button";
    const name = document.createElement("span");
    name.textContent = glyph.name;
    const meta = document.createElement("small");
    meta.textContent = (glyph.codepoint_label || "Glyph " + String(glyph.id))
      + " · adv " + String(glyph.advance);
    button.append(name, meta);
    button.addEventListener("click", () => {
      selectGlyph(glyph.id);
    });
    list.append(button);
  }
  setText(
    "glyph-list-note",
    glyphs.length >= 200
      ? "Showing first 200 matches. Refine search."
      : "Showing " + String(glyphs.length) + " " + plural(glyphs.length, "glyph", "glyphs") + ".",
  );
  return glyphs;
}

function selectGlyph(id: number): GlyphDetail {
  selectedId = id;
  detail = JSON.parse(glyph_detail(id)) as GlyphDetail;
  const buttons = document.querySelectorAll<HTMLButtonElement>(".glyph-button");
  buttons.forEach((button, index) => {
    const glyph = glyphs.at(index);
    button.classList.toggle("active", glyph !== undefined && glyph.id === selectedId);
  });
  clearSelection();
  hoverPoint = null;
  measureStart = null;
  measureEnd = null;
  backdrop = backdrops.get(id) ?? null;
  backdropDrag = null;
  penPoints = new Array<FontPoint>();
  penHover = null;
  ellipseDrag = null;
  marqueeDrag = null;
  transformDrag = null;
  diagnosticsCache = null;
  syncBackdropControls();
  updateSelectedInfo();
  if (showComb) {
    refreshDiagnostics();
  }
  draw();
  return detail;
}

function drawGuide(
  label: string,
  value: number,
  baselineY: number,
  scale: number,
  width: number,
): void {
  const y = baselineY - value * scale;
  context.strokeStyle = value === 0 ? "#38bdf8" : "#223041";
  context.lineWidth = value === 0 ? 1.5 : 1;
  context.beginPath();
  context.moveTo(0, y);
  context.lineTo(width, y);
  context.stroke();
  context.fillStyle = "#8b96a5";
  context.fillText(label, 16, y - 6);
}

function midpoint(a: GlyphPoint, b: GlyphPoint): GlyphPoint {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, kind: "Corner" };
}


function traceContourPath(
  contour: Contour,
  offset: FontPoint,
  mapX: (value: number) => number,
  mapY: (value: number) => number,
): void {
  const points = contour.points;
  if (points.length === 0) {
    return;
  }
  const startIndex = points.findIndex((point) => point.kind !== "OffCurve");
  let start: GlyphPoint;
  let ordered: Array<GlyphPoint>;
  if (startIndex >= 0) {
    start = points.at(startIndex) as GlyphPoint;
    ordered = points.slice(startIndex + 1).concat(points.slice(0, startIndex));
  } else {
    start = midpoint(points.at(points.length - 1) as GlyphPoint, points.at(0) as GlyphPoint);
    ordered = points.slice();
  }
  const sequence = ordered.concat(Array.of(start));
  context.moveTo(mapX(start.x + offset.x), mapY(start.y + offset.y));
  let index = 0;
  while (index < ordered.length) {
    const point = sequence.at(index) as GlyphPoint;
    const next = sequence.at(index + 1) as GlyphPoint;
    const after = sequence.at(index + 2);
    if (point.kind !== "OffCurve") {
      context.lineTo(mapX(point.x + offset.x), mapY(point.y + offset.y));
      index += 1;
    } else if (next.kind !== "OffCurve") {
      context.quadraticCurveTo(
        mapX(point.x + offset.x),
        mapY(point.y + offset.y),
        mapX(next.x + offset.x),
        mapY(next.y + offset.y),
      );
      index += 2;
    } else if (after !== undefined && after.kind !== "OffCurve") {
      context.bezierCurveTo(
        mapX(point.x + offset.x),
        mapY(point.y + offset.y),
        mapX(next.x + offset.x),
        mapY(next.y + offset.y),
        mapX(after.x + offset.x),
        mapY(after.y + offset.y),
      );
      index += 3;
    } else {
      const implied = midpoint(point, next);
      context.quadraticCurveTo(
        mapX(point.x + offset.x),
        mapY(point.y + offset.y),
        mapX(implied.x + offset.x),
        mapY(implied.y + offset.y),
      );
      index += 1;
    }
  }
  if (contour.closed) {
    context.closePath();
  }
}

function proofDetailForChar(character: string): GlyphDetail | null {
  const cached = proofCache.get(character);
  if (cached !== undefined) {
    return cached;
  }
  const codepoint = character.codePointAt(0) ?? 0;
  const label = "U+" + codepoint.toString(16).toUpperCase().padStart(4, "0");
  const found = JSON.parse(search_glyphs(label, 1)) as Array<GlyphSummary>;
  const glyph = found.at(0);
  const proof = glyph && glyph.unicodes.includes(codepoint)
    ? JSON.parse(glyph_detail(glyph.id)) as GlyphDetail
    : null;
  proofCache.set(character, proof);
  return proof;
}

function draw(): void {
  const rect = canvas.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) {
    return;
  }
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(rect.width * ratio);
  canvas.height = Math.round(rect.height * ratio);
  context.setTransform(ratio, 0, 0, ratio, 0, 0);

  const width = rect.width;
  const height = rect.height;
  const units = summary?.units_per_em ?? 1000;
  const ascender = summary?.ascender ?? 800;
  const descender = summary?.descender ?? -200;
  const advance = detail?.advance ?? Math.round(units * 0.7);
  const bounds = detail?.bounds ?? null;
  const contentLeft = Math.min(0, bounds?.x_min ?? 0);
  const contentRight = Math.max(advance, bounds?.x_max ?? advance);
  const contentWidth = Math.max(1, contentRight - contentLeft);
  const contentHeight = Math.max(1, ascender - descender);
  const fitScale = Math.min((width * 0.62) / contentWidth, (height * 0.72) / contentHeight);
  const scale = fitScale * zoom;
  const originX = (width - contentWidth * scale) / 2 - contentLeft * scale + panX;
  const baselineY = height * 0.72 + panY;
  transform = { scale, originX, baselineY, width, height, contentWidth, contentLeft };
  const mapX = (value: number): number => originX + value * scale;
  const mapY = (value: number): number => baselineY - value * scale;

  context.fillStyle = "#0b0e13";
  context.fillRect(0, 0, width, height);
  if (backdrop && backdrop.visible && backdrop.image.naturalWidth > 0) {
    const imageHeightFont = (ascender - descender) * backdrop.scale;
    const imageWidthFont = imageHeightFont
      * (backdrop.image.naturalWidth / backdrop.image.naturalHeight);
    context.save();
    context.globalAlpha = backdrop.opacity;
    context.filter = backdrop.invert ? "invert(1)" : "none";
    context.drawImage(
      backdrop.image,
      mapX(backdrop.offsetX),
      mapY(backdrop.offsetY + imageHeightFont),
      imageWidthFont * scale,
      imageHeightFont * scale,
    );
    context.restore();
  }
  context.font = "12px Inter, ui-sans-serif, system-ui, sans-serif";
  context.textBaseline = "alphabetic";
  drawGuide("ascender", ascender, baselineY, scale, width);
  drawGuide("cap height", Math.round(units * 0.7), baselineY, scale, width);
  drawGuide("x-height", Math.round(units * 0.5), baselineY, scale, width);
  drawGuide("baseline", 0, baselineY, scale, width);
  drawGuide("descender", descender, baselineY, scale, width);

  context.strokeStyle = "#334155";
  context.setLineDash(Array.of(6, 6));
  for (const value of Array.of(0, advance)) {
    context.beginPath();
    context.moveTo(mapX(value), 0);
    context.lineTo(mapX(value), height);
    context.stroke();
  }
  context.setLineDash(new Array<number>());

  if (!detail) {
    return;
  }

  if (activeTool === "text" && textProof.length > 0) {
    let cursorX = textOrigin.x;
    context.beginPath();
    for (const character of textProof) {
      if (character === " ") {
        cursorX += Math.round(units * 0.25);
        continue;
      }
      const proof = proofDetailForChar(character);
      if (!proof) {
        cursorX += Math.round(units * 0.5);
        continue;
      }
      for (const contour of proof.transformed_contours) {
        traceContourPath(contour, { x: cursorX, y: textOrigin.y }, mapX, mapY);
      }
      cursorX += proof.advance;
    }
    context.fillStyle = "rgba(34, 211, 238, 0.16)";
    context.fill("evenodd");
    context.strokeStyle = "rgba(34, 211, 238, 0.75)";
    context.lineWidth = 1.25;
    context.stroke();
    context.strokeStyle = "#22d3ee";
    context.beginPath();
    context.moveTo(mapX(textOrigin.x), mapY(textOrigin.y - 40));
    context.lineTo(mapX(textOrigin.x), mapY(textOrigin.y + 40));
    context.stroke();
    context.fillStyle = "#a5f3fc";
    context.fillText(textProof, mapX(textOrigin.x), mapY(textOrigin.y + ascender + 60));
  }

  if (deltaEnabledCount() > 0) {
    const ghost = detail.delta_stack.preview_enabled
      ? detail.source_contours
      : detail.transformed_contours;
    context.beginPath();
    for (const contour of ghost) {
      traceContourPath(contour, { x: 0, y: 0 }, mapX, mapY);
    }
    context.strokeStyle = detail.delta_stack.preview_enabled
      ? "rgba(232, 121, 249, 0.65)"
      : "rgba(34, 211, 238, 0.65)";
    context.lineWidth = 1.25;
    context.setLineDash(Array.of(5, 4));
    context.stroke();
    context.setLineDash(new Array<number>());
    context.fillStyle = detail.delta_stack.preview_enabled ? "#f0abfc" : "#67e8f9";
    context.fillText(
      detail.delta_stack.preview_enabled ? "source" : "Delta preview off: transformed ghost",
      mapX(0),
      mapY(ascender + 42),
    );
  }

  context.beginPath();
  for (const contour of detail.contours) {
    if (contour.closed) {
      traceContourPath(contour, { x: 0, y: 0 }, mapX, mapY);
    }
  }
  context.save();
  context.globalAlpha = outlineOnly ? 0 : glyphFillOpacity;
  context.fillStyle = "#f2f5f9";
  context.fill("evenodd");
  context.restore();
  context.strokeStyle = "#7dd3fc";
  context.lineWidth = outlineOnly || glyphFillOpacity < 0.5 ? 2 : 1.25;
  context.stroke();

  context.beginPath();
  for (const contour of detail.contours) {
    if (!contour.closed) {
      traceContourPath(contour, { x: 0, y: 0 }, mapX, mapY);
    }
  }
  context.strokeStyle = "#fb923c";
  context.lineWidth = 2;
  context.stroke();

  if (penPoints.length > 0) {
    context.strokeStyle = "#22d3ee";
    context.fillStyle = "#22d3ee";
    context.lineWidth = 1.5;
    context.beginPath();
    const first = penPoints.at(0) as FontPoint;
    context.moveTo(mapX(first.x), mapY(first.y));
    for (const point of penPoints.slice(1)) {
      context.lineTo(mapX(point.x), mapY(point.y));
    }
    if (penHover) {
      context.lineTo(mapX(penHover.x), mapY(penHover.y));
    }
    context.stroke();
    for (const point of penPoints) {
      context.beginPath();
      context.arc(mapX(point.x), mapY(point.y), 5, 0, Math.PI * 2);
      context.fill();
    }
  }

  if (ellipseDrag) {
    const xMin = Math.min(ellipseDrag.start.x, ellipseDrag.current.x);
    const xMax = Math.max(ellipseDrag.start.x, ellipseDrag.current.x);
    const yMin = Math.min(ellipseDrag.start.y, ellipseDrag.current.y);
    const yMax = Math.max(ellipseDrag.start.y, ellipseDrag.current.y);
    context.strokeStyle = "#22d3ee";
    context.setLineDash(Array.of(6, 4));
    context.beginPath();
    context.ellipse(
      mapX((xMin + xMax) / 2),
      mapY((yMin + yMax) / 2),
      Math.abs(xMax - xMin) * scale / 2,
      Math.abs(yMax - yMin) * scale / 2,
      0,
      0,
      Math.PI * 2,
    );
    context.stroke();
    context.strokeRect(mapX(xMin), mapY(yMax), (xMax - xMin) * scale, (yMax - yMin) * scale);
    context.setLineDash(new Array<number>());
  }

  if (knifeDrag) {
    const hits = knifeIntersections(knifeDrag.start, knifeDrag.current);
    const contours = new Set(hits.map((hit) => hit.contourIndex));
    context.strokeStyle = contours.size > 1 ? "#f87171" : "#22d3ee";
    context.fillStyle = "#facc15";
    context.lineWidth = 1.5;
    context.setLineDash(Array.of(7, 4));
    context.beginPath();
    context.moveTo(mapX(knifeDrag.start.x), mapY(knifeDrag.start.y));
    context.lineTo(mapX(knifeDrag.current.x), mapY(knifeDrag.current.y));
    context.stroke();
    context.setLineDash(new Array<number>());
    for (const hit of hits) {
      context.beginPath();
      context.arc(mapX(hit.point.x), mapY(hit.point.y), 5, 0, Math.PI * 2);
      context.fill();
    }
    context.fillStyle = contours.size > 1 ? "#fecaca" : "#a5f3fc";
    context.fillText(
      knifeModeLabel(knifeMode) + ": " + String(hits.length) + " crossings, "
        + String(contours.size) + " contours",
      mapX(knifeDrag.current.x) + 10,
      mapY(knifeDrag.current.y) - 10,
    );
  }

  context.strokeStyle = "rgba(251, 191, 36, 0.28)";
  context.lineWidth = 1;
  for (const contour of detail.contours) {
    const first = contour.points.at(0);
    if (!first || contour.points.length < 2) {
      continue;
    }
    context.beginPath();
    context.moveTo(mapX(first.x), mapY(first.y));
    for (let index = 1; index < contour.points.length; index += 1) {
      const point = contour.points.at(index);
      if (point) {
        context.lineTo(mapX(point.x), mapY(point.y));
      }
    }
    if (contour.closed) {
      context.closePath();
    }
    context.stroke();
  }

  for (let contourIndex = 0; contourIndex < detail.contours.length; contourIndex += 1) {
    const contour = detail.contours.at(contourIndex);
    if (!contour) {
      continue;
    }
    for (let pointIndex = 0; pointIndex < contour.points.length; pointIndex += 1) {
      const point = contour.points.at(pointIndex);
      if (!point) {
        continue;
      }
      const selected = isSelected(contourIndex, pointIndex);
      const hovered = hoverPoint !== null
        && hoverPoint.contourIndex === contourIndex
        && hoverPoint.pointIndex === pointIndex;
      if (selected || hovered) {
        context.beginPath();
        context.arc(mapX(point.x), mapY(point.y), selected ? 8 : 6, 0, Math.PI * 2);
        context.strokeStyle = selected ? "#ffffff" : "#7dd3fc";
        context.lineWidth = 1.5;
        context.stroke();
      }
      context.beginPath();
      context.arc(mapX(point.x), mapY(point.y), selected ? 4 : 3, 0, Math.PI * 2);
      if (point.kind === "OffCurve") {
        context.strokeStyle = "#fbbf24";
        context.lineWidth = 1.5;
        context.stroke();
      } else {
        context.fillStyle = "#38bdf8";
        context.fill();
      }
    }
  }

  if (showComb && diagnosticsCache) {
    context.strokeStyle = "rgba(232, 121, 249, 0.55)";
    context.lineWidth = 1;
    context.beginPath();
    for (const sample of diagnosticsCache.comb) {
      const length = Math.min(160, Math.abs(sample.curvature) * 20000);
      context.moveTo(mapX(sample.x), mapY(sample.y));
      context.lineTo(
        mapX(sample.x + sample.normal_x * length),
        mapY(sample.y + sample.normal_y * length),
      );
    }
    context.stroke();
    context.strokeStyle = "#f87171";
    context.lineWidth = 1.5;
    for (const brk of diagnosticsCache.tangent_breaks) {
      const point = detail.contours.at(brk.contour_index)?.points.at(brk.point_index);
      if (!point) {
        continue;
      }
      const px = mapX(point.x);
      const py = mapY(point.y);
      context.beginPath();
      context.moveTo(px - 6, py - 6);
      context.lineTo(px + 6, py + 6);
      context.moveTo(px + 6, py - 6);
      context.lineTo(px - 6, py + 6);
      context.stroke();
    }
  }

  const selBounds = activeTool === "edit" ? selectionBoundsTs() : null;
  if (selBounds && selectionRefs().length > 0) {
    context.strokeStyle = "rgba(34, 211, 238, 0.8)";
    context.lineWidth = 1;
    context.strokeRect(
      mapX(selBounds.xMin),
      mapY(selBounds.yMax),
      (selBounds.xMax - selBounds.xMin) * scale,
      (selBounds.yMax - selBounds.yMin) * scale,
    );
    context.fillStyle = "#ffffff";
    context.strokeStyle = "#0891b2";
    for (const handle of handlePositions(selBounds)) {
      context.fillRect(mapX(handle.x) - 3.5, mapY(handle.y) - 3.5, 7, 7);
      context.strokeRect(mapX(handle.x) - 3.5, mapY(handle.y) - 3.5, 7, 7);
    }
  }

  if (marqueeDrag) {
    const xMin = Math.min(marqueeDrag.start.x, marqueeDrag.current.x);
    const xMax = Math.max(marqueeDrag.start.x, marqueeDrag.current.x);
    const yMin = Math.min(marqueeDrag.start.y, marqueeDrag.current.y);
    const yMax = Math.max(marqueeDrag.start.y, marqueeDrag.current.y);
    context.strokeStyle = "#22d3ee";
    context.fillStyle = "rgba(34, 211, 238, 0.12)";
    context.setLineDash(Array.of(5, 4));
    context.fillRect(mapX(xMin), mapY(yMax), (xMax - xMin) * scale, (yMax - yMin) * scale);
    context.strokeRect(mapX(xMin), mapY(yMax), (xMax - xMin) * scale, (yMax - yMin) * scale);
    context.setLineDash(new Array<number>());
  }

  if (transformDrag) {
    const b = transformDrag.bounds;
    const ghost: SelectionBounds = { xMin: b.xMin, yMin: b.yMin, xMax: b.xMax, yMax: b.yMax };
    const dx = transformDrag.current.x - transformDrag.start.x;
    const dy = transformDrag.current.y - transformDrag.start.y;
    if (transformDrag.handle === "move") {
      ghost.xMin += dx;
      ghost.xMax += dx;
      ghost.yMin += dy;
      ghost.yMax += dy;
    } else {
      if (transformDrag.handle.includes("w")) ghost.xMin = transformDrag.current.x;
      if (transformDrag.handle.includes("e")) ghost.xMax = transformDrag.current.x;
      if (transformDrag.handle.includes("n")) ghost.yMax = transformDrag.current.y;
      if (transformDrag.handle.includes("s")) ghost.yMin = transformDrag.current.y;
    }
    context.strokeStyle = "#e879f9";
    context.setLineDash(Array.of(6, 4));
    context.strokeRect(
      mapX(Math.min(ghost.xMin, ghost.xMax)),
      mapY(Math.max(ghost.yMin, ghost.yMax)),
      Math.abs(ghost.xMax - ghost.xMin) * scale,
      Math.abs(ghost.yMax - ghost.yMin) * scale,
    );
    context.setLineDash(new Array<number>());
    context.fillStyle = "#f0abfc";
    context.fillText(
      transformDrag.handle + " dx " + String(Math.round(dx)) + " dy " + String(Math.round(dy)),
      mapX(transformDrag.current.x) + 10,
      mapY(transformDrag.current.y) - 10,
    );
  }

  if (measureStart && measureEnd) {
    const startX = mapX(measureStart.x);
    const startY = mapY(measureStart.y);
    const endX = mapX(measureEnd.x);
    const endY = mapY(measureEnd.y);
    const dx = measureEnd.x - measureStart.x;
    const dy = measureEnd.y - measureStart.y;
    const distance = Math.round(Math.hypot(dx, dy));
    context.strokeStyle = "#22d3ee";
    context.fillStyle = "#22d3ee";
    context.lineWidth = 1.5;
    context.beginPath();
    context.moveTo(startX, startY);
    context.lineTo(endX, endY);
    context.stroke();
    for (const endpoint of Array.of(Array.of(startX, startY), Array.of(endX, endY))) {
      context.beginPath();
      context.arc(endpoint.at(0) ?? 0, endpoint.at(1) ?? 0, 3, 0, Math.PI * 2);
      context.fill();
    }
    const label = "dx " + String(dx) + " dy " + String(dy) + " dist " + String(distance);
    context.font = "12px Inter, ui-sans-serif, system-ui, sans-serif";
    const labelWidth = context.measureText(label).width + 16;
    const labelX = Math.min(width - labelWidth - 8, Math.max(8, endX + 10));
    const labelY = Math.max(24, endY - 10);
    context.fillStyle = "rgba(8, 47, 73, 0.92)";
    context.fillRect(labelX, labelY - 16, labelWidth, 22);
    context.fillStyle = "#e0f2fe";
    context.fillText(label, labelX + 8, labelY);
  }
}

async function openFile(file: File): Promise<void> {
  setText("import-status", "Opening " + file.name + "...");
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    setText("import-status", "Opening " + file.name + " in font worker...");
    const imported = await importFontInWorker(bytes, 0);
    const opened = refreshSummary(load_project(imported.projectBytes));
    clearHistory();
    setText(
      "import-status",
      "Opened " + file.name + ": " + opened.family + " " + opened.style
        + ", " + String(opened.glyph_count) + " glyphs.",
    );
    const letterA = JSON.parse(search_glyphs("U+0041", 1)) as Array<GlyphSummary>;
    const firstA = letterA.at(0);
    if (firstA !== undefined) {
      searchInput.value = "U+0041";
      refreshGlyphs(searchInput.value);
      selectGlyph(firstA.id);
    } else {
      searchInput.value = "";
      const shown = refreshGlyphs("");
      const firstOutline = shown.find((glyph) => glyph.contour_count > 0);
      selectGlyph((firstOutline ?? shown.at(0))?.id ?? 0);
    }
  } catch (error) {
    setText("import-status", "Could not open " + file.name + ": " + errorMessage(error));
  }
}

function parseCodepoint(value: string): number {
  const trimmed = value.trim();
  if (!trimmed) {
    throw new Error("codepoint is required");
  }
  const lowered = trimmed.toLowerCase();
  if (lowered.startsWith("u+")) {
    return Number.parseInt(trimmed.substring(2), 16);
  }
  if (lowered.startsWith("0x")) {
    return Number.parseInt(trimmed.substring(2), 16);
  }
  const characters = Array.from(trimmed);
  if (characters.length === 1) {
    return characters.at(0)?.codePointAt(0) ?? 0;
  }
  const hexDigits = "0123456789abcdefABCDEF";
  if (trimmed.length >= 4 && Array.from(trimmed).every((character) => hexDigits.includes(character))) {
    return Number.parseInt(trimmed, 16);
  }
  throw new Error("enter U+03C3, a hex codepoint, or one character");
}

function addGlyphFromForm(): void {
  try {
    const codepoint = parseCodepoint(codepointInput.value);
    const fallbackName = "uni" + codepoint.toString(16).toUpperCase().padStart(4, "0");
    const name = glyphNameInput.value.trim() || fallbackName;
    const added = JSON.parse(
      add_glyph(name, codepoint, cloneInput.checked ? selectedId : undefined),
    ) as GlyphDetail;
    refreshSummary();
    searchInput.value = added.codepoint_label;
    refreshGlyphs(searchInput.value);
    selectGlyph(added.id);
    setText(
      "extend-status",
      "Added " + added.name + " " + added.codepoint_label
        + (cloneInput.checked ? " cloned from selected glyph." : " as a blank glyph."),
    );
  } catch (error) {
    setText("extend-status", errorMessage(error));
  }
}

const PROJECT_DB_NAME = "sigmatype-projects";
const PROJECT_STORE_NAME = "projects";
const SELECTED_PROJECT_KEY = "sigmatype:selectedProjectId";

function projectRequest<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("IndexedDB request failed"));
  });
}

function projectTransactionDone(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("IndexedDB transaction failed"));
    transaction.onabort = () => reject(transaction.error ?? new Error("IndexedDB transaction aborted"));
  });
}

function openProjectDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(PROJECT_DB_NAME, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(PROJECT_STORE_NAME)) {
        db.createObjectStore(PROJECT_STORE_NAME, { keyPath: "id" });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("could not open IndexedDB"));
  });
}

async function listProjectRecords(): Promise<Array<ProjectRecord>> {
  const db = await openProjectDb();
  try {
    const transaction = db.transaction(PROJECT_STORE_NAME, "readonly");
    const records = await projectRequest(
      transaction.objectStore(PROJECT_STORE_NAME).getAll() as IDBRequest<Array<ProjectRecord>>,
    );
    return records.sort((a, b) => b.updatedAt - a.updatedAt);
  } finally {
    db.close();
  }
}

async function getProjectRecord(id: string): Promise<ProjectRecord | null> {
  const db = await openProjectDb();
  try {
    const transaction = db.transaction(PROJECT_STORE_NAME, "readonly");
    const record = await projectRequest(
      transaction.objectStore(PROJECT_STORE_NAME).get(id) as IDBRequest<ProjectRecord | undefined>,
    );
    return record ?? null;
  } finally {
    db.close();
  }
}

async function putProjectRecord(record: ProjectRecord): Promise<void> {
  const db = await openProjectDb();
  try {
    const transaction = db.transaction(PROJECT_STORE_NAME, "readwrite");
    transaction.objectStore(PROJECT_STORE_NAME).put(record);
    await projectTransactionDone(transaction);
  } finally {
    db.close();
  }
}

async function deleteProjectRecord(id: string): Promise<void> {
  const db = await openProjectDb();
  try {
    const transaction = db.transaction(PROJECT_STORE_NAME, "readwrite");
    transaction.objectStore(PROJECT_STORE_NAME).delete(id);
    await projectTransactionDone(transaction);
  } finally {
    db.close();
  }
}

function projectIdFromName(name: string): string {
  const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return slug || "project";
}

async function refreshProjectList(): Promise<Array<ProjectRecord>> {
  const records = await listProjectRecords();
  const list = byId<HTMLDivElement>("project-list");
  const selectedProjectId = localStorage.getItem(SELECTED_PROJECT_KEY);
  list.replaceChildren();
  if (records.length === 0) {
    const empty = document.createElement("p");
    empty.className = "note";
    empty.textContent = "No saved projects yet.";
    list.append(empty);
    void refreshPublishExplorer().catch(() => {});
    return records;
  }
  for (const record of records) {
    const row = document.createElement("div");
    row.className = record.id === selectedProjectId ? "project-row active" : "project-row";
    const loadButton = document.createElement("button");
    loadButton.type = "button";
    loadButton.className = "project-load";
    const title = document.createElement("span");
    title.textContent = record.name;
    const meta = document.createElement("small");
    meta.textContent = record.family + " " + record.style + " · schema "
      + String(record.schemaVersion) + " · " + new Date(record.updatedAt).toLocaleString();
    loadButton.append(title, meta);
    loadButton.addEventListener("click", () => {
      void loadProjectById(record.id).catch((error: unknown) => {
        setText("project-status", errorMessage(error));
      });
    });
    const deleteButton = document.createElement("button");
    deleteButton.type = "button";
    deleteButton.className = "project-delete";
    deleteButton.textContent = "Delete";
    deleteButton.addEventListener("click", () => {
      void deleteProjectById(record.id).catch((error: unknown) => {
        setText("project-status", errorMessage(error));
      });
    });
    row.append(loadButton, deleteButton);
    list.append(row);
  }
  void refreshPublishExplorer().catch(() => {});
  return records;
}

async function saveProject(nameOverride?: string): Promise<ProjectRecord> {
  const current = summary ?? refreshSummary();
  const name = (nameOverride ?? projectNameInput.value).trim()
    || current.family + " working copy";
  const record: ProjectRecord = {
    id: projectIdFromName(name),
    name,
    family: current.family,
    style: current.style,
    schemaVersion: project_schema_version(),
    selectedGlyphId: selectedId,
    updatedAt: Date.now(),
    bytes: encode_current_font(),
  };
  await putProjectRecord(record);
  localStorage.setItem(SELECTED_PROJECT_KEY, record.id);
  projectNameInput.value = record.name;
  await refreshProjectList();
  setText(
    "project-status",
    "Saved " + record.name + " (" + String(record.bytes.length) + " bytes, schema "
      + String(record.schemaVersion) + "). Reload restores this project.",
  );
  return record;
}

async function loadProjectRecord(record: ProjectRecord): Promise<FontSummary> {
  const supported = project_schema_version();
  if (record.schemaVersion !== supported) {
    throw new Error(
      "Project " + record.name + " uses schema " + String(record.schemaVersion)
        + ", but SigmaType supports schema " + String(supported)
        + ". Project was not loaded or deleted.",
    );
  }
  const loaded = refreshSummary(load_project(record.bytes));
  clearHistory();
  searchInput.value = "";
  refreshGlyphs("");
  const glyphId = Math.min(Math.max(record.selectedGlyphId, 0), Math.max(loaded.glyph_count - 1, 0));
  selectGlyph(glyphId);
  localStorage.setItem(SELECTED_PROJECT_KEY, record.id);
  projectNameInput.value = record.name;
  await refreshProjectList();
  setText("import-status", "Loaded local project " + record.name + ".");
  setText("project-status", "Loaded " + record.name + " from IndexedDB.");
  return loaded;
}

async function loadProjectById(id: string): Promise<FontSummary> {
  const record = await getProjectRecord(id);
  if (!record) {
    throw new Error("Saved project " + id + " was not found.");
  }
  return loadProjectRecord(record);
}

async function deleteProjectById(id: string): Promise<void> {
  await deleteProjectRecord(id);
  if (localStorage.getItem(SELECTED_PROJECT_KEY) === id) {
    localStorage.removeItem(SELECTED_PROJECT_KEY);
  }
  await refreshProjectList();
  setText("project-status", "Deleted saved project " + id + ". Current font was not changed.");
}

async function restoreSelectedProject(): Promise<void> {
  await refreshProjectList();
  const id = localStorage.getItem(SELECTED_PROJECT_KEY);
  if (!id) {
    return;
  }
  try {
    await loadProjectById(id);
  } catch (error) {
    setText("project-status", errorMessage(error));
  }
}

function resetSample(): void {
  refreshSummary(reset_font());
  clearHistory();
  searchInput.value = "";
  refreshGlyphs("");
  selectGlyph(1);
  setText("import-status", "Built-in sample loaded.");
  setText("extend-status", "");
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunkSize = 32768;
  for (let index = 0; index < bytes.length; index += chunkSize) {
    const chunk = bytes.subarray(index, index + chunkSize);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}

function base64ToBytes(data: string): Uint8Array {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function exportFilename(format: string): string {
  const family = summary ? summary.family : "SigmaType";
  const style = summary ? summary.style : "";
  const raw = (family + " " + style).normalize("NFC").trim();
  const base = raw
    .replace(/[^\p{L}\p{M}\p{N}]+/gu, "-")
    .replace(/^-+|-+$/gu, "");
  return (base || "SigmaType") + "." + format.toLowerCase();
}

function exportMimeType(format: string): string {
  if (format === "otf") {
    return "font/otf";
  }
  if (format === "woff2") {
    return "font/woff2";
  }
  return "font/ttf";
}

async function downloadCurrentTtf(): Promise<void> {
  try {
    setText("export-status", "Compiling TTF in font worker...");
    const bytes = await exportFontInWorker(encode_current_font(), "ttf");
    const filename = exportFilename("ttf");
    const blob = new Blob(Array.of(new Uint8Array(bytes).buffer), { type: "font/ttf" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.append(link);
    link.click();
    link.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 0);
    const message = "Downloaded " + filename + " (" + String(bytes.length) + " bytes).";
    setText("export-status", message);
    setHint(message);
  } catch (error) {
    const message = "Export failed: " + errorMessage(error);
    setText("export-status", message);
    setHint(message);
  }
}

function createExportControls(panel: HTMLDivElement): void {
  panel.className = "editor-tab-panel export-controls";
  const button = document.createElement("button");
  button.type = "button";
  button.id = "export-ttf";
  button.className = "action-button export-button";
  button.textContent = "Download TTF";
  button.title = "Compile and download the current font as a validated TrueType font";
  button.addEventListener("click", () => {
    void downloadCurrentTtf();
  });
  const status = document.createElement("p");
  status.id = "export-status";
  status.className = "note export-status";
  status.textContent = "Validated TrueType export in a Web Worker. Publish bundles live in the Publish tab. OTF and WOFF2 are not implemented yet.";
  panel.append(button, status);
}

let publishObjectUrls = new Array<string>();

interface PublishBundle {
  entry: PublishedFontEntry;
  css: string;
  metadata: Record<string, unknown>;
  filename: string;
  byte_length: number;
  data: string;
}

async function fetchPublishedCatalog(): Promise<Array<PublishedFontEntry>> {
  const response = await fetch(new URL("fonts/catalog.json", document.baseURI));
  if (!response.ok) {
    throw new Error("published catalog failed: HTTP " + String(response.status));
  }
  const data = await response.json() as { fonts?: unknown };
  if (!Array.isArray(data.fonts)) {
    throw new Error("published catalog has no fonts array");
  }
  return data.fonts as Array<PublishedFontEntry>;
}

function publishMetaText(entry: PublishedFontEntry): string {
  return entry.designer + " · " + entry.license + " · "
    + String(entry.glyph_count) + " glyphs · "
    + String(entry.mapped_codepoints) + " mapped · v" + entry.version
    + " · " + entry.formats.join(", ").toUpperCase();
}

function publishRow(entry: PublishedFontEntry, badge: string, withLinks: boolean): HTMLDivElement {
  const row = document.createElement("div");
  row.className = "publish-row";
  const title = document.createElement("strong");
  title.textContent = badge + ": " + entry.family + " " + entry.style;
  const meta = document.createElement("small");
  meta.textContent = publishMetaText(entry);
  row.append(title, meta);
  if (withLinks) {
    const links = document.createElement("span");
    links.className = "publish-links";
    for (const item of Array.of(
      { label: "TTF", href: entry.cdn.ttf },
      { label: "CSS", href: entry.cdn.css },
      { label: "Metadata", href: entry.cdn.metadata },
    )) {
      const link = document.createElement("a");
      link.href = item.href;
      link.textContent = item.label;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      links.append(link);
    }
    row.append(links);
  }
  return row;
}

async function refreshPublishExplorer(): Promise<Array<PublishedFontEntry>> {
  const list = document.getElementById("publish-explorer");
  const catalog = await fetchPublishedCatalog();
  if (!list) {
    return catalog;
  }
  list.replaceChildren();
  for (const entry of catalog) {
    list.append(publishRow(entry, "Published", true));
  }
  if (summary) {
    list.append(publishRow(buildPublishedEntry(summary), "Current font", false));
  }
  const records = await listProjectRecords();
  if (records.length === 0) {
    const empty = document.createElement("p");
    empty.className = "note";
    empty.textContent = "Local projects: none saved yet.";
    list.append(empty);
  }
  for (const record of records) {
    const row = document.createElement("div");
    row.className = "publish-row";
    const title = document.createElement("strong");
    title.textContent = "Local project: " + record.name;
    const meta = document.createElement("small");
    meta.textContent = record.family + " " + record.style + " · schema "
      + String(record.schemaVersion) + " · " + new Date(record.updatedAt).toLocaleString();
    row.append(title, meta);
    list.append(row);
  }
  return catalog;
}

async function preparePublishBundle(cdnBaseOverride?: string): Promise<PublishBundle> {
  const input = document.getElementById("publish-cdn-base") as HTMLInputElement | null;
  const cdnBase = (cdnBaseOverride ?? input?.value ?? DEFAULT_CDN_BASE).trim() || DEFAULT_CDN_BASE;
  const current = summary ?? refreshSummary();
  const entry = buildPublishedEntry(current, cdnBase);
  const bytes = await exportFontInWorker(encode_current_font(), "ttf");
  const css = buildFontCss(entry);
  const metadata = buildPublishMetadata(entry);
  const filename = entry.slug + ".ttf";
  const downloads = document.getElementById("publish-downloads");
  if (downloads) {
    for (const url of publishObjectUrls) {
      URL.revokeObjectURL(url);
    }
    publishObjectUrls = new Array<string>();
    downloads.replaceChildren();
    const artifacts = Array.of(
      { label: "Download " + filename, name: filename, blob: new Blob(Array.of(new Uint8Array(bytes).buffer), { type: "font/ttf" }) },
      { label: "Download font.css", name: "font.css", blob: new Blob(Array.of(css), { type: "text/css" }) },
      { label: "Download metadata.json", name: "metadata.json", blob: new Blob(Array.of(JSON.stringify(metadata, null, 2) + "\n"), { type: "application/json" }) },
    );
    for (const artifact of artifacts) {
      const url = URL.createObjectURL(artifact.blob);
      publishObjectUrls.push(url);
      const link = document.createElement("a");
      link.href = url;
      link.download = artifact.name;
      link.textContent = artifact.label;
      downloads.append(link);
    }
  }
  const cssBox = document.getElementById("publish-css") as HTMLTextAreaElement | null;
  if (cssBox) {
    cssBox.value = css;
  }
  const message = "Publish bundle ready: " + filename + " (" + String(bytes.length)
    + " bytes), font.css, metadata.json. License and attribution travel in CSS and metadata.";
  setText("publish-status", message);
  setHint(message);
  return {
    entry,
    css,
    metadata,
    filename,
    byte_length: bytes.length,
    data: bytesToBase64(bytes),
  };
}

function createPublishControls(panel: HTMLDivElement): void {
  panel.className = "editor-tab-panel publish-controls";
  const intro = document.createElement("p");
  intro.className = "note";
  intro.textContent = "Font explorer: published catalog, current font, and local projects. "
    + "Prepare a TTF publish bundle with @font-face CSS and license metadata. "
    + "OpenType and WOFF2 export are not implemented yet.";
  const explorer = document.createElement("div");
  explorer.id = "publish-explorer";
  explorer.className = "publish-explorer";
  const controls = document.createElement("div");
  controls.className = "publish-control-row";
  const refresh = document.createElement("button");
  refresh.type = "button";
  refresh.className = "action-button secondary";
  refresh.textContent = "Refresh explorer";
  refresh.addEventListener("click", () => {
    void refreshPublishExplorer().catch((error: unknown) => {
      setText("publish-status", "Explorer failed: " + errorMessage(error));
    });
  });
  const cdnLabel = document.createElement("label");
  cdnLabel.className = "publish-cdn-label";
  cdnLabel.textContent = "CDN base ";
  const cdnInput = document.createElement("input");
  cdnInput.id = "publish-cdn-base";
  cdnInput.type = "url";
  cdnInput.value = DEFAULT_CDN_BASE;
  cdnInput.spellcheck = false;
  cdnLabel.append(cdnInput);
  const prepare = document.createElement("button");
  prepare.type = "button";
  prepare.id = "publish-prepare";
  prepare.className = "action-button";
  prepare.textContent = "Prepare publish bundle";
  prepare.addEventListener("click", () => {
    void preparePublishBundle().catch((error: unknown) => {
      setText("publish-status", "Publish failed: " + errorMessage(error));
    });
  });
  controls.append(refresh, cdnLabel, prepare);
  const status = document.createElement("p");
  status.id = "publish-status";
  status.className = "note";
  status.textContent = "Published sample loads from fonts/catalog.json on this site and from jsDelivr CDN.";
  const downloads = document.createElement("div");
  downloads.id = "publish-downloads";
  downloads.className = "publish-links";
  const cssBox = document.createElement("textarea");
  cssBox.id = "publish-css";
  cssBox.className = "publish-css";
  cssBox.readOnly = true;
  cssBox.setAttribute("aria-label", "Publish @font-face CSS");
  cssBox.placeholder = "@font-face CSS appears here after preparing a publish bundle.";
  panel.append(intro, explorer, controls, status, downloads, cssBox);
  void refreshPublishExplorer().catch((error: unknown) => {
    setText("publish-status", "Explorer failed: " + errorMessage(error));
  });
}

function stringParam(params: Record<string, unknown>, key: string): string {
  const value = params[key];
  if (typeof value !== "string") {
    throw new Error(key + " must be a string");
  }
  return value;
}

function numberParam(params: Record<string, unknown>, key: string): number {
  const value = params[key];
  if (typeof value !== "number") {
    throw new Error(key + " must be a number");
  }
  return value;
}

async function agentCall(
  method: string,
  params: Record<string, unknown> = {},
): Promise<unknown> {
  if (method === "get_font_summary") {
    return refreshSummary();
  }
  if (method === "get_validation" || method === "validate_font") {
    return {
      issue_count: validation_issue_count(),
      issues: JSON.parse(validation_issues()),
    };
  }
  if (method === "search_glyphs") {
    const query = typeof params.query === "string" ? params.query : "";
    const limit = typeof params.limit === "number" ? params.limit : 200;
    return JSON.parse(search_glyphs(query, limit)) as Array<GlyphSummary>;
  }
  if (method === "get_glyph") {
    return selectGlyph(numberParam(params, "id"));
  }
  if (method === "import_font_base64") {
    const faceIndex = typeof params.face_index === "number" ? params.face_index : 0;
    const imported = await importFontInWorker(
      base64ToBytes(stringParam(params, "data")),
      faceIndex,
    );
    const opened = refreshSummary(load_project(imported.projectBytes));
    clearHistory();
    searchInput.value = "";
    refreshGlyphs("");
    selectGlyph(0);
    return opened;
  }
  if (method === "add_glyph") {
    const cloneFrom = typeof params.clone_from === "number" ? params.clone_from : undefined;
    const added = JSON.parse(
      add_glyph(stringParam(params, "name"), numberParam(params, "codepoint"), cloneFrom),
    ) as GlyphDetail;
    refreshSummary();
    searchInput.value = added.codepoint_label;
    refreshGlyphs(searchInput.value);
    selectGlyph(added.id);
    return added;
  }
  if (method === "move_point") {
    const id = numberParam(params, "id");
    if (id !== selectedId) {
      selectGlyph(id);
    }
    if (deltaPreviewActive()) {
      throw new Error(
        "move_point edits source points; turn Delta preview off or Apply or Revert Delta first",
      );
    }
    const moved = commitMove(
      numberParam(params, "contour_index"),
      numberParam(params, "point_index"),
      { x: numberParam(params, "x"), y: numberParam(params, "y") },
    );
    if (!moved) {
      throw new Error("move_point failed");
    }
    return moved;
  }
  if (method === "undo") {
    return undoMove();
  }
  if (method === "redo") {
    return redoMove();
  }
  if (method === "add_master") {
    const name = stringParam(params, "name");
    const added = JSON.parse(add_master(name)) as FontSummary;
    const master = added.masters.find(
      (candidate) => candidate.name.toLowerCase() === name.toLowerCase(),
    );
    if (master) {
      activateMaster(master.id, "Master " + master.name + " added and active.");
      return summary;
    }
    return refreshSummary(JSON.stringify(added));
  }
  if (method === "set_active_master") {
    const masterId = numberParam(params, "master");
    if (!activateMaster(
      masterId,
      "Active master " + String(masterId) + ". Delta stacks and export use this master.",
    )) {
      throw new Error("set_active_master failed");
    }
    return summary;
  }
  if (method === "delta_op") {
    const id = numberParam(params, "id");
    if (id !== selectedId) {
      selectGlyph(id);
    }
    if (typeof params.master === "number" && summary
      && params.master !== summary.active_master
      && !activateMaster(params.master, "Active master " + String(params.master) + ".")) {
      throw new Error("delta_op master switch failed");
    }
    const op = stringParam(params, "op");
    const deltaParams = typeof params.params === "object" && params.params !== null
      ? params.params as Record<string, unknown>
      : {};
    if (!runDeltaOp(op, deltaParams, "Delta " + op + " applied via agent.")) {
      throw new Error("delta_op " + op + " failed");
    }
    if ((op === "add_layer" || op === "copy_from" || op === "copy_to") && detail) {
      const layer = detail.delta_stack.layers.at(detail.delta_stack.layers.length - 1);
      selectedDeltaLayerId = layer ? layer.id : null;
      if (layer) {
        populateDeltaFields(layer);
      }
      updateDeltaPanel();
    }
    if (op === "apply" || op === "revert") {
      selectedDeltaLayerId = null;
      updateDeltaPanel();
    }
    return detail;
  }
  if (method === "encode_project_base64") {
    return bytesToBase64(encode_current_font());
  }
  if (method === "export_font_base64") {
    const format = typeof params.format === "string" ? params.format.toLowerCase() : "ttf";
    const bytes = await exportFontInWorker(encode_current_font(), format);
    return {
      format,
      filename: exportFilename(format),
      mime_type: exportMimeType(format),
      byte_length: bytes.length,
      data: bytesToBase64(bytes),
    };
  }
  if (method === "list_published_fonts") {
    return fetchPublishedCatalog();
  }
  if (method === "prepare_publish_bundle") {
    return preparePublishBundle(
      typeof params.cdn_base === "string" ? params.cdn_base : undefined,
    );
  }
  if (method === "list_projects") {
    const records = await listProjectRecords();
    return records.map((record) => ({
      id: record.id,
      name: record.name,
      family: record.family,
      style: record.style,
      schema_version: record.schemaVersion,
      selected_glyph_id: record.selectedGlyphId,
      updated_at: record.updatedAt,
      byte_length: record.bytes.length,
    }));
  }
  if (method === "save_project") {
    const name = typeof params.name === "string" ? params.name : undefined;
    const record = await saveProject(name);
    return { id: record.id, name: record.name, byte_length: record.bytes.length };
  }
  if (method === "load_project") {
    return loadProjectById(stringParam(params, "id"));
  }
  if (method === "delete_project") {
    const id = stringParam(params, "id");
    await deleteProjectById(id);
    return { deleted: id };
  }
  if (method === "reset_font") {
    resetSample();
    return summary;
  }
  throw new Error("unknown SigmaType agent method " + method);
}

window.SigmaTypeAgent = { call: agentCall };
window.addEventListener("message", (event: MessageEvent) => {
  if (event.origin !== window.location.origin) {
    return;
  }
  const data = event.data as Record<string, unknown> | null;
  if (!data || typeof data.method !== "string") {
    return;
  }
  const id = data.id;
  const params = typeof data.params === "object" && data.params !== null
    ? data.params as Record<string, unknown>
    : {};
  void agentCall(data.method, params)
    .then((result) => {
      window.postMessage({ id, result }, event.origin);
    })
    .catch((error: unknown) => {
      window.postMessage({ id, error: errorMessage(error) }, event.origin);
    });
});

interface ToolButtonSpec {
  tool: Tool | "planned" | "fit";
  label: string;
  shortcut: string;
  title: string;
  disabled: boolean;
}

function setHint(text: string): void {
  const hint = document.getElementById("tool-hint");
  if (hint) {
    hint.textContent = text;
  }
}

function setTool(tool: Tool): void {
  activeTool = tool;
  if (tool !== "pen") {
    penPoints = new Array<FontPoint>();
    penHover = null;
  }
  if (tool !== "ellipse") {
    ellipseDrag = null;
  }
  if (tool !== "knife") {
    knifeDrag = null;
  }
  const knifeModes = document.querySelector<HTMLElement>(".knife-modes");
  if (knifeModes) {
    knifeModes.style.display = tool === "knife" ? "flex" : "none";
  }
  document.querySelectorAll<HTMLButtonElement>(".tool-button").forEach((button) => {
    button.classList.toggle("active", button.dataset.tool === tool);
  });
  canvas.style.cursor = tool === "hand"
    ? "grab"
    : tool === "text"
      ? "text"
      : tool === "edit"
        ? "default"
        : "crosshair";
  const sourceTool = tool === "edit" || tool === "pen" || tool === "ellipse"
    || tool === "knife" || tool === "scissors";
  const previewTurnedOff = sourceTool && deltaPreviewActive()
    && runDeltaOp(
      "set_preview",
      { enabled: false },
      "Delta preview off. Source contours shown; Delta stack preserved.",
    );
  if (tool === "edit") {
    setHint("Edit: drag blue on-curve or yellow off-curve points. Arrows nudge, Shift arrows move 10.");
  } else if (tool === "pen") {
    setHint("Pen: click corner points. Enter, double-click, or click the first point closes the contour. Backspace removes a point, Esc cancels.");
  } else if (tool === "knife") {
    setHint(knifeModeHint());
  } else if (tool === "scissors") {
    setHint("Scissors: click a point or segment to cut the contour open. Shift-click a point deletes it.");
  } else if (tool === "measure") {
    setHint("Measure: drag on canvas to read dx, dy, and distance in font units.");
  } else if (tool === "text") {
    setHint("Text: click to place the proof origin, then type. Backspace edits, Esc returns to Edit.");
  } else if (tool === "ellipse") {
    setHint("Ellipse: drag a bounding box. Hold Shift for a circle.");
  } else {
    setHint("Hand: drag to pan. Mouse wheel zooms, 0 fits glyph.");
  }
  if (previewTurnedOff) {
    const hint = document.getElementById("tool-hint");
    setHint("Delta preview off; stack preserved. " + (hint?.textContent ?? ""));
  }
  draw();
}

function fitView(): void {
  panX = 0;
  panY = 0;
  zoom = 1;
  setHint("Fit glyph view. Edit with V, measure with L, pan with H or Space.");
  draw();
}

function clearHistory(): void {
  undoStack.length = 0;
  redoStack.length = 0;
  selectedPoint = null;
  hoverPoint = null;
  dragPoint = null;
  measureStart = null;
  measureEnd = null;
  penPoints = new Array<FontPoint>();
  penHover = null;
  ellipseDrag = null;
  proofCache.clear();
}

function syncFillControls(): void {
  document.querySelectorAll<HTMLInputElement>(".glyph-fill-opacity").forEach((input) => {
    input.value = String(Math.round(glyphFillOpacity * 100));
  });
  document.querySelectorAll<HTMLSpanElement>(".glyph-fill-value").forEach((value) => {
    value.textContent = String(Math.round(glyphFillOpacity * 100)) + "%";
  });
  document.querySelectorAll<HTMLInputElement>(".glyph-outline-only").forEach((input) => {
    input.checked = outlineOnly;
  });
}

function createFillControls(container: HTMLElement): void {
  const fillLabel = document.createElement("label");
  fillLabel.className = "backdrop-control";
  const fillText = document.createElement("span");
  fillText.textContent = "Glyph fill";
  const fill = document.createElement("input");
  fill.className = "glyph-fill-opacity";
  fill.type = "range";
  fill.min = "0";
  fill.max = "100";
  fill.value = "100";
  fill.addEventListener("input", () => {
    glyphFillOpacity = Number(fill.value) / 100;
    if (glyphFillOpacity > 0) {
      outlineOnly = false;
    }
    syncFillControls();
    draw();
  });
  const fillValue = document.createElement("span");
  fillValue.className = "slider-value glyph-fill-value";
  fillValue.textContent = "100%";
  fillLabel.append(fillText, fill, fillValue);
  container.append(fillLabel);

  const outlineLabel = document.createElement("label");
  outlineLabel.className = "backdrop-control";
  const outlineText = document.createElement("span");
  outlineText.textContent = "Outline only";
  const outline = document.createElement("input");
  outline.className = "glyph-outline-only";
  outline.type = "checkbox";
  outline.addEventListener("change", () => {
    outlineOnly = outline.checked;
    syncFillControls();
    setHint(outlineOnly ? "Outline-only view. Press F to restore fill." : "Glyph fill shown.");
    draw();
  });
  outlineLabel.append(outlineText, outline);
  container.append(outlineLabel);
}

function createVectorControls(panel: HTMLDivElement): void {
  const info = document.createElement("span");
  info.className = "tool-hint vector-selection-info";
  info.textContent = "0 selected";
  panel.append(info);
  const row = (labelText: string): HTMLDivElement => {
    const div = document.createElement("div");
    div.className = "vector-row";
    const label = document.createElement("span");
    label.className = "vector-row-label";
    label.textContent = labelText;
    div.append(label);
    panel.append(div);
    return div;
  };
  const button = (
    parent: HTMLDivElement,
    label: string,
    action: () => void,
  ): HTMLButtonElement => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "tool-button vector-button";
    btn.textContent = label;
    btn.addEventListener("click", action);
    parent.append(btn);
    return btn;
  };
  const numberField = (
    parent: HTMLDivElement,
    label: string,
    className: string,
    value: string,
  ): void => {
    const wrap = document.createElement("label");
    wrap.className = "vector-field";
    const text = document.createElement("span");
    text.textContent = label;
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.className = className;
    input.value = value;
    wrap.append(text, input);
    parent.append(wrap);
  };
  const fieldValue = (className: string, fallback: number): number => {
    const element = panel.querySelector("." + className) as HTMLInputElement | null;
    const value = element ? Number(element.value) : fallback;
    return Number.isFinite(value) ? value : fallback;
  };
  const primaryParams = (): Record<string, unknown> => {
    const primary = selectedPoint ?? selectionRefs().at(0);
    return {
      contour: primary ? primary.contourIndex : 0,
      point: primary ? primary.pointIndex : 0,
    };
  };

  const moveRow = row("Move");
  numberField(moveRow, "dx", "vector-dx", "10");
  numberField(moveRow, "dy", "vector-dy", "0");
  button(moveRow, "Move", () => {
    runVectorOp("move", {
      dx: fieldValue("vector-dx", 0),
      dy: fieldValue("vector-dy", 0),
    }, "Selection moved by numeric offset.");
  });

  const scaleRow = row("Scale");
  numberField(scaleRow, "sx", "vector-sx", "1.1");
  numberField(scaleRow, "sy", "vector-sy", "1.1");
  button(scaleRow, "Scale", () => {
    runVectorOp("scale", {
      sx: fieldValue("vector-sx", 1),
      sy: fieldValue("vector-sy", 1),
    }, "Selection scaled around its center.");
  });

  const rotateRow = row("Rotate");
  numberField(rotateRow, "deg", "vector-rotate", "15");
  button(rotateRow, "Rotate", () => {
    runVectorOp("rotate", {
      degrees: fieldValue("vector-rotate", 0),
    }, "Selection rotated around its center.");
  });

  const skewRow = row("Skew");
  numberField(skewRow, "x deg", "vector-skew-x", "10");
  numberField(skewRow, "y deg", "vector-skew-y", "0");
  button(skewRow, "Skew", () => {
    runVectorOp("skew", {
      x_degrees: fieldValue("vector-skew-x", 0),
      y_degrees: fieldValue("vector-skew-y", 0),
    }, "Selection skewed around its center.");
  });

  const alignRow = row("Align");
  const alignModes = Array.of(
    Array.of("Left", "left"),
    Array.of("Center X", "center_x"),
    Array.of("Right", "right"),
    Array.of("Bottom", "bottom"),
    Array.of("Center Y", "center_y"),
    Array.of("Top", "top"),
  );
  for (const pair of alignModes) {
    const label = pair.at(0) ?? "";
    const mode = pair.at(1) ?? "";
    button(alignRow, label, () => {
      runVectorOp("align", { mode }, "Selection aligned " + label + ".");
    });
  }

  const distributeRow = row("Distribute");
  button(distributeRow, "Horizontal", () => {
    runVectorOp("distribute", { axis: "horizontal" }, "Points distributed horizontally.");
  });
  button(distributeRow, "Vertical", () => {
    runVectorOp("distribute", { axis: "vertical" }, "Points distributed vertically.");
  });
  button(distributeRow, "Flip H", () => {
    runVectorOp("flip_horizontal", {}, "Selection flipped horizontally.");
  });
  button(distributeRow, "Flip V", () => {
    runVectorOp("flip_vertical", {}, "Selection flipped vertically.");
  });

  createVectorControlsRest(panel, row, button, numberField, fieldValue, primaryParams);
}

type VectorRowFn = (labelText: string) => HTMLDivElement;
type VectorButtonFn = (
  parent: HTMLDivElement,
  label: string,
  action: () => void,
) => HTMLButtonElement;
type VectorFieldFn = (
  parent: HTMLDivElement,
  label: string,
  className: string,
  value: string,
) => void;
type VectorValueFn = (className: string, fallback: number) => number;

function createVectorControlsRest(
  panel: HTMLDivElement,
  row: VectorRowFn,
  button: VectorButtonFn,
  numberField: VectorFieldFn,
  fieldValue: VectorValueFn,
  primaryParams: () => Record<string, unknown>,
): void {
  const contourRow = row("Contour");
  button(contourRow, "Reverse", () => {
    runVectorOp("reverse", primaryParams(), "Contour direction reversed. Reselect points.", true);
  });
  button(contourRow, "Set start", () => {
    runVectorOp("set_start", primaryParams(), "Start point set. Reselect points.", true);
  });
  const addCurvePointsButton = (
    label: string,
    op: string,
    addedHint: string,
    noneHint: string,
  ): void => {
    button(contourRow, label, () => {
      const before = detail
        ? detail.contours.reduce((sum, contour) => sum + contour.points.length, 0)
        : 0;
      if (!runVectorOp(op, {}, addedHint, false)) {
        return;
      }
      const after = detail
        ? detail.contours.reduce((sum, contour) => sum + contour.points.length, 0)
        : 0;
      if (after === before) {
        setHint(noneHint);
      } else {
        clearSelection();
        updateSelectedInfo();
        draw();
      }
    });
  };
  addCurvePointsButton(
    "Add extrema",
    "add_extrema",
    "Extrema points added. Reselect points.",
    "No extrema to add. Selection kept.",
  );
  addCurvePointsButton(
    "Add inflections",
    "add_inflections",
    "Inflection points added. Reselect points.",
    "No inflections to add. Selection kept.",
  );

  const kindRow = row("Point kind");
  const kinds = Array.of(
    Array.of("Corner", "corner"),
    Array.of("Smooth", "smooth"),
    Array.of("Tangent", "tangent"),
  );
  for (const pair of kinds) {
    const label = pair.at(0) ?? "";
    const kind = pair.at(1) ?? "";
    button(kindRow, label, () => {
      const params = primaryParams();
      params.kind = kind;
      runVectorOp("set_kind", params, "Point kind set to " + label + ".");
    });
  }

  const booleanRow = row("Boolean");
  numberField(booleanRow, "A", "vector-bool-a", "0");
  numberField(booleanRow, "B", "vector-bool-b", "1");
  const booleanOps = Array.of(
    Array.of("Union", "union"),
    Array.of("Subtract", "subtract"),
    Array.of("Intersect", "intersect"),
    Array.of("Divide", "divide"),
  );
  for (const pair of booleanOps) {
    const label = pair.at(0) ?? "";
    const booleanOp = pair.at(1) ?? "";
    button(booleanRow, label, () => {
      runVectorOp("boolean", {
        contour_a: Math.round(fieldValue("vector-bool-a", 0)),
        contour_b: Math.round(fieldValue("vector-bool-b", 1)),
        boolean_op: booleanOp,
      }, "Boolean " + label + " complete. Reselect points.", true);
    });
  }

  const tensionRow = row("Tension");
  numberField(tensionRow, "factor", "vector-tension", "1.1");
  button(tensionRow, "Apply tension", () => {
    runVectorOp("tension", {
      factor: fieldValue("vector-tension", 1),
    }, "Handle tension scaled.");
  });

  const diagRow = row("Diagnostics");
  button(diagRow, "Toggle comb G", () => {
    showComb = !showComb;
    if (showComb) {
      refreshDiagnostics();
    }
    setHint(showComb ? "Curvature comb on." : "Curvature comb off.");
    updateVectorPanel();
    draw();
  });
  button(diagRow, "Refresh", () => {
    refreshDiagnostics();
    draw();
  });
  const diag = document.createElement("span");
  diag.className = "tool-hint vector-diagnostics";
  diag.textContent = "Diagnostics not loaded. Toggle comb or press G.";
  panel.append(diag);
  const hint = document.createElement("span");
  hint.className = "tool-hint";
  hint.textContent = "Shift+click toggles points. Drag empty space for marquee. "
    + "Drag handles to scale, drag inside bounds to move. Arrows nudge, "
    + "Shift+arrows Power Nudge, Alt+arrows Lever.";
  panel.append(hint);
}


function deltaInput(className: string): HTMLInputElement | null {
  return document.querySelector("." + className) as HTMLInputElement | null;
}

function deltaFieldValue(className: string, fallback: number): number {
  const input = deltaInput(className);
  const value = input ? Number(input.value) : fallback;
  return Number.isFinite(value) ? value : fallback;
}

function setDeltaField(className: string, value: number): void {
  const input = deltaInput(className);
  if (input) {
    input.value = String(value);
  }
}

function populateDeltaFields(layer: DeltaLayer): void {
  const kind = document.querySelector(".delta-kind") as HTMLSelectElement | null;
  if (kind) {
    kind.value = deltaKindValue(layer.kind);
  }
  setDeltaField("delta-scale-x", layer.scale_x);
  setDeltaField("delta-scale-y", layer.scale_y);
  setDeltaField("delta-degrees", layer.degrees);
  setDeltaField("delta-skew-x", layer.skew_x_degrees);
  setDeltaField("delta-skew-y", layer.skew_y_degrees);
  setDeltaField("delta-stem-compensation", layer.stem_compensation);
  setDeltaField("delta-horizontal-correction", layer.horizontal_correction);
  const enabled = deltaInput("delta-layer-enabled");
  if (enabled) {
    enabled.checked = layer.enabled;
  }
}

function applyDeltaKindDefaults(kind: string): void {
  if (kind === "rotate") {
    setDeltaField("delta-scale-x", 1);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 10);
    setDeltaField("delta-skew-x", 0);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 1);
    setDeltaField("delta-horizontal-correction", 1);
  } else if (kind === "skew") {
    setDeltaField("delta-scale-x", 1);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 0);
    setDeltaField("delta-skew-x", 10);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 0.9);
    setDeltaField("delta-horizontal-correction", 0.9);
  } else if (kind === "condense") {
    setDeltaField("delta-scale-x", 0.8);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 0);
    setDeltaField("delta-skew-x", 0);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 0.85);
    setDeltaField("delta-horizontal-correction", 1);
  } else if (kind === "expand") {
    setDeltaField("delta-scale-x", 1.2);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 0);
    setDeltaField("delta-skew-x", 0);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 0.85);
    setDeltaField("delta-horizontal-correction", 1);
  } else if (kind === "optical_oblique") {
    setDeltaField("delta-scale-x", 1);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 12);
    setDeltaField("delta-skew-x", 0);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 0.85);
    setDeltaField("delta-horizontal-correction", 0.9);
  } else {
    setDeltaField("delta-scale-x", 0.85);
    setDeltaField("delta-scale-y", 1);
    setDeltaField("delta-degrees", 0);
    setDeltaField("delta-skew-x", 0);
    setDeltaField("delta-skew-y", 0);
    setDeltaField("delta-stem-compensation", 0.85);
    setDeltaField("delta-horizontal-correction", 0.85);
  }
}

function deltaParamsFromFields(): Record<string, unknown> {
  const kind = document.querySelector(".delta-kind") as HTMLSelectElement | null;
  const enabled = deltaInput("delta-layer-enabled");
  return {
    kind: kind ? kind.value : "scale",
    scale_x: deltaFieldValue("delta-scale-x", 1),
    scale_y: deltaFieldValue("delta-scale-y", 1),
    degrees: deltaFieldValue("delta-degrees", 0),
    skew_x_degrees: deltaFieldValue("delta-skew-x", 0),
    skew_y_degrees: deltaFieldValue("delta-skew-y", 0),
    stem_compensation: deltaFieldValue("delta-stem-compensation", 1),
    horizontal_correction: deltaFieldValue("delta-horizontal-correction", 1),
    enabled: enabled ? enabled.checked : true,
  };
}

function runDeltaOp(
  op: string,
  params: Record<string, unknown>,
  hint: string,
): boolean {
  params.master = summary ? summary.active_master : detail ? detail.active_master : 0;
  try {
    detail = JSON.parse(delta_op(selectedId, op, JSON.stringify(params))) as GlyphDetail;
    selectedId = detail.id;
    proofCache.clear();
    diagnosticsCache = null;
    refreshSummary();
    refreshGlyphs(searchInput.value);
    updateSelectedInfo();
    if (showComb) {
      refreshDiagnostics();
    }
    setHint(hint);
    draw();
    return true;
  } catch (error) {
    setHint("Delta " + op + " failed: " + errorMessage(error));
    updateDeltaPanel();
    draw();
    return false;
  }
}

function activateMaster(masterId: number, hint: string): boolean {
  try {
    const summaryJson = set_active_master(masterId);
    selectedDeltaLayerId = null;
    proofCache.clear();
    diagnosticsCache = null;
    detail = JSON.parse(glyph_detail(selectedId)) as GlyphDetail;
    clearSelection();
    refreshSummary(summaryJson);
    refreshGlyphs(searchInput.value);
    updateSelectedInfo();
    if (showComb) {
      refreshDiagnostics();
    }
    setHint(hint);
    draw();
    return true;
  } catch (error) {
    setHint("Master switch failed: " + errorMessage(error));
    updateDeltaPanel();
    return false;
  }
}

function deltaLayerSummary(layer: DeltaLayer): string {
  const parts = Array.of(
    "#" + String(layer.id) + " " + deltaKindLabel(layer.kind),
  );
  if (layer.kind === "Scale" || layer.kind === "Condense" || layer.kind === "Expand") {
    parts.push("sx " + layer.scale_x.toFixed(3) + " sy " + layer.scale_y.toFixed(3));
  }
  if (layer.kind === "Rotate" || layer.kind === "OpticalOblique") {
    parts.push(layer.degrees.toFixed(1) + " deg");
  }
  if (layer.kind === "Skew") {
    parts.push(
      "x " + layer.skew_x_degrees.toFixed(1) + " deg y "
        + layer.skew_y_degrees.toFixed(1) + " deg",
    );
  }
  parts.push("stem " + layer.stem_compensation.toFixed(2));
  parts.push("horiz " + layer.horizontal_correction.toFixed(2));
  parts.push(layer.enabled ? "enabled" : "disabled");
  return parts.join(" · ");
}

function updateDeltaPanel(): void {
  const status = document.querySelector(".delta-status");
  if (!status) {
    return;
  }
  const masterSelect = document.querySelector(".delta-master") as HTMLSelectElement | null;
  if (masterSelect && summary) {
    const signature = summary.masters
      .map((master) => String(master.id) + ":" + master.name)
      .join("|");
    if (masterSelect.dataset.signature !== signature) {
      masterSelect.replaceChildren();
      for (const master of summary.masters) {
        const option = document.createElement("option");
        option.value = String(master.id);
        option.textContent = master.name + " (" + String(master.id) + ")";
        masterSelect.append(option);
      }
      masterSelect.dataset.signature = signature;
    }
    masterSelect.value = String(summary.active_master);
  }
  if (!detail) {
    status.textContent = "No glyph selected.";
    return;
  }
  if (
    selectedDeltaLayerId !== null
    && !detail.delta_stack.layers.some((layer) => layer.id === selectedDeltaLayerId)
  ) {
    selectedDeltaLayerId = null;
  }
  const masterName = summary?.masters
    .find((master) => master.id === detail?.active_master)?.name
    ?? "Master " + String(detail.active_master);
  const latest = detail.delta_history.at(detail.delta_history.length - 1);
  status.textContent = masterName
    + " · own contours " + String(detail.own_contour_count)
    + " · components " + String(detail.component_count)
    + " · Delta layers " + String(deltaEnabledCount())
    + "/" + String(detail.delta_stack.layers.length)
    + " · preview " + (detail.delta_stack.preview_enabled ? "on" : "off")
    + " · vertical stem " + formatStem(detail.stem_before.vertical)
    + " to " + formatStem(detail.stem_after.vertical)
    + " (" + String(detail.stem_before.vertical_samples) + " samples)"
    + " · horizontal stem " + formatStem(detail.stem_before.horizontal)
    + " to " + formatStem(detail.stem_after.horizontal)
    + " (" + String(detail.stem_before.horizontal_samples) + " samples)"
    + " · history " + String(detail.delta_history.length)
    + (latest ? " latest " + deltaActionLabel(latest.action) : "");
  const preview = deltaInput("delta-preview");
  if (preview) {
    preview.checked = detail.delta_stack.preview_enabled;
    preview.disabled = detail.delta_stack.layers.length === 0;
  }
  const update = document.querySelector(".delta-update") as HTMLButtonElement | null;
  if (update) {
    update.disabled = selectedDeltaLayerId === null;
  }
  for (const className of Array.of("delta-apply", "delta-revert")) {
    const button = document.querySelector("." + className) as HTMLButtonElement | null;
    if (button) {
      button.disabled = detail.delta_stack.layers.length === 0;
    }
  }
  const list = document.querySelector(".delta-stack-list") as HTMLDivElement | null;
  if (!list) {
    return;
  }
  list.replaceChildren();
  if (detail.delta_stack.layers.length === 0) {
    const empty = document.createElement("span");
    empty.className = "tool-hint";
    empty.textContent = "No Delta layers for this glyph in the active master. Source contours are unchanged.";
    list.append(empty);
    return;
  }
  for (const layer of detail.delta_stack.layers) {
    const row = document.createElement("div");
    row.className = layer.id === selectedDeltaLayerId
      ? "delta-layer-row active"
      : "delta-layer-row";
    const text = document.createElement("span");
    text.className = "delta-layer-text";
    text.textContent = deltaLayerSummary(layer);
    const select = document.createElement("button");
    select.type = "button";
    select.className = "tool-button vector-button delta-layer-select";
    select.dataset.layerId = String(layer.id);
    select.textContent = "Select";
    select.addEventListener("click", () => {
      selectedDeltaLayerId = layer.id;
      populateDeltaFields(layer);
      updateDeltaPanel();
      setHint("Selected Delta layer " + deltaLayerSummary(layer) + ".");
    });
    const toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "tool-button vector-button delta-layer-toggle";
    toggle.dataset.layerId = String(layer.id);
    toggle.textContent = layer.enabled ? "Disable" : "Enable";
    toggle.addEventListener("click", () => {
      runDeltaOp(
        "toggle_layer",
        { layer_id: layer.id, enabled: !layer.enabled },
        "Delta layer " + String(layer.id) + (layer.enabled ? " disabled." : " enabled."),
      );
    });
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "tool-button vector-button delta-layer-remove";
    remove.dataset.layerId = String(layer.id);
    remove.textContent = "Remove";
    remove.addEventListener("click", () => {
      if (runDeltaOp(
        "remove_layer",
        { layer_id: layer.id },
        "Delta layer " + String(layer.id) + " removed. Source contours unchanged.",
      ) && selectedDeltaLayerId === layer.id) {
        selectedDeltaLayerId = null;
        updateDeltaPanel();
      }
    });
    row.append(text, select, toggle, remove);
    list.append(row);
  }
}

function createDeltaControls(panel: HTMLDivElement): void {
  const status = document.createElement("span");
  status.className = "tool-hint delta-status";
  status.textContent = "Delta status loading.";
  panel.append(status);
  const row = (labelText: string): HTMLDivElement => {
    const div = document.createElement("div");
    div.className = "vector-row delta-row";
    const label = document.createElement("span");
    label.className = "vector-row-label";
    label.textContent = labelText;
    div.append(label);
    panel.append(div);
    return div;
  };
  const button = (
    parent: HTMLDivElement,
    label: string,
    className: string,
    action: () => void,
  ): HTMLButtonElement => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "tool-button vector-button " + className;
    btn.textContent = label;
    btn.addEventListener("click", action);
    parent.append(btn);
    return btn;
  };
  const numberField = (
    parent: HTMLDivElement,
    label: string,
    className: string,
    value: string,
  ): void => {
    const wrap = document.createElement("label");
    wrap.className = "vector-field";
    const text = document.createElement("span");
    text.textContent = label;
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.className = className;
    input.value = value;
    wrap.append(text, input);
    parent.append(wrap);
  };

  const masterRow = row("Master");
  const masterSelect = document.createElement("select");
  masterSelect.className = "delta-master";
  masterSelect.setAttribute("aria-label", "Active master");
  masterSelect.addEventListener("change", () => {
    const masterId = Number(masterSelect.value);
    const master = summary?.masters.find((candidate) => candidate.id === masterId);
    activateMaster(
      masterId,
      "Active master " + (master ? master.name : String(masterId))
        + ". Delta stacks and export use this master.",
    );
  });
  masterRow.append(masterSelect);
  const newMaster = document.createElement("input");
  newMaster.type = "text";
  newMaster.className = "delta-new-master";
  newMaster.placeholder = "New master";
  newMaster.setAttribute("aria-label", "New master name");
  masterRow.append(newMaster);
  button(masterRow, "Add master", "delta-add-master", () => {
    const name = newMaster.value.trim();
    if (!name) {
      setHint("Type a master name before Add master.");
      return;
    }
    try {
      const added = JSON.parse(add_master(name)) as FontSummary;
      const master = added.masters.find(
        (candidate) => candidate.name.toLowerCase() === name.toLowerCase(),
      );
      newMaster.value = "";
      if (master) {
        activateMaster(master.id, "Master " + master.name + " added and active.");
      } else {
        refreshSummary(JSON.stringify(added));
        setHint("Master " + name + " added.");
      }
    } catch (error) {
      setHint("Add master failed: " + errorMessage(error));
    }
  });

  const layerRow = row("Layer");
  const kind = document.createElement("select");
  kind.className = "delta-kind";
  kind.setAttribute("aria-label", "Delta kind");
  for (const pair of Array.of(
    Array.of("scale", "Scale"),
    Array.of("condense", "Condense"),
    Array.of("expand", "Expand"),
    Array.of("rotate", "Rotate"),
    Array.of("skew", "Skew"),
    Array.of("optical_oblique", "Optical oblique"),
  )) {
    const option = document.createElement("option");
    option.value = pair.at(0) ?? "scale";
    option.textContent = pair.at(1) ?? "Scale";
    kind.append(option);
  }
  kind.addEventListener("change", () => {
    applyDeltaKindDefaults(kind.value);
    setHint("Delta kind " + deltaKindLabel(kind.value) + " defaults loaded.");
  });
  layerRow.append(kind);
  numberField(layerRow, "scale x", "delta-scale-x", "0.85");
  numberField(layerRow, "scale y", "delta-scale-y", "1");
  numberField(layerRow, "degrees", "delta-degrees", "0");
  numberField(layerRow, "skew x", "delta-skew-x", "0");
  numberField(layerRow, "skew y", "delta-skew-y", "0");
  numberField(layerRow, "stem comp", "delta-stem-compensation", "0.85");
  numberField(layerRow, "horiz corr", "delta-horizontal-correction", "0.85");
  const enabledLabel = document.createElement("label");
  enabledLabel.className = "vector-field";
  const enabledText = document.createElement("span");
  enabledText.textContent = "enabled";
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  enabled.className = "delta-layer-enabled";
  enabled.checked = true;
  enabledLabel.append(enabledText, enabled);
  layerRow.append(enabledLabel);

  const actionRow = row("Actions");
  button(actionRow, "Add layer", "delta-add-layer", () => {
    if (runDeltaOp(
      "add_layer",
      deltaParamsFromFields(),
      "Delta layer added. Source contours preserved; preview shows transformed output.",
    ) && detail) {
      const layer = detail.delta_stack.layers.at(detail.delta_stack.layers.length - 1);
      selectedDeltaLayerId = layer ? layer.id : null;
      if (layer) {
        populateDeltaFields(layer);
      }
      updateDeltaPanel();
    }
  });
  button(actionRow, "Update selected", "delta-update", () => {
    if (selectedDeltaLayerId === null) {
      setHint("Select a Delta layer before Update selected.");
      return;
    }
    const params = deltaParamsFromFields();
    params.id = selectedDeltaLayerId;
    runDeltaOp("update_layer", params, "Delta layer updated. Source contours preserved.");
  });
  const previewLabel = document.createElement("label");
  previewLabel.className = "vector-field";
  const previewText = document.createElement("span");
  previewText.textContent = "Preview";
  const preview = document.createElement("input");
  preview.type = "checkbox";
  preview.className = "delta-preview";
  preview.checked = true;
  preview.addEventListener("change", () => {
    runDeltaOp(
      "set_preview",
      { enabled: preview.checked },
      preview.checked
        ? "Delta preview on. Transformed contours shown with source ghost."
        : "Delta preview off. Source contours shown with transformed ghost; export still uses Delta.",
    );
  });
  previewLabel.append(previewText, preview);
  actionRow.append(previewLabel);
  button(actionRow, "Apply Delta", "delta-apply", () => {
    const components = detail ? detail.component_count : 0;
    if (runDeltaOp(
      "apply",
      {},
      components > 0
        ? "Delta applied. Resolved transformed contours baked into source and components cleared."
        : "Delta applied. Transformed contours baked into source; stack cleared.",
    )) {
      selectedDeltaLayerId = null;
      updateDeltaPanel();
    }
  });
  button(actionRow, "Revert Delta", "delta-revert", () => {
    if (runDeltaOp(
      "revert",
      {},
      "Delta reverted. Stack cleared; source contours unchanged.",
    )) {
      selectedDeltaLayerId = null;
      updateDeltaPanel();
    }
  });

  const copyRow = row("Copy");
  numberField(copyRow, "glyph id", "delta-copy-glyph", "2");
  const copyGlyphId = (): number | null => {
    const value = Math.round(deltaFieldValue("delta-copy-glyph", -1));
    if (!Number.isFinite(value) || value < 0) {
      setHint("Type a valid glyph id for Delta copy.");
      return null;
    }
    return value;
  };
  button(copyRow, "Copy to glyph", "delta-copy-to", () => {
    const target = copyGlyphId();
    if (target === null) {
      return;
    }
    if (runDeltaOp(
      "copy_to",
      { target },
      "Delta stack copied to glyph " + String(target) + ".",
    ) && detail) {
      clearSelection();
      const layer = detail.delta_stack.layers.at(detail.delta_stack.layers.length - 1);
      selectedDeltaLayerId = layer ? layer.id : null;
      updateSelectedInfo();
      draw();
    }
  });
  button(copyRow, "Copy from glyph", "delta-copy-from", () => {
    const source = copyGlyphId();
    if (source === null) {
      return;
    }
    if (runDeltaOp(
      "copy_from",
      { source },
      "Delta stack copied from glyph " + String(source) + ".",
    ) && detail) {
      const layer = detail.delta_stack.layers.at(detail.delta_stack.layers.length - 1);
      selectedDeltaLayerId = layer ? layer.id : null;
      updateDeltaPanel();
    }
  });

  const list = document.createElement("div");
  list.className = "delta-stack-list";
  panel.append(list);
  const hint = document.createElement("span");
  hint.className = "tool-hint";
  hint.textContent = "Delta is non-destructive per glyph and master. "
    + "Stem compensation 0 keeps stem width, 1 applies the full transform to stems. "
    + "Turn preview off to edit source points. Export uses the active master transformed contours.";
  panel.append(hint);
  updateDeltaPanel();
}

function setEditorTab(tab: string): void {
  document.querySelectorAll<HTMLButtonElement>(".editor-tab").forEach((button) => {
    button.classList.toggle("active", button.dataset.tab === tab);
  });
  document.querySelectorAll<HTMLDivElement>(".editor-tab-panel").forEach((panel) => {
    panel.classList.toggle("hidden", panel.dataset.panel !== tab);
  });
}

function createEditorTabs(): void {
  const parent = canvas.parentElement;
  if (!parent) {
    return;
  }
  const wrap = document.createElement("div");
  wrap.className = "editor-tabs-wrap";
  const tabBar = document.createElement("div");
  tabBar.className = "editor-tabs";
  tabBar.setAttribute("role", "tablist");
  tabBar.setAttribute("aria-label", "Editor panels");
  const panels = document.createElement("div");
  panels.className = "editor-tab-panels";
  const panelById = new Map<string, HTMLDivElement>();
  const specs = Array.of(
    { id: "tools", label: "Tools" },
    { id: "vector", label: "Vector" },
    { id: "delta", label: "Delta" },
    { id: "backdrop", label: "Backdrop" },
    { id: "workflow", label: "Workflow" },
    { id: "export", label: "Export" },
    { id: "publish", label: "Publish" },
    { id: "view", label: "View" },
  );
  for (const spec of specs) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "editor-tab";
    button.dataset.tab = spec.id;
    button.textContent = spec.label;
    button.addEventListener("click", () => {
      setEditorTab(spec.id);
    });
    tabBar.append(button);
    const panel = document.createElement("div");
    panel.className = "editor-tab-panel";
    panel.dataset.panel = spec.id;
    panels.append(panel);
    panelById.set(spec.id, panel);
  }
  wrap.append(tabBar, panels);
  parent.insertBefore(wrap, canvas);

  const workflow = document.querySelector(".workflow-bar");
  const toolbar = document.querySelector(".editor-toolbar");
  const backdropControls = document.querySelector(".backdrop-controls");
  const workflowPanel = panelById.get("workflow");
  const exportPanel = panelById.get("export");
  const publishPanel = panelById.get("publish");
  const toolsPanel = panelById.get("tools");
  const vectorPanel = panelById.get("vector");
  const deltaPanel = panelById.get("delta");
  const backdropPanel = panelById.get("backdrop");
  const viewPanel = panelById.get("view");
  if (workflow && workflowPanel) workflowPanel.append(workflow);
  if (exportPanel) createExportControls(exportPanel);
  if (publishPanel) createPublishControls(publishPanel);
  if (toolbar && toolsPanel) toolsPanel.append(toolbar);
  if (backdropControls && backdropPanel) backdropPanel.append(backdropControls);
  if (backdropPanel) createFillControls(backdropPanel);
  if (vectorPanel) {
    vectorPanel.className = "editor-tab-panel vector-controls";
    createVectorControls(vectorPanel);
    updateVectorPanel();
  }
  if (deltaPanel) {
    deltaPanel.className = "editor-tab-panel delta-controls";
    createDeltaControls(deltaPanel);
    updateDeltaPanel();
  }
  if (viewPanel) {
    viewPanel.className = "editor-tab-panel view-controls";
    createFillControls(viewPanel);
    const fit = document.createElement("button");
    fit.type = "button";
    fit.className = "tool-button";
    fit.textContent = "Fit 0";
    fit.addEventListener("click", fitView);
    const hint = document.createElement("span");
    hint.className = "tool-hint";
    hint.textContent = "View: glyph fill opacity, outline-only F, fit 0, wheel zoom, H or Space pan.";
    viewPanel.append(fit, hint);
  }
  setEditorTab("tools");
  syncFillControls();
}

function setWorkflowStage(stage: string): void {
  document.querySelectorAll<HTMLButtonElement>(".workflow-button").forEach((button) => {
    button.classList.toggle("active", button.dataset.stage === stage);
  });
  if (stage === "concept") {
    setEditorTab("backdrop");
    setTool("edit");
    setHint("Concept: upload a sketch backdrop with Shift+B. Align key letters like n to baseline, x-height, stems, contrast, and advance width.");
  } else if (stage === "digitize") {
    setEditorTab("tools");
    setTool("edit");
    setHint("Digitize: Edit V drags points, Pen P draws contours, Knife J inserts points, Scissors Q cuts, Ellipse O drags ovals.");
  } else if (stage === "extend") {
    setEditorTab("workflow");
    codepointInput.focus();
    codepointInput.select();
    setHint("Extend: add or clone glyphs for coverage first, then refine components, anchors, metrics, and naming.");
  } else if (stage === "spacing") {
    setEditorTab("tools");
    setTool("measure");
    setHint("Spacing and kerning: measure sidebearings now. Pair proofing for AV, To, and We plus kern editing are planned.");
  } else if (stage === "features") {
    setEditorTab("workflow");
    setHint("Features: OpenType alternates, ligatures, stylistic sets, and feature code are planned after core editing and export.");
  } else if (stage === "proof") {
    setEditorTab("workflow");
    setHint("Proof: real text in sizes and languages, print checks, browser rendering, and interpolation checks are planned.");
  } else if (stage === "export") {
    setEditorTab("export");
    setHint("Export QA: download a validated TTF from Export, or prepare a CDN publish bundle in Publish. OTF and WOFF2 are not implemented yet.");
  }
}

function createWorkflowBar(): void {
  const parent = canvas.parentElement;
  if (!parent) {
    return;
  }
  const bar = document.createElement("div");
  bar.className = "workflow-bar";
  bar.setAttribute("role", "navigation");
  bar.setAttribute("aria-label", "Font design workflow");
  const stages = Array.of(
    { id: "concept", label: "1 Concept", title: "Sketch, key letters, backdrop alignment (Alt+1)" },
    { id: "digitize", label: "2 Digitize", title: "Bezier outlines and point editing (Alt+2)" },
    { id: "extend", label: "3 Extend", title: "Character set, components, family planning (Alt+3)" },
    { id: "spacing", label: "4 Spacing", title: "Sidebearings and kerning pairs (Alt+4)" },
    { id: "features", label: "5 Features", title: "OpenType features and hinting decisions (Alt+5)" },
    { id: "proof", label: "6 Proof", title: "Real text, sizes, languages, rendering checks (Alt+6)" },
    { id: "export", label: "7 Export QA", title: "Compile, validate, master, export binaries (Alt+7)" },
  );
  for (const stage of stages) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = stage.id === "digitize" ? "workflow-button active" : "workflow-button";
    button.dataset.stage = stage.id;
    button.title = stage.title;
    button.textContent = stage.label;
    button.addEventListener("click", () => {
      setWorkflowStage(stage.id);
    });
    bar.append(button);
  }
  parent.insertBefore(bar, canvas);
}

function backdropInput(id: string): HTMLInputElement | null {
  return document.getElementById(id) as HTMLInputElement | null;
}

function syncBackdropControls(): void {
  const status = document.getElementById("backdrop-status");
  const opacity = backdropInput("backdrop-opacity");
  const scale = backdropInput("backdrop-scale");
  const offsetX = backdropInput("backdrop-x");
  const offsetY = backdropInput("backdrop-y");
  const visible = backdropInput("backdrop-visible");
  const invert = backdropInput("backdrop-invert");
  const locked = backdropInput("backdrop-locked");
  const clear = document.getElementById("backdrop-clear") as HTMLButtonElement | null;
  const disabled = backdrop === null;
  for (const input of Array.of(opacity, scale, offsetX, offsetY, visible, invert, locked)) {
    if (input) {
      input.disabled = disabled;
    }
  }
  if (clear) {
    clear.disabled = disabled;
  }
  if (status) {
    status.textContent = backdrop ? backdrop.name : "No backdrop for this glyph";
  }
  const opacityValue = document.getElementById("backdrop-opacity-value");
  const scaleValue = document.getElementById("backdrop-scale-value");
  if (opacityValue) {
    opacityValue.textContent = backdrop ? String(Math.round(backdrop.opacity * 100)) + "%" : "--";
  }
  if (scaleValue) {
    scaleValue.textContent = backdrop ? String(Math.round(backdrop.scale * 100)) + "%" : "--";
  }
  if (!backdrop) {
    return;
  }
  if (opacity) opacity.value = String(Math.round(backdrop.opacity * 100));
  if (scale) scale.value = String(Math.round(backdrop.scale * 100));
  if (offsetX) offsetX.value = String(Math.round(backdrop.offsetX));
  if (offsetY) offsetY.value = String(Math.round(backdrop.offsetY));
  if (visible) visible.checked = backdrop.visible;
  if (invert) invert.checked = backdrop.invert;
  if (locked) locked.checked = backdrop.locked;
}

function updateBackdropFromControls(): void {
  if (!backdrop) {
    return;
  }
  const opacity = backdropInput("backdrop-opacity");
  const scale = backdropInput("backdrop-scale");
  const offsetX = backdropInput("backdrop-x");
  const offsetY = backdropInput("backdrop-y");
  const visible = backdropInput("backdrop-visible");
  const invert = backdropInput("backdrop-invert");
  const locked = backdropInput("backdrop-locked");
  if (opacity) backdrop.opacity = Number(opacity.value) / 100;
  if (scale) backdrop.scale = Number(scale.value) / 100;
  if (offsetX) backdrop.offsetX = Number(offsetX.value) || 0;
  if (offsetY) backdrop.offsetY = Number(offsetY.value) || 0;
  if (visible) backdrop.visible = visible.checked;
  if (invert) backdrop.invert = invert.checked;
  if (locked) backdrop.locked = locked.checked;
  const opacityValue = document.getElementById("backdrop-opacity-value");
  const scaleValue = document.getElementById("backdrop-scale-value");
  if (opacityValue) opacityValue.textContent = String(Math.round(backdrop.opacity * 100)) + "%";
  if (scaleValue) scaleValue.textContent = String(Math.round(backdrop.scale * 100)) + "%";
  draw();
}

function loadBackdropFile(file: File): void {
  const image = new Image();
  const objectUrl = URL.createObjectURL(file);
  image.onload = () => {
    backdrop = {
      image,
      name: file.name,
      opacity: 0.45,
      scale: 1,
      offsetX: 0,
      offsetY: summary?.descender ?? -200,
      visible: true,
      invert: true,
      locked: true,
    };
    backdrops.set(selectedId, backdrop);
    syncBackdropControls();
    setHint("Backdrop loaded for this glyph. Unlock it to drag alignment, B toggles visibility.");
    draw();
  };
  image.onerror = () => {
    URL.revokeObjectURL(objectUrl);
    setHint("Could not load backdrop image " + file.name + ".");
  };
  image.src = objectUrl;
}

function createBackdropControls(): void {
  const parent = canvas.parentElement;
  if (!parent) {
    return;
  }
  const controls = document.createElement("div");
  controls.className = "backdrop-controls";
  controls.setAttribute("aria-label", "Sketch backdrop controls");

  const title = document.createElement("strong");
  title.textContent = "Backdrop";
  controls.append(title);

  const file = document.createElement("input");
  file.id = "backdrop-file";
  file.type = "file";
  file.accept = "image/*";
  backdropFileInput = file;
  file.addEventListener("change", () => {
    const selected = file.files?.item(0);
    if (selected) {
      loadBackdropFile(selected);
    }
    file.value = "";
  });
  controls.append(file);

  const makeControl = (labelText: string, input: HTMLInputElement): HTMLLabelElement => {
    const label = document.createElement("label");
    label.className = "backdrop-control";
    const text = document.createElement("span");
    text.textContent = labelText;
    label.append(text, input);
    input.addEventListener("input", updateBackdropFromControls);
    input.addEventListener("change", updateBackdropFromControls);
    return label;
  };

  const opacity = document.createElement("input");
  opacity.id = "backdrop-opacity";
  opacity.type = "range";
  opacity.min = "0";
  opacity.max = "100";
  opacity.value = "45";
  const opacityControl = makeControl("Backdrop opacity", opacity);
  const opacityValue = document.createElement("span");
  opacityValue.id = "backdrop-opacity-value";
  opacityValue.className = "slider-value";
  opacityValue.textContent = "45%";
  opacityControl.append(opacityValue);
  controls.append(opacityControl);

  const scale = document.createElement("input");
  scale.id = "backdrop-scale";
  scale.type = "range";
  scale.min = "10";
  scale.max = "300";
  scale.value = "100";
  const scaleControl = makeControl("Backdrop scale", scale);
  const scaleValue = document.createElement("span");
  scaleValue.id = "backdrop-scale-value";
  scaleValue.className = "slider-value";
  scaleValue.textContent = "100%";
  scaleControl.append(scaleValue);
  controls.append(scaleControl);

  const offsetX = document.createElement("input");
  offsetX.id = "backdrop-x";
  offsetX.type = "number";
  offsetX.step = "10";
  offsetX.value = "0";
  controls.append(makeControl("X", offsetX));

  const offsetY = document.createElement("input");
  offsetY.id = "backdrop-y";
  offsetY.type = "number";
  offsetY.step = "10";
  offsetY.value = "-200";
  controls.append(makeControl("Y", offsetY));

  const visible = document.createElement("input");
  visible.id = "backdrop-visible";
  visible.type = "checkbox";
  visible.checked = true;
  controls.append(makeControl("Show", visible));

  const invert = document.createElement("input");
  invert.id = "backdrop-invert";
  invert.type = "checkbox";
  invert.checked = true;
  controls.append(makeControl("Invert", invert));

  const locked = document.createElement("input");
  locked.id = "backdrop-locked";
  locked.type = "checkbox";
  locked.checked = true;
  controls.append(makeControl("Lock", locked));

  const clear = document.createElement("button");
  clear.id = "backdrop-clear";
  clear.type = "button";
  clear.className = "tool-button";
  clear.textContent = "Clear";
  clear.addEventListener("click", () => {
    backdrops.delete(selectedId);
    backdrop = null;
    syncBackdropControls();
    setHint("Backdrop cleared for this glyph.");
    draw();
  });
  controls.append(clear);

  const status = document.createElement("span");
  status.id = "backdrop-status";
  status.className = "tool-hint";
  status.textContent = "No backdrop for this glyph";
  controls.append(status);

  parent.insertBefore(controls, canvas);
}

function createToolbar(): void {
  const parent = canvas.parentElement;
  if (!parent) {
    return;
  }
  const toolbar = document.createElement("div");
  toolbar.className = "editor-toolbar";
  toolbar.setAttribute("role", "toolbar");
  toolbar.setAttribute("aria-label", "Glyph editing tools");
  const specs: Array<ToolButtonSpec> = Array.of(
    { tool: "edit", label: "Edit", shortcut: "V", title: "Edit points (V or A)", disabled: false },
    { tool: "pen", label: "Pen", shortcut: "P", title: "Pen tool (P)", disabled: false },
    { tool: "knife", label: "Knife", shortcut: "J", title: "Knife tool (J)", disabled: false },
    { tool: "scissors", label: "Scissors", shortcut: "Q", title: "Scissors tool (Q)", disabled: false },
    { tool: "measure", label: "Measure", shortcut: "L", title: "Measure tool (L)", disabled: false },
    { tool: "text", label: "Text", shortcut: "T", title: "Text proof tool (T)", disabled: false },
    { tool: "ellipse", label: "Ellipse", shortcut: "O", title: "Ellipse tool (O)", disabled: false },
    { tool: "hand", label: "Hand", shortcut: "H", title: "Hand pan tool (H or Space)", disabled: false },
    { tool: "fit", label: "Fit", shortcut: "0", title: "Fit glyph view (0)", disabled: false },
  );
  for (const spec of specs) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "tool-button";
    button.dataset.tool = spec.tool;
    button.title = spec.title;
    button.disabled = spec.disabled;
    const label = document.createElement("span");
    label.textContent = spec.label;
    const shortcut = document.createElement("kbd");
    shortcut.textContent = spec.shortcut;
    button.append(label, shortcut);
    const tool = spec.tool;
    if (tool === "fit") {
      button.addEventListener("click", fitView);
    } else if (tool !== "planned") {
      button.addEventListener("click", () => {
        setTool(tool);
      });
    }
    toolbar.append(button);
  }
  const hint = document.createElement("span");
  hint.id = "tool-hint";
  hint.className = "tool-hint";
  toolbar.append(hint);
  const knifeModes = document.createElement("div");
  knifeModes.className = "knife-modes";
  knifeModes.style.display = "none";
  knifeModes.setAttribute("aria-label", "Knife modes");
  const modeSpecs: Array<{ mode: KnifeMode; label: string }> = Array.of(
    { mode: "add", label: "Add nodes" },
    { mode: "break", label: "Break contour" },
    { mode: "slice", label: "Slice contour" },
  );
  for (const spec of modeSpecs) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = spec.mode === knifeMode ? "tool-button knife-mode-button active" : "tool-button knife-mode-button";
    button.dataset.mode = spec.mode;
    button.textContent = spec.label;
    button.title = spec.label + " knife mode. Tap J to cycle.";
    button.addEventListener("click", () => {
      setTool("knife");
      setKnifeMode(spec.mode);
    });
    knifeModes.append(button);
  }
  toolbar.append(knifeModes);
  parent.insertBefore(toolbar, canvas);
}

function screenToFont(clientX: number, clientY: number): FontPoint {
  const currentTransform = transform;
  if (!currentTransform) {
    return { x: 0, y: 0 };
  }
  const rect = canvas.getBoundingClientRect();
  return {
    x: Math.round(((clientX - rect.left) - currentTransform.originX) / currentTransform.scale),
    y: Math.round((currentTransform.baselineY - (clientY - rect.top)) / currentTransform.scale),
  };
}

function fontToScreen(point: FontPoint): FontPoint {
  const currentTransform = transform;
  if (!currentTransform) {
    return { x: 0, y: 0 };
  }
  return {
    x: currentTransform.originX + point.x * currentTransform.scale,
    y: currentTransform.baselineY - point.y * currentTransform.scale,
  };
}

function pointAt(clientX: number, clientY: number): PointRef | null {
  if (!detail) {
    return null;
  }
  const rect = canvas.getBoundingClientRect();
  const localX = clientX - rect.left;
  const localY = clientY - rect.top;
  let best: PointRef | null = null;
  let bestDistance = 14;
  for (let contourIndex = 0; contourIndex < detail.contours.length; contourIndex += 1) {
    const contour = detail.contours.at(contourIndex);
    if (!contour) {
      continue;
    }
    for (let pointIndex = 0; pointIndex < contour.points.length; pointIndex += 1) {
      const point = contour.points.at(pointIndex);
      if (!point) {
        continue;
      }
      const screen = fontToScreen(point);
      const distance = Math.hypot(screen.x - localX, screen.y - localY);
      if (distance < bestDistance) {
        bestDistance = distance;
        best = { contourIndex, pointIndex };
      }
    }
  }
  return best;
}

function knifeModeLabel(mode: KnifeMode): string {
  return mode === "add" ? "Add nodes" : mode === "break" ? "Break contour" : "Slice contour";
}

function knifeModeHint(): string {
  if (knifeMode === "add") {
    return "Knife Add nodes: click a segment or drag a line across outlines. J cycles mode, Shift constrains, Shift-click a node duplicates it.";
  }
  if (knifeMode === "break") {
    return "Knife Break contour: drag across a contour once or twice to open it. J cycles mode, Shift constrains horizontal or vertical.";
  }
  return "Knife Slice contour: drag across a closed contour exactly twice to split it into closed contours. Shorter result is selected.";
}

function setKnifeMode(mode: KnifeMode): void {
  knifeMode = mode;
  document.querySelectorAll<HTMLButtonElement>(".knife-mode-button").forEach((button) => {
    button.classList.toggle("active", button.dataset.mode === mode);
  });
  setHint(knifeModeHint());
  draw();
}

function cycleKnifeMode(direction: number): void {
  const modes: Array<KnifeMode> = Array.of("add", "break", "slice");
  const index = modes.indexOf(knifeMode);
  const next = modes.at((index + direction + modes.length) % modes.length) as KnifeMode;
  setKnifeMode(next);
}

function snappedKnifePoint(event: PointerEvent, start?: FontPoint): FontPoint {
  let position = screenToFont(event.clientX, event.clientY);
  if (start && event.shiftKey) {
    if (Math.abs(position.x - start.x) >= Math.abs(position.y - start.y)) {
      position = { x: position.x, y: start.y };
    } else {
      position = { x: start.x, y: position.y };
    }
    return position;
  }
  const hit = pointAt(event.clientX, event.clientY);
  if (hit && detail) {
    const point = detail.contours.at(hit.contourIndex)?.points.at(hit.pointIndex);
    if (point) {
      return { x: point.x, y: point.y };
    }
  }
  const segment = segmentAt(event.clientX, event.clientY);
  return segment ? segment.point : position;
}

interface KnifeIntersection {
  contourIndex: number;
  point: FontPoint;
}

function knifeIntersections(start: FontPoint, end: FontPoint): Array<KnifeIntersection> {
  const hits: Array<KnifeIntersection> = new Array<KnifeIntersection>();
  if (!detail) {
    return hits;
  }
  const cutX = end.x - start.x;
  const cutY = end.y - start.y;
  for (let contourIndex = 0; contourIndex < detail.contours.length; contourIndex += 1) {
    const contour = detail.contours.at(contourIndex);
    if (!contour || contour.points.length < 2) {
      continue;
    }
    const segmentCount = contour.closed ? contour.points.length : contour.points.length - 1;
    for (let segment = 0; segment < segmentCount; segment += 1) {
      const a = contour.points.at(segment) as GlyphPoint;
      const b = contour.points.at((segment + 1) % contour.points.length) as GlyphPoint;
      const rx = b.x - a.x;
      const ry = b.y - a.y;
      const denominator = rx * cutY - ry * cutX;
      if (Math.abs(denominator) < 0.000001) {
        continue;
      }
      const qx = start.x - a.x;
      const qy = start.y - a.y;
      const t = (qx * cutY - qy * cutX) / denominator;
      const u = (qx * ry - qy * rx) / denominator;
      if (t < 0 || t > 1 || u < 0 || u > 1) {
        continue;
      }
      const point = { x: Math.round(a.x + t * rx), y: Math.round(a.y + t * ry) };
      if (!hits.some((hit) => hit.contourIndex === contourIndex
        && Math.hypot(hit.point.x - point.x, hit.point.y - point.y) < 2)) {
        hits.push({ contourIndex, point });
      }
    }
  }
  return hits;
}

interface SegmentHit {
  contourIndex: number;
  afterIndex: number;
  point: FontPoint;
}

function segmentAt(clientX: number, clientY: number): SegmentHit | null {
  if (!detail) {
    return null;
  }
  const rect = canvas.getBoundingClientRect();
  const localX = clientX - rect.left;
  const localY = clientY - rect.top;
  let best: SegmentHit | null = null;
  let bestDistance = 16;
  for (let contourIndex = 0; contourIndex < detail.contours.length; contourIndex += 1) {
    const contour = detail.contours.at(contourIndex);
    if (!contour || contour.points.length < 2) {
      continue;
    }
    const segmentCount = contour.closed ? contour.points.length : contour.points.length - 1;
    for (let afterIndex = 0; afterIndex < segmentCount; afterIndex += 1) {
      const a = contour.points.at(afterIndex) as GlyphPoint;
      const b = contour.points.at((afterIndex + 1) % contour.points.length) as GlyphPoint;
      const screenA = fontToScreen(a);
      const screenB = fontToScreen(b);
      const dx = screenB.x - screenA.x;
      const dy = screenB.y - screenA.y;
      const lengthSquared = dx * dx + dy * dy;
      const t = lengthSquared === 0
        ? 0
        : Math.max(0, Math.min(1, ((localX - screenA.x) * dx + (localY - screenA.y) * dy) / lengthSquared));
      const projectedX = screenA.x + t * dx;
      const projectedY = screenA.y + t * dy;
      const distance = Math.hypot(localX - projectedX, localY - projectedY);
      if (distance < bestDistance) {
        bestDistance = distance;
        best = {
          contourIndex,
          afterIndex,
          point: {
            x: Math.round(a.x + t * (b.x - a.x)),
            y: Math.round(a.y + t * (b.y - a.y)),
          },
        };
      }
    }
  }
  return best;
}

function applyDetail(json: string, hint: string): GlyphDetail {
  detail = JSON.parse(json) as GlyphDetail;
  refreshGlyphs(searchInput.value);
  refreshValidation();
  updateSelectedInfo();
  setHint(hint);
  draw();
  return detail;
}

function selectionRefs(): Array<PointRef> {
  if (selectedPoints.length > 0) {
    return selectedPoints;
  }
  return selectedPoint ? Array.of(selectedPoint) : new Array<PointRef>();
}

function isSelected(contourIndex: number, pointIndex: number): boolean {
  return selectionRefs().some(
    (ref) => ref.contourIndex === contourIndex && ref.pointIndex === pointIndex,
  );
}

function setSelection(refs: Array<PointRef>): void {
  selectedPoints = refs;
  selectedPoint = refs.at(refs.length - 1) ?? null;
  updateSelectedInfo();
  updateVectorPanel();
  draw();
}

function clearSelection(): void {
  selectedPoints = new Array<PointRef>();
  selectedPoint = null;
}

function pruneSelection(): void {
  if (!detail) {
    clearSelection();
    return;
  }
  selectedPoints = selectedPoints.filter((ref) => {
    const contour = detail?.contours.at(ref.contourIndex);
    return contour !== undefined && ref.pointIndex < contour.points.length;
  });
  if (selectedPoint) {
    const contour = detail.contours.at(selectedPoint.contourIndex);
    if (!contour || selectedPoint.pointIndex >= contour.points.length) {
      selectedPoint = selectedPoints.at(0) ?? null;
    }
  }
}

function selectionBoundsTs(): SelectionBounds | null {
  if (!detail) {
    return null;
  }
  let bounds: SelectionBounds | null = null;
  for (const ref of selectionRefs()) {
    const point = detail.contours.at(ref.contourIndex)?.points.at(ref.pointIndex);
    if (!point) {
      continue;
    }
    if (!bounds) {
      bounds = { xMin: point.x, yMin: point.y, xMax: point.x, yMax: point.y };
    } else {
      bounds.xMin = Math.min(bounds.xMin, point.x);
      bounds.yMin = Math.min(bounds.yMin, point.y);
      bounds.xMax = Math.max(bounds.xMax, point.x);
      bounds.yMax = Math.max(bounds.yMax, point.y);
    }
  }
  return bounds;
}

function refreshDiagnostics(): void {
  try {
    diagnosticsCache = JSON.parse(glyph_diagnostics(selectedId)) as GlyphDiagnostics;
  } catch {
    diagnosticsCache = null;
  }
  updateVectorPanel();
}

function updateVectorPanel(): void {
  const info = document.querySelector(".vector-selection-info");
  if (info) {
    const refs = selectionRefs();
    const bounds = selectionBoundsTs();
    let text = String(refs.length) + " selected";
    if (bounds) {
      text += " · x " + String(Math.round(bounds.xMin))
        + " to " + String(Math.round(bounds.xMax))
        + " · y " + String(Math.round(bounds.yMin))
        + " to " + String(Math.round(bounds.yMax));
    }
    info.textContent = text;
  }
  const diag = document.querySelector(".vector-diagnostics");
  if (diag) {
    if (!diagnosticsCache) {
      diag.textContent = "Diagnostics not loaded. Toggle comb or press G.";
    } else {
      const d = diagnosticsCache;
      diag.textContent = "extrema " + String(d.extrema_count)
        + " · inflections " + String(d.inflection_count)
        + " · tangent breaks " + String(d.tangent_breaks.length)
        + " · max handle ratio " + d.max_handle_ratio.toFixed(2)
        + " (1.00 is even)";
    }
  }
}

function runVectorOpWithRefs(
  op: string,
  params: Record<string, unknown>,
  refs: Array<PointRef>,
  hint: string,
  clearAfter = false,
): boolean {
  if (guardSourceEdit("Vector operation")) {
    return false;
  }
  params.points = refs.map((ref) => Array.of(ref.contourIndex, ref.pointIndex));
  try {
    applyDetail(vector_op(selectedId, op, JSON.stringify(params)), hint);
    if (clearAfter) {
      clearSelection();
      updateSelectedInfo();
    } else {
      pruneSelection();
    }
    if (showComb) {
      refreshDiagnostics();
    }
    updateVectorPanel();
    draw();
    return true;
  } catch (error) {
    try {
      detail = JSON.parse(glyph_detail(selectedId)) as GlyphDetail;
    } catch {
      detail = detail;
    }
    setHint(op + " failed: " + errorMessage(error));
    draw();
    return false;
  }
}

function runVectorOp(
  op: string,
  params: Record<string, unknown>,
  hint: string,
  clearAfter = false,
): boolean {
  return runVectorOpWithRefs(op, params, selectionRefs(), hint, clearAfter);
}

function leverNudge(dx: number, dy: number): void {
  const primary = selectedPoint ?? selectionRefs().at(0);
  if (!detail || !primary) {
    return;
  }
  const contour = detail.contours.at(primary.contourIndex);
  if (!contour || contour.points.length < 3) {
    return;
  }
  const count = contour.points.length;
  const neighbors = Array.of(
    { contourIndex: primary.contourIndex, pointIndex: (primary.pointIndex + count - 1) % count },
    { contourIndex: primary.contourIndex, pointIndex: (primary.pointIndex + 1) % count },
  );
  const moved = runVectorOpWithRefs(
    "move",
    { dx: dx / 2, dy: dy / 2 },
    neighbors,
    "Lever nudge: neighbors follow at half distance.",
  );
  if (moved) {
    runVectorOpWithRefs(
      "move",
      { dx, dy },
      Array.of(primary),
      "Lever nudge complete.",
    );
  }
}

function handlePositions(bounds: SelectionBounds): Array<{ id: string; x: number; y: number }> {
  const cx = (bounds.xMin + bounds.xMax) / 2;
  const cy = (bounds.yMin + bounds.yMax) / 2;
  return Array.of(
    { id: "nw", x: bounds.xMin, y: bounds.yMax },
    { id: "n", x: cx, y: bounds.yMax },
    { id: "ne", x: bounds.xMax, y: bounds.yMax },
    { id: "e", x: bounds.xMax, y: cy },
    { id: "se", x: bounds.xMax, y: bounds.yMin },
    { id: "s", x: cx, y: bounds.yMin },
    { id: "sw", x: bounds.xMin, y: bounds.yMin },
    { id: "w", x: bounds.xMin, y: cy },
  );
}

function handleAt(event: PointerEvent): string | null {
  const bounds = selectionBoundsTs();
  if (!bounds || selectionRefs().length === 0) {
    return null;
  }
  const rect = canvas.getBoundingClientRect();
  const mouseX = event.clientX - rect.left;
  const mouseY = event.clientY - rect.top;
  for (const handle of handlePositions(bounds)) {
    const screen = fontToScreen(handle);
    if (Math.hypot(screen.x - mouseX, screen.y - mouseY) < 10) {
      return handle.id;
    }
  }
  return null;
}

function commitPen(): void {
  if (guardSourceEdit("Pen contour")) {
    return;
  }
  const points = penPoints.filter((point, index) => {
    const previous = penPoints.at(index - 1);
    return index === 0 || !previous || previous.x !== point.x || previous.y !== point.y;
  });
  if (points.length < 3) {
    setHint("Pen needs at least three points to close a contour.");
    return;
  }
  try {
    const json = add_contour(
      selectedId,
      JSON.stringify(points.map((point) => ({ x: point.x, y: point.y, kind: "Corner" }))),
      true,
    );
    penPoints = new Array<FontPoint>();
    penHover = null;
    const updated = applyDetail(json, "Pen contour added. Edit points with V or draw another contour.");
    selectedPoint = { contourIndex: updated.contours.length - 1, pointIndex: 0 };
    updateSelectedInfo();
    draw();
  } catch (error) {
    setHint("Pen failed: " + errorMessage(error));
  }
}

function commitEllipse(): void {
  if (guardSourceEdit("Ellipse contour")) {
    ellipseDrag = null;
    draw();
    return;
  }
  if (!ellipseDrag) {
    return;
  }
  const start = ellipseDrag.start;
  const current = ellipseDrag.current;
  ellipseDrag = null;
  if (Math.abs(current.x - start.x) < 10 || Math.abs(current.y - start.y) < 10) {
    setHint("Ellipse drag was too small.");
    draw();
    return;
  }
  try {
    const json = add_ellipse(
      selectedId,
      Math.min(start.x, current.x),
      Math.min(start.y, current.y),
      Math.max(start.x, current.x),
      Math.max(start.y, current.y),
    );
    const updated = applyDetail(json, "Ellipse contour added with smooth points and off-curve handles.");
    selectedPoint = { contourIndex: updated.contours.length - 1, pointIndex: 0 };
    updateSelectedInfo();
    draw();
  } catch (error) {
    setHint("Ellipse failed: " + errorMessage(error));
    draw();
  }
}

function commitMove(
  contourIndex: number,
  pointIndex: number,
  to: FontPoint,
  from?: FontPoint,
  record = true,
): GlyphDetail | null {
  if (!detail) {
    return null;
  }
  if (guardSourceEdit("Move point")) {
    detail = JSON.parse(glyph_detail(selectedId)) as GlyphDetail;
    updateSelectedInfo();
    draw();
    return null;
  }
  const point = detail.contours.at(contourIndex)?.points.at(pointIndex);
  if (!point) {
    throw new Error("point does not exist");
  }
  const start = from ?? { x: point.x, y: point.y };
  if (start.x === to.x && start.y === to.y) {
    updateSelectedInfo();
    draw();
    return detail;
  }
  detail = JSON.parse(
    move_point(selectedId, contourIndex, pointIndex, to.x, to.y),
  ) as GlyphDetail;
  selectedPoint = { contourIndex, pointIndex };
  if (record) {
    undoStack.push({ glyphId: selectedId, contourIndex, pointIndex, from: start, to });
    redoStack.length = 0;
  }
  updateSelectedInfo();
  draw();
  return detail;
}

function applyMoveCommand(command: MoveCommand, target: FontPoint): GlyphDetail {
  if (selectedId !== command.glyphId) {
    selectGlyph(command.glyphId);
  }
  detail = JSON.parse(
    move_point(command.glyphId, command.contourIndex, command.pointIndex, target.x, target.y),
  ) as GlyphDetail;
  selectedPoint = { contourIndex: command.contourIndex, pointIndex: command.pointIndex };
  updateSelectedInfo();
  draw();
  return detail;
}

function undoMove(): GlyphDetail | null {
  if (guardSourceEdit("Undo")) {
    return detail;
  }
  const command = undoStack.pop();
  if (!command) {
    setHint("Nothing to undo.");
    return detail;
  }
  const updated = applyMoveCommand(command, command.from);
  redoStack.push(command);
  setHint("Undid point move.");
  return updated;
}

function redoMove(): GlyphDetail | null {
  if (guardSourceEdit("Redo")) {
    return detail;
  }
  const command = redoStack.pop();
  if (!command) {
    setHint("Nothing to redo.");
    return detail;
  }
  const updated = applyMoveCommand(command, command.to);
  undoStack.push(command);
  setHint("Redid point move.");
  return updated;
}

function nudgeSelected(dx: number, dy: number): void {
  if (!detail || selectionRefs().length === 0) {
    return;
  }
  const power = Math.abs(dx) > 1 || Math.abs(dy) > 1;
  runVectorOp(
    "move",
    { dx, dy },
    (power ? "Power Nudge " : "Nudge ")
      + String(selectionRefs().length) + " points by "
      + String(dx) + ", " + String(dy) + ".",
  );
}

createWorkflowBar();
createToolbar();
createBackdropControls();
createEditorTabs();
setTool("edit");
syncBackdropControls();

canvas.addEventListener("pointerdown", (event: PointerEvent) => {
  canvas.setPointerCapture(event.pointerId);
  if (activeTool === "hand" || event.button === 1) {
    panDrag = { startX: event.clientX, startY: event.clientY, panX, panY };
    canvas.style.cursor = "grabbing";
    return;
  }
  if (event.button !== 0) {
    return;
  }
  if (activeTool === "measure") {
    measureStart = screenToFont(event.clientX, event.clientY);
    measureEnd = measureStart;
    draw();
    return;
  }
  if (
    (activeTool === "pen" || activeTool === "ellipse"
      || activeTool === "knife" || activeTool === "scissors")
    && guardSourceEdit("This tool")
  ) {
    draw();
    return;
  }
  if (activeTool === "pen") {
    const position = screenToFont(event.clientX, event.clientY);
    const first = penPoints.at(0);
    if (first && penPoints.length >= 3) {
      const rect = canvas.getBoundingClientRect();
      const screen = fontToScreen(first);
      if (Math.hypot(screen.x - (event.clientX - rect.left), screen.y - (event.clientY - rect.top)) < 14) {
        commitPen();
        return;
      }
    }
    penPoints.push(position);
    penHover = position;
    setHint("Pen point " + String(penPoints.length) + " at " + String(position.x) + ", " + String(position.y) + ". Enter closes.");
    draw();
    return;
  }
  if (activeTool === "ellipse") {
    const position = screenToFont(event.clientX, event.clientY);
    ellipseDrag = { start: position, current: position };
    draw();
    return;
  }
  if (activeTool === "knife") {
    const hit = pointAt(event.clientX, event.clientY);
    if (hit && event.shiftKey && detail) {
      const point = detail.contours.at(hit.contourIndex)?.points.at(hit.pointIndex);
      if (point) {
        try {
          applyDetail(
            insert_point(selectedId, hit.contourIndex, hit.pointIndex, point.x, point.y),
            "Knife duplicated node at " + String(point.x) + ", " + String(point.y) + ".",
          );
          selectedPoint = { contourIndex: hit.contourIndex, pointIndex: hit.pointIndex + 1 };
          updateSelectedInfo();
          draw();
        } catch (error) {
          setHint("Knife duplicate failed: " + errorMessage(error));
        }
        return;
      }
    }
    const position = snappedKnifePoint(event);
    knifeDrag = { start: position, current: position };
    draw();
    return;
  }
  if (activeTool === "scissors") {
    const hit = pointAt(event.clientX, event.clientY);
    try {
      if (hit && event.shiftKey) {
        selectedPoint = null;
        applyDetail(
          delete_point(selectedId, hit.contourIndex, hit.pointIndex),
          "Scissors deleted the selected point.",
        );
      } else if (hit) {
        selectedPoint = null;
        applyDetail(
          cut_contour(selectedId, hit.contourIndex, hit.pointIndex),
          "Scissors cut the contour open at that point.",
        );
      } else {
        const segment = segmentAt(event.clientX, event.clientY);
        if (!segment) {
          setHint("Scissors found no point or segment within reach.");
          return;
        }
        detail = JSON.parse(
          insert_point(selectedId, segment.contourIndex, segment.afterIndex, segment.point.x, segment.point.y),
        ) as GlyphDetail;
        selectedPoint = null;
        applyDetail(
          cut_contour(selectedId, segment.contourIndex, segment.afterIndex + 1),
          "Scissors inserted a point and cut the contour open there.",
        );
      }
    } catch (error) {
      setHint("Scissors failed: " + errorMessage(error));
    }
    return;
  }
  if (activeTool === "text") {
    textOrigin = screenToFont(event.clientX, event.clientY);
    setHint("Text proof origin " + String(textOrigin.x) + ", " + String(textOrigin.y) + ". Type to proof spacing.");
    draw();
    return;
  }
  const position = screenToFont(event.clientX, event.clientY);
  const handle = handleAt(event);
  if (handle) {
    if (guardSourceEdit("Transform selection")) {
      draw();
      return;
    }
    const bounds = selectionBoundsTs();
    if (bounds) {
      transformDrag = { handle, start: position, current: position, bounds };
      draw();
      return;
    }
  }
  const hit = pointAt(event.clientX, event.clientY);
  if (hit && event.shiftKey) {
    const before = selectionRefs();
    const refs = before.filter(
      (ref) => ref.contourIndex !== hit.contourIndex || ref.pointIndex !== hit.pointIndex,
    );
    if (refs.length === before.length) {
      refs.push(hit);
    }
    setSelection(refs);
    setHint(String(refs.length) + " points selected. Shift+click toggles points.");
    return;
  }
  if (hit && detail) {
    if (!isSelected(hit.contourIndex, hit.pointIndex)) {
      selectedPoints = Array.of(hit);
    }
    selectedPoint = hit;
    const point = detail.contours.at(hit.contourIndex)?.points.at(hit.pointIndex);
    if (point && !deltaPreviewActive()) {
      dragPoint = { ...hit, from: { x: point.x, y: point.y }, moved: false };
    } else if (point) {
      guardSourceEdit("Drag point");
    }
  } else if (backdrop && backdrop.visible && !backdrop.locked && event.altKey) {
    backdropDrag = {
      start: position,
      offsetX: backdrop.offsetX,
      offsetY: backdrop.offsetY,
    };
    setHint("Dragging backdrop alignment. Lock it when aligned to baseline and x-height.");
  } else {
    const bounds = selectionBoundsTs();
    if (bounds && selectionRefs().length > 1
      && position.x >= bounds.xMin && position.x <= bounds.xMax
      && position.y >= bounds.yMin && position.y <= bounds.yMax) {
      if (!guardSourceEdit("Move selection")) {
        transformDrag = { handle: "move", start: position, current: position, bounds };
      }
    } else {
      marqueeDrag = { start: position, current: position, additive: event.shiftKey };
    }
  }
  updateSelectedInfo();
  draw();
});

canvas.addEventListener("pointermove", (event: PointerEvent) => {
  if (panDrag) {
    panX = panDrag.panX + event.clientX - panDrag.startX;
    panY = panDrag.panY + event.clientY - panDrag.startY;
    draw();
    return;
  }
  if (activeTool === "measure" && measureStart && event.buttons > 0) {
    measureEnd = screenToFont(event.clientX, event.clientY);
    draw();
    return;
  }
  if (activeTool === "pen" && penPoints.length > 0) {
    penHover = screenToFont(event.clientX, event.clientY);
    draw();
    return;
  }
  if (activeTool === "knife" && knifeDrag) {
    knifeDrag.current = snappedKnifePoint(event, knifeDrag.start);
    const hits = knifeIntersections(knifeDrag.start, knifeDrag.current);
    const contours = new Set(hits.map((hit) => hit.contourIndex));
    if (contours.size > 1) {
      setHint("Warning: knife line crosses " + String(contours.size) + " contours with "
        + String(hits.length) + " crossings.");
    } else {
      setHint(knifeModeLabel(knifeMode) + ": " + String(hits.length) + " crossings. Release to cut.");
    }
    draw();
    return;
  }
  if (activeTool === "ellipse" && ellipseDrag) {
    const position = screenToFont(event.clientX, event.clientY);
    if (event.shiftKey) {
      const size = Math.max(
        Math.abs(position.x - ellipseDrag.start.x),
        Math.abs(position.y - ellipseDrag.start.y),
      );
      ellipseDrag.current = {
        x: ellipseDrag.start.x + (position.x < ellipseDrag.start.x ? -size : size),
        y: ellipseDrag.start.y + (position.y < ellipseDrag.start.y ? -size : size),
      };
    } else {
      ellipseDrag.current = position;
    }
    draw();
    return;
  }
  if (backdropDrag && backdrop) {
    const position = screenToFont(event.clientX, event.clientY);
    backdrop.offsetX = backdropDrag.offsetX + position.x - backdropDrag.start.x;
    backdrop.offsetY = backdropDrag.offsetY + position.y - backdropDrag.start.y;
    syncBackdropControls();
    draw();
    return;
  }
  if (marqueeDrag) {
    marqueeDrag.current = screenToFont(event.clientX, event.clientY);
    draw();
    return;
  }
  if (transformDrag) {
    transformDrag.current = screenToFont(event.clientX, event.clientY);
    draw();
    return;
  }
  if (dragPoint && detail) {
    const position = screenToFont(event.clientX, event.clientY);
    const point = detail.contours.at(dragPoint.contourIndex)
      ?.points.at(dragPoint.pointIndex);
    if (point) {
      point.x = position.x;
      point.y = position.y;
      dragPoint.moved = position.x !== dragPoint.from.x || position.y !== dragPoint.from.y;
      updateSelectedInfo();
      draw();
    }
    return;
  }
  if (activeTool === "edit") {
    const nextHover = pointAt(event.clientX, event.clientY);
    const changed = (hoverPoint === null) !== (nextHover === null)
      || hoverPoint?.contourIndex !== nextHover?.contourIndex
      || hoverPoint?.pointIndex !== nextHover?.pointIndex;
    hoverPoint = nextHover;
    canvas.style.cursor = nextHover ? "pointer" : "default";
    if (changed) {
      draw();
    }
  }
});

canvas.addEventListener("pointerup", (event: PointerEvent) => {
  if (panDrag) {
    panDrag = null;
    canvas.style.cursor = activeTool === "hand" ? "grab" : "default";
    return;
  }
  if (activeTool === "measure" && measureStart) {
    measureEnd = screenToFont(event.clientX, event.clientY);
    draw();
    return;
  }
  if (activeTool === "knife" && knifeDrag) {
    const drag = knifeDrag;
    knifeDrag = null;
    const distance = Math.hypot(drag.current.x - drag.start.x, drag.current.y - drag.start.y);
    try {
      if (distance < 8) {
        if (knifeMode === "slice") {
          setHint("Slice contour needs a drag across a closed contour exactly twice.");
          draw();
          return;
        }
        const segment = segmentAt(event.clientX, event.clientY);
        if (!segment) {
          setHint("Knife found no segment within reach. Click closer to an outline segment.");
          draw();
          return;
        }
        if (knifeMode === "add") {
          const updated = applyDetail(
            insert_point(selectedId, segment.contourIndex, segment.afterIndex, segment.point.x, segment.point.y),
            "Knife inserted a point at " + String(segment.point.x) + ", " + String(segment.point.y) + ".",
          );
          selectedPoint = {
            contourIndex: segment.contourIndex,
            pointIndex: Math.min(segment.afterIndex + 1, (updated.contours.at(segment.contourIndex)?.points.length ?? 1) - 1),
          };
        } else {
          detail = JSON.parse(
            insert_point(selectedId, segment.contourIndex, segment.afterIndex, segment.point.x, segment.point.y),
          ) as GlyphDetail;
          selectedPoint = null;
          applyDetail(
            cut_contour(selectedId, segment.contourIndex, segment.afterIndex + 1),
            "Knife Break contour opened the contour at " + String(segment.point.x) + ", " + String(segment.point.y) + ".",
          );
        }
        updateSelectedInfo();
        draw();
        return;
      }
      const result = JSON.parse(
        slice_line(selectedId, drag.start.x, drag.start.y, drag.current.x, drag.current.y, knifeMode),
      ) as { detail: GlyphDetail; selected_contour: number };
      detail = result.detail;
      refreshGlyphs(searchInput.value);
      selectedPoint = { contourIndex: result.selected_contour, pointIndex: 0 };
      updateSelectedInfo();
      setHint("Knife " + knifeModeLabel(knifeMode) + " complete. Selected contour "
        + String(result.selected_contour) + ".");
      draw();
    } catch (error) {
      setHint("Knife " + knifeModeLabel(knifeMode) + " failed: " + errorMessage(error));
      draw();
    }
    return;
  }
  if (activeTool === "ellipse" && ellipseDrag) {
    commitEllipse();
    return;
  }
  if (marqueeDrag) {
    const drag = marqueeDrag;
    marqueeDrag = null;
    const xMin = Math.min(drag.start.x, drag.current.x);
    const xMax = Math.max(drag.start.x, drag.current.x);
    const yMin = Math.min(drag.start.y, drag.current.y);
    const yMax = Math.max(drag.start.y, drag.current.y);
    const refs = drag.additive ? selectionRefs().slice() : new Array<PointRef>();
    if (detail && (xMax - xMin > 2 || yMax - yMin > 2)) {
      for (let c = 0; c < detail.contours.length; c += 1) {
        const contour = detail.contours.at(c);
        if (!contour) {
          continue;
        }
        for (let i = 0; i < contour.points.length; i += 1) {
          const point = contour.points.at(i);
          if (point && point.x >= xMin && point.x <= xMax
            && point.y >= yMin && point.y <= yMax
            && !refs.some((ref) => ref.contourIndex === c && ref.pointIndex === i)) {
            refs.push({ contourIndex: c, pointIndex: i });
          }
        }
      }
    }
    setSelection(refs);
    setHint(String(refs.length) + " points selected. Drag handles or use the Vector tab.");
    return;
  }
  if (transformDrag) {
    const drag = transformDrag;
    transformDrag = null;
    const dx = drag.current.x - drag.start.x;
    const dy = drag.current.y - drag.start.y;
    if (dx === 0 && dy === 0) {
      draw();
      return;
    }
    if (drag.handle === "move") {
      runVectorOp("move", { dx, dy }, "Selection moved.");
      return;
    }
    const b = drag.bounds;
    const width = Math.max(1, b.xMax - b.xMin);
    const height = Math.max(1, b.yMax - b.yMin);
    let sx = 1;
    let sy = 1;
    let cx = (b.xMin + b.xMax) / 2;
    let cy = (b.yMin + b.yMax) / 2;
    if (drag.handle.includes("e")) {
      sx = (drag.current.x - b.xMin) / width;
      cx = b.xMin;
    }
    if (drag.handle.includes("w")) {
      sx = (b.xMax - drag.current.x) / width;
      cx = b.xMax;
    }
    if (drag.handle.includes("n")) {
      sy = (drag.current.y - b.yMin) / height;
      cy = b.yMin;
    }
    if (drag.handle.includes("s")) {
      sy = (b.yMax - drag.current.y) / height;
      cy = b.yMax;
    }
    if (sx <= 0.01 || sy <= 0.01) {
      setHint("Scale drag was too small or crossed the opposite edge.");
      draw();
      return;
    }
    runVectorOp(
      "scale",
      { sx, sy, cx, cy },
      "Selection scaled x" + sx.toFixed(2) + " y" + sy.toFixed(2) + ".",
    );
    return;
  }
  if (backdropDrag) {
    backdropDrag = null;
    syncBackdropControls();
    draw();
    return;
  }
  if (dragPoint && detail) {
    const drag = dragPoint;
    const point = detail.contours.at(drag.contourIndex)?.points.at(drag.pointIndex);
    dragPoint = null;
    if (point && drag.moved && selectionRefs().length > 1) {
      runVectorOp(
        "move",
        { dx: point.x - drag.from.x, dy: point.y - drag.from.y },
        String(selectionRefs().length) + " points moved.",
      );
    } else if (point && drag.moved) {
      commitMove(drag.contourIndex, drag.pointIndex, { x: point.x, y: point.y }, drag.from);
    } else {
      draw();
    }
  }
});

canvas.addEventListener("pointercancel", () => {
  if (dragPoint && detail) {
    const point = detail.contours.at(dragPoint.contourIndex)
      ?.points.at(dragPoint.pointIndex);
    if (point) {
      point.x = dragPoint.from.x;
      point.y = dragPoint.from.y;
    }
  }
  dragPoint = null;
  panDrag = null;
  updateSelectedInfo();
  draw();
});

canvas.addEventListener("dblclick", () => {
  if (activeTool === "pen") {
    commitPen();
  }
});

canvas.addEventListener("wheel", (event: WheelEvent) => {
  const currentTransform = transform;
  if (!currentTransform) {
    return;
  }
  event.preventDefault();
  const rect = canvas.getBoundingClientRect();
  const mouseX = event.clientX - rect.left;
  const mouseY = event.clientY - rect.top;
  const fontX = (mouseX - currentTransform.originX) / currentTransform.scale;
  const fontY = (currentTransform.baselineY - mouseY) / currentTransform.scale;
  const factor = Math.exp(-event.deltaY * 0.001);
  const nextZoom = Math.min(8, Math.max(0.25, zoom * factor));
  if (nextZoom === zoom) {
    return;
  }
  const nextScale = currentTransform.scale * (nextZoom / zoom);
  const desiredOriginX = mouseX - fontX * nextScale;
  const desiredBaselineY = mouseY + fontY * nextScale;
  const nextBaseOriginX = (currentTransform.width - currentTransform.contentWidth * nextScale) / 2
    - currentTransform.contentLeft * nextScale;
  panX = desiredOriginX - nextBaseOriginX;
  panY = desiredBaselineY - currentTransform.height * 0.72;
  zoom = nextZoom;
  draw();
}, { passive: false });

window.addEventListener("keydown", (event: KeyboardEvent) => {
  const target = event.target instanceof HTMLElement ? event.target : null;
  const typing = target !== null
    && (target.tagName === "INPUT" || target.tagName === "TEXTAREA"
      || target.tagName === "SELECT" || target.isContentEditable);
  if (typing) {
    if (event.key === "Escape") {
      target.blur();
    }
    return;
  }
  const lower = event.key.toLowerCase();
  const modifier = event.metaKey || event.ctrlKey;
  if (modifier && lower === "z") {
    event.preventDefault();
    if (event.shiftKey) {
      redoMove();
    } else {
      undoMove();
    }
    return;
  }
  if (modifier && lower === "y") {
    event.preventDefault();
    redoMove();
    return;
  }
  if (event.altKey && !modifier) {
    const stages = Array.of(
      "concept",
      "digitize",
      "extend",
      "spacing",
      "features",
      "proof",
      "export",
    );
    const stageIndex = Number(event.key) - 1;
    const stage = stageIndex >= 0 && stageIndex < stages.length
      ? stages.at(stageIndex)
      : undefined;
    if (stage) {
      event.preventDefault();
      setWorkflowStage(stage);
      return;
    }
  }
  if (event.altKey && !modifier && event.key.startsWith("Arrow")) {
    event.preventDefault();
    const step = event.shiftKey ? 10 : 1;
    const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
    const dy = event.key === "ArrowDown" ? -step : event.key === "ArrowUp" ? step : 0;
    leverNudge(dx, dy);
    return;
  }
  if (modifier || event.altKey) {
    return;
  }
  if (activeTool === "text") {
    if (event.key === "Escape") {
      setTool("edit");
    } else if (event.key === "Backspace") {
      event.preventDefault();
      textProof = textProof.slice(0, -1);
      setHint("Text proof: " + (textProof || "(empty)"));
      draw();
    } else if (event.key.length === 1) {
      event.preventDefault();
      textProof += event.key;
      setHint("Text proof: " + textProof);
      draw();
    }
    return;
  }
  if (event.code === "Space" && !event.repeat) {
    event.preventDefault();
    previousTool = activeTool;
    setTool("hand");
    return;
  }
  if (lower === "v" || lower === "a") {
    setTool("edit");
    return;
  }
  if (lower === "l") {
    setTool("measure");
    return;
  }
  if (lower === "h") {
    setTool("hand");
    return;
  }
  if (event.key === "0") {
    fitView();
    return;
  }
  if (event.key === "/") {
    event.preventDefault();
    searchInput.focus();
    searchInput.select();
    return;
  }
  if (lower === "g") {
    showComb = !showComb;
    if (showComb) {
      refreshDiagnostics();
    }
    setHint(showComb
      ? "Curvature comb on. Magenta teeth show curvature, red X marks tangent breaks."
      : "Curvature comb off.");
    updateVectorPanel();
    draw();
    return;
  }
  if (lower === "f") {
    outlineOnly = !outlineOnly;
    syncFillControls();
    setHint(outlineOnly ? "Outline-only view. Press F to restore fill." : "Glyph fill shown.");
    draw();
    return;
  }
  if (lower === "b") {
    if (event.shiftKey) {
      backdropFileInput?.click();
    } else if (backdrop) {
      backdrop.visible = !backdrop.visible;
      syncBackdropControls();
      setHint(backdrop.visible ? "Backdrop shown." : "Backdrop hidden.");
      draw();
    } else {
      setHint("No backdrop for this glyph. Shift+B uploads a sketch image.");
    }
    return;
  }
  if (activeTool === "pen" && event.key === "Enter") {
    event.preventDefault();
    commitPen();
    return;
  }
  if (activeTool === "pen" && event.key === "Backspace") {
    event.preventDefault();
    penPoints.pop();
    setHint("Pen point removed. " + String(penPoints.length) + " points remain.");
    draw();
    return;
  }
  if (lower === "p") {
    setTool("pen");
    return;
  }
  if (lower === "j") {
    if (activeTool === "knife") {
      cycleKnifeMode(event.shiftKey ? -1 : 1);
    } else {
      setTool("knife");
      setKnifeMode(knifeMode);
    }
    return;
  }
  if (lower === "q") {
    setTool("scissors");
    return;
  }
  if (lower === "t") {
    setTool("text");
    return;
  }
  if (lower === "o") {
    setTool("ellipse");
    return;
  }
  if (event.key === "3") {
    setHint("Rectangle is not in the toolbar yet. Pen P and Ellipse O create contours now.");
    return;
  }
  if (event.key.startsWith("Arrow") && selectionRefs().length > 0) {
    event.preventDefault();
    const step = event.shiftKey ? 10 : 1;
    const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
    const dy = event.key === "ArrowDown" ? -step : event.key === "ArrowUp" ? step : 0;
    nudgeSelected(dx, dy);
    return;
  }
  if (event.key === "Escape") {
    if (activeTool === "pen" && penPoints.length > 0) {
      penPoints = new Array<FontPoint>();
      penHover = null;
      setHint("Pen contour cancelled.");
    } else if (activeTool === "ellipse" && ellipseDrag) {
      ellipseDrag = null;
      setHint("Ellipse cancelled.");
    } else if (dragPoint && detail) {
      const point = detail.contours.at(dragPoint.contourIndex)
        ?.points.at(dragPoint.pointIndex);
      if (point) {
        point.x = dragPoint.from.x;
        point.y = dragPoint.from.y;
      }
      dragPoint = null;
    } else if (measureStart) {
      measureStart = null;
      measureEnd = null;
    } else {
      clearSelection();
      marqueeDrag = null;
      transformDrag = null;
    }
    updateSelectedInfo();
    draw();
  }
});

window.addEventListener("keyup", (event: KeyboardEvent) => {
  if (event.code === "Space" && activeTool === "hand" && previousTool !== "hand") {
    setTool(previousTool);
  }
});

fileInput.addEventListener("change", () => {
  const file = fileInput.files?.item(0);
  if (file) {
    void openFile(file);
  }
});

window.addEventListener("dragover", (event: DragEvent) => {
  event.preventDefault();
  document.body.classList.add("drag-over");
});
window.addEventListener("dragleave", () => {
  document.body.classList.remove("drag-over");
});
window.addEventListener("drop", (event: DragEvent) => {
  event.preventDefault();
  document.body.classList.remove("drag-over");
  const file = event.dataTransfer?.files.item(0);
  if (file) {
    void openFile(file);
  }
});

searchInput.addEventListener("input", () => {
  refreshGlyphs(searchInput.value);
});
byId<HTMLButtonElement>("add-glyph").addEventListener("click", addGlyphFromForm);
byId<HTMLButtonElement>("reset-font").addEventListener("click", resetSample);
byId<HTMLButtonElement>("save-project").addEventListener("click", () => {
  void saveProject().catch((error: unknown) => {
    setText("project-status", errorMessage(error));
  });
});

async function loadWasm(): Promise<void> {
  try {
    await init();
    refreshSummary();
    refreshGlyphs("");
    selectGlyph(1);
    await restoreSelectedProject();
    await refreshPublishExplorer().catch((error: unknown) => {
      setText("publish-status", "Explorer failed: " + errorMessage(error));
    });
    setText("wasm-status", "WASM ready");
  } catch (error) {
    setText("wasm-status", "WASM failed");
    setText("wasm-note", errorMessage(error));
    console.error(error);
  }
}

void loadWasm();
new ResizeObserver(draw).observe(canvas);
draw();
