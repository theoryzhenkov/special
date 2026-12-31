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

check: lint test

theornet_home := env("THEORNET_HOME", home_directory() / "local/area.apps/prj.theornet/repo.home.prj_theornet")

# Preview theornet/ as theor.net/projects/special, using a checkout of the website
site:
    just --justfile "{{ theornet_home }}/justfile" dev-project special "{{ justfile_directory() }}"
