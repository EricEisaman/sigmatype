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

Online agents that require remote MCP HTTP need the MCP server hosted on a real server or worker. The hosted server still loads the live 【entity-GitHub¦canonical_name=GitHub】 Pages WASM assets unless explicitly configured otherwise.

## Tool principle

MCP tools are thin wrappers over the Rust WASM API. Font logic stays in Rust. TypeScript owns browser UI and storage. The MCP server owns transport, asset loading, validation of tool params, and structured errors.

## Export honesty

Export tools must return real font bytes. Until TrueType export lands, export returns a structured unavailable error instead of placeholder data.
