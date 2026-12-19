import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";

const root = new URL("../", import.meta.url);
const pkg = JSON.parse(await readFile(new URL("web/package.json", root), "utf8"));
const out = new URL("web/dist/agent/", root);
await mkdir(out, { recursive: true });
for (const name of ["sigma_wasm.js", "sigma_wasm_bg.wasm", "sigma_wasm.d.ts"]) {
  await copyFile(new URL("web/src/wasm-pkg/" + name, root), new URL(name, out));
}

const obj = (properties, required = []) => ({
  type: "object",
  properties,
  required,
  additionalProperties: false,
});
const tools = [
  { name: "get_font_summary", description: "Summary of the current font: family, style, metrics, glyph count, warnings.", inputSchema: obj({}) },
  { name: "search_glyphs", description: "Search glyphs by name, codepoint label, or unicode.", inputSchema: obj({ query: { type: "string" }, limit: { type: "number" } }) },
  { name: "get_glyph", description: "Glyph detail with contours by glyph id.", inputSchema: obj({ id: { type: "number" } }, ["id"]) },
  { name: "import_font_base64", description: "Import a TTF, OTF, or TTC font from base64 data. WOFF and WOFF2 return a structured error.", inputSchema: obj({ data: { type: "string" }, face_index: { type: "number" } }, ["data"]) },
  { name: "add_glyph", description: "Add a glyph by name and codepoint, optionally cloning an existing glyph id.", inputSchema: obj({ name: { type: "string" }, codepoint: { type: "number" }, clone_from: { type: "number" } }, ["name", "codepoint"]) },
  { name: "encode_project_base64", description: "Encode the current SigmaType project payload as base64.", inputSchema: obj({}) },
  { name: "export_font_base64", description: "Export real font bytes as base64. Format ttf is supported; other formats return a structured error.", inputSchema: obj({ format: { type: "string" } }) },
  { name: "validate_font", description: "Validation issue count and issue list for the current font.", inputSchema: obj({}) },
  { name: "reset_font", description: "Reset the session to the default Sigma Scholar font.", inputSchema: obj({}) },
];

const manifest = {
  name: "sigmatype-agent",
  version: pkg.version,
  project_schema_version: 1,
  assets: {
    javascript: "sigma_wasm.js",
    wasm: "sigma_wasm_bg.wasm",
    types: "sigma_wasm.d.ts",
  },
  tools,
};
await writeFile(new URL("manifest.json", out), JSON.stringify(manifest, null, 2) + "\n");
console.log("agent assets ok: web/dist/agent/manifest.json with " + tools.length + " tools");
