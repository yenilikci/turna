#!/usr/bin/env bash
# Runs the CI checks except the advisory audit (audit.yml). Run
# `cargo fmt --all` first to fix formatting.
set -euo pipefail
cd "$(dirname "$0")/.."

# The versions CI uses. Update them with the action pins in ci.yml.
install="cargo install --locked cargo-deny@0.22.2 typos-cli@1.53.0"
for tool in cargo-deny typos; do
  command -v "$tool" > /dev/null || { echo "Missing $tool. Install the tools with: $install"; exit 1; }
done

# Fail on warnings in this crate, not in dependencies, as CI does.
export CARGO_BUILD_WARNINGS=deny

# CI uses --locked, so Cargo.lock must exist and be committed.
[ -f Cargo.lock ] || cargo generate-lockfile

cargo fmt --all --check
cargo clippy --all-targets --all-features --locked
cargo test --all-features --locked
cargo doc --no-deps --all-features --locked
# Its own folder: in the shared one, the next `cargo test` runs the old program.
cargo package --locked --allow-dirty --quiet --target-dir target/package-check
# Advisories are checked by audit.yml, weekly and when dependencies change.
cargo deny check bans licenses sources
typos

# The oldest supported Rust, if that toolchain is installed (CI always runs it).
msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
if rustup toolchain list | grep -q "^$msrv"; then
  cargo "+$msrv" check --locked --all-targets --all-features
else
  echo "Skipped the Rust $msrv check; install it with: rustup toolchain install $msrv --profile minimal"
fi
echo "All checks passed."
