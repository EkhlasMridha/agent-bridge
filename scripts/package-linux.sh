#!/usr/bin/env bash
# Builds dist/AgentBridge-<ver>-linux-x64.tar.gz (static musl binary). Needs Docker, or run natively with the musl target installed.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
NAME="AgentBridge-$VER-linux-x64"; STAGE="dist/$NAME"; rm -rf "$STAGE"; mkdir -p "$STAGE" dist
if command -v docker >/dev/null; then
  docker run --rm -v "$ROOT:/src" -v ar-cargo:/usr/local/cargo/registry -v ar-target:/target \
    -e CARGO_TARGET_DIR=/target -e CARGO_INCREMENTAL=0 -w /src rust:1-bookworm bash -c \
    'apt-get update -qq >/dev/null && apt-get install -y -qq musl-tools >/dev/null && rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1 && cargo build --release --target x86_64-unknown-linux-musl && cp /target/x86_64-unknown-linux-musl/release/agentbridge /src/dist/agentbridge-linux-tmp'
  mv dist/agentbridge-linux-tmp "$STAGE/agentbridge"
else
  cargo build --release --target x86_64-unknown-linux-musl
  cp "${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-musl/release/agentbridge" "$STAGE/agentbridge"
fi
cp scripts/templates/linux/* "$STAGE/"; chmod +x "$STAGE"/{agentbridge,install.sh,uninstall.sh}
cp -r integrations "$STAGE/"; cp docs/SETUP_GUIDE.md docs/provider-capabilities.md "$STAGE/"
tar -C dist -czf "dist/$NAME.tar.gz" "$NAME"
( cd dist && sha256sum "$NAME.tar.gz" | tee "$NAME.SHA256SUMS.txt" )
