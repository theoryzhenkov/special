---
scope: L1
summary: "SPECial CLI contract: invocation, single-word commands, checks, coverage, review, and JSON output"
depends:
  - docs/L0-tooling@3b01d4ebf0a4
  - docs/files/L1-files#assertions@3645b330baac
  - docs/files/L1-files#depends@3401ae0b2485
  - docs/files/L1-files#staleness@7ede25dfb647
  - docs/files/L1-files-typed#assertions@d33a12cdfdef
  - docs/files/L2-files#assertions@87ea0e8ac9f5
  - docs/files/L2-files#queries@82c30edf67c4
  - docs/files/L2-files#configuration@812fed775c8b
  - docs/files/L2-files#content-hashes@eea125349883
  - docs/files/L2-files-assertions#assertions@e2a4cd8305f8
  - docs/files/L2-files-assertions#test-linking@b64bb82c7a27
  - docs/files/L3-files-hashing#test-vectors@c37eae3a41a6
  - docs/L1-documentation-style#size-budgets@81e14be68248
  - docs/L1-divergence#assertions@87347aef35eb
code:
  - cli/**
---

# SPECial CLI

`special` answers the [navigation queries](files/L2-files.md#queries), checks a project against the standard (including assertion coverage), and records reviews by updating `seen` hashes. This file defines its project discovery, single-word commands, check rules, and output guarantees. Why the CLI exists is in [L0-tooling](L0-tooling.md).

## Assertions {#assertions}

| ID                   | Sev.   | Assertion                                                                                                        |
| -------------------- | ------ | ---------------------------------------------------------------------------------------------------------------- |
| project-discovery    | MUST   | Project root is the nearest ancestor directory with `special.conf.toml`, or cwd with defaults if none exists.    |
| version-gate         | MUST   | Exit code 2 when the configured `version` is unsupported; missing `version` means 0.1.                           |
| scan-paths           | MUST   | Scan SPECial files only under `paths` (skipping `ignore` globs); read other Markdown only as edge targets.       |
| target-syntax        | MUST   | Targets use `path[#id]` relative to project root; leading `./` and trailing `.md` are normalized away.           |
| output-paths         | MUST   | Output names spec files relative to project root without `.md`.                                                  |
| read-only            | MUST   | Only `review` writes files.                                                                                      |
| exit-codes           | MUST   | Exit 0 on success, 1 on check errors or missing named target, 2 on usage, config, or I/O errors.                 |
| compact-text         | SHOULD | Default text output is one compact line per record with no decorative chrome.                                    |
| finding-cites-rule   | MUST   | Every `check` finding cites its enforced assertion as `path#id`.                                                 |
| finding-severity     | MUST   | Severity is `error` for `MUST` assertions and `warning` for `SHOULD` assertions.                                 |
| strict-warnings      | MUST   | `check` exits 1 on errors, and with `--strict` also on warnings.                                                 |
| check-filtering      | MUST   | `check` honors `--ignore <rule>`, `ignore_rules` (full `path#id` or bare `id`), and `--no-coverage`.             |
| hash-vectors         | MUST   | `special hash` reproduces every [test vector](files/L3-files-hashing.md#test-vectors).                           |
| rdeps-from-depends   | MUST   | `dependents` is computed strictly from `depends` entries.                                                        |
| code-lookup          | MUST   | `ls --code <path…>` returns every spec whose `code` globs match any given project-relative path.                 |
| read-depth           | MUST   | `read --depth <N>` deduplicates and bundles targets with `depends` and `context` up to `N` hops safely on cycles; `--paths` lists targets and token totals only. |
| size-tokens          | MUST   | Sizes are body UTF-8 bytes divided by 4, rounded up.                                                             |
| stale-local-and-diff | MUST   | `stale` and `check` emit `local` when set; `stale --diff` diffs since `seen` via VCS history or notes unavailability gracefully. |
| coverage-discovery   | MUST   | Coverage recognizes `spec: path#id` comments (any common comment syntax) and `tests/spec/<spec-name>/<id>.*` files. |
| review-explicit      | MUST   | `review` acts only on given files or `--all`; it has no default.                                                 |
| review-seen-only     | MUST   | `review` alters only `seen` values, preserving every other byte of the file.                                     |
| review-entry-form    | MUST   | `review` writes missing `seen` in the entry's form (`@hash` on shorthand, `seen:` on full-form).                 |
| review-atomic        | MUST   | `review` writes nothing if any entry it would update points at a missing target.                                 |
| json-flag            | MUST   | With `--json`, a command emits exactly one JSON document to stdout with a `schema` field.                        |
| json-stable          | MUST   | Within one `schema` value, JSON fields are only added, never removed, renamed, or retyped.                       |

## 1. Invocation {#invocation}

```
special <command> [options] [targets…] [--json]
```

The CLI resolves the project per [configuration](files/L2-files.md#configuration) and implements version 0.2 only. A 0.1 project gets exit code 2 and a pointer to the migration steps in the changelog. Default text output is compact for both people and agents; scripts that parse output pass `--json`.

## 2. Commands {#commands}

Every command is a single word; flags control scope, depth, and format.

| Command                                                       | Does                                                                             |
| ------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `ls [dir…] [--scope <S>] [--type <T>] [--code <path>…]`       | Lists matching specs with scope, type, status, body token size, and summary      |
| `read <target…> [--depth <N>] [--paths] [--meta]`             | Reads files, sections, or assertions; optionally bundles `depends` and `context` |
| `check [--strict] [--no-coverage] [--ignore <rule>…] [path…]` | Runs [checks](#checks) across the project, or filters findings to named files    |
| `stale [--diff] [path…]`                                      | Lists stale `depends` entries (with `local` when set), optionally diffing VCS    |
| `review <path…> [--only <target>…]`, `review --all`           | Sets `seen` on the files' `depends` entries; see [review](#review)               |
| `dependents <target>`                                         | Lists files whose `depends` name the target or any section inside it             |
| `assertions [--uncovered] [path…]`                            | Lists assertion IDs, severities, and linked test coverage                        |
| `hash <target>`                                               | Prints a target's [content hash](files/L2-files.md#content-hashes)               |

### Query details {#query-details}

- **`ls`**: positional `dir…` arguments narrow by directory (domain). `--code <path…>` normalizes each path relative to project root and matches against `code` globs. Multiple filters intersect.
- **`read`**: `--depth 0` (default) prints only the requested targets. `--depth 1` appends their direct `depends` and `context` targets; higher values walk further hops while deduplicating and breaking cycles. `--paths` prints resolved targets and token totals without bodies. `--meta` prints frontmatter only.
- **`dependents`**: a target without `#id` matches every `depends` entry naming that file, with or without a section.
- **`stale --diff`**: finds the target file's last jj or git revision matching `seen`, extracts that target text, and prints a unified diff against current text. Outside VCS, or if `seen` is absent from history, it still reports the stale entry with an unavailable-diff note.

## 3. Checks {#checks}

`check` reports one finding per violation; severity follows from the cited assertion.

| Rule                                                  | Sev.    | Finding                                                                  |
| ----------------------------------------------------- | ------- | ------------------------------------------------------------------------ |
| `docs/files/L2-files#frontmatter-yaml`                | error   | Frontmatter missing or not a YAML mapping                                |
| `docs/files/L1-files#required-fields`                 | error   | `scope` or `summary` missing                                             |
| `docs/files/L2-files#scope-prefix`                    | error   | `scope` disagrees with filename prefix                                   |
| `docs/files/L1-files#dangling-ref`                    | error   | `depends`, `context`, `local`, or `spec:` link names a missing target    |
| `docs/files/L1-files#staleness-rule`                  | error   | `depends` `seen` is missing or differs from current hash                 |
| `docs/files/L1-files#anchor-namespace`                | error   | Duplicate heading anchor or assertion ID in one file                     |
| `docs/files/L1-files-typed#no-permanent-on-ephemeral` | error   | Permanent file depends on ephemeral file                                 |
| `docs/files/L1-files-typed#satisfies-ids-exist`       | error   | `satisfies` entry names a missing assertion                              |
| `docs/files/L2-files-assertions#must-coverage`        | error   | `MUST` assertion has no linked test                                      |
| `docs/L1-divergence#no-register-status`               | error   | `type: DEVIATION` register declares `status`                             |
| `docs/L1-divergence#depends-on-cited`                 | error   | `DEVIATION` register cites a `Ref` not covered by its `depends`          |
| `docs/L1-divergence#disposition-values`               | error   | `DEVIATION` row uses an invalid disposition                              |
| `docs/files/L1-files#narrow-depends`                  | warning | `depends` targets the root index                                         |
| `docs/L1-documentation-style#size-budget`             | warning | Body exceeds its scope's [size budget](L1-documentation-style.md#size-budgets) |

### Coverage and filtering {#coverage-and-filtering}

Coverage scans `tests` from `special.conf.toml`, or non-ignored project files outside `paths` when `tests` is omitted (skipping `.git`, `.jj`, `.venv`, `node_modules`, `dist`, `build`, `target`, `__pycache__`, `site`, `ignore` globs, and binary or unreadable files).

A link matches either a comment `(?:^|\s)(?:#|//|--|/\*|<!--|;|%)\s*spec:\s*<path>#<id>` or `tests/spec/<spec-name>/<name>.<ext>`, where `<name>` matches `<id>` after normalizing `-`/`_` and stripping leading `test_` or trailing `_test`, `.test`, or `.spec`. Rules can be suppressed via `ignore_rules` or `--ignore <rule>` (full `path#id` or bare `id`); `--no-coverage` skips `must-coverage` and test scanning.

## 4. Review {#review}

`review` records that a file was checked against its dependencies. For each `depends` entry on each named file (narrowed by `--only` when given), it updates `seen` to the target's current hash and prints changed entries; current entries are untouched.

Run `review` only after verifying the file against changed targets (`--all` is for migrations and initial adoption). `review` edits frontmatter as text rather than re-serializing YAML so comments, key order, and quoting survive.

## 5. JSON output {#json-output}

Every `--json` response is an object with `schema` (currently `1`), `command`, and a command payload. `check` returns:

```json
{
  "schema": 1,
  "command": "check",
  "findings": [
    {
      "rule": "docs/files/L1-files#staleness-rule",
      "severity": "error",
      "file": "docs/L0-tooling",
      "line": 6,
      "target": "docs/files/L2-files#queries",
      "local": "query-details",
      "message": "stale: seen 5f0b6902c859, now 82c30edf67c4"
    }
  ]
}
```

`line` (1-based) and `local` appear when relevant. An exit-2 error under `--json` writes `{"schema": 1, "command": "<command>", "error": "<message>"}`.

!!! note
    Advisory VCS code-drift reporting and deviation-register querying from [L0-tooling](L0-tooling.md) will be specified here when added.
