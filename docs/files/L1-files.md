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
  - docs/L1-documentation-style
  - docs/L1-divergence
---

# File contracts

Every SPECial file carries frontmatter with two required fields, `scope` and `summary`, and optional edges to other files. A `depends` edge records the content hash of what the file was last verified against; when the target's hash no longer matches, the file is potentially stale. `dependents`, `context`, and `code` are navigation only. Typed-document fields are in [L1-files-typed](L1-files-typed.md); naming, configuration, and the hash procedure are in [L2-files](L2-files.md).

## Assertions {#assertions}

| ID                      | Sev.   | Assertion                                                                                     |
| ----------------------- | ------ | --------------------------------------------------------------------------------------------- |
| required-fields         | MUST   | Every SPECial file declares `scope` and `summary`.                                            |
| staleness-rule          | MUST   | A `depends` entry is stale when its `seen` is absent or differs from the target's current content hash; a file with a stale entry is potentially stale. |
| review-sets-seen        | MUST   | Verifying a file against a target sets that entry's `seen` to the target's current hash.      |
| no-review-cascade       | MUST   | Updating `seen` never makes another file stale.                                               |
| depends-source-of-truth | MUST   | `depends` is the source of truth for staleness; `dependents` is a navigation aid only.        |
| edge-symmetry           | SHOULD | Every `depends` edge has a matching file-level `dependents` edge and vice versa, except edges from ephemeral files and to test sentinels. |
| narrow-depends          | SHOULD | `depends` names the narrowest target that can invalidate the file; the root index is not a dependency target. |
| explicit-anchors        | MUST   | Every heading referenced by `section`, `local`, or `path#id` carries an explicit `{#id}` anchor. |
| anchor-namespace        | MUST   | Section anchors and assertion IDs are unique together within a file.                          |
| dangling-ref            | MUST   | A reference to a missing file, anchor, or assertion ID is reported as dangling.               |
| context-weightless      | MUST   | `context` entries never make a file stale and need no inverse edge.                           |
| code-weightless         | MUST   | `code` globs never make a file stale.                                                         |
| code-globs-relative     | MUST   | `code` globs resolve relative to the project root.                                            |

## 1. Frontmatter {#frontmatter}

Frontmatter is YAML between two `---` lines that open the file.

```yaml
---
scope: L1
summary: "OAuth2/OIDC flows, token lifecycle, session management"
depends:
  - docs/auth/L0-auth@7d2f0c4e9a1b                     # file-level
  - docs/auth/L2-user-model#token-schema@91c0e5f3a2b8  # section-level
  - docs/auth/L1-session                                # never verified: stale
  - path: docs/auth/L2-user-model                       # full form, for local
    section: token-claims
    local: validation-rules
    seen: 4be1c09a77d2
context:
  - docs/auth/L1-session#token-refresh
code:
  - src/auth/**
dependents:
  - docs/auth/L2-auth-flow
---
```

### 1.1. Schema {#schema}

