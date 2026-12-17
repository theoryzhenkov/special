---
scope: L3
summary: "Sentinel for the agent card and reference in assets/ — flags them when the standard changes"
depends:
  - docs/files/L0-files@3098ee021a05
  - docs/files/L1-files@34cf4f91046c
  - docs/files/L1-files-typed@fa89e2e0342e
  - docs/files/L2-files@abe2e4532746
  - docs/files/L1-files-assertions@b21c65629be2
  - docs/files/L2-files-assertions@24b285c3838e
  - docs/L0-documentation-style@8f55a45a2b8a
  - docs/L0-tooling@3b01d4ebf0a4
  - docs/L0-divergence@cd8a4196fbd4
  - docs/L1-divergence@3b4fe38f9884
  - docs/L1-documentation-style@88849a179448
  - docs/files/L3-files-hashing#test-vectors@c37eae3a41a6
---

# Agent reference sentinel

This file brings the two agent artifacts into the dependency graph: `assets/special.md`, the always-loaded card, and `assets/special-reference.md`, the full reference agents fetch on demand. Neither is a SPECial file; they are distribution artifacts. When a document listed in `depends` changes, this sentinel goes stale, and both artifacts, and the description of them in [L1-agent-setup](L1-agent-setup.md), must be checked against the change before its `seen` hashes are updated. The `spechash` function in the reference must still reproduce the [test vectors](files/L3-files-hashing.md#test-vectors).
