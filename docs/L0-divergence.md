---
scope: L0
summary: "Recording divergences between spec and implementation"
depends:
  - docs/files/L1-files-assertions#realization@c3c2ba1de2c7
dependents:
  - docs/L1-divergence
  - docs/L3-agent-reference
---

# Divergence

SPECial tracks whether specs are consistent with each other (spec-to-spec staleness) and whether specs are realized by tests (assertion coverage). What it does not capture is the case where the *implementation intentionally differs* from the specification — a deliberate choice, not a missing feature or a bug. Without a home for these, divergences get buried in commit messages and code comments, invisible to anyone reading the spec.

Deviation registers address this. A spec project can keep one or more `DEVIATION`-typed files that record every intentional divergence: what the spec says, what the code does, why, and the disposition. The register links back to the spec claims it diverges from through the existing `depends` mechanism, so a deviation shows up in a spec's `dependents` and participates in staleness — reusing the engine rather than building a parallel one.

This is the as-built principle: keep the specification (intent) and the deviation register (reality) as separate artifacts. Do not edit the divergence back into the spec — a spec that silently records its own exceptions is no longer a statement of intent.

## 1. What deviations are {#what-deviations-are}

A deviation is a recorded, intentional divergence between a specification claim and the implementation. It is **not**:

- A bug — a spec violation is a bug, fixed in code, not recorded as a deviation.
- A missing feature — uncovered by an assertion, tracked as [realization](files/L1-files-assertions.md#realization), not a deviation.
- A spec change — if the code is right and the spec is wrong, update the spec, and its dependents go stale automatically; do not file a deviation.

A deviation is the case where the code is *deliberately* not what the spec says, and both are kept: the spec states the intended design, the register records the standing exception and its rationale.

## 2. How deviations are recorded {#recording}

Deviations live in registers: `DEVIATION`-typed files with one table row per divergence, giving the spec claim, what the spec says, what the code does, why, and the row's disposition. A register depends on the specs it cites, so a spec change flags the register for review, and the spec in turn lists the register among its `dependents`. The register contract is in [L1-divergence](L1-divergence.md).
