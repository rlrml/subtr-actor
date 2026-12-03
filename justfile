# justfile for subtr-actor

# Rust and Python tooling should come from the flake dev shell rather than the
# caller's ambient PATH.
nix_develop := "nix develop -c"
nix_shell_bash := "nix develop -c bash -lc"

# Default recipe to list available commands
default:
    @just --list

# Build all packages
build:
    {{nix_develop}} cargo build --release

# Build Python package
build-python:
    {{nix_shell_bash}} 'cd python && cargo build --release'

# Build JavaScript/WASM package
build-js:
    cd js && npm run build

# Run the stats evaluation player dev server
dev-stats:
    cd js/stat-evaluation-player && npm run dev

# Run tests
test:
    {{nix_develop}} cargo test

# Download replay metadata/stats JSON from ballchasing.com for a specific replay id
ballchasing-replay-json replay_id output='':
    #!/usr/bin/env bash
    set -euo pipefail
    target_path="{{output}}"
    if [[ -z "${BALLCHASING_API_KEY:-}" ]]; then
        echo "BALLCHASING_API_KEY is not set. Run 'direnv allow' or export it manually." >&2
        exit 1
    fi
    if [[ -z "$target_path" ]]; then
        target_path="ballchasing-{{replay_id}}.json"
    fi
    curl --fail --silent --show-error \
        -H "Authorization: ${BALLCHASING_API_KEY}" \
        "https://ballchasing.com/api/replays/{{replay_id}}" \
        -o "$target_path"
    echo "Wrote $target_path"

# Download the raw replay file from ballchasing.com for a specific replay id
ballchasing-replay-file replay_id output='':
    #!/usr/bin/env bash
    set -euo pipefail
    target_path="{{output}}"
    if [[ -z "${BALLCHASING_API_KEY:-}" ]]; then
        echo "BALLCHASING_API_KEY is not set. Run 'direnv allow' or export it manually." >&2
        exit 1
    fi
    if [[ -z "$target_path" ]]; then
        target_path="ballchasing-{{replay_id}}.replay"
    fi
    curl --fail --silent --show-error \
        -H "Authorization: ${BALLCHASING_API_KEY}" \
        "https://ballchasing.com/api/replays/{{replay_id}}/file" \
        -o "$target_path"
    echo "Wrote $target_path"

# Download both the replay file and ballchasing JSON into flat asset files
ballchasing-fixture replay_id name:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p assets
    just ballchasing-replay-json {{replay_id}} "assets/{{name}}.ballchasing.json"
    just ballchasing-replay-file {{replay_id}} "assets/{{name}}.replay"
    printf '%s\n' '{{replay_id}}' > "assets/{{name}}.replay_id.txt"
    echo "Prepared fixture assets/{{name}}.*"

# Run Python tests
test-python:
    {{nix_shell_bash}} 'set -euo pipefail; out=$(mktemp -d); maturin build --manifest-path python/Cargo.toml --release --out "$out/wheels"; python3 -m zipfile -e "$out"/wheels/*.whl "$out/site"; cd python && PYTHONPATH="$out/site" pytest -q --import-mode=append'

# Recreate the threat-model virtual environment exactly from its lockfile.
threat-model-sync:
    nix develop .#threat-model -c uv sync --locked --project scripts/threat_model

# Train using the Nix-built uv lock environment. Pass training arguments after `--`.
threat-model-train *args:
    nix run .#train-threat-model -- {{args}}

# Run the whiff-learning workflow CLI (scripts/whiff_model/whifflab.py). Pass subcommand args.
whiff-model *args:
    {{nix_shell_bash}} 'cd scripts/whiff_model && uv run --locked python whifflab.py {{args}}'

# Run a promo-video script (bakkesmod/dev/promo/README.md), e.g. `just promo assemble edit/edl.json`.
promo *args:
    {{nix_shell_bash}} 'bakkesmod/dev/promo/promo {{args}}'

