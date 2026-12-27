default:
    @just --list

# Create .env and approve .envrc, after cloning
setup:
    [ -f .env ] || cp .env.example .env
    direnv allow .

test:
    cargo test --manifest-path cli/Cargo.toml

lint:
    cargo fmt --check --manifest-path cli/Cargo.toml
    cargo clippy --manifest-path cli/Cargo.toml --all-targets -- -D warnings

fmt:
    cargo fmt --manifest-path cli/Cargo.toml
    nixfmt flake.nix

# Build the documentation site strictly
docs:
    uv run mkdocs build --strict

check: lint test docs
