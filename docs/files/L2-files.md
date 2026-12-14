---
scope: L2
summary: "File naming, domain structure, navigation, configuration, path resolution"
depends:
  - docs/files/L0-files#navigation-and-context@fda384ca74f9
  - docs/files/L0-files#project-structure@d3ce6f66e269
  - docs/files/L1-files#scope@5f6d181f1aff
  - docs/files/L1-files-typed#type@0679fa9b5a8f
  - docs/files/L1-files-typed#lifecycle@b21f8255ec2c
---

# File structure

This document covers how SPECial files are named, grouped into domains, navigated, and resolved. Frontmatter contracts and staleness invariants are in [L1-files](L1-files.md); motivation in [L0-files](L0-files.md).

## Assertions {#assertions}

| ID                 | Sev. | Assertion                                                                          |
| ------------------ | ---- | ---------------------------------------------------------------------------------- |
| scope-prefix       | MUST | A file's scope is encoded as its filename prefix.                                  |
| domain-derived     | MUST | A file's domain is derived from its path; it has no frontmatter field.             |
| domain-not-segment | MUST | Domain is not a `naming_order` segment.                                            |
| paths-relative     | MUST | All spec paths are resolved relative to the project root, without the `.md` extension. |
| version-key        | SHOULD | `special.conf.toml` declares the SPECial version the project follows.             |
| no-index-copies    | SHOULD | Summaries are not copied into other files' bodies or into a committed listing; tooling queries the frontmatter instead. |
| frontmatter-yaml   | MUST | Frontmatter is YAML between a first line `---` and the next line that is exactly `---`. |
| hash-body-only     | MUST | File-level hashes cover the body only; frontmatter is never hashed.                |
| section-extent     | MUST | A section's hashed text runs from its anchored heading to the next heading of the same or higher level, ignoring fenced code. |
| hash-normalization | MUST | Line endings, trailing spaces and tabs, and blank-line runs are normalized before hashing. |
| hash-format        | MUST | `seen` is the first 12 lowercase hex digits of the SHA-256 of the normalized UTF-8 text. |

## 1. File naming {#file-naming}

