---
scope: L3
summary: "Sentinel for the agent card and reference in assets/ — flags them when the standard changes"
depends:
  - docs/files/L0-files@3098ee021a05
  - docs/files/L1-files@5f9f4f0a9b87
  - docs/files/L1-files-typed@7cfdf7030f12
  - docs/files/L2-files@0a9eb6d2f958
  - docs/files/L1-files-assertions@b21c65629be2
  - docs/files/L2-files-assertions@9eb60c864634
  - docs/L0-documentation-style@8f55a45a2b8a
  - docs/L0-tooling@2406e3e0060b
  - docs/L0-divergence@7155158285da
  - docs/L1-divergence@55576d2ec0cc
  - docs/L1-documentation-style@0cdae9434bb3
  - docs/files/L3-files-hashing#test-vectors@c37eae3a41a6
dependents:
  - docs/L1-agent-setup
---

# Agent reference sentinel

This file brings the two agent artifacts into the dependency graph: `assets/special.md`, the always-loaded card, and `assets/special-reference.md`, the full reference agents fetch on demand. Neither is a SPECial file; they are distribution artifacts. When a document listed in `depends` changes, this sentinel goes stale, and both artifacts, and the description of them in [L1-agent-setup](L1-agent-setup.md), must be checked against the change before its `seen` hashes are updated. The `spechash` function in the reference must still reproduce the [test vectors](files/L3-files-hashing.md#test-vectors).
