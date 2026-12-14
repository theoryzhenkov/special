---
scope: L1
summary: "Typed and ephemeral documents — lifecycle, type, status, and their edge rules"
depends:
  - docs/files/L1-files#depends@3401ae0b2485
  - docs/files/L1-files#dependents@f39a60e5fdcf
context:
  - docs/files/L2-files#type-lifecycle-encoding
dependents:
  - docs/files/L2-files
  - docs/L1-divergence
  - docs/L3-agent-reference
---

# Typed documents

Most SPECial files are permanent documentation. Some exist for a bounded period or serve a specific purpose — plans, issues, RFCs, deviation registers. This document defines the frontmatter fields that classify them and the rules that keep their lifecycle from damaging permanent documentation. The core schema is in [L1-files](L1-files.md).

## Assertions {#assertions}

| ID                        | Sev.   | Assertion                                                                                    |
| ------------------------- | ------ | -------------------------------------------------------------------------------------------- |
| no-permanent-on-ephemeral | MUST   | A permanent file never depends on an ephemeral file.                                         |
| type-default-lifecycle    | MAY    | A type's default lifecycle applies unless overridden by an explicit `lifecycle` field.       |
| satisfies-ids-exist       | MUST   | Every `satisfies` entry names an existing assertion.                                         |
| satisfies-covered-on-done | SHOULD | Every `satisfies` assertion has a passing linked test before a `PLAN` reaches `done` or an `ISSUE` reaches `resolved`. |

## 1. Lifecycle {#lifecycle}

`lifecycle` distinguishes permanent documentation from temporary specifications that exist for a bounded period — feature plans, implementation designs, branch-scoped work.

| Value       | Meaning                                                                                                             |
| ----------- | ------------------------------------------------------------------------------------------------------------------- |
| `permanent` | Default. Omitting the field is equivalent to `permanent`. Part of the long-lived documentation.                     |
| `ephemeral` | Temporary specification. Expected to be deleted when the work it supports is complete (e.g. after a branch merges). |

Some [document types](#type) default to `ephemeral`. An explicit `lifecycle` value in frontmatter always takes precedence over the type-implied default.

Lifecycle can also be encoded in [file naming](L2-files.md#file-naming) via the `EPH` prefix or `eph/` directory segment. Frontmatter is the source of truth.

Ephemeral files follow the same frontmatter schema as permanent files. The differences are in how they participate in the dependency graph:

- **Ephemeral → permanent `depends`: one-way.** An ephemeral file may `depends` on permanent files. The permanent files do **not** add matching `dependents` entries. Since `dependents` carries [no semantic weight](L1-files.md#dependents), this does not affect staleness detection.
- **Permanent → ephemeral `depends`: forbidden.** A permanent file must never `depends` on an ephemeral file. This ensures deleting ephemeral files never creates dangling references in permanent documentation.
- **Ephemeral → ephemeral: normal rules.** Ephemeral files that form their own subgraph (e.g. a plan with a detailed design underneath) use standard bidirectional `depends`/`dependents` edges. They share a lifecycle and are deleted together.

Staleness tracking works normally for ephemeral files: if a permanent dependency changes, the ephemeral file is flagged stale. The difference is that staleness never propagates _from_ an ephemeral file into permanent files, because no permanent file depends on it.

## 2. Type {#type}

`type` classifies the purpose of a document. Standard documentation files omit the field.

The type set is open — any uppercase string is valid. The following types are recommended:

| Type     | Purpose                                          | Default lifecycle |
| -------- | ------------------------------------------------ | ----------------- |
| _(none)_ | Standard documentation                           | `permanent`       |
| `PLAN`   | Implementation plans, feature designs            | `ephemeral`       |
| `ISSUE`  | Tracked problems, bugs, improvement requests     | `ephemeral`       |
| `RFC`    | Requests for comment, proposals under discussion | `ephemeral`       |
| `DEVIATION` | Recorded divergences between spec and implementation | `permanent`   |

When a type has a default lifecycle, that default applies unless overridden by an explicit `lifecycle` field. Custom types default to `permanent`.

`DEVIATION` is the one recommended type that defaults to `permanent` — a deviation is a durable fact about the system, not temporary work. Deviation registers are covered in [L1-divergence](../L1-divergence.md).

Type can also be encoded in [file naming](L2-files.md#type-lifecycle-encoding) via a filename prefix or directory segment. Frontmatter is the source of truth.

## 3. Status {#status}

`status` records where a typed document sits in its own lifecycle — distinct from [`lifecycle`](#lifecycle) (how long the document lives) and from [realization](L1-files-assertions.md#realization) (whether code matches the spec). It applies to typed documents whose purpose implies a life cycle: plans, issues, RFCs. Permanent, un-typed specifications carry no `status` — their state is [realization](L1-files-assertions.md#realization), derived from assertions.

The value set is open; recommended values are conventional per type:

| Type        | Recommended status values                                      |
| ----------- | -------------------------------------------------------------- |
| `PLAN`      | `draft` → `accepted` → `in-progress` → `done` \| `abandoned`  |
| `RFC`       | `draft` → `accepted` → `superseded`                           |
| `ISSUE`     | `open` → `resolved` \| `wont-fix`                             |
| `DEVIATION` | _(no `status`; the register's `disposition` column covers it)_ |

Status lives in frontmatter, which [content hashes](L2-files.md#content-hashes) exclude, so a status change does not make dependents stale. When an ephemeral document reaches a terminal status (`done`, `abandoned`, `resolved`, `wont-fix`, `superseded`), it is a candidate for deletion under its [ephemeral lifecycle](#lifecycle).

## 4. Satisfies {#satisfies}

`satisfies` lists the assertions a `PLAN` or `ISSUE` will make true, as qualified IDs:

```yaml
# docs/auth/plan/L2-refresh-rotation.md
type: PLAN
status: in-progress
depends:
  - docs/auth/L1-auth#token-fields@3c8e0b91d4f7
context:
  - docs/auth/L2-auth-flow#token-issuance
satisfies:
  - docs/auth/L1-auth#token-fields
  - docs/auth/L1-auth#expired-reject
```

With section-precise `depends` and [`context`](L1-files.md#context), a typed document becomes a self-contained hand-off. A coordinator gives a worker agent the plan plus exactly the sections it names, and the `satisfies` list tells the worker what done means. When the document reaches a terminal status, coverage is the acceptance check: each listed assertion has a linked, passing test before a `PLAN` moves to `done` or an `ISSUE` to `resolved`.

`satisfies` carries no staleness weight and, like any edge from an ephemeral file, needs no inverse in the permanent spec. Its entries must name assertions that exist; a renamed or removed assertion leaves a dangling reference that tooling reports.