SPECial files encode metadata in two places: **frontmatter** (source of truth) and the **file path** (discoverability aid). The file path can encode scope, [type](L1-files-typed.md#type), [lifecycle](L1-files-typed.md#lifecycle), and [domain](#domain-and-subdomain) using filename prefixes or directory segments interchangeably.

### 1.1. Scope prefix {#scope-encoding}

Every SPECial file encodes its scope level as a filename prefix:

```
L0-security.md
L1-authentication.md
L2-auth-flow.md
L3-token-validation.md
```

The prefix makes scope immediately visible in file listings and allows tools to infer scope without parsing frontmatter.

### 1.2. Type and lifecycle encoding {#type-lifecycle-encoding}

Type and lifecycle can each be expressed as an **uppercase filename prefix** or a **lowercase directory segment**. These two forms are interchangeable — a project may use either or both, as long as the encoding is consistent with frontmatter.

| Encoding              | Filename prefix | Directory segment |
| --------------------- | --------------- | ----------------- |
| Type (e.g. `PLAN`)    | `PLAN-`         | `plan/`           |
| Lifecycle `ephemeral` | `EPH-`          | `eph/`            |

The ordering of lifecycle, type, and scope segments in the file path is a project-level convention. SPECial does not enforce a particular order — choose whichever grouping makes navigating your documentation easiest and stay consistent within the project. The [SPECial CLI](../L0-tooling.md) reads the configured order from [`naming_order`](#configuration) in `special.conf.toml`.

All of the following encode the same file (`lifecycle: ephemeral`, `type: PLAN`, `scope: L1`):

```
# lifecycle → type → scope (default)
docs/security/EPH-PLAN-L1-auth-refactor.md
docs/security/eph/plan/L1-auth-refactor.md

# type → lifecycle → scope
docs/security/PLAN-EPH-L1-auth-refactor.md
docs/security/plan/eph/L1-auth-refactor.md

# type → scope (lifecycle implied by type)
docs/security/PLAN-L1-auth-refactor.md
docs/security/plan/L1-auth-refactor.md
```

Standard permanent documentation uses neither type nor lifecycle encoding — just the scope prefix:

```
docs/security/L0-security.md
```

When type already implies ephemeral lifecycle (e.g. `PLAN`), the `EPH` encoding is redundant and can be omitted:

```
docs/security/plan/L1-auth-refactor.md      # type implies ephemeral
docs/security/PLAN-L1-auth-refactor.md       # same, prefix style
```

### 1.3. Domain and subdomain {#domain-and-subdomain}

A *domain* is a cohesive area of a system — auth, payments, notifications. A *subdomain* is a finer subdivision, such as `oidc` or `sessions` within `auth`. Domains are an **optional** organizational layer: a small project may keep files flat; a larger one groups files into domain directories.

Unlike [type](L1-files-typed.md#type) and [lifecycle](L1-files-typed.md#lifecycle), domain has **no frontmatter field**. It is derived from the file path, following the same derive-over-assert principle as [realization](L1-files-assertions.md#realization): the path is the single source of truth, so domain cannot drift from it.

Domain and subdomain are materialized as directories under a [`paths`](#path-resolution) entry, and may optionally be mirrored in the filename for flat-list self-description. The forms are interchangeable, like type and lifecycle encoding:

```
docs/L0-auth.md                              # filename-only: domain in name, no directory
docs/auth/L0-auth.md                         # directory + filename: domain in both
docs/auth/oidc/L2-auth-oidc-token-flow.md    # directory + filename, with subdomain
docs/auth/oidc/L2-token-flow.md              # directory-only: domain in path, not name
```

When a domain directory is present, it is authoritative. Mirroring the domain in the filename is an optional readability convention and is not parsed as a separate field. When no directory is present, the filename may indicate the domain informally.

Domain is **not** a [`naming_order`](#configuration) segment. `naming_order` governs only the `lifecycle`/`type`/`scope` prefixes; the domain/subdomain/name form the trailing name portion. The full encoded filename is therefore:

```
<lifecycle>-<type>-<scope>-<domain>-<subdomain>-<name>.md
```

with any of lifecycle/type/domain/subdomain omitted when unused. A domain's L0 lives inside its domain directory when one is used:

```
docs/
  auth/                                 # domain
    L0-auth.md                           # domain motivation
    L1-auth.md                           # contracts
    oidc/                                # subdomain
      L2-auth-oidc-token-flow.md
  payments/
    L0-payments.md
```

### 1.4. Glob patterns {#glob-patterns}

The encoding styles give different glob ergonomics. Choose whichever fits the project:

```
# prefix style
L1-*.md              →  all standard L1 contracts
PLAN-*.md            →  all plans (any scope)
PLAN-L1-*.md         →  all L1 plans
EPH-*.md             →  all ephemeral files (prefix-encoded)
*L1-*.md             →  all L1 files including typed ones

# directory style
plan/L1-*.md         →  all L1 plans
plan/**/*.md         →  all plans (any scope)
eph/**/*.md          →  all ephemeral files (directory-encoded)

# domain directories
auth/*.md            →  all files in the auth domain
auth/oidc/*.md       →  all files in the auth/oidc subdomain
*/L0-*.md            →  every domain's L0
```

## 2. Navigation {#navigation}

SPECial uses `summary` and the dependency graph for incremental navigation — both for human readers and agents managing context budgets.

### 2.1. Summary {#summary}

Each file's `summary` is the authoritative one-line description of its contents. An agent that meets a path in a `depends` or `context` list reads that file's summary and scope to decide whether to load its body.

### 2.2. Queries {#queries}

The frontmatter of every file, taken together, is the project's index. SPECial keeps no second copy of it: no committed manifest, no hand-maintained `dependents` list, and no summaries copied into a parent's body. Copies drift without being flagged, and a project-wide listing grows until reading it costs what the scope levels were meant to save.

Tooling answers a fixed set of queries over the frontmatter instead, computed when asked:

| Query                | Returns                                                                                   |
| -------------------- | ----------------------------------------------------------------------------------------- |
| List                 | Path, scope, type, status, approximate body size, and summary; narrowed by directory, scope, type, or governed `code` file |
| Read                 | One or more files, sections, or assertions; optionally frontmatter only, bundled with `depends` and `context` to a chosen depth, or listed as paths and token sizes without bodies |
| Reverse dependencies | Files whose `depends` name a target                                                       |
| Stale                | Stale `depends` entries, their `local` target when set, and optionally a diff since `seen` |
| Assertions           | Assertion IDs and severities, with test coverage                                          |

Sizes are reported in approximate tokens (body UTF-8 bytes ÷ 4, rounded up), so an agent can budget context before it reads. Until a CLI exists, the agent reference documents shell one-liners for the queries that don't need a graph walk. A generated listing is acceptable only as a fallback for agents without shell access: produced on demand, kept out of version control, and never treated as part of the specification.

### 2.3. Root index file {#root-index-file}

A **root index file** (configured as `root` in `special.conf.toml`, default: `README`) serves as the entry point, effectively an `L-1` scope. Its body introduces the project and links its domains for human readers. Nothing depends on it, and [file discovery](#path-resolution) goes through `paths`, not through the root.

```yaml
# README.md
---
scope: root
summary: "Project documentation index"
---
# My Project
```

## 3. Configuration {#configuration}

The project root is the nearest directory at or above the working directory containing `special.conf.toml`. If none is found, SPECial treats the working directory as the project root with default values.

```toml
# special.conf.toml
version = "0.2"                              # SPECial version the project follows
root = "README"                              # entry point file (default: "README")
paths = ["."]                                # directories containing SPECial files (default: ["."])
naming_order = ["lifecycle", "type", "scope"]  # segment order in file paths (default)
# tests = ["tests"]                          # optional paths/globs to scan for linked tests
# ignore = []                                # optional extra glob patterns to skip
# ignore_rules = []                          # optional check rule IDs to suppress
```

| Field          | Type       | Default                          | Description                                                                                                         |
| -------------- | ---------- | -------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `version`      | `string`   | `"0.1"`                          | SPECial version the project follows. Tooling applies that version's rules; absent means 0.1, the last version with date-based staleness. |
| `root`         | `string`   | `"README"`                       | Entry point file, without `.md` extension.                                                                          |
| `paths`        | `string[]` | `["."]`                          | Directories to scan for SPECial files, relative to project root.                                                    |
| `naming_order` | `string[]` | `["lifecycle", "type", "scope"]` | Order of metadata segments in file paths. Used by CLI for parsing and generating file names. See [File naming](#file-naming). |
| `tests`        | `string[]` | _(auto)_                         | Directories or globs to scan for `spec:` test links and `tests/spec/` files. When omitted, tooling scans non-ignored project files outside `paths`. |
| `ignore`       | `string[]` | `[]`                             | Additional relative globs skipped when scanning specs or tests.                                                     |
| `ignore_rules` | `string[]` | `[]`                             | Rule IDs (full `path#id` or bare `id`) suppressed during checks.                                                    |

## 4. Path resolution {#path-resolution}

All SPECial paths are resolved **relative to the project root**, without the `.md` extension.

```toml
# special.conf.toml
paths = ["docs", "src"]
```

```
project/
  special.conf.toml              # paths = ["docs", "src"]
  docs/
    index.md                     # path: docs/index (root file)
    security/                    # domain
      L0-security.md             # path: docs/security/L0-security
    auth/                        # domain
      L1-auth.md                 # path: docs/auth/L1-auth
      oidc/                      # subdomain
        L2-auth-oidc-token-flow.md  # path: docs/auth/oidc/L2-auth-oidc-token-flow
  src/
    auth/
      L3-auth-token-validation.md  # path: src/auth/L3-auth-token-validation
```

!!! note

    SPECial is fully compatible with `mkdocs` (and possibly other markdown static site builders). You can add your mkdocs `docs_dir` to `paths`, and serve SPECial files as public documentation, utilising all of SPECial features for maintaining documentation and synchronising it with live code and specification.

## 5. Content hashes {#content-hashes}

`seen` values in `depends` are content hashes. Every implementation must compute the same hash for the same content, so the procedure is fixed:

1. **Select the target text.** First convert CRLF and CR line endings to LF. For a file-level dependency, the target is the file's body: everything after the frontmatter, which opens with a first line of exactly `---` and closes at the next line of exactly `---`. For a section, the heading line that carries the anchor, through the line before the next heading of the same or a higher level, or the end of the file. For an assertion ID, that assertion's table row. Headings are ATX headings (one to six `#` after at most three spaces of indentation); an anchor is `{#id}` at the end of the heading line, spaces inside the braces allowed, and IDs use letters, digits, `-`, and `_`. An assertion row is a table row whose first cell is the ID and whose second cell is `MUST`, `SHOULD`, or `MAY`. Lines inside fenced code blocks (CommonMark fences) are never headings or assertion rows, and an ID that matches more than one heading or row has no hash.
2. **Normalize.** Strip trailing spaces and tabs from every line, collapse runs of blank lines into one, drop leading and trailing blank lines, and end the text with a single LF.
3. **Hash.** Take the SHA-256 of the normalized text's UTF-8 bytes. `seen` holds its first 12 lowercase hex digits.

Frontmatter is never hashed. That is what keeps reviews from cascading: updating `seen`, rewording a `summary`, or changing a typed document's `status` leaves the file's hash unchanged, so none of its dependents go stale. Normalization keeps whitespace-only edits from triggering reviews. Every other change counts, including a reworded heading.

Twelve hex digits (48 bits) make an accidental collision between two versions of one section negligible while keeping frontmatter readable. A reference implementation and test vectors are in [L3-files-hashing](L3-files-hashing.md).
