#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

bash scripts/package-holochain.sh
cargo test --locked --manifest-path happ/Cargo.toml -p kinspace_files
node --check dist/app.js
node --check dist/holochain-adapter.js
node --check dist/holochain-client.js
git diff --check
sha256sum outputs/kinspace_webhapp.webhapp
