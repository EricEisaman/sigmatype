import { mkdir, readFile, writeFile } from "node:fs/promises";
import {
  current_font_summary,
  export_current_font,
  initSync,
} from "../web/src/wasm-pkg/sigma_wasm.js";

const wasmBytes = await readFile(
  new URL("../web/src/wasm-pkg/sigma_wasm_bg.wasm", import.meta.url),
);
initSync({ module: wasmBytes });

const summary = JSON.parse(current_font_summary());
const slug = "sigma-scholar";
const cdnBase = "https://cdn.jsdelivr.net/gh/EricEisaman/sigmatype@main/web/public/fonts/";
const files = {
  ttf: slug + "/" + slug + ".ttf",
  css: slug + "/font.css",
  metadata: slug + "/metadata.json",
};
const entry = {
  slug,
  family: summary.family,
  style: summary.style,
  designer: summary.designer,
  license: summary.license,
  attribution: summary.family + " by " + summary.designer + ". " + summary.license,
  version: summary.version,
  units_per_em: summary.units_per_em,
  ascender: summary.ascender,
  descender: summary.descender,
  glyph_count: summary.glyph_count,
  mapped_codepoints: summary.mapped_codepoints,
  formats: ["ttf"],
  files,
  cdn: {
    ttf: cdnBase + files.ttf,
    css: cdnBase + files.css,
    metadata: cdnBase + files.metadata,
  },
};
const css = [
  "/* " + entry.attribution + " */",
  "@font-face {",
  '  font-family: "' + entry.family + '";',
  '  src: url("./' + slug + '.ttf") format("truetype");',
  "  font-style: normal;",
  "  font-weight: 400;",
  "  font-display: swap;",
  "}",
  "",
].join("\n");
const metadata = { schema: 1, generated_by: "SigmaType", ...entry };
const catalog = { schema: 1, generated_by: "SigmaType", fonts: [entry] };
const fontDir = new URL("../web/public/fonts/" + slug + "/", import.meta.url);
await mkdir(fontDir, { recursive: true });
const ttf = export_current_font("ttf");
await writeFile(new URL(slug + ".ttf", fontDir), ttf);
await writeFile(new URL("font.css", fontDir), css);
await writeFile(new URL("metadata.json", fontDir), JSON.stringify(metadata, null, 2) + "\n");
await writeFile(
  new URL("../web/public/fonts/catalog.json", import.meta.url),
  JSON.stringify(catalog, null, 2) + "\n",
);
console.log("publish sample ok: " + files.ttf + " " + String(ttf.length) + " bytes");
