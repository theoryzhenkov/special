---
scope: L0
summary: "Why SPECial exists: a verified link graph and section-query engine over Markdown and code, with domain rules moved into declarative profiles."
---

# SPECial

SPECial links pieces of text across a repository, detects when a linked target changes, and extracts exact slices of text within a token budget. It works across Markdown documents and source code through one addressing and hashing model.

## Responsibility boundary {#boundary}

SPECial owns a verified graph of text. Files, Markdown sections, and named code regions are addressable nodes (`path` or `path#id`). Directed links connect them, optionally stamped with the target's content hash (`@seen`). The CLI validates the graph, answers targeted queries, reads slices with bounded link expansion, and updates `@seen` hashes after review.

SPECial knows no domain. Scope levels (`L0`–`L3`), required metadata fields, filename prefixes, and size budgets are not part of the core engine. They live in declarative profiles so a project can adopt them, change them, or drop them without changing the tool.

SPECial owns no routing, federation, or orchestration. It does not aggregate docs across repositories, invoke models, push hints into agent sessions, or run tests. Playbook composes global docs into a SPECial repository; external tools and harness adapters query `special` over its CLI or `--json` output.

## What SPECial provides {#offer}

- **One address scheme for docs and code:** `path` or `path#id` addresses a whole file, an anchored Markdown heading, or a `@special:start` region in any text or source file.
- **Content-hashed staleness without cascades:** stamping a link with `@seen` flags it when the target's normalized content changes. Updating `@seen` never changes the hash of the file being reviewed, so reviews never cascade.
- **Context-efficient reads:** `special read` pulls only the requested section or region, expands links up to a bounded hop depth and token budget, and previews token totals before loading bodies.
- **Zero-ceremony core checks:** four structural checks (dangling links, stale hashes, duplicate IDs, malformed syntax) plus optional declarative profile checks.
- **Machine-readable graph:** every command supports `--json`, passing arbitrary frontmatter metadata through untouched for downstream routers and scripts.

## Non-goals {#non-goals}

SPECial does not parse programming language ASTs; code regions and code links use simple comment markers so the engine stays fast and language-agnostic. It does not ship assertion tables, test-coverage scanners, or deviation registers — projects that want coverage or policy checks write small scripts over `special ls --json`. Profiles are declarative data, not a rule-scripting language. Ephemeral files carry no special link prohibitions; deleting an ephemeral file that permanent text still links to surfaces directly as a dangling link.

## Specification map {#map}

- [L1-graph](L1-graph.md) — nodes, addresses, Markdown and code markers, links, staleness, and ephemeral paths.
- [L1-profiles](L1-profiles.md) — `special.conf.toml`, declarative profile schema, and the built-in `none` and `standard` profiles.
- [L1-cli](L1-cli.md) — the four commands (`ls`, `read`, `check`, `review`), check rules, exit codes, and JSON schema.
- [L2-hashing](L2-hashing.md) — normalization, extraction rules, reference implementation, and test vectors.
