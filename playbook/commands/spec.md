---
description: Initialize, update, or verify SPECial v0.2 documentation for the current project
argument-hint: [domain or topic to document]
---

## Reference

- Read `{{AGENT_HOME}}/docs/special/L0-special.md` for the SPECial v0.2 agent card.
- Consult `{{AGENT_HOME}}/docs/special/L1-special-reference.md` for frontmatter fields, `@seen` content hashes, `special` CLI commands (and shell fallbacks), assertions, typed docs, deviation registers, and scope size budgets.

## Context

- Has `special` CLI: !`command -v special >/dev/null 2>&1 && echo "yes" || echo "no"`
- Has `special.conf.toml`: !`test -f special.conf.toml && echo "yes" || echo "no"`
- Existing spec files: !`find . -name 'L[0-3]-*.md' -o -name 'special.conf.toml' 2>/dev/null | head -30`
- Project structure: !`find . -maxdepth 3 -type f \( -name '*.py' -o -name '*.ts' -o -name '*.rs' -o -name '*.go' -o -name '*.toml' -o -name '*.json' \) | head -40`

## Task

Initialize, update, or verify SPECial v0.2 documentation for this project. Prefer the `special` CLI when available; fall back to the shell queries in `L1-special-reference.md` otherwise.

### If no `special.conf.toml` exists (initialize):

1. **Explore the project** to understand its domains, architecture, and key areas.
2. **Ask the user** which domains to document and where spec files should live (e.g., `docs/`).
3. **Create `special.conf.toml`** with `version = "0.2"`, `root`, `paths`, and `naming_order`.
4. **Create the root file** (e.g., `docs/index.md` or `README.md`) with `scope: root` and `summary` frontmatter.
5. **Create L0 domain files** for each identified domain with SPECial v0.2 frontmatter (`scope`, `summary`).
6. **Link narrow dependencies** via `depends` entries (`path[#id]@<seen>`) and populate hashes with `special review --all` (or `spechash`), never depending on the root.
7. **Verify** with `special check --no-coverage --strict` (or `special check` once tests exist), then report what was created and suggest next steps (L1/L2 specs and assertion tables to add).

### If `special.conf.toml` exists (update):

1. **Orient progressively**: run `special ls` (or `special ls --code <file>` when starting from source files) before loading full bodies; use `special read <path> --depth 1` to bundle a spec with its `depends` and `context`.
2. **Check staleness and validation**: run `special check` and `special stale --diff` to find stale `@seen` hashes, dangling refs, oversized bodies, or uncovered `MUST` assertions. Use `special dependents <target>` to see what depends on a target you edit.
3. **If `$ARGUMENTS` specifies a topic**: create or update spec files for that topic at the appropriate scope (`L0`–`L3`), giving referenced headings `{#id}` anchors and placing `| ID | Sev. | Assertion |` tables before prose in L1–L3 sections.
4. **If no arguments**: address findings from `special check` and scan for undocumented domains or missing `code` globs.
5. **Verify dependents and refresh `@seen`**: for each file staled by an edit, verify it against the changed target (`special stale --diff`); fix its body first if needed, then run `special review <path>`.
6. **Handle divergence properly**: fix buggy code, fix wrong specs, or record intentional, lasting differences in a `type: DEVIATION` register.
7. **Report** what was created/updated, which `@seen` hashes were refreshed, and any remaining findings from `special check`.

### Rules

- Frontmatter requires `scope` (`root`, `L0`–`L3`) and `summary`; optional: `depends`, `context`, `code`, `lifecycle`, `type`, `status`, `satisfies`. Never add `modified`/`reviewed` dates or `dependents` (reverse dependencies are derived from `depends`).
- Filenames carry the scope prefix (`L{0-3}-<name>.md`, with optional lifecycle/type prefixes per `naming_order`). Paths in `depends`, `context`, and `satisfies` are project-root-relative without `.md`.
- Depend on the narrowest `{#id}` section that can invalidate the file, never on the root; put background reading in `context`.
- Open each body with an abstract of at most four sentences, put assertion tables before prose in L1–L3, and stay within scope body size budgets (`root` 1k, `L0` 2k, `L1` 3k, `L2`/`L3` 4k approximate tokens = body bytes ÷ 4).
- When unsure about domain boundaries, scope levels, or whether code or spec is wrong, ask the user.

### Arguments provided

Topic: $ARGUMENTS
