---
scope: L1
summary: "CLI contract for special v0.3: four commands (ls, read, check, review), flags, check rules, exit codes, and JSON schema 2."
depends:
  - docs/L0-special#offer@e7b44ff750a7
  - docs/L1-graph#addresses@9bcbac1078ea
  - docs/L1-graph#staleness@93a5a2668a30
  - docs/L1-profiles#config@0186a4cddd13
  - docs/L1-profiles#profile-schema@fcb8d816e85f
code:
  - cli/src/main.rs
  - cli/src/lib.rs
  - cli/src/commands.rs
  - cli/src/check.rs
  - cli/src/review.rs
  - cli/src/vcs.rs
  - cli/src/error.rs
---

# SPECial CLI

`special` exposes four single-word commands: `ls`, `read`, `check`, and `review`. Only `review` writes files. Default output is one compact line per record; `--json` emits one structured JSON object with `schema: 2`.

## 1. Invocation and exit codes {#invocation}

```text
special <command> [options] [targets…] [--json]
```

| Exit code | Meaning |
| --- | --- |
| `0` | Success (including `check` with warnings only, unless `--strict`). |
| `1` | `check` found errors (or warnings with `--strict`), or a named target in `read`/`review` does not exist. |
| `2` | Usage error, unsupported `version`, malformed `special.conf.toml`, or I/O failure. |

## 2. Commands {#commands}

### `ls` {#cmd-ls}

```text
special ls [path…] [--for <file>…] [--inbound <target>] [--outbound <target>]
           [--stale] [--field <k=v>…] [--ephemeral | --all]
           [--sections] [--code] [--json]
```

Lists matching nodes. By default lists `doc` nodes and excludes ephemeral paths unless `--ephemeral`, `--all`, or an explicit `path` inside an ephemeral directory is passed. Filters intersect:

- `path…`: restricts to files under the given path prefix or exact file.
- `--for <file>…`: matches doc nodes whose `code` globs cover `<file>`, plus any node linked directly to or from `<file>` (in either direction).
- `--inbound <target>`: nodes containing a link to `<target>` (a file target without `#id` matches links to that file or any `#id` inside it).
- `--outbound <target>`: targets linked from `<target>`.
- `--stale`: nodes with at least one stale link.
- `--field <k=v>` (repeatable): matches frontmatter `meta[k] == v` (e.g. `--field scope=L0`).
- `--sections`: expands each node's `#id` headings and regions with their token sizes and hashes.
- `--code`: includes `code` nodes carrying `@special:` markers or regions.

Default text output prints one tab-separated line per node: `path`, `tokens` (e.g. `840t`), key profile fields (e.g. `scope`), ephemeral tag if any, and `summary`.

### `read` {#cmd-read}

```text
special read <target…> [--depth <N>] [--max-tokens <T>] [--paths] [--meta] [--json]
```

Reads files, Markdown `#sections`, or code `#regions`.

- `--depth <N>` (default `0`): appends targets reachable through `bundle = true` links up to `N` hops, deduplicated in breadth-first order and safe on cycles.
- `--max-tokens <T>`: stops adding expanded targets once adding the next target would exceed `T` tokens; requested depth-0 targets are always included. Omitted targets are listed in the footer (`truncated` in JSON) so the caller sees what was skipped and its token cost.
- `--paths`: prints only the resolved targets and token totals without bodies.
- `--meta`: prints frontmatter metadata, outgoing links, and current content hashes instead of bodies.

### `check` {#cmd-check}

```text
special check [path…] [--strict] [--diff] [--ignore <rule>…] [--no-ephemeral] [--json]
```

Validates the graph and active profile across the project (or filtered to findings in `path…`).

