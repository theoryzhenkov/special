---
scope: L0
summary: "What the SPECial CLI is for: the checks and queries that are impractical by hand"
depends:
  - docs/files/L0-files#project-structure@d3ce6f66e269
  - docs/files/L1-files#schema@0394a67413cc
  - docs/files/L1-files#staleness@7ede25dfb647
  - docs/files/L1-files#code@1670695344a5
  - docs/files/L2-files#queries@82c30edf67c4
  - docs/files/L2-files#content-hashes@eea125349883
  - docs/files/L1-files-assertions#realization@c3c2ba1de2c7
  - docs/files/L2-files-assertions#coverage-reporting@219226c38a67
---

# Tooling

Part of the standard is impractical without tooling: nobody normalizes and hashes a section by hand to fill in `seen`. The SPECial CLI does that work, along with every check that would otherwise depend on a reader's discipline:

- Answering the [navigation queries](files/L2-files.md#queries) (listing specs by directory, scope, type, or governed `code` file; reading and bundling targets; deriving reverse dependencies) so agents load only what a task needs
- Validating frontmatter against the schema, and reporting dangling references to files, anchors, and assertion IDs
- Detecting stale files by comparing `seen` hashes with current [content hashes](files/L2-files.md#content-hashes), diffing what changed since `seen`, and updating `seen` after a review
- Reporting [assertion coverage](files/L1-files-assertions.md) — the [realization](files/L1-files-assertions.md#realization) signal
- Validating [deviation registers](L1-divergence.md) and surfacing a spec's recorded divergences
- Reporting code under a spec's [`code`](files/L1-files.md#code) globs that changed after the spec last did

!!! note
    The CLI lives in `cli/` (Rust binary `special`). Its contract is [L1-tooling](L1-tooling.md).
