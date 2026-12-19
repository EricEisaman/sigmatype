#!/usr/bin/env bash
set -eu
cd /workspaces/sigmatype
echo "== memory =="
free -h || true
echo "== disk =="
df -h . || true
echo "== generated sizes =="
du -sh target web/node_modules web/dist web/src/wasm-pkg 2>/dev/null || true
echo "== top processes by memory =="
ps aux --sort=-%mem | head -n 12 || true
echo "== listening ports =="
ss -tlnp 2>/dev/null | head -n 20 || true
