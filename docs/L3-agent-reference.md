---
scope: L3
summary: "Sentinel for assets/special.md — tracks when the agent reference needs updating"
depends:
  - docs/files/L0-files
  - docs/files/L1-files
  - docs/files/L1-files-typed
  - docs/files/L2-files
  - docs/files/L1-files-assertions
  - docs/files/L2-files-assertions
  - docs/L0-documentation-style
  - docs/L0-tooling
  - docs/L0-divergence
dependents:
  - docs/L1-agent-setup
---

# Agent reference sentinel

This file tracks dependencies for `assets/special.md`, the downloadable agent reference. When any dependency listed above is modified, this sentinel goes stale, signaling that `assets/special.md` needs regeneration.

The agent reference itself is not a SPECial file — it is a standalone distribution artifact. This sentinel bridges it into the dependency graph.