# Unit tests for the whiff-learning workflow.
test-whiff-model:
    {{nix_shell_bash}} 'cd scripts/whiff_model && uv run --locked python -m unittest whiff_model_tests'

# Publish main Rust crate to crates.io
publish-rust:
    {{nix_develop}} cargo publish -p subtr-actor

# Publish Python package to PyPI (builds sdist for cross-platform compatibility)
publish-python:
    {{nix_shell_bash}} 'cd python && maturin build --release --sdist'
    {{nix_shell_bash}} 'cd python && TWINE_USERNAME=__token__ TWINE_PASSWORD=$(pass show pypi.org/imalison | grep token: | awk '"'"'{print $2}'"'"') twine upload ../target/wheels/*'

# Publish JavaScript package to npm
publish-js:
    cd js && npm run publish

# Publish all packages in correct order (Rust first, then bindings)
publish-all: publish-rust publish-python publish-js
    @echo "All packages published successfully!"

# Clean build artifacts
clean:
    {{nix_develop}} cargo clean
    rm -rf python/dist
    rm -rf js/pkg
    rm -f python/*.so

# Format code
fmt:
    {{nix_develop}} cargo fmt

# Check formatting (matches CI: --all)
fmt-check:
    {{nix_develop}} cargo fmt --all -- --check

# Run clippy (matches CI: --workspace --all-targets --all-features -D warnings)
clippy:
    {{nix_develop}} cargo clippy --workspace --all-targets --all-features -- -D warnings

# Regenerate the README overview section from the src/lib.rs crate docs
readme:
    {{nix_develop}} cargo rdme --force --heading-base-level 0

# Check the README overview is in sync with the src/lib.rs crate docs (matches CI)
check-readme:
    {{nix_develop}} cargo rdme --check --heading-base-level 0

# ---------------------------------------------------------------------------
# CI preflight gates
#
# `just check` is the fast quality gate that mirrors the blocking lint/compile
# checks CI runs on every PR. Agents MUST run it clean before committing. It
# deliberately omits the slow jobs (cargo test, release build, JS bundling,
# ts-rs binding regen) -- run those targeted, or via `check-types` / `test`,
# when the change actually touches them.
# ---------------------------------------------------------------------------

# Fast quality gate: Rust quality + JS style. Run this clean before every commit.
check: check-rust check-style check-threat-model check-whiff-model

# Rust quality gate (mirrors CI "Rust quality" job, minus tests/release build)
check-rust:
    {{nix_develop}} python3 scripts/check_release_versions.py
    {{nix_develop}} cargo fmt --all -- --check
    {{nix_develop}} cargo metadata --locked --format-version 1 > /dev/null
    {{nix_develop}} cargo clippy --workspace --all-targets --all-features -- -D warnings
    {{nix_develop}} cargo rdme --check --heading-base-level 0

# JS/TS style gate (prettier + eslint; mirrors CI "Check JS/TS style")
check-style:
    cd js && npm run check:style

# Offline threat-model tooling: lock drift and Python style/lint.
check-threat-model:
    nix develop .#threat-model -c bash -lc 'cd scripts/threat_model && uv lock --check && ruff check . && ruff format --check .'

# Offline whiff-learning tooling: lock drift and Python style/lint.
check-whiff-model:
    nix develop .#threat-model -c bash -lc 'cd scripts/whiff_model && uv lock --check && ruff check . && ruff format --check .'

# Heavy JS/TS gate: ts-rs binding drift + typecheck. Run when you change JS/TS or an exported (ts-rs) Rust type. Needs built wasm pkg + JS deps.
check-types:
    cd js/player && npm run check
    cd js/stat-evaluation-player && npm run check

# Version bump (requires version as argument)
# Updates workspace version and subtr-actor dependency in bindings, tags and pushes
bump version:
    python3 scripts/sync_release_versions.py "{{version}}"
    python3 scripts/check_release_versions.py
    git add -u
    git commit -m "Bump version to {{version}}"
    git tag -a "v{{version}}" -m "Release v{{version}}"
    git push && git push --tags
