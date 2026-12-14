---
scope: L0
summary: "SPECial CLI overview"
depends:
  - docs/files/L0-files@a5c64520db85
  - docs/files/L1-files@dc998f8249f6
  - docs/files/L1-files-typed@78a6e19ac704
  - docs/files/L2-files@9ee13cd291ab
  - docs/files/L1-files-assertions@0ec50e05218b
  - docs/files/L2-files-assertions@d6ef6eb2c395
dependents:
  - docs/L3-agent-reference
---

# Tooling

SPECial CLI exists to automate the parts that are tedious or error-prone to do by hand:

- Validating frontmatter against the schema
- Detecting stale files by comparing `seen` hashes with current [content hashes](files/L2-files.md#content-hashes), and updating `seen` after a review
- Keeping the dependency graph consistent (matching `depends` / `dependents` edges)
- Reporting [assertion coverage](files/L1-files-assertions.md) — the [realization](files/L1-files-assertions.md#realization) signal
- Indexing [deviation registers](L0-divergence.md) and surfacing a spec's recorded divergences
- Validating domain/subdomain encoding (directory vs filename agreement)
- Reporting code under a spec's [`code`](files/L1-files.md#code) globs that changed after the spec last did

!!! note
CLI is not implemented: this document is a stub for a future CLI L0.
