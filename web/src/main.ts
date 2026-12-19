import "./style.css";
import init, {
  default_font_family,
  default_font_style,
  default_glyph_count,
  default_units_per_em,
  encode_default_font,
  export_extension,
  normalize_tag,
  project_schema_version,
  validation_issue_count,
  version,
} from "./wasm-pkg/sigma_wasm.js";

const canvasElement = document.querySelector<HTMLCanvasElement>("#editor-canvas");
if (!canvasElement) {
  throw new Error("editor canvas not found");
}
const canvas: HTMLCanvasElement = canvasElement;

const contextElement = canvas.getContext("2d");
if (!contextElement) {
  throw new Error("2d canvas context not available");
}
const context: CanvasRenderingContext2D = contextElement;

let selectedGlyph = "Sigma";

const buttons = document.querySelectorAll<HTMLButtonElement>(".glyph-button");
buttons.forEach((button) => {
  button.addEventListener("click", () => {
    selectedGlyph = button.dataset.glyph ?? "Sigma";
    buttons.forEach((item) => item.classList.toggle("active", item === button));
    draw();
  });
});

function draw(): void {
  const rect = canvas.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(rect.width * ratio);
  canvas.height = Math.round(rect.height * ratio);
  context.setTransform(ratio, 0, 0, ratio, 0, 0);

  const width = rect.width;
  const height = rect.height;
  const scale = Math.min(width, height) / 1150;
  const originX = width * 0.28;
  const baselineY = height * 0.72;

  context.fillStyle = "#0b0e13";
  context.fillRect(0, 0, width, height);

  const guides = [
    { label: "ascender", value: 800 },
    { label: "cap height", value: 700 },
    { label: "x-height", value: 500 },
    { label: "baseline", value: 0 },
    { label: "descender", value: -200 },
  ];

  context.font = "12px Inter, ui-sans-serif, system-ui, sans-serif";
  context.textBaseline = "alphabetic";

  for (const guide of guides) {
    const y = baselineY - guide.value * scale;
    context.strokeStyle = guide.value === 0 ? "#38bdf8" : "#223041";
    context.lineWidth = guide.value === 0 ? 1.5 : 1;
    context.beginPath();
    context.moveTo(0, y);
    context.lineTo(width, y);
    context.stroke();
    context.fillStyle = "#8b96a5";
    context.fillText(guide.label, 16, y - 6);
  }

  context.strokeStyle = "#334155";
  context.setLineDash([6, 6]);
  for (const value of [0, 700]) {
    const x = originX + value * scale;
    context.beginPath();
    context.moveTo(x, 0);
    context.lineTo(x, height);
    context.stroke();
  }
  context.setLineDash([]);

  if (selectedGlyph === "Sigma") {
    context.fillStyle = "#f2f5f9";
    context.font = String(Math.round(760 * scale)) + "px Georgia, serif";
    context.fillText("Σ", originX + 40 * scale, baselineY);
  } else {
    const x = originX + 90 * scale;
    const y = baselineY - 700 * scale;
    const boxWidth = 520 * scale;
    const boxHeight = 700 * scale;
    context.strokeStyle = "#f2f5f9";
    context.lineWidth = 3;
    context.strokeRect(x, y, boxWidth, boxHeight);
    context.beginPath();
    context.moveTo(x, y);
    context.lineTo(x + boxWidth, y + boxHeight);
    context.moveTo(x + boxWidth, y);
    context.lineTo(x, y + boxHeight);
    context.stroke();
  }
}

function setText(id: string, value: string): void {
  const element = document.getElementById(id);
  if (element) {
    element.textContent = value;
  }
}

async function loadWasm(): Promise<void> {
  try {
    await init();
    setText("font-family", default_font_family());
    setText("font-style", default_font_style());
    setText("units-per-em", String(default_units_per_em()));
    const project = encode_default_font();
    const magic = new TextDecoder().decode(project.slice(0, 4));
    setText(
      "wasm-note",
      "sigma-wasm " + version()
        + " · schema " + String(project_schema_version())
        + " · " + String(default_glyph_count()) + " glyphs"
        + " · " + String(validation_issue_count()) + " validation issues"
        + " · project " + magic + " " + String(project.length) + " bytes"
        + " · tag " + normalize_tag("#Greek")
        + " · export ." + (export_extension("woff2") ?? "unknown"),
    );
    setText("wasm-status", "WASM ready");
  } catch (error) {
    setText("wasm-status", "WASM failed");
    setText("wasm-note", error instanceof Error ? error.message : String(error));
    console.error(error);
  }
}

void loadWasm();

new ResizeObserver(draw).observe(canvas);
draw();