| Field        | Type       | Req. | Description                                                                                   |
| ------------ | ---------- | ---- | --------------------------------------------------------------------------------------------- |
| `scope`      | `enum`     | yes  | Depth of detail: `root`, L0–L3. Also the filename prefix.                                     |
| `summary`    | `string`   | yes  | One-line description, used for [navigation](L2-files.md#navigation).                          |
| `depends`    | `(string \| object)[]` | no | Targets whose changes can make this file stale. See [Depends](#depends).                      |
| `dependents` | `string[]` | no   | Inverse of `depends`, for navigation. See [Dependents](#dependents).                          |
| `context`    | `string[]` | no   | Reading list for working on this file. See [Context](#context).                               |
| `code`       | `string[]` | no   | Globs of the implementation this file governs. See [Code](#code).                             |
| `lifecycle`  | `enum`     | no   | `permanent` (default) or `ephemeral`. See [Lifecycle](L1-files-typed.md#lifecycle).           |
| `type`       | `string`   | no   | Document type; also encoded in the filename. See [Type](L1-files-typed.md#type).              |
| `status`     | `string`   | no   | Where a typed document is in its life cycle. See [Status](L1-files-typed.md#status).          |
| `satisfies`  | `string[]` | no   | Assertions a typed document will make true. See [Satisfies](L1-files-typed.md#satisfies).     |

A file's domain comes from its path, not from a field. See [Domain and subdomain](L2-files.md#domain-and-subdomain).

#### 1.1.1. Scope {#scope}

| Level                    | Answers                                                                                     | Access                                                                             |
| ------------------------ | ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| root: Index              | What domains exist in this project?                                                         | Entry point. An agent reads this first to orient and pick a domain.                |
| L0: Context & Motivation | What is this domain, why does it exist, what are the stakes?                                | An agent reads this to decide whether this domain is relevant to its task.         |
| L1: Contracts            | What are the interfaces, invariants, constraints, rules?                                    | An agent reads this to work _with_ the domain without understanding its internals. |
| L2: Structure & Flows    | What are the components, how do they interact, what are the key sequences?                  | An agent reads this to modify or extend the domain.                                |
| L3: Implementation       | What are the implementation patterns, edge cases, known issues, performance considerations? | An agent reads this to debug or optimize within the domain.                        |

#### 1.1.2. Depends {#depends}

Y depends on X when a change to X can make Y wrong. `depends` is the **source of truth** for staleness.

Depend on the narrowest target that can actually invalidate the file: a section rather than a whole file when only one section matters. Edges that fire on irrelevant changes cost reviews, and fruitless reviews teach readers to skip them. Belonging to the same project or domain is not a dependency, and the root index is not a valid target. A file needed only to *understand* this one belongs in [`context`](#context).

| Field     | Type     | Req. | Description                                                                                         |
| --------- | -------- | ---- | --------------------------------------------------------------------------------------------------- |
| `path`    | `string` | yes  | Path to the dependency file.                                                                        |
| `section` | `string` | no   | Anchor ID of the section, or assertion, this file depends on. Omitted: the whole file.              |
| `local`   | `string` | no   | Anchor ID of the section in this file that depends on `section`. Omitted: the whole file.           |
| `seen`    | `string` | no   | [Content hash](L2-files.md#content-hashes) of the target at the last verification. Absent: never verified. |

Entries use the one-line shorthand `path[#section][@seen]` unless they need `local`, as in the [example](#frontmatter) above.

`section` and `local` name sections by **explicit anchor**, never by heading text, so renumbering or rewording a heading breaks nothing. Any heading that a `section`, `local`, or `path#id` reference points at carries one, in attribute-list syntax:

```markdown
## 2.3. Token schema {#token-schema}
```

Section anchors and [assertion IDs](L2-files-assertions.md#assertion-ids) share one namespace per file, so `path#id` addresses either; a `section` that names an assertion scopes the dependency to that one row. A reference to a missing file, anchor, or assertion is dangling, and tooling reports it.

!!! note
    Attribute-list anchors render on MkDocs (with `attr_list`) and Pandoc. GitHub's Markdown view shows them as literal text.

#### 1.1.3. Dependents {#dependents}

`dependents` lists the files that depend on this one, as plain paths: an entry names a file even when the edge it mirrors is section-level. It carries **no semantic weight**: staleness is always computed from `depends`, and tooling can compute the same list as a [reverse-dependency query](L2-files.md#queries). When present, it mirrors `depends`, with two exceptions: permanent files do not list [ephemeral](L1-files-typed.md#lifecycle) dependents, and listing a [test sentinel](L2-files-assertions.md#staleness-integration) is optional.

#### 1.1.4. Context {#context}

`context` lists what an agent should load before working on this file, beyond its `depends`. It answers "what do I need to understand this?", where `depends` answers "what can make this wrong?". Entries are `path` or `path#id` strings:

```yaml
# docs/files/L1-files-assertions.md
context:
  - docs/files/L2-files-assertions#assertion-tables   # the format the contract refers to
```

Context targets never make the file stale and need no inverse. Tooling combines `depends` and `context` into a file's reading set.

#### 1.1.5. Code {#code}

`code` lists the implementation a spec governs, as globs relative to the project root. It takes an agent from a spec straight to its files, the reverse of [`spec:` comments](L2-files-assertions.md#code-linking). Code stays outside the staleness graph, since hashing source trees would turn every refactor into a spec review, so `code` never makes a file stale.

Tooling may derive an advisory signal from version control: files matching `code` that changed after the spec file last did, a hint that the implementation drifted from, or caught up with, its spec.

#### 1.1.6. Staleness {#staleness}

`seen` holds the [content hash](L2-files.md#content-hashes) of an entry's target — the whole file, or only its `section` — when this file was last verified against it.

The staleness rule: an entry is **stale** when it has no `seen`, or its `seen` differs from the target's current hash. A file with a stale entry is **potentially stale** and needs verification against the targets that changed.

If the file is still consistent with a changed target, set `seen` to the target's current hash. If not, edit the file, then set `seen`. Frontmatter is never hashed, so updating `seen` cannot make another file stale: reviews do not cascade. Body edits do: they change the file's hash, and the hash of any section they touch, so every entry pointing at changed text goes stale until its file has been verified.

Hashing takes tooling: the SPECial CLI, once it exists, or the `spechash` shell function in the agent reference. [L3-files-hashing](L3-files-hashing.md) has a reference implementation.
