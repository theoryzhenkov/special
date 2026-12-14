---
scope: L3
summary: "Sentinel for the agent card and reference in assets/ — flags them when the standard changes"
depends:
  - docs/files/L0-files@3098ee021a05
  - docs/files/L1-files@f25f27ad6402
  - docs/files/L1-files-typed@3ee40063032c
  - docs/files/L2-files@fff12ec6dfc9
  - docs/files/L1-files-assertions@a445e8143eeb
  - docs/files/L2-files-assertions@58e6649943ae
  - docs/L0-documentation-style@8f55a45a2b8a
  - docs/L0-tooling@7b28b1458614
  - docs/L0-divergence@cf151672c451
  - docs/L1-documentation-style@0cdae9434bb3
dependents:
  - docs/L1-agent-setup
---

# Agent reference sentinel

This file brings the two agent artifacts into the dependency graph: `assets/special.md`, the always-loaded card, and `assets/special-reference.md`, the full reference agents fetch on demand. Neither is a SPECial file; they are distribution artifacts. When a document listed in `depends` changes, this sentinel goes stale, and both artifacts must be checked against the change before its `seen` hashes are updated.
