#!/usr/bin/env bash
# Every check CI runs, in order. Passes on a clean checkout with rustup and Node installed.
#
#   scripts/ci.sh             all checks, then the negative tests
#   SKIP_NEGATIVE=1 scripts/ci.sh   all checks only
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$PWD
DEMO=$ROOT/examples/demo

# rust-toolchain.toml only takes effect through rustup's cargo proxy.
toolchain=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
if ! cargo --version | grep -q "$toolchain"; then
    echo "cargo isn't $toolchain: put rustup's cargo (~/.cargo/bin) first on PATH" >&2
    exit 1
fi

step() { printf '\n==> %s\n' "$*"; }

step "rustfmt"
cargo fmt --all --check

step "clippy, warnings denied"
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings

step "tests"
cargo test --workspace
cargo test -p laravel-inertia-typed --features runtime-check

step "release build, where the runtime check passes responses through"
cargo build --release --workspace

step "generated TypeScript matches the Rust types"
(cd "$DEMO" && cargo run -q -- types:generate)
git diff --exit-code -- "$DEMO/resources/js/types/generated"
untracked=$(git ls-files --others --exclude-standard -- "$DEMO/resources/js/types/generated")
if [ -n "$untracked" ]; then
    echo "types:generate created files that aren't committed: $untracked" >&2
    exit 1
fi

step "frontend dependencies"
if [ ! -d "$DEMO/node_modules" ]; then
    (cd "$DEMO" && npm ci --no-audit --no-fund)
fi

step "tsc"
(cd "$DEMO" && npx tsc --noEmit)

step "eslint"
(cd "$DEMO" && npx eslint resources/js)

if [ -z "${SKIP_NEGATIVE:-}" ]; then
    step "negative tests: each check fails when it should"
    "$ROOT/scripts/negative.sh"
fi

printf '\nAll checks passed.\n'
