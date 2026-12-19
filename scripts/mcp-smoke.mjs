import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";

const dist = new URL("../web/dist/", import.meta.url).pathname;
const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".css": "text/css", ".svg": "image/svg+xml" };
const server = createServer(async (req, res) => {
  try {
    const path = normalize(join(dist, decodeURIComponent(new URL(req.url, "http://x").pathname)));
    if (!path.startsWith(dist)) throw new Error("bad path");
    const body = await readFile(path);
    res.writeHead(200, { "content-type": types[extname(path)] || "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end("not found");
  }
});
await new Promise((resolve) => server.listen(4174, "127.0.0.1", resolve));

const child = spawn("node", ["mcp/server.mjs"], {
  env: { ...process.env, SIGMATYPE_AGENT_URL: "http://127.0.0.1:4174/agent/manifest.json" },
  stdio: ["pipe", "pipe", "inherit"],
});
let buffer = "";
const pending = new Map();
child.stdout.on("data", (chunk) => {
  buffer += chunk;
  let index;
  while ((index = buffer.indexOf("\n")) >= 0) {
    const line = buffer.slice(0, index);
    buffer = buffer.slice(index + 1);
    if (!line.trim()) continue;
    const message = JSON.parse(line);
    pending.get(message.id)?.(message);
    pending.delete(message.id);
  }
});
let nextId = 1;
function rpc(method, params) {
  const id = nextId++;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  });
}
async function tool(name, args = {}) {
  const response = await rpc("tools/call", { name, arguments: args });
  if (response.error || response.result.isError) {
    throw new Error(name + " failed: " + JSON.stringify(response));
  }
  return JSON.parse(response.result.content[0].text);
}
function assertEqual(actual, expected, label) {
  if (actual !== expected) throw new Error(label + ": expected " + expected + ", got " + actual);
}

try {
  const init = await rpc("initialize", { protocolVersion: "2025-03-26", capabilities: {}, clientInfo: { name: "mcp-smoke", version: "0" } });
  assertEqual(init.result.serverInfo.name, "sigmatype-mcp", "server name");
  child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  const listed = await rpc("tools/list", {});
  const names = listed.result.tools.map((t) => t.name);
  for (const required of ["get_font_summary", "search_glyphs", "add_glyph", "encode_project_base64", "export_font_base64", "validate_font", "import_font_base64"]) {
    if (!names.includes(required)) throw new Error("missing tool " + required);
  }
  const summary = await tool("get_font_summary");
  assertEqual(summary.family, "Sigma Scholar", "summary family");
  const found = await tool("search_glyphs", { query: "U+03A3", limit: 10 });
  assertEqual(found[0].name, "Sigma", "search sigma");
  const added = await tool("add_glyph", { name: "sigma", codepoint: 0x03c3, clone_from: found[0].id });
  assertEqual(added.codepoint_label, "U+03C3", "added label");
  const validation = await tool("validate_font");
  assertEqual(validation.issue_count, 0, "validation issues");
  const project = await tool("encode_project_base64");
  if (!Buffer.from(project.data, "base64").subarray(0, 4).equals(Buffer.from("SIGT"))) {
    throw new Error("project magic missing");
  }
  const exported = await tool("export_font_base64", { format: "ttf" });
  const ttf = Buffer.from(exported.data, "base64");
  assertEqual(ttf.readUInt32BE(0), 0x00010000, "ttf magic");
  const cff = await readFile(new URL("../crates/sigma-codec/tests/fixtures/cff-test.otf", import.meta.url));
  const imported = await tool("import_font_base64", { data: cff.toString("base64") });
  assertEqual(imported.family, "Sigma CFF Test", "imported CFF family");
  assertEqual(imported.source_format, "OpenType CFF", "imported CFF format");
  const glyph = await tool("get_glyph", { id: 2 });
  if (glyph.contour_count < 1) throw new Error("imported glyph missing contours");
  const reset = await tool("reset_font");
  assertEqual(reset.family, "Sigma Scholar", "reset family");
  console.log("mcp smoke ok: " + names.length + " tools, summary/search/add/validate/encode/export/import/reset against local agent assets");
} finally {
  child.kill();
  server.close();
}