| Rule ID | Source | Sev. | Meaning |
| --- | --- | --- | --- |
| `dangling-link` | core | error | Link target file, `#id`, or `local` section does not exist. |
| `stale-link` | core | error | `@seen` differs from current hash, or is missing on a tracked link. |
| `duplicate-id` | core | error | Two headings or `@special:start` regions share an ID in one file. |
| `invalid-syntax` | core | error | Malformed YAML frontmatter or unclosed/mismatched `@special` region marker. |
| `missing-field` | profile | error | Required frontmatter field is absent or empty. |
| `invalid-field` | profile | error | Field value is not in configured `values`. |
| `filename-prefix` | profile | error | Filename does not match `<value>-` for a `prefix = true` field. |
| `size-budget` | profile | warning | Body tokens exceed the configured budget for the field's value. |

- `--diff`: for each `stale-link`, looks up the target's `@seen` version in `jj` or `git` history and attaches a unified diff (degrading gracefully when history is unavailable).
- `--strict`: exits `1` on warnings as well as errors.
- `--ignore <rule>` (repeatable): suppresses findings with that rule ID, in addition to `ignore_rules` in `special.conf.toml`.
- `--no-ephemeral`: skips findings originating from ephemeral files.

### `review` {#cmd-review}

```text
special review <path…> [--only <target>…]
special review --all
```

Updates stale `@seen` hashes to each target's current hash in the named files (or all scanned files with `--all`), across both Markdown frontmatter and inline `@special:` code comments (`@` or `@oldhash` → `@newhash`).

- Requires explicit paths or `--all`; has no default.
- `--only <target>` (repeatable) restricts updates to links targeting those addresses.
- Edits files as text so comments, formatting, key order, and quoting stay intact.
- Atomic across the invocation: writes nothing if any link it would update is dangling.

## 3. JSON output {#json}

Every `--json` response includes `schema: 2` and `command`. Within `schema: 2`, fields may be added but never removed, renamed, or retyped. Exit-2 errors emit `{"schema": 2, "command": "<cmd>", "error": "<message>"}`.

### `ls --json` {#json-ls}

```json
{
  "schema": 2,
  "command": "ls",
  "root": "docs/L0-special",
  "nodes": [
    {
      "path": "docs/L1-graph",
      "kind": "doc",
      "ephemeral": false,
      "tokens": 1120,
      "hash": "a1b2c3d4e5f6",
      "summary": "Graph model: ...",
      "meta": { "scope": "L1", "summary": "Graph model: ..." },
      "code_globs": ["cli/src/graph.rs"],
      "sections": [
        { "id": "addresses", "kind": "heading", "line": 22, "tokens": 140, "hash": "112233445566" }
      ],
      "links": [
        { "kind": "depends", "target": "docs/L0-special#boundary", "local": null, "seen": "998877665544", "stale": false, "line": 5 }
      ]
    }
  ]
}
```

### `read --json` {#json-read}

```json
{
  "schema": 2,
  "command": "read",
  "total_tokens": 960,
  "items": [
    { "target": "docs/L1-graph#addresses", "depth": 0, "tokens": 140, "hash": "112233445566", "text": "## 2. Addresses {#addresses}\n..." }
  ],
  "truncated": [
    { "target": "docs/L2-hashing#extraction", "depth": 1, "tokens": 410 }
  ]
}
```

### `check --json` {#json-check}

```json
{
  "schema": 2,
  "command": "check",
  "findings": [
    {
      "rule": "stale-link",
      "severity": "error",
      "file": "src/auth.rs",
      "line": 14,
      "source": "src/auth.rs#refresh",
      "target": "docs/auth/L1-auth#token-schema",
      "message": "stale: seen a1b2c3d4e5f6, now 82c30edf67c4",
      "diff": null
    }
  ]
}
```

### `review --json` {#json-review}

```json
{
  "schema": 2,
  "command": "review",
  "updated": [
    { "file": "docs/L1-graph", "line": 5, "target": "docs/L0-special#boundary", "old_seen": null, "new_seen": "998877665544" }
  ]
}
```
