#!/usr/bin/env node
import { createInterface } from "node:readline";

const manifestUrl =
  process.env.SIGMATYPE_AGENT_URL ||
  "https://ericeisaman.github.io/sigmatype/agent/manifest.json";
const MAX_IMPORT_BASE64 = 48 * 1024 * 1024;

let manifest = null;
let wasm = null;

async function loadCore() {
  if (wasm) return wasm;
  const manifestResponse = await fetch(manifestUrl);
  if (!manifestResponse.ok) {
    throw new Error("manifest fetch failed " + manifestResponse.status + " from " + manifestUrl);
  }
  manifest = await manifestResponse.json();
  const jsUrl = new URL(manifest.assets.javascript, manifestUrl);
  const wasmUrl = new URL(manifest.assets.wasm, manifestUrl);
  const [jsResponse, wasmResponse] = await Promise.all([fetch(jsUrl), fetch(wasmUrl)]);
  if (!jsResponse.ok) throw new Error("agent javascript fetch failed " + jsResponse.status + " from " + jsUrl);
  if (!wasmResponse.ok) throw new Error("agent wasm fetch failed " + wasmResponse.status + " from " + wasmUrl);
  const jsText = await jsResponse.text();
  const wasmBytes = new Uint8Array(await wasmResponse.arrayBuffer());
  const moduleUrl = "data:text/javascript;base64," + Buffer.from(jsText).toString("base64");
  wasm = await import(moduleUrl);
  wasm.initSync({ module: wasmBytes });
  return wasm;
}

function summary(core) {
  return JSON.parse(core.current_font_summary());
}

async function callTool(name, args = {}) {
  const core = await loadCore();
  switch (name) {
    case "get_font_summary":
      return summary(core);
    case "search_glyphs":
      return JSON.parse(core.search_glyphs(String(args.query ?? ""), Number(args.limit ?? 200)));
    case "get_glyph":
      return JSON.parse(core.glyph_detail(Number(args.id)));
    case "import_font_base64": {
      const data = String(args.data ?? "");
      if (data.length > MAX_IMPORT_BASE64) {
        throw new Error("import data exceeds 36 MB limit");
      }
      return JSON.parse(core.import_font(new Uint8Array(Buffer.from(data, "base64")), Number(args.face_index ?? 0)));
    }
    case "add_glyph":
      return JSON.parse(core.add_glyph(String(args.name), Number(args.codepoint), args.clone_from === undefined ? undefined : Number(args.clone_from)));
    case "encode_project_base64":
      return { data: Buffer.from(core.encode_current_font()).toString("base64") };
    case "export_font_base64": {
      const format = String(args.format ?? "ttf").toLowerCase();
      const bytes = core.export_current_font(format);
      return { format, byte_length: bytes.length, data: Buffer.from(bytes).toString("base64") };
    }
    case "validate_font":
      return { issue_count: core.validation_issue_count(), issues: JSON.parse(core.validation_issues()) };
    case "reset_font":
      core.reset_font();
      return summary(core);
    default:
      throw new Error("unknown tool " + name);
  }
}

function send(message) {
  process.stdout.write(JSON.stringify(message) + "\n");
}

async function handle(message) {
  const { id, method, params } = message;
  if (id === undefined || id === null) return;
  try {
    if (method === "initialize") {
      await loadCore();
      send({
        jsonrpc: "2.0",
        id,
        result: {
          protocolVersion: params?.protocolVersion || "2025-03-26",
          capabilities: { tools: {} },
          serverInfo: { name: "sigmatype-mcp", version: manifest.version },
          instructions: "SigmaType font tools backed by WASM assets from " + manifestUrl,
        },
      });
    } else if (method === "ping") {
      send({ jsonrpc: "2.0", id, result: {} });
    } else if (method === "tools/list") {
      await loadCore();
      send({ jsonrpc: "2.0", id, result: { tools: manifest.tools } });
    } else if (method === "tools/call") {
      try {
        const result = await callTool(params?.name, params?.arguments || {});
        send({
          jsonrpc: "2.0",
          id,
          result: {
            content: [{ type: "text", text: JSON.stringify(result) }],
            structuredContent: Array.isArray(result) ? { items: result } : result,
          },
        });
      } catch (error) {
        send({
          jsonrpc: "2.0",
          id,
          result: {
            content: [{ type: "text", text: String(error?.message || error) }],
            isError: true,
          },
        });
      }
    } else {
      send({ jsonrpc: "2.0", id, error: { code: -32601, message: "method not found: " + method } });
    }
  } catch (error) {
    send({ jsonrpc: "2.0", id, error: { code: -32000, message: String(error?.message || error) } });
  }
}

const lines = createInterface({ input: process.stdin });
for await (const line of lines) {
  if (!line.trim()) continue;
  await handle(JSON.parse(line));
}
