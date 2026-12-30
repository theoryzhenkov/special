# Changelog

## 0.3.0 — 2026-12-30

SPECial is now a link graph over Markdown and code. Documentation conventions moved out of the core into optional profiles, and assertions, deviation registers, and typed documents are gone. 0.2 projects need the migration below.

### Breaking

- Require `version = "0.3"` in `special.conf.toml`. The CLI exits 2 on any other version.
- Default to `profile = "none"`, which checks only links and syntax. The `scope`, `summary`, filename, and size rules now need `profile = "standard"`.
- Replace `context` with `see`.
- Remove assertion tables, `spec:` test links, and coverage checks. Assertion IDs are no longer link targets.
- Remove deviation registers and the special meaning of `type`, `status`, `lifecycle`, and `satisfies`. They are still allowed as ordinary frontmatter.
- Decide whether a file is ephemeral from the `ephemeral` path globs alone, and allow links between permanent and ephemeral files in both directions.
- Reduce the CLI to `ls`, `read`, `check`, and `review`.
- Rename every check rule to a short ID such as `stale-link`, and change `--json` output to `schema: 2`.
- Remove `naming_order` and `tests` from `special.conf.toml`.

### Added

- Add `@special:start <id>` and `@special:end` comments, which make a region of any text file a link target.
- Add `@special: path#id` comments, which link code to docs or other code. A trailing `@` tracks the target by hash.
- Add profiles: frontmatter fields, link kinds, and size budgets declared in TOML, with `none` and `standard` built in.
- Add `code_paths`, `ephemeral`, and `profile` to `special.conf.toml`.
- Add `ls --for`, `--inbound`, `--outbound`, `--stale`, `--field`, and `--sections`.
- Add `read --max-tokens`, which limits what `--depth` adds and lists what was left out.
- Add `check --diff`, which shows how a target changed since it was last reviewed.

### Changed

- Ignore the hashes on inline links when hashing a file or region, so a review never makes another link stale. Hashes of Markdown files and headings are the same as in 0.2.
- Read files on up to four threads, and skip lines without markers. Checking 4,000 files with 200,000 links takes 0.5 s instead of 2.6 s, and nixpkgs 0.75 s instead of 2.2 s.
- Read each file's history once for `check --diff`. 300 stale links take 0.2 s instead of 104 s.
- Fix `check --diff` finding no history when the project is in a subfolder of its git repository.
- Rewrite the specification as five documents and the agent card and reference to match.

### Migrating from 0.2

1. In `special.conf.toml`, set `version = "0.3"` and `profile = "standard"`, and remove `naming_order` and `tests`. Replace the entries in `ignore_rules` with the new rule IDs. Without the profile, the scope, summary, filename, and size checks stop running, and nothing warns you.
2. Rename `context` to `see` in every file. The CLI treats a leftover `context` as unknown metadata and doesn't check its links.
3. Point links at assertion IDs to the section that contains the table instead. `special check` reports the old ones as `dangling-link`. The tables can stay as plain Markdown.
4. Replace `# spec: path#assertion` comments in tests with `# @special: path#section@`. If you relied on the coverage check, rebuild it as a script over `special ls --code --json`.
5. Make sure ephemeral files match an `ephemeral` glob, since `lifecycle: ephemeral` no longer has any effect. Under `standard`, only `EPH-` may come before the scope: rename `EPH-PLAN-L1-auth.md` to `EPH-L1-auth-plan.md`, or move it to `eph/plan/L1-auth.md`.
6. Delete deviation registers, or keep them as ordinary documents. To go on validating `type` or `status`, declare them under `[fields.*]`.
7. If tests or fixtures contain sample `@special` comments, exclude them with `ignore` or set `code_paths`.
8. Run `special check`. Existing hashes on files and headings stay valid, so what it reports needs a fix or a real review. Run `special review <path>` on each file once you've verified it.

Update scripts that call the CLI:

| 0.2 | 0.3 |
| --- | --- |
| `ls --scope L1`, `ls --type PLAN` | `ls --field scope=L1`, `ls --field type=PLAN` |
| `ls --code <file>` | `ls --for <file>` (`--code` now includes code files in the list) |
| `stale`, `stale --diff` | `ls --stale`, `check --diff` |
| `dependents <target>` | `ls --inbound <target>` |
| `hash <target>` | `read <target> --paths` |
| `check --no-coverage` | `check` |
| `stale --code`, `assertions`, `deviations` | no replacement |

From 0.1, follow the 0.2 migration below first, but skip its last step and use `special review` at the end instead.

## 0.2 — unreleased

Staleness is now computed from content hashes, sections are addressed by explicit anchors, and the standard gained fields and rules that let agents read less. 0.1 projects need the migration below.

### Breaking

- Replace `modified` and `reviewed` with `seen` content hashes on `depends` entries. An entry is stale when `seen` is missing or differs from the target's current hash.
- Remove the `dependents` frontmatter field; reverse dependencies are derived from `depends` rather than maintained by hand.
- Restrict frontmatter to YAML between `---` lines; TOML and JSON frontmatter are no longer allowed, since the hash procedure must find where frontmatter ends.
- Address sections by explicit `{#id}` anchors in `section`, `local`, and `path#id`, instead of heading text. Anchors and assertion IDs share one namespace per file.

### Added

- Add `context`, a reading list with no staleness weight.
- Add `code`, implementation globs for bidirectional spec-to-code navigation, with an advisory version-control drift signal.
- Add `satisfies`, the assertions a PLAN or ISSUE will make true.
- Add `version`, `tests`, `ignore`, and `ignore_rules` to `special.conf.toml`.
- Define navigation queries over frontmatter: list (including by `code`), read (with depth bundling, `--paths`, and `--meta`), reverse dependencies, stale (with optional VCS diff), and assertions.
- Define the content hash procedure (L2-files), with a reference implementation and test vectors (L3-files-hashing).
- Add L1-documentation-style: abstract first, contract first, body size budgets per scope.
- Add the `path[#id][@seen]` shorthand for `depends` entries.
- Replace the single agent reference with an agent card (`special.md`) and a full reference (`special-reference.md`).
- Specify the `special` CLI contract in L1-tooling.

### Changed

- Depend on the narrowest target that can invalidate a file; the root index is not a dependency target.
- Split typed-document fields (lifecycle, type, status, satisfies) into L1-files-typed.
- Remove the convention of copying dependents' summaries into a body; query frontmatter instead.
- Clarify project discovery (walk upward for `special.conf.toml`) and domain derivation (directory is authoritative; filename mirroring is optional and unchecked).

### Fixed

- Resolve the standard's own root dependencies, which pointed at `index` instead of `docs/index`.
- Add frontmatter to the agent setup page and rename it to `L1-agent-setup`.

### Migrating from 0.1

1. Add `version = "0.2"` to `special.conf.toml`, and convert any TOML or JSON frontmatter to YAML.
2. Give every heading referenced by `section` or `local` an explicit `{#id}` anchor, and replace those values with the IDs.
3. Remove `modified`, `reviewed`, and `dependents` from every file.
4. Remove `depends` edges on the root index; move edges that only aid understanding to `context`.
5. Verify each file against its dependencies and record `seen` hashes, using the `spechash` function in the agent reference until the SPECial CLI exists.
