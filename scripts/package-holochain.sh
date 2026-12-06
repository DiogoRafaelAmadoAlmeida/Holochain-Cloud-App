#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

command -v cargo >/dev/null || { echo "cargo is required (run inside the Holochain development environment)." >&2; exit 1; }
command -v rustc >/dev/null || { echo "rustc is required (install the pinned Rust toolchain)." >&2; exit 1; }
command -v hc >/dev/null || { echo "hc is required (run inside the Holochain development environment)." >&2; exit 1; }
command -v zip >/dev/null || { echo "zip is required to package the web UI." >&2; exit 1; }
command -v npm >/dev/null || { echo "npm is required to build the bundled Holochain client." >&2; exit 1; }
command -v zip >/dev/null || { echo "zip is required to package the web UI." >&2; exit 1; }

hc_version="$(hc --version 2>/dev/null | sed -n 's/^holochain_cli //p')"
if [[ "$hc_version" != "0.7.2" ]]; then
  echo "Holochain CLI 0.7.2 is required; found '${hc_version:-unknown}'." >&2
  exit 1
fi

npm ci --no-audit --fund=false
npm run build:client

RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg getrandom_backend=\"custom\" -C link-arg=--allow-undefined" \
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
install -D -m 0644 happ/webapp/workdir/kinspace_webhapp.webhapp outputs/kinspace_webhapp.webhapp
printf 'Created %s\n' "$repo_root/outputs/kinspace_webhapp.webhapp"
