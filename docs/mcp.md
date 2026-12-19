# SigmaType MCP Integration

SigmaType is designed so agents use the same Rust WASM font core as the browser editor.

## How it works

GitHub Pages hosts the live app and stable agent assets. It does not run an MCP server.

- Live app: https://ericeisaman.github.io/sigmatype/
- Agent manifest: https://ericeisaman.github.io/sigmatype/agent/manifest.json
- Agent WASM JavaScript: https://ericeisaman.github.io/sigmatype/agent/sigma_wasm.js
- Agent WASM binary: https://ericeisaman.github.io/sigmatype/agent/sigma_wasm_bg.wasm

Local agents run the MCP server in mcp/ over stdio. The server reads SIGMATYPE_AGENT_URL, fetches the manifest and WASM assets, initializes the WASM core, and exposes font tools.

Online agents that control a browser use the page bridge: window.SigmaTypeAgent.call with a method name and params object, or postMessage JSON-RPC with request ids and allowed origins.

Online agents that require remote MCP HTTP need the MCP server hosted on a real server or worker. The hosted server still loads the live GitHub Pages WASM assets unless explicitly configured otherwise.

## Tool principle

MCP tools are thin wrappers over the Rust WASM API. Font logic stays in Rust. TypeScript owns browser UI and storage. The MCP server owns transport, asset loading, validation of tool params, and structured errors.

## Export honesty

Export tools return real font bytes. export_font_base64 with format ttf returns validated TrueType bytes from sigma-export. Unsupported formats return a structured error instead of placeholder data.

## Local setup

    node mcp/server.mjs

Set SIGMATYPE_AGENT_URL to a manifest URL to use local dev or preview assets explicitly. There is no silent fallback from live to local; fetch failures report the real URL and status. Import data is base64 with a 36 MB limit, never a filesystem path.
