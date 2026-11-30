#!/usr/bin/env bash
# Breaks the demo on purpose, once per enforcement mechanism, and checks that the mechanism
# catches it. Runs in a throwaway copy of the repository, so the working tree is never touched.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$PWD
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Workspace crates rebuild in the copy, because its path differs; dependencies stay cached here.
export CARGO_TARGET_DIR=$ROOT/target/negative

failures=0
pass() { printf '  ok    %s\n' "$1"; }
fail() { printf '  FAIL  %s\n' "$1"; failures=$((failures + 1)); }

# expect_failure NAME PATTERN COMMAND...: the command must fail and print PATTERN.
expect_failure() {
    local name=$1 pattern=$2
    shift 2
    local output
    if output=$("$@" 2>&1); then
        fail "$name: the command succeeded"
        printf '%s\n' "$output" | tail -20 | sed 's/^/        /'
    elif printf '%s' "$output" | grep -qE -- "$pattern"; then
        pass "$name"
    else
        fail "$name: failed without printing /$pattern/"
        printf '%s\n' "$output" | tail -20 | sed 's/^/        /'
    fi
}

echo "Copying the repository to $WORK"
git ls-files -z | rsync -a --from0 --files-from=- "$ROOT/" "$WORK/"
ln -s "$ROOT/examples/demo/node_modules" "$WORK/examples/demo/node_modules"
cd "$WORK"
git init -q && git add -A && git -c user.name=ci -c user.email=ci@localhost -c commit.gpgsign=false commit -qm baseline
DEMO=$WORK/examples/demo
reset() { git checkout -q -- . && git clean -fdq -e node_modules; }

echo "Clippy denies the untyped Inertia APIs"
clippy=$(cd fixtures/clippy-denied && cargo clippy -q 2>&1 || true)
for path in 'laravel::inertia::render' 'laravel::inertia::Inertia::render' 'inertia::Inertia::render' \
    'laravel::inertia::Inertia::share' 'laravel::inertia::Page::with' 'laravel::routing::Router::inertia' \
    'laravel::inertia::props'; do
    if printf '%s' "$clippy" | grep -qF "disallowed method \`$path\`" ||
        printf '%s' "$clippy" | grep -qF "disallowed macro \`$path\`"; then
        pass "clippy: $path"
    else
        fail "clippy: $path didn't fire"
    fi
done

echo "ESLint denies Inertia's untyped exports"
printf "import { usePage } from '@inertiajs/react';\nexport const probe = usePage;\n" >"$DEMO/resources/js/probe.ts"
expect_failure "eslint: usePage from @inertiajs/react" "'usePage' import from '@inertiajs/react' is restricted" \
    bash -c "cd '$DEMO' && npx eslint resources/js"
reset

echo "A renamed Rust field breaks tsc"
sed -i.bak 's/email/email_address/g' "$DEMO/src/models.rs" && rm "$DEMO/src/models.rs.bak"
sed -i.bak 's/user\.email\./user.email_address./' "$DEMO/src/http/handlers/users.rs" && rm "$DEMO/src/http/handlers/users.rs.bak"
(cd "$DEMO" && cargo run -q -- types:generate >/dev/null 2>&1)
expect_failure "tsc: User.email renamed to email_address" "Property 'email' does not exist on type 'User'" \
    bash -c "cd '$DEMO' && npx tsc --noEmit"
reset

echo "pages.check.ts rejects a page whose props don't match"
cat >"$DEMO/resources/js/pages/Users/Show.tsx" <<'TSX'
export default function Show({ name }: { name: string }) {
    return <h1>{name}</h1>;
}
TSX
expect_failure "tsc: Users/Show expects a prop the Rust type doesn't send" "pages.check.ts.*PageComponent<'Users/Show'>|Property 'name' is missing" \
    bash -c "cd '$DEMO' && npx tsc --noEmit"
reset

echo "A missing page file fails the registry test and tsc"
rm "$DEMO/resources/js/pages/Users/Create.tsx"
expect_failure "cargo test: Users/Create has no .tsx" 'registered pages without a .tsx file: \["Users/Create"\]' \
    bash -c "cd '$DEMO' && cargo test -q --test types every_page_has_a_file"
expect_failure "tsc: pages.check.ts imports Users/Create" "Cannot find module '../../pages/Users/Create'" \
    bash -c "cd '$DEMO' && npx tsc --noEmit"
reset

echo "Stale generated files fail the freshness test and the diff check"
perl -0pi -e 's/pub struct UsersShow \{\n    pub user: User,/pub struct UsersShow {\n    pub user: User,\n    pub visits: u32,/' "$DEMO/src/http/pages.rs"
perl -0pi -e 's/page\(UsersShow \{ user \}\)/page(UsersShow { user, visits: 1 })/' "$DEMO/src/http/handlers/users.rs"
expect_failure "cargo test: pages.ts is stale" 'stale generated files: \["pages.ts"\]' \
    bash -c "cd '$DEMO' && cargo test -q --test types the_generated_typescript_is_fresh"
expect_failure "types:generate --check" 'stale in .*: pages.ts' \
    bash -c "cd '$DEMO' && cargo run -q -- types:generate --check"
(cd "$DEMO" && cargo run -q -- types:generate >/dev/null 2>&1)
expect_failure "git diff after regenerating" 'visits: number' \
    git diff --exit-code -- "$DEMO/resources/js/types/generated"
reset

if [ "$failures" -gt 0 ]; then
    echo "$failures negative test(s) didn't fail as they should" >&2
    exit 1
fi
echo "Every check caught its problem."
