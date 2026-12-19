<p align="center"><img src="docs/assets/sigmatype-hero.webp" alt="SigmaType browser font editor showing a Sigma glyph Bezier outline with node handles" width="100%"></p>

# SigmaType

[![Deploy to GitHub Pages](https://github.com/EricEisaman/sigmatype/actions/workflows/deploy.yml/badge.svg)](https://github.com/EricEisaman/sigmatype/actions/workflows/deploy.yml) [![Rust WASM](https://img.shields.io/badge/Rust-WASM-dea584?logo=rust)](https://www.rust-lang.org/) [![TypeScript Vite](https://img.shields.io/badge/TypeScript-Vite-3178c6?logo=typescript)](https://vite.dev/) [![GitHub Pages](https://img.shields.io/badge/GitHub_Pages-Actions-222222?logo=github)](https://ericeisaman.github.io/sigmatype/) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

A browser font designer with a Rust and WebAssembly core and a TypeScript
editor shell. SigmaType is being built for designing, testing, exporting,
and eventually publishing fonts directly from the web, with GitHub Codespaces
as the development environment and GitHub Pages as the deployment target.

## Intentions

- Make font design approachable in the browser without a desktop install.
- Keep the font model, outline math, project codec, search, and export logic in Rust.
- Use TypeScript for the editor shell, canvas interaction, and browser storage.
- Save and reload projects locally with IndexedDB.
- Export TrueType today, expanding toward OpenType and WOFF2.
- Published fonts load from GitHub Pages or jsDelivr CDN with license metadata attached. See [docs/publishing.md](docs/publishing.md).

## Quick start

Open the repository in GitHub Codespaces, then start the dev server from the
terminal:

    ./dev

Forward port 5173 in the Codespaces Ports tab, then open the forwarded URL.
The dev entry point builds the WASM package if it is missing and installs web
dependencies if they are missing.

Run automated pre-deploy e2e checks:

    ./e2e

Useful commands:

| Command | Purpose |
| --- | --- |
| ./dev | Start the Vite dev server on port 5173 |
| ./smoke | Build WASM, start Vite dev on port 5174, and curl index, entry module, favicon, and WASM assets |
| ./e2e | Build WASM, assert WASM values in Node, build the shell, serve dist, and assert the WASM-ready DOM in headless Chromium |
| ./user-e2e | Print the user-assisted local dev server browser checklist |
| ./issues | List outstanding project issues; also supports search, view, all, and labels |
| ./summary | Print read-only repo state evidence for end-of-session handoff |
| bash scripts/preview.sh | Build and preview the production dist on port 4173 |
| bash scripts/verify.sh | Format, test, clippy, WASM build, web build, and git status |
| bash scripts/memory.sh | Inspect Codespaces RAM, disk, generated sizes, processes, and ports |
| bash scripts/api-access.sh | Diagnose gh auth, repo permission, Pages API, and workflow access without printing tokens |
| bash scripts/check-live.sh | Curl the GitHub Pages URL after deployment |

Stop the dev server before running e2e or verify so builds do not compete for
Codespaces memory.

## Repository map

| Path | Purpose |
| --- | --- |
| crates/sigma-geom | Geometry and outline math |
| crates/sigma-model | Font and project model |
| crates/sigma-codec | SigmaType project encoding |
| crates/sigma-export | Validation and TrueType export |
| crates/sigma-search | Tag normalization and search support |
| crates/sigma-wasm | wasm-bindgen boundary used by the web shell |
| web | Vite and TypeScript editor shell |
| mcp | Local MCP stdio server backed by the live agent WASM assets |
| scripts | Repeatable build, dev, preview, verify, e2e, memory, API, and live-check workflows |
| dev | Human entry point for the dev server |
| smoke | Human entry point for dev-server smoke checks |
| e2e | Human entry point for automated pre-deploy checks |
| user-e2e | Human entry point for the browser checklist |
| AGENTS.md | Entry point for coding agents working in this repository |
| .agents | Skills, intent, and glossary for agent-assisted development |
| .github/workflows/deploy.yml | GitHub Pages deployment workflow |

## Architecture

    TypeScript editor shell
            |
            v
        sigma-wasm
            |
            v
    Rust model, geometry, codec, search, and export crates

The Rust workspace owns durable font logic. The TypeScript shell owns browser
interaction. The WASM boundary stays small and explicit so editor commands,
project bytes, validation results, and export artifacts can cross it cleanly.
Heavy import and export run in a Web Worker with transferable byte payloads.
The editor shell keeps small explicit commands and surfaces worker errors in
status text without freezing the canvas.

## The .agents directory

The .agents directory is development infrastructure, not runtime code. It is
not shipped to the browser and the font designer does not depend on it at
runtime. It exists so coding agents and human reviewers make repeatable
decisions in this repository instead of rediscovering local constraints every
session.

Start with AGENTS.md. Then use .agents/skills/INTENT.md for project intent
and .agents/skills/GLOSSARY.md for shared vocabulary. Agents then examine
open issues with ./issues before choosing work, align the work to the
intentions above, update the relevant issue with evidence, and open a new
issue for discovered blockers or follow-ups after searching for duplicates.
The verify-sigmatype skill owns the smoke, automated e2e, and
user-assisted local e2e test ladder.
Near the end of a session, agents use the end-of-session-summary skill
and ./summary to define the current repo state before handoff. Each skill is a small,
composable instruction set for one kind of work:

| Skill | Use it when |
| --- | --- |
| verify-sigmatype | Finishing Rust, WASM, web, config, or deploy changes |
| wasm-api-change | Changing exported WASM names, types, or expected values |
| pages-deploy | Changing or debugging GitHub Pages deployment |
| paste-safe-terminal | Giving terminal commands that must survive Codespaces paste |
| codespaces-environment | Tooling, devcontainer, ports, or setup differ between sessions |
| codespaces-memory | Builds are killed, disk fills, or RAM pressure appears |
| codespaces-checkpoint | Staging, reviewing, committing, or pushing work |
| codespaces-token-access | gh returns 403, Pages or settings APIs fail, or token scope is in question |
| github-issues | Opening, searching, commenting on, labeling, closing, or reopening project issues |
| ui-best-practices | Designing or polishing tabs, buttons, sliders, inputs, or editor layout |
| font-design-best-practices | Coverage, metrics, outlines, spacing, kerning, OpenType, proofing, import, export, or release work |
| mcp-integration | Agent tools, browser bridge, agent manifest, or MCP server work |
| end-of-session-summary | Defining repo state before handoff at session close |

The rule is simple: skills decide when and why; scripts execute repeatable
workflows. When a command chain repeats, it belongs in scripts. When a
decision repeats, it belongs in a skill.

## Development workflow

1. At the start of a work session, run ./smoke when code or scripts changed, then run ./dev, forward port 5173, complete the user-assisted local e2e checklist, inspect the page, and suggest visual or workflow improvements.
2. Examine ./issues and choose work aligned with the intentions above.
3. Make one focused change at a time.
4. Run bash scripts/verify.sh for code or config changes.
5. Run ./smoke and ./e2e before pushing a deploy change. For UI changes, record the user-assisted local e2e result or mark it pending.
6. Review staged paths before committing.
7. Push main to trigger the Pages workflow.
8. Run bash scripts/check-live.sh after the workflow succeeds.

## MCP and agent access

Local agents run the MCP server in mcp/ over stdio. It fetches the agent
manifest and WASM assets from the live GitHub Pages URL by default, or from
SIGMATYPE_AGENT_URL when explicitly set, and exposes font tools backed by the
same Rust WASM core as the editor: summary, glyph search and detail, import,
add glyph, project encode, TrueType export, validation, and reset.

    node mcp/server.mjs

Online agents that control a browser use window.SigmaTypeAgent.call or
same-origin postMessage JSON-RPC on the live page. GitHub Pages is static and
does not host MCP transport; remote MCP HTTP requires hosting mcp/server.mjs
on a real server or worker. See docs/mcp.md.

## Deployment

Pushing to main runs the Deploy to GitHub Pages workflow. The workflow tests
the Rust workspace, runs clippy with warnings denied, builds the WASM package,
installs web dependencies with npm ci, builds the Vite shell, uploads web/dist,
and deploys it to GitHub Pages.

Repository Pages settings must use GitHub Actions as the build and deployment
source. The intended live URL is:

https://ericeisaman.github.io/sigmatype/

## Project status

| Area | Status |
| --- | --- |
| Rust workspace and WASM boundary | Done |
| TypeScript editor shell with canvas guides | Done |
| Convenience scripts, Node WASM e2e, and real browser e2e | Done |
| Agent skills directory | Done |
| Editor core | Done |
| IndexedDB project storage | Done |
| TrueType export | Done |
| Web Worker import and export | Done |
| Font explorer and publish flow | Done |
| MCP integration and agent assets | Done |
| OpenType and WOFF2 export | Planned |

## License

MIT. See LICENSE.
