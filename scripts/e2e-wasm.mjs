import { readFile } from "node:fs/promises";
import {
  add_ellipse,
  add_glyph,
  add_master,
  current_font_summary,
  cut_contour,
  default_font_family,
  default_glyph_count,
  encode_default_font,
  export_extension,
  delete_point,
  delta_op,
  glyph_detail,
  glyph_diagnostics,
  insert_point,
  encode_current_font,
  export_current_font,
  import_font,
  load_project,
  move_point,
  initSync,
  normalize_tag,
  project_schema_version,
  reset_font,
  search_glyphs,
  set_active_master,
  validation_issue_count,
  validation_issues,
  vector_op,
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
assertEqual(project_schema_version(), 2, "schema version");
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
assertEqual(summary.designer, "SirFizX", "summary designer");
if (!summary.license.includes("MIT License")) {
  throw new Error("summary license missing MIT: " + summary.license);
}

const sigmaSearch = JSON.parse(search_glyphs("U+03A3", 10));
assertEqual(sigmaSearch.at(0).name, "Sigma", "search sigma");

const sigmaDetail = JSON.parse(glyph_detail(1));
if (sigmaDetail.contour_count < 1) {
  throw new Error("sigma detail missing contours");
}

const vectorPoints = Array.of(Array.of(0, 0), Array.of(0, 1), Array.of(0, 2));
function runVector(id, op, params) {
  params.points = vectorPoints;
  return JSON.parse(vector_op(id, op, JSON.stringify(params)));
}
function totalPoints(detail) {
  return detail.contours.reduce((sum, contour) => sum + contour.points.length, 0);
}
function runDelta(id, op, params) {
  return JSON.parse(delta_op(id, op, JSON.stringify(params)));
}
function contourWidth(contours) {
  let minX = Infinity;
  let maxX = -Infinity;
  for (const contour of contours) {
    for (const point of contour.points) {
      minX = Math.min(minX, point.x);
      maxX = Math.max(maxX, point.x);
    }
  }
  return maxX - minX;
}
function assertClose(actual, expected, tolerance, label) {
  if (Math.abs(actual - expected) > tolerance) {
    throw new Error(label + ": expected " + String(expected) + ", got " + String(actual));
  }
}

const sigmaDiag = JSON.parse(glyph_diagnostics(1));
if (typeof sigmaDiag.extrema_count !== "number") {
  throw new Error("sigma diagnostics missing extrema_count");
}
if (typeof sigmaDiag.inflection_count !== "number") {
  throw new Error("sigma diagnostics missing inflection_count");
}
if (!Array.isArray(sigmaDiag.comb) || !Array.isArray(sigmaDiag.tangent_breaks)) {
  throw new Error("sigma diagnostics missing comb or tangent_breaks");
}
const sigmaFirst = sigmaDetail.contours.at(0).points.at(0);
const sigmaMoved = runVector(1, "move", { dx: 5, dy: -3 });
assertEqual(sigmaMoved.contours.at(0).points.at(0).x, sigmaFirst.x + 5, "vector move x");
assertEqual(sigmaMoved.contours.at(0).points.at(0).y, sigmaFirst.y - 3, "vector move y");
const sigmaScaled = runVector(1, "scale", { sx: 1, sy: 1, cx: 0, cy: 0 });
assertEqual(sigmaScaled.contour_count, sigmaDetail.contour_count, "vector scale contours");
const sigmaRotated = runVector(1, "rotate", { degrees: 0 });
assertEqual(sigmaRotated.contour_count, sigmaDetail.contour_count, "vector rotate contours");
const sigmaSkewed = runVector(1, "skew", { x_degrees: 0, y_degrees: 0 });
assertEqual(sigmaSkewed.contour_count, sigmaDetail.contour_count, "vector skew contours");
const sigmaAligned = runVector(1, "align", { mode: "left" });
const alignedX = sigmaAligned.contours.at(0).points.at(0).x;
assertEqual(sigmaAligned.contours.at(0).points.at(1).x, alignedX, "vector align point 1");
assertEqual(sigmaAligned.contours.at(0).points.at(2).x, alignedX, "vector align point 2");
const sigmaDistributed = runVector(1, "distribute", { axis: "vertical" });
assertEqual(
  sigmaDistributed.contour_count,
  sigmaDetail.contour_count,
  "vector distribute contours",
);
const flipBeforeX = sigmaDistributed.contours.at(0).points.at(0).x;
runVector(1, "flip_horizontal", {});
const sigmaFlipped = runVector(1, "flip_horizontal", {});
if (Math.abs(sigmaFlipped.contours.at(0).points.at(0).x - flipBeforeX) > 0.001) {
  throw new Error("vector flip twice did not restore x");
}
runVector(1, "flip_vertical", {});
runVector(1, "flip_vertical", {});
const sigmaTension = runVector(1, "tension", { factor: 1.1 });
assertEqual(sigmaTension.contour_count, sigmaDetail.contour_count, "vector tension contours");
const sigmaKind = runVector(1, "set_kind", { contour: 0, point: 0, kind: "tangent" });
assertEqual(sigmaKind.contours.at(0).points.at(0).kind, "Tangent", "vector set kind");
const contourPointCount = sigmaKind.contours.at(0).points.length;
const sigmaReversed = runVector(1, "reverse", { contour: 0 });
assertEqual(
  sigmaReversed.contours.at(0).points.length,
  contourPointCount,
  "vector reverse point count",
);
const sigmaStart = runVector(1, "set_start", { contour: 0, point: 1 });
assertEqual(
  sigmaStart.contours.at(0).points.length,
  contourPointCount,
  "vector set start point count",
);
const pointsBeforeExtrema = totalPoints(sigmaStart);
const sigmaExtrema = runVector(1, "add_extrema", {});
if (totalPoints(sigmaExtrema) < pointsBeforeExtrema) {
  throw new Error("vector add extrema removed points");
}
const pointsBeforeInflections = totalPoints(sigmaExtrema);
const sigmaInflections = runVector(1, "add_inflections", {});
if (totalPoints(sigmaInflections) < pointsBeforeInflections) {
  throw new Error("vector add inflections removed points");
}
const sigmaEllipse = JSON.parse(add_ellipse(1, 80, 80, 340, 340));
assertEqual(
  sigmaEllipse.contour_count,
  sigmaInflections.contour_count + 1,
  "vector boolean setup contour count",
);
const sigmaBoolean = runVector(1, "boolean", {
  contour_a: 0,
  contour_b: sigmaEllipse.contour_count - 1,
  boolean_op: "union",
});
if (sigmaBoolean.contour_count < 1 || totalPoints(sigmaBoolean) < 3) {
  throw new Error("vector boolean union produced no usable contour");
}
const sigmaDiagAfter = JSON.parse(glyph_diagnostics(1));
if (!Array.isArray(sigmaDiagAfter.comb)) {
  throw new Error("sigma diagnostics after boolean missing comb");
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

const cffBytes = await readFile(
  new URL("../crates/sigma-codec/tests/fixtures/cff-test.otf", import.meta.url),
);
const cffSummary = JSON.parse(import_font(cffBytes, 0));
assertEqual(cffSummary.family, "Sigma CFF Test", "CFF family");
assertEqual(cffSummary.glyph_count, 3, "CFF glyph count");
assertEqual(cffSummary.source_format, "OpenType CFF", "CFF source format");
const cffSigma = JSON.parse(search_glyphs("U+03A3", 10)).at(0);
assertEqual(cffSigma.name, "Sigma", "CFF sigma search");
if (JSON.parse(glyph_detail(cffSigma.id)).contour_count < 1) {
  throw new Error("CFF sigma missing contours");
}
const cffDetail = JSON.parse(glyph_detail(cffSigma.id));
const cffDiag = JSON.parse(glyph_diagnostics(cffSigma.id));
if (typeof cffDiag.extrema_count !== "number" || !Array.isArray(cffDiag.comb)) {
  throw new Error("CFF sigma diagnostics missing extrema or comb");
}
const cffFirst = cffDetail.contours.at(0).points.at(0);
const cffMoved = runVector(cffSigma.id, "move", { dx: 2, dy: 2 });
assertEqual(cffMoved.contours.at(0).points.at(0).x, cffFirst.x + 2, "CFF vector move x");
assertEqual(cffMoved.contours.at(0).points.at(0).y, cffFirst.y + 2, "CFF vector move y");
const cffKind = runVector(cffSigma.id, "set_kind", {
  contour: 0,
  point: 0,
  kind: "tangent",
});
assertEqual(cffKind.contours.at(0).points.at(0).kind, "Tangent", "CFF vector set kind");
const cffPointsBeforeExtrema = totalPoints(cffKind);
const cffExtrema = runVector(cffSigma.id, "add_extrema", {});
if (totalPoints(cffExtrema) < cffPointsBeforeExtrema) {
  throw new Error("CFF vector add extrema removed points");
}
const cffPointsBeforeInflections = totalPoints(cffExtrema);
const cffInflections = runVector(cffSigma.id, "add_inflections", {});
if (totalPoints(cffInflections) < cffPointsBeforeInflections) {
  throw new Error("CFF vector add inflections removed points");
}
const cffDiagAfter = JSON.parse(glyph_diagnostics(cffSigma.id));
if (!Array.isArray(cffDiagAfter.tangent_breaks)) {
  throw new Error("CFF sigma diagnostics after vector ops missing tangent breaks");
}
const cffDeltaBefore = JSON.parse(glyph_detail(cffSigma.id));
assertEqual(cffDeltaBefore.delta_stack.layers.length, 0, "CFF Delta starts empty");
const cffSourceWidth = contourWidth(cffDeltaBefore.source_contours);
const cffDelta = runDelta(cffSigma.id, "add_layer", {
  master: 0,
  kind: "condense",
  scale_x: 0.8,
  scale_y: 1,
  degrees: 0,
  skew_x_degrees: 0,
  skew_y_degrees: 0,
  stem_compensation: 0.85,
  horizontal_correction: 1,
  enabled: true,
});
assertEqual(cffDelta.delta_stack.layers.length, 1, "CFF Delta layer count");
assertClose(
  contourWidth(cffDelta.source_contours),
  cffSourceWidth,
  0.001,
  "CFF Delta source width preserved",
);
if (!(contourWidth(cffDelta.transformed_contours) < cffSourceWidth)) {
  throw new Error("CFF Delta condense did not narrow transformed contours");
}
if (!("vertical" in cffDelta.stem_before) || !("horizontal" in cffDelta.stem_after)) {
  throw new Error("CFF Delta stem measurements missing");
}
const cffPreviewOff = runDelta(cffSigma.id, "set_preview", { master: 0, enabled: false });
assertClose(
  contourWidth(cffPreviewOff.contours),
  cffSourceWidth,
  0.001,
  "CFF Delta preview off shows source",
);
const cffReverted = runDelta(cffSigma.id, "revert", { master: 0 });
assertEqual(cffReverted.delta_stack.layers.length, 0, "CFF Delta revert clears stack");
assertClose(
  contourWidth(cffReverted.source_contours),
  cffSourceWidth,
  0.001,
  "CFF Delta revert source width",
);
reset_font();
assertEqual(
  JSON.parse(current_font_summary()).glyph_count,
  2,
  "reset after CFF import",
);

const added = JSON.parse(add_glyph("sigma", 0x03c3, 1));
assertEqual(added.codepoint_label, "U+03C3", "added glyph label");
assertEqual(
  JSON.parse(current_font_summary()).glyph_count,
  3,
  "glyph count after add",
);

const moved = JSON.parse(move_point(added.id, 0, 0, 123, 456));
assertEqual(moved.contours.at(0).points.at(0).x, 123, "moved point x");
assertEqual(moved.contours.at(0).points.at(0).y, 456, "moved point y");

const pointCountBeforeInsert = moved.contours.at(0).points.length;
const inserted = JSON.parse(insert_point(added.id, 0, 0, 140, 470));
assertEqual(inserted.contours.at(0).points.length, pointCountBeforeInsert + 1, "inserted point count");
assertEqual(inserted.contours.at(0).points.at(1).x, 140, "inserted point x");
assertEqual(inserted.contours.at(0).points.at(1).y, 470, "inserted point y");
const deleted = JSON.parse(delete_point(added.id, 0, 1));
assertEqual(deleted.contours.at(0).points.length, pointCountBeforeInsert, "deleted point count");
assertEqual(validation_issue_count(), 0, "validation after point edits");
assertEqual(JSON.parse(validation_issues()).length, 0, "validation issue list after point edits");

let moveError = "";
try {
  move_point(added.id, 999, 0, 0, 0);
} catch (error) {
  moveError = String(error);
}
if (!moveError.includes("contour 999 does not exist")) {
  throw new Error("invalid move error missing: " + moveError);
}

const savedProject = encode_current_font();
const loadedSummary = JSON.parse(load_project(savedProject));
assertEqual(loadedSummary.glyph_count, 3, "loaded project glyph count");
assertEqual(
  JSON.parse(glyph_detail(added.id)).contours.at(0).points.at(0).x,
  123,
  "loaded project moved point x",
);

const deltaBefore = JSON.parse(glyph_detail(added.id));
assertEqual(deltaBefore.delta_stack.layers.length, 0, "Delta starts empty");
assertEqual(loadedSummary.active_master, 0, "Delta active master starts at Regular");
assertEqual(loadedSummary.masters.length, 1, "Delta master count starts at one");
const deltaSourceWidth = contourWidth(deltaBefore.source_contours);
const deltaSourceFirst = deltaBefore.source_contours.at(0).points.at(0);
const deltaAdded = runDelta(added.id, "add_layer", {
  master: 0, kind: "condense", scale_x: 0.8, scale_y: 1, degrees: 0,
  skew_x_degrees: 0, skew_y_degrees: 0, stem_compensation: 0.85,
  horizontal_correction: 1, enabled: true,
});
assertEqual(deltaAdded.delta_stack.layers.length, 1, "Delta layer count");
assertEqual(deltaAdded.delta_stack.layers.at(0).kind, "Condense", "Delta condense kind");
assertEqual(deltaAdded.delta_stack.preview_enabled, true, "Delta preview starts on");
assertClose(contourWidth(deltaAdded.source_contours), deltaSourceWidth, 0.001, "Delta source width preserved");
if (!(contourWidth(deltaAdded.transformed_contours) < deltaSourceWidth)) {
  throw new Error("Delta condense did not narrow transformed contours");
}
assertClose(contourWidth(deltaAdded.contours), contourWidth(deltaAdded.transformed_contours), 0.001, "Delta preview shows transformed");
if (!("vertical" in deltaAdded.stem_before) || !("horizontal" in deltaAdded.stem_after)) {
  throw new Error("Delta stem measurements missing");
}
if (!(deltaAdded.delta_history.length >= 1)) {
  throw new Error("Delta history missing add layer entry");
}
const deltaPreviewOff = runDelta(added.id, "set_preview", { master: 0, enabled: false });
assertClose(contourWidth(deltaPreviewOff.contours), deltaSourceWidth, 0.001, "Delta preview off shows source");
const deltaPreviewOn = runDelta(added.id, "set_preview", { master: 0, enabled: true });
assertClose(contourWidth(deltaPreviewOn.contours), contourWidth(deltaPreviewOn.transformed_contours), 0.001, "Delta preview on shows transformed");

const deltaLayerId = deltaAdded.delta_stack.layers.at(0).id;
const deltaOptical = runDelta(added.id, "update_layer", {
  master: 0, id: deltaLayerId, kind: "optical_oblique",
  scale_x: 1, scale_y: 1, degrees: 12,
  skew_x_degrees: 0, skew_y_degrees: 0,
  stem_compensation: 0.85, horizontal_correction: 0.9, enabled: true,
});
assertEqual(deltaOptical.delta_stack.layers.at(0).kind, "OpticalOblique", "Delta optical oblique kind");
if (JSON.stringify(deltaOptical.transformed_contours) === JSON.stringify(deltaOptical.source_contours)) {
  throw new Error("Delta optical oblique did not transform contours");
}
const deltaToggledOff = runDelta(added.id, "toggle_layer", {
  master: 0, layer_id: deltaLayerId, enabled: false,
});
assertEqual(deltaToggledOff.delta_stack.layers.at(0).enabled, false, "Delta toggle off");
assertClose(contourWidth(deltaToggledOff.transformed_contours), deltaSourceWidth, 0.001, "Delta disabled layer width");
const deltaToggledOn = runDelta(added.id, "toggle_layer", {
  master: 0, layer_id: deltaLayerId, enabled: true,
});
assertEqual(deltaToggledOn.delta_stack.layers.at(0).enabled, true, "Delta toggle on");

const deltaCopiedTo = runDelta(added.id, "copy_to", { master: 0, target: 1 });
assertEqual(deltaCopiedTo.id, 1, "Delta copy to returns target glyph");
assertEqual(deltaCopiedTo.delta_stack.layers.length, 1, "Delta copy to layer count");
const deltaTargetReverted = runDelta(1, "revert", { master: 0 });
assertEqual(deltaTargetReverted.delta_stack.layers.length, 0, "Delta target revert");
const deltaCopiedFrom = runDelta(1, "copy_from", { master: 0, source: added.id });
assertEqual(deltaCopiedFrom.id, 1, "Delta copy from returns glyph");
assertEqual(deltaCopiedFrom.delta_stack.layers.length, 1, "Delta copy from layer count");
const deltaApplyWidth = contourWidth(deltaCopiedFrom.transformed_contours);
const deltaApplied = runDelta(1, "apply", { master: 0 });
assertEqual(deltaApplied.delta_stack.layers.length, 0, "Delta apply clears stack");
assertClose(contourWidth(deltaApplied.source_contours), deltaApplyWidth, 1, "Delta apply bakes width");

const expandedSummary = JSON.parse(add_master("Expanded"));
assertEqual(expandedSummary.masters.length, 2, "Delta master count after add");
const expandedMaster = expandedSummary.masters.find((master) => master.name === "Expanded");
if (!expandedMaster) {
  throw new Error("Expanded master missing after add_master");
}
const expandedActive = JSON.parse(set_active_master(expandedMaster.id));
assertEqual(expandedActive.active_master, expandedMaster.id, "Delta expanded master active");
const deltaMasterBefore = JSON.parse(glyph_detail(added.id));
assertEqual(deltaMasterBefore.active_master, expandedMaster.id, "Delta detail active master");
assertEqual(deltaMasterBefore.delta_stack.layers.length, 0, "Delta stack is per master");
const deltaExpanded = runDelta(added.id, "add_layer", {
  master: expandedMaster.id, kind: "expand", scale_x: 1.2, scale_y: 1, degrees: 0,
  skew_x_degrees: 0, skew_y_degrees: 0, stem_compensation: 0.85,
  horizontal_correction: 1, enabled: true,
});
if (!(contourWidth(deltaExpanded.transformed_contours) > deltaSourceWidth)) {
  throw new Error("Delta expand did not widen transformed contours");
}
const deltaExported = export_current_font("ttf");
assertEqual(deltaExported.at(0), 0, "Delta exported sfnt byte 0");
assertEqual(deltaExported.at(1), 1, "Delta exported sfnt byte 1");

const regularActive = JSON.parse(set_active_master(0));
assertEqual(regularActive.active_master, 0, "Delta Regular master active again");
const deltaRegular = JSON.parse(glyph_detail(added.id));
assertEqual(deltaRegular.delta_stack.layers.length, 1, "Delta Regular stack preserved");
assertEqual(deltaRegular.delta_stack.layers.at(0).kind, "OpticalOblique", "Delta Regular optical preserved");
const regularExported = export_current_font("ttf");
let deltaExportDiffers = deltaExported.length !== regularExported.length;
for (let index = 0; index < Math.min(deltaExported.length, regularExported.length); index += 1) {
  if (deltaExported.at(index) !== regularExported.at(index)) {
    deltaExportDiffers = true;
    break;
  }
}
if (!deltaExportDiffers) {
  throw new Error("Delta master export did not differ from Regular export");
}
const deltaReverted = runDelta(added.id, "revert", { master: 0 });
assertEqual(deltaReverted.delta_stack.layers.length, 0, "Delta revert clears stack");
assertEqual(deltaReverted.source_contours.at(0).points.at(0).x, deltaSourceFirst.x, "Delta revert source x");
assertEqual(deltaReverted.source_contours.at(0).points.at(0).y, deltaSourceFirst.y, "Delta revert source y");
assertEqual(validation_issue_count(), 0, "validation after Delta proof");

const badSchemaProject = savedProject.slice();
badSchemaProject[4] = 99;
badSchemaProject[5] = 0;
let schemaError = "";
try {
  load_project(badSchemaProject);
} catch (error) {
  schemaError = String(error);
}
if (!schemaError.includes("unsupported project schema 99")) {
  throw new Error("schema mismatch error missing: " + schemaError);
}
assertEqual(
  JSON.parse(current_font_summary()).glyph_count,
  3,
  "schema mismatch keeps current font",
);

const exported = export_current_font("ttf");
assertEqual(exported.at(0), 0, "exported sfnt byte 0");
assertEqual(exported.at(1), 1, "exported sfnt byte 1");
assertEqual(exported.at(2), 0, "exported sfnt byte 2");
assertEqual(exported.at(3), 0, "exported sfnt byte 3");
const tableCount = exported.at(4) * 256 + exported.at(5);
const tableTags = new Set();
for (let index = 0; index < tableCount; index += 1) {
  const offset = 12 + index * 16;
  tableTags.add(new TextDecoder().decode(exported.slice(offset, offset + 4)));
}
for (const tag of Array.of("OS/2", "cmap", "glyf", "head", "hhea", "hmtx", "loca", "maxp", "name", "post")) {
  if (!tableTags.has(tag)) {
    throw new Error("exported TTF missing table " + tag);
  }
}

let woff2Error = "";
try {
  export_current_font("woff2");
} catch (error) {
  woff2Error = String(error);
}
if (!woff2Error.includes("WOFF2 export is not implemented yet")) {
  throw new Error("woff2 export error missing: " + woff2Error);
}

let unknownFormatError = "";
try {
  export_current_font("svg");
} catch (error) {
  unknownFormatError = String(error);
}
if (!unknownFormatError.includes("unsupported export format: svg")) {
  throw new Error("unknown export format error missing: " + unknownFormatError);
}

const reimported = JSON.parse(import_font(exported, 0));
assertEqual(reimported.family, "Sigma Scholar", "reimported exported family");
assertEqual(reimported.glyph_count, 3, "reimported exported glyph count");
assertEqual(validation_issue_count(), 0, "validation after reimport");
JSON.parse(cut_contour(added.id, 0, 0));
assertEqual(validation_issue_count(), 1, "validation after cut contour");
const cutIssues = JSON.parse(validation_issues());
assertEqual(cutIssues.length, 1, "cut validation issue count");
if (!cutIssues.at(0).includes("open contour")) {
  throw new Error("cut validation issue missing: " + cutIssues.at(0));
}

console.log(
  "e2e wasm ok: version " + version()
    + ", project " + String(project.length) + " bytes"
    + ", exported ttf " + String(exported.length) + " bytes"
    + ", vector sample/import proof ok"
    + ", validation issues after cut " + String(validation_issue_count()),
);
