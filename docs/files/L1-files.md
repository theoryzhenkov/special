---
scope: L1
summary: "Frontmatter schema, dependency edges, and hash-based staleness contracts"
depends:
  - docs/files/L0-files#approach@1392bbdacfe1
context:
  - docs/files/L2-files#path-resolution
dependents:
  - docs/files/L1-files-typed
  - docs/files/L1-files-assertions
  - docs/files/L2-files
  - docs/files/L2-files-assertions
  - docs/L0-tooling
  - docs/L3-agent-reference
---

# File contracts

This document defines the frontmatter schema and the staleness invariants that govern SPECial files. Typed and ephemeral documents (lifecycle, type, status) are covered in [L1-files-typed](L1-files-typed.md). Motivation is in [L0-files](L0-files.md); file naming, domain structure, and configuration are in [L2-files](L2-files.md).

## 1. Frontmatter {#frontmatter}

Frontmatter is a YAML, TOML or JSON block at the beginning of the `.md` file. Frontmatter is used by SPECial to store structured metadata.

```yaml
---
scope: L1
summary: "OAuth2/OIDC flows, token lifecycle, session management"
depends:
  - path: auth/L2-user-model
    section: token-schema
    local: validation-rules
    seen: 91c0e5f3a2b8
context:
  - auth/L1-session#token-refresh
dependents:
  - path: auth/L2-auth-datastructures
---
```

### 1.1. Schema {#schema}

