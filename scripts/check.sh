#!/usr/bin/env bash
# Runs every check. Run `cargo fmt --all` first to fix formatting.
set -euo pipefail
cd "$(dirname "$0")/.."

install="cargo install --locked cargo-deny@0.22.2 typos-cli@1.53.0"
for tool in cargo-deny typos; do
  command -v "$tool" > /dev/null || { echo "Missing $tool. Install the tools with: $install"; exit 1; }
done

# Fail on warnings in this crate, not in dependencies.
export CARGO_BUILD_WARNINGS=deny

# The checks use --locked, so Cargo.lock must exist and be committed.
[ -f Cargo.lock ] || cargo generate-lockfile

cargo fmt --all --check
cargo clippy --all-targets --all-features --locked
cargo test --all-features --locked
cargo doc --no-deps --all-features --locked
# Its own folder: in the shared one, the next `cargo test` runs the old program.
cargo package --locked --allow-dirty --quiet --target-dir target/package-check
cargo deny check
typos

# The oldest supported Rust, if that toolchain is installed.
msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
if rustup toolchain list | grep -q "^$msrv"; then
  cargo "+$msrv" check --locked --all-targets --all-features
else
  echo "Skipped the Rust $msrv check; install it with: rustup toolchain install $msrv --profile minimal"
fi
echo "All checks passed."
