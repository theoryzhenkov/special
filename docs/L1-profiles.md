---
scope: L1
summary: "Configuration in special.conf.toml and declarative profiles for metadata fields, link kinds, and token budgets."
depends:
  - docs/L0-special#boundary@e5780bd1e965
  - docs/L1-graph#discovery@189d1488b084
  - docs/L1-graph#links@e828a7859b08
  - docs/L1-graph#ephemeral@e3d982670748
code:
  - cli/src/config.rs
---

# Configuration and profiles

Core SPECial validates only the link graph. Conventions such as `L0`–`L3` scopes, required summaries, filename prefixes, and size budgets live in declarative profiles loaded from `special.conf.toml`.

## 1. Project configuration {#config}

`special.conf.toml` sits at the project root:

```toml
version = "0.3"
profile = "standard"               # "none" (default), "standard", or a relative path
root = "docs/L0-special"           # optional entry point (canonical path, no .md)
paths = ["docs"]                   # directories scanned for Markdown doc nodes
code_paths = ["src", "cli"]        # optional; defaults to all non-ignored files outside paths
ephemeral = ["**/eph/**", "**/EPH-*"]
ignore = ["site/**", "fixtures/**"]
ignore_rules = []                  # rule IDs suppressed during check
```

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `version` | `string` | `"0.3"` | Standard version. Missing `version` in an existing config exits 2 with a migration hint. |
| `profile` | `string` | `"none"` | Built-in profile name (`"none"`, `"standard"`) or project-relative path to a `.toml` profile file. |
| `root` | `string` | _(none)_ | Entry-point document path (without `.md`), exposed in `ls --json` for top-level orientation. |
| `paths` | `string[]` | `["."]` | Directories or globs scanned for Markdown document nodes. |
| `code_paths` | `string[]` | _(outside `paths`)_ | Directories or globs scanned for inline `@special:` code markers and regions. |
| `ephemeral` | `string[]` | `["**/eph/**", "**/EPH-*"]` | Globs classifying nodes as ephemeral. |
| `ignore` | `string[]` | `[]` | Extra project-relative globs skipped during scanning. |
| `ignore_rules` | `string[]` | `[]` | Check rule IDs suppressed across the project. |

A project may also define `[fields.*]` and `[links.*]` directly in `special.conf.toml`; local definitions merge over the selected profile.

## 2. Profile schema {#profile-schema}

A profile is a TOML file with two tables — `[fields.<name>]` and `[links.<name>]` — plus optional `ephemeral` and `code_field` defaults. Profiles contain no expressions, conditions, or custom rule scripts.

### Field definitions {#fields}

```toml
[fields.scope]
required = true
values = ["root", "L0", "L1", "L2", "L3"]
prefix = true
prefix_exempt = ["root"]
budgets = { root = 1000, L0 = 2000, L1 = 3000, L2 = 4000, L3 = 4000 }
```

| Property | Type | Default | Enforces |
| --- | --- | --- | --- |
| `required` | `bool` | `false` | `missing-field` (error) if absent or empty on a doc node. |
| `values` | `string[]` | _(any)_ | `invalid-field` (error) if present value is not in the list. |
| `prefix` | `bool` | `false` | `filename-prefix` (error) if filename does not start with `<value>-` (after stripping any ephemeral prefix). |
| `prefix_exempt` | `string[]` | `[]` | Field values exempt from `prefix` checking (e.g. `root` on `README.md`). |
| `budgets` | `map<string, int>` | `{}` | `size-budget` (warning) when a doc node's body tokens exceed the budget for its field value. |

Undeclared frontmatter fields are always allowed and forwarded in `meta` under `--json`.

### Link kind definitions {#link-kinds}

```toml
[links.depends]
seen = true
bundle = true

[links.see]
seen = false
bundle = true
```

| Property | Type | Default | Effect |
| --- | --- | --- | --- |
| `seen` | `bool` | `false` | When `true`, missing `@seen` is reported as `stale-link` and stamped by `review`. |
| `bundle` | `bool` | `true` | When `true`, `read --depth N` traverses links of this kind. |

`code_field` (string, default `"code"`) names the frontmatter field holding code globs.

## 3. Built-in profiles {#builtins}

### `none` (default) {#profile-none}

Bare link engine. No required frontmatter fields, no budgets, no prefix checks. Recognizes `depends` (`seen = true, bundle = true`), `see` (`seen = false, bundle = true`), `code` globs, and inline `@special:` markers.

### `standard` {#profile-standard}

The shipped `L0`–`L3` documentation profile:

```toml
ephemeral = ["**/eph/**", "**/EPH-*"]
code_field = "code"

[fields.summary]
required = true

[fields.scope]
required = true
values = ["root", "L0", "L1", "L2", "L3"]
prefix = true
prefix_exempt = ["root"]
budgets = { root = 1000, L0 = 2000, L1 = 3000, L2 = 4000, L3 = 4000 }

[links.depends]
seen = true
bundle = true

[links.see]
seen = false
bundle = true
```

## 4. Custom policies {#custom-policies}

Checks that go beyond declarative fields and links — such as verifying every spec section has a linked test, enforcing custom lifecycle states, or validating domain-specific tables — belong in small project scripts that consume `special ls --json` or `special check --json`. Keeping profiles free of a rule language keeps the schema small and predictable.
