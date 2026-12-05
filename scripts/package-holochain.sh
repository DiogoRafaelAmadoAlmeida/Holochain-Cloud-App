#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

command -v cargo >/dev/null || { echo "cargo is required (run inside the Holochain development environment)." >&2; exit 1; }
command -v hc >/dev/null || { echo "hc is required (run inside the Holochain development environment)." >&2; exit 1; }
command -v zip >/dev/null || { echo "zip is required to package the web UI." >&2; exit 1; }

cargo build --manifest-path happ/Cargo.toml --release --target wasm32-unknown-unknown
hc dna pack happ/dna/workdir
hc app pack happ/workdir
mkdir -p happ/webapp/workdir/ui
rm -f happ/webapp/workdir/ui/ui.zip
(
  cd dist
  zip -q -r ../happ/webapp/workdir/ui/ui.zip .
)
hc web-app pack happ/webapp/workdir
printf 'Created %s\n' "$repo_root/happ/webapp/workdir/kinspace_webhapp.webhapp"