| Field        | Type       | Required | Description                                                            |
| ------------ | ---------- | -------- | ---------------------------------------------------------------------- |
| `scope`      | `enum`     | yes      | Depth of detail: `root`, L0–L3. Also expressed in file name.           |
| `summary`    | `string`   | yes      | One-line description, used for [navigation](L2-files.md#navigation).  |
| `lifecycle`  | `enum`     | no       | `permanent` (default) or `ephemeral`. See [Lifecycle](L1-files-typed.md#lifecycle). |
| `type`       | `string`   | no       | Document type. Also expressed in file name. See [Type](L1-files-typed.md#type).     |
| `status`     | `string`   | no       | Lifecycle status of a typed doc. See [Status](L1-files-typed.md#status).           |
| `satisfies`  | `string[]` | no       | Assertions a typed doc will make true, as `path#id`. See [Satisfies](L1-files-typed.md#satisfies). |
| `depends`    | `object[]` | no       | This file can become stale after changes to these files.               |
| `dependents` | `object[]` | no       | These files can become stale after changes to this file.               |
| `context`    | `string[]` | no       | Reading list: files or sections to load before working on this file. No staleness weight. |
| `code`       | `string[]` | no       | Globs of the implementation this file governs. Navigation only. See [Code](#code).        |

A file's domain is derived from its path, not a frontmatter field. See [Domain and subdomain](L2-files.md#domain-and-subdomain).

#### 1.1.1. Scope {#scope}

| Level                    | Answers                                                                                     | Access                                                                             |
| ------------------------ | ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| root: Index              | What domains exist in this project?                                                         | Entry point. An agent reads this first to orient and pick a domain.                |
| L0: Context & Motivation | What is this domain, why does it exist, what are the stakes?                                | An agent reads this to decide whether this domain is relevant to its task.         |
| L1: Contracts            | What are the interfaces, invariants, constraints, rules?                                    | An agent reads this to work _with_ the domain without understanding its internals. |
| L2: Structure & Flows    | What are the components, how do they interact, what are the key sequences?                  | An agent reads this to modify or extend the domain.                                |
| L3: Implementation       | What are the implementation patterns, edge cases, known issues, performance considerations? | An agent reads this to debug or optimize within the domain.                        |

#### 1.1.2. Depends {#depends}

If changes to file X can affect file Y, then Y depends on X. For example, if changes in `L0-accessibility` can affect `L1-user-interface`, then `L1-user-interface` sets `depends: [L0-accessibility]`.

Depend on the narrowest target that can actually invalidate this file — a section rather than a whole file when only one section matters. Every edge that fires on an irrelevant change costs a review, and reviews that never find anything teach readers to skip them. Belonging to the same project, domain, or standard is not a dependency: the root index in particular is almost never a valid `depends` target. If a file only needs another one to be *understood*, list it in [`context`](#context) instead.

`depends` is the **source of truth** for staleness detection. Each entry has the following schema:

| Field     | Type     | Required | Description                                                                                                  |
| --------- | -------- | -------- | ------------------------------------------------------------------------------------------------------------ |
| `path`    | `string` | yes      | Path to the dependency file.                                                                                 |
| `section` | `string` | no       | Anchor ID of the section (or assertion) in the dependency file that this file depends on. If omitted, the dependency is file-level. |
| `local`   | `string` | no       | Anchor ID of the section in this file that depends on `section`. If omitted, the whole file is considered dependent. |
| `seen`    | `string` | no       | [Content hash](L2-files.md#content-hashes) of the target when this file was last verified against it. Absent means never verified. See [Staleness](#staleness). |

When `section` and `local` are specified, staleness is scoped: only changes under that heading in the dependency are relevant, and only the local heading needs review.

`section` and `local` name sections by **explicit anchor**, never by heading text. A heading that any `section`, `local`, or `path#id` reference points at carries an anchor in attribute-list syntax:

```markdown
## 2.3. Token schema {#token-schema}
```

Heading text and numbering can then change freely: renumbering a document or rewording a heading leaves every reference intact. A reference to an anchor that does not exist is a dangling edge, and tooling reports it the same way it reports a missing file.

Section anchors and [assertion IDs](L2-files-assertions.md#assertion-ids) share one namespace per file, so `path#id` addresses either: `docs/auth/L1-auth#token-schema` is a section, `docs/auth/L1-auth#token-fields` an assertion. A `section` that names an assertion scopes the dependency to that single assertion.

!!! note
    Attribute-list anchors render on MkDocs (with the `attr_list` extension), Pandoc, and most static site generators. GitHub's Markdown view shows them as literal text.

Entries can use the one-line shorthand `path[#section][@seen]` whenever `local` is not needed:

```yaml
depends:
  - docs/L0-accessibility@4be1c09a77d2                 # file-level, verified
  - docs/auth/L2-user-model#token-schema@91c0e5f3a2b8  # section-level, verified
  - docs/auth/L0-auth                                  # never verified: always stale
  - path: docs/auth/L2-user-model                      # full form, needed for local
    section: token-schema
    local: validation-rules
    seen: 91c0e5f3a2b8
```

#### 1.1.3. Dependents {#dependents}

Inverse of `depends`. Lists files that depend on this file, used for navigating the dependency graph in the forward direction — after changing a file, its `dependents` tell you which files to check for staleness.

`dependents` carries **no semantic weight** for staleness — that is always computed from `depends`. It exists purely as a navigation aid. Every `depends` edge should have a matching `dependents` edge and vice versa.

`dependents` entries follow the same schema and shorthand rules as `depends`.

#### 1.1.4. Context {#context}

`context` is a reading list: the files or sections an agent should load before working on this file, beyond what `depends` already names. It answers "what do I need to understand this?", where `depends` answers "what can make this wrong?".

```yaml
# docs/files/L1-files-assertions.md
context:
  - docs/files/L2-files-assertions#assertion-tables   # the format, needed to read the contract
```

Entries are `path` or `path#id` strings. Like `dependents`, `context` carries **no semantic weight**: changes to a context target never make this file stale, and context edges need no inverse. Tooling can combine `depends` and `context` to give an agent the minimal reading set for a task.

#### 1.1.5. Code {#code}

`code` lists the implementation a spec governs, as globs relative to the project root:

```yaml
# docs/auth/L1-auth.md
code:
  - src/auth/**
  - cmd/login/main.go
```

It lets an agent go from a spec straight to the files that implement it, without grepping for [`spec:` comments](L2-files-assertions.md#code-linking), which link the other way. Like `context`, `code` carries **no semantic weight**: code stays outside the staleness graph, because hashing source trees would flag every refactor as a spec review.

Tooling may still derive a soft signal from version control: files matching `code` that changed in commits after the spec file itself last changed are reported as "code changed since the spec was last touched". The signal is advisory. It never makes a file stale, but it is the closest SPECial gets to noticing that an implementation has drifted from, or caught up with, its spec.

#### 1.1.6. Staleness {#staleness}

Each `depends` entry records what this file was last verified against: `seen` holds the [content hash](L2-files.md#content-hashes) of the target — the whole dependency file, or only its `section` — at the time of that verification.

The staleness rule: a `depends` entry is **stale** when it has no `seen`, or when its `seen` differs from the target's current hash. A file with at least one stale entry is **potentially stale** and needs verification against the targets that changed.

Verifying resolves it. If the file is still consistent with the target, set the entry's `seen` to the target's current hash. If it is not, edit the file, then update `seen`. Frontmatter is never hashed, so updating `seen` cannot make any other file stale: a review does not cascade. An edit to the body changes this file's own hash, so every entry that points at it goes stale automatically, and the change propagates through the graph until each affected file has been verified. Nobody bumps anything by hand, and an edit cannot be forgotten.

Hashes replace the `modified` and `reviewed` dates of SPECial 0.1. Dates could not order two edits made on the same day, depended on every editor remembering to bump them, and flagged a whitespace fix the same way as a changed invariant. A hash is derived from the content itself. Edit history, when you need it, comes from version control.

Computing a hash takes tooling: the SPECial CLI reports stale entries and updates `seen` after a review. [L3-files-hashing](L3-files-hashing.md) has a reference implementation.

## 2. Assertions {#assertions}

| ID                          | Sev.   | Assertion                                                                                    |
| --------------------------- | ------ | -------------------------------------------------------------------------------------------- |
| required-fields             | MUST   | Every SPECial file declares `scope` and `summary`.                                           |
| staleness-rule              | MUST   | A `depends` entry is stale when its `seen` is absent or differs from the target's current content hash; a file with a stale entry is potentially stale. |
| review-sets-seen            | MUST   | Verifying a file against a target sets that entry's `seen` to the target's current hash.     |
| no-review-cascade           | MUST   | Updating `seen` never makes another file stale.                                              |
| depends-source-of-truth     | MUST   | `depends` is the source of truth for staleness; `dependents` is a navigation aid only.      |
| edge-symmetry               | SHOULD | Every `depends` edge has a matching `dependents` edge and vice versa.                       |
| explicit-anchors            | MUST   | Every heading referenced by `section`, `local`, or `path#id` carries an explicit `{#id}` anchor. |
| anchor-namespace            | MUST   | Section anchors and assertion IDs are unique together within a file.                         |
| dangling-ref                | MUST   | A reference to a missing file, anchor, or assertion ID is reported as dangling.              |
| narrow-depends              | SHOULD | `depends` names the narrowest target that can invalidate the file; the root index is not a dependency target. |
| context-weightless          | MUST   | `context` entries never make a file stale and need no inverse edge.                          |
| code-weightless             | MUST   | `code` globs never make a file stale.                                                        |
| code-globs-relative         | MUST   | `code` globs resolve relative to the project root.                                           |
