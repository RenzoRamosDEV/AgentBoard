#!/usr/bin/env bash
# Renombra los instaladores del release, y sus firmas `.sig` del updater, a
# AgentBoard-App_<versión>_<sistema>_<arch>.<ext> para distinguirlos del servidor MCP suelto
# (AgentBoard-MCP_<versión>_<sistema>). Los nombres salen de scripts/release-assets.mjs, el mismo
# módulo que genera latest.json, para que sus URLs coincidan siempre con los assets.
# Uso: scripts/rename-release-assets.sh <tag>
set -euo pipefail
node "$(dirname "$0")/release-assets.mjs" rename "$1"
