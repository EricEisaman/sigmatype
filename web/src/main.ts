import "./style.css";
import init, {
  add_glyph,
  current_font_summary,
  encode_current_font,
  glyph_detail,
  import_font,
  project_schema_version,
  reset_font,
  search_glyphs,
  version,
} from "./wasm-pkg/sigma_wasm.js";

interface Bounds {
  x_min: number;
  y_min: number;
  x_max: number;
  y_max: number;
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
}

interface SigmaTypeAgent {
  call(method: string, params?: Record<string, unknown>): Promise<unknown>;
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

let summary: FontSummary | null = null;
let glyphs: Array<GlyphSummary> = new Array<GlyphSummary>();
let selectedId = 1;
let detail: GlyphDetail | null = null;

function setText(id: string, value: string): void {
  byId<HTMLElement>(id).textContent = value;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function refreshSummary(summaryJson?: string): FontSummary {
  summary = JSON.parse(summaryJson ?? current_font_summary()) as FontSummary;
  setText("font-family", summary.family);
  setText("font-style", summary.style);
  setText("units-per-em", String(summary.units_per_em));
  setText("glyph-count", String(summary.glyph_count));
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
      : "Showing " + String(glyphs.length) + " glyphs.",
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
  setText(
    "selected-glyph-info",
    detail.name
      + (detail.codepoint_label ? " · " + detail.codepoint_label : "")
      + " · glyph " + String(detail.id)
      + " · advance " + String(detail.advance)
      + " · " + String(detail.contour_count) + " contours"
      + " · " + String(detail.point_count) + " points",
  );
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
  const scale = Math.min((width * 0.62) / contentWidth, (height * 0.72) / contentHeight);
  const originX = width * 0.3 - contentLeft * scale;
  const baselineY = height * 0.72;
  const mapX = (value: number): number => originX + value * scale;
  const mapY = (value: number): number => baselineY - value * scale;

  context.fillStyle = "#0b0e13";
  context.fillRect(0, 0, width, height);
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

  context.beginPath();
  for (const contour of detail.contours) {
    const points = contour.points;
    if (points.length === 0) {
      continue;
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
    context.moveTo(mapX(start.x), mapY(start.y));
    let index = 0;
    while (index < ordered.length) {
      const point = sequence.at(index) as GlyphPoint;
      const next = sequence.at(index + 1) as GlyphPoint;
      const after = sequence.at(index + 2);
      if (point.kind !== "OffCurve") {
        context.lineTo(mapX(point.x), mapY(point.y));
        index += 1;
      } else if (next.kind !== "OffCurve") {
        context.quadraticCurveTo(mapX(point.x), mapY(point.y), mapX(next.x), mapY(next.y));
        index += 2;
      } else if (after !== undefined && after.kind !== "OffCurve") {
        context.bezierCurveTo(
          mapX(point.x),
          mapY(point.y),
          mapX(next.x),
          mapY(next.y),
          mapX(after.x),
          mapY(after.y),
        );
        index += 3;
      } else {
        const implied = midpoint(point, next);
        context.quadraticCurveTo(
          mapX(point.x),
          mapY(point.y),
          mapX(implied.x),
          mapY(implied.y),
        );
        index += 1;
      }
    }
    context.closePath();
  }
  context.fillStyle = "#f2f5f9";
  context.fill("evenodd");
  context.strokeStyle = "#7dd3fc";
  context.lineWidth = 1.25;
  context.stroke();

  for (const contour of detail.contours) {
    for (const point of contour.points) {
      context.beginPath();
      context.arc(mapX(point.x), mapY(point.y), 3, 0, Math.PI * 2);
      if (point.kind === "OffCurve") {
        context.strokeStyle = "#fbbf24";
        context.stroke();
      } else {
        context.fillStyle = "#38bdf8";
        context.fill();
      }
    }
  }
}

async function openFile(file: File): Promise<void> {
  setText("import-status", "Opening " + file.name + "...");
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const opened = refreshSummary(import_font(bytes, 0));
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

function resetSample(): void {
  refreshSummary(reset_font());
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
    const opened = refreshSummary(
      import_font(base64ToBytes(stringParam(params, "data")), faceIndex),
    );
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
  if (method === "encode_project_base64") {
    return bytesToBase64(encode_current_font());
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

async function loadWasm(): Promise<void> {
  try {
    await init();
    refreshSummary();
    refreshGlyphs("");
    selectGlyph(1);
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
