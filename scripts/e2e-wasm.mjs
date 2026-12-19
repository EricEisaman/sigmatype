import { readFile } from "node:fs/promises";
import {
  add_glyph,
  current_font_summary,
  default_font_family,
  default_glyph_count,
  encode_default_font,
  export_extension,
  glyph_detail,
  import_font,
  initSync,
  normalize_tag,
  project_schema_version,
  search_glyphs,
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

const summary = JSON.parse(current_font_summary());
assertEqual(summary.family, "Sigma Scholar", "summary family");
assertEqual(summary.glyph_count, 2, "summary glyph count");

const sigmaSearch = JSON.parse(search_glyphs("U+03A3", 10));
assertEqual(sigmaSearch.at(0).name, "Sigma", "search sigma");

const sigmaDetail = JSON.parse(glyph_detail(1));
if (sigmaDetail.contour_count < 1) {
  throw new Error("sigma detail missing contours");
}

let importError = "";
try {
  import_font(new TextEncoder().encode("nope"), 0);
} catch (error) {
  importError = String(error);
}
if (!importError.includes("unsupported font")) {
  throw new Error("invalid import error missing: " + importError);
}
assertEqual(
  JSON.parse(current_font_summary()).glyph_count,
  2,
  "failed import keeps current font",
);

const added = JSON.parse(add_glyph("sigma", 0x03c3, 1));
assertEqual(added.codepoint_label, "U+03C3", "added glyph label");
assertEqual(
  JSON.parse(current_font_summary()).glyph_count,
  3,
  "glyph count after add",
);

console.log("e2e wasm ok: version " + version() + ", project " + String(project.length) + " bytes");
