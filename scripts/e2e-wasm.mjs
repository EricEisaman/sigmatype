import { readFile } from "node:fs/promises";
import {
  default_font_family,
  default_glyph_count,
  encode_default_font,
  export_extension,
  initSync,
  normalize_tag,
  project_schema_version,
  validation_issue_count,
  version,
} from "../web/src/wasm-pkg/sigma_wasm.js";

const wasmBytes = await readFile(
  new URL("../web/src/wasm-pkg/sigma_wasm_bg.wasm", import.meta.url),
);
initSync({ module: wasmBytes });

function assertEqual(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(label + ": expected " + String(expected) + ", got " + String(actual));
  }
}

assertEqual(version(), "0.1.0", "version");
assertEqual(project_schema_version(), 1, "schema version");
assertEqual(default_font_family(), "Sigma Scholar", "font family");
assertEqual(default_glyph_count(), 2, "glyph count");
assertEqual(validation_issue_count(), 0, "validation issues");
assertEqual(normalize_tag("#Greek"), "greek", "normalized tag");
assertEqual(export_extension("woff2"), "woff2", "export extension");

const project = encode_default_font();
const magic = new TextDecoder().decode(project.slice(0, 4));
assertEqual(magic, "SIGT", "project magic");
if (project.length <= 14) {
  throw new Error("project payload too short: " + String(project.length));
}

console.log("e2e wasm ok: version " + version() + ", project " + String(project.length) + " bytes");
