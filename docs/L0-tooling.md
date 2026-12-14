---
scope: L0
summary: "What the SPECial CLI is for: the checks and queries that are impractical by hand"
depends:
  - docs/files/L0-files#project-structure@d3ce6f66e269
  - docs/files/L1-files#schema@b47dacc793cb
  - docs/files/L1-files#staleness@ec51dcfa955f
  - docs/files/L1-files#code@29696a2ee580
  - docs/files/L2-files#queries@5f0b6902c859
  - docs/files/L2-files#content-hashes@3582a957be67
  - docs/files/L2-files#domain-and-subdomain@c551536003c4
  - docs/files/L1-files-assertions#realization@c3c2ba1de2c7
  - docs/files/L2-files-assertions#coverage-reporting@219226c38a67
dependents:
  - docs/L3-agent-reference
---

# Tooling

Since SPECial 0.2, part of the standard is impractical without tooling: nobody normalizes and hashes a section by hand to fill in `seen`. The SPECial CLI does that work, along with every check that would otherwise depend on a reader's discipline:

- Answering the [navigation queries](files/L2-files.md#queries) (summaries, frontmatter, sections, reverse dependencies, reading sets) so agents load only what a task needs
- Validating frontmatter against the schema, and reporting dangling references to files, anchors, and assertion IDs
- Detecting stale files by comparing `seen` hashes with current [content hashes](files/L2-files.md#content-hashes), and updating `seen` after a review
- Keeping the dependency graph consistent (matching `depends` / `dependents` edges)
- Reporting [assertion coverage](files/L1-files-assertions.md) — the [realization](files/L1-files-assertions.md#realization) signal
- Indexing [deviation registers](L0-divergence.md) and surfacing a spec's recorded divergences
- Validating domain/subdomain encoding (directory vs filename agreement)
- Reporting code under a spec's [`code`](files/L1-files.md#code) globs that changed after the spec last did

!!! note
    The CLI is not implemented yet. Its design will be specified in this domain.
