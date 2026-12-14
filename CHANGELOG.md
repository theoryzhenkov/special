# Changelog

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
