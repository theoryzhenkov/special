---
scope: L1
summary: "Deviation register contract — DEVIATION type, table format, references, staleness"
depends:
  - docs/L0-divergence#what-deviations-are@43e8f23cff96
  - docs/files/L1-files-typed#type@0679fa9b5a8f
  - docs/files/L1-files-typed#status@b9174c5c8efa
  - docs/files/L2-files-assertions#assertion-ids@4256bda5bd69
  - docs/files/L1-files#depends@3401ae0b2485
dependents:
  - docs/L3-agent-reference
---

# Deviation registers

A deviation register is a `DEVIATION`-typed file that records each intentional divergence between a spec and its implementation in a table, and depends on every spec it cites so spec changes flag it for review. Why registers exist, and what does not count as a deviation, is in [L0-divergence](L0-divergence.md).

## Assertions {#assertions}

| ID                     | Sev.   | Assertion                                                                                     |
| ---------------------- | ------ | --------------------------------------------------------------------------------------------- |
| register-type          | MUST   | A register declares `type: DEVIATION`; its lifecycle defaults to `permanent`.                 |
| no-register-status     | MUST   | A register has no `status` field; each row's `Disposition` carries its state.                 |
| deviation-table-format | MUST   | Deviations appear as Markdown tables under a heading containing "Deviations", with `Ref`, `Spec says`, `Reality`, and `Rationale` columns. |
| ref-qualified          | MUST   | `Ref` names a spec claim as `path#id`, where `id` is an assertion ID or a section anchor.      |
| depends-on-cited       | MUST   | A register depends on every spec claim it cites in a `Ref`.                                    |
| disposition-values     | MUST   | `Disposition` is `accepted` (the default), `superseded`, or `reconciled-into-spec`.           |
| one-organization       | SHOULD | A project organizes its registers one way: one global register, one per domain, or one file per deviation. |

## 1. The DEVIATION type {#deviation-type}

A deviation register is a SPECial file with `type: DEVIATION`. Unlike other recommended types, `DEVIATION` defaults to the `permanent` [lifecycle](files/L1-files-typed.md#lifecycle) — a deviation is a durable fact about the system, not temporary work. A register is therefore a living document: it grows as new divergences are accepted and shrinks as old ones are reconciled back into the spec.

A `DEVIATION` file carries no [`status`](files/L1-files-typed.md#status) field. The per-row `Disposition` column (below) serves the same purpose at the row level.

## 2. Deviation tables {#deviation-tables}

Deviations are declared in the register body as Markdown tables under a heading containing the word "Deviations". A register may have multiple deviation sections (e.g., one per domain).

### 2.1. Table schema {#table-schema}

| Column        | Required | Description                                                                  |
| ------------- | -------- | ---------------------------------------------------------------------------- |
| `Ref`         | yes      | The spec claim being diverged from: `path#assertion-id` or `path#section`.   |
| `Spec says`   | yes      | What the specification requires (quoted or paraphrased).                     |
| `Reality`     | yes      | What the implementation actually does.                                      |
| `Rationale`   | yes      | Why the divergence is intentional and acceptable.                            |
| `Disposition` | no       | `accepted` (default) \| `superseded` \| `reconciled-into-spec`.             |

Example:

```markdown
### Deviations

| Ref                              | Spec says                | Reality                | Rationale                         | Disposition |
| -------------------------------- | ------------------------ | ---------------------- | --------------------------------- | ----------- |
| docs/auth/L1-auth#token-fields   | Tokens carry `signature` | Tokens carry `mac`     | Legacy clients validate MAC only  | accepted    |
| docs/auth/L1-auth#expiry-window  | 15-minute expiry         | 60-minute expiry       | Mobile client refresh constraints | accepted    |
```

### 2.2. Referencing spec claims {#referencing-spec-claims}

`Ref` points at the precise spec claim being diverged from. When the claim is an [assertion](files/L2-files-assertions.md#assertion-ids), use its qualified ID: `docs/auth/L1-auth#token-fields`. When it is a prose section, use the path and the section's anchor: `docs/auth/L2-auth-flow#token-issuance`.

## 3. Staleness integration {#staleness-integration}

A deviation register declares every spec it references as a `depends` entry. This is what makes divergences visible from the spec: each referenced spec lists the register among its `dependents`, and the staleness rule applies normally — when a referenced spec section changes, its hash no longer matches the register's `seen`, and the register is flagged for re-verification.

```yaml
# docs/deviations.md
---
type: DEVIATION
scope: L1
summary: "Recorded divergences between the auth spec and its implementation"
depends:
  - docs/auth/L1-auth#assertions@3c8e0b91d4f7
---
```

Reviewing a flagged register means checking each deviation against the changed spec:

- If the spec changed such that the divergence no longer exists, set the row's `Disposition` to `reconciled-into-spec` (and, ideally, remove the row once reconciled).
- If the divergence still holds, update the entry's `seen` to the spec's current hash.

A change to code that makes a recorded divergence inaccurate (e.g., the implementation catches up to the spec) is **not** automatically detected — code is not part of the staleness graph, the same limitation that applies to [realization](files/L1-files-assertions.md#realization). Reconciliation there is manual, recorded via the `Disposition` column. A referenced spec's [`code`](files/L1-files.md#code) globs give tooling a hint: code that changed after the register did is worth checking against its rows.

## 4. Organization {#organization}

A project may keep a single global register, one register per domain, or one file per deviation. A single register with a table is the lightest form and mirrors the [assertion table](files/L1-files-assertions.md) convention; per-domain registers give finer staleness granularity. Choose one and stay consistent.
