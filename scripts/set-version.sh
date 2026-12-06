#!/usr/bin/env bash
# Pone la misma versión en todos los manifiestos (frontend, app Tauri y servidor MCP).
# El workflow de Release lo usa para compilar cada build con la versión que publica.
# Uso: scripts/set-version.sh <versión>   (p. ej. 2.0.1, sin «v»)
set -euo pipefail
V="${1:?Uso: scripts/set-version.sh <versión>}"
cd "$(dirname "$0")/.."

# Solo la primera línea de versión de cada manifiesto (la del paquete); el resto, intacto.
for f in package.json src-tauri/tauri.conf.json; do
  perl -0pi -e 's/^  "version": "[^"]*"/  "version": "'"$V"'"/m' "$f"
done
for f in src-tauri/Cargo.toml src-tauri/mcp/Cargo.toml; do
  perl -0pi -e 's/^version = "[^"]*"/version = "'"$V"'"/m' "$f"
done

echo "Versión $V aplicada"
