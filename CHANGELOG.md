# Changelog

## 0.2 — unreleased

Staleness is now computed from content hashes, sections are addressed by explicit anchors, and the standard gained fields and rules that let agents read less. 0.1 projects need the migration below.

### Breaking

- Replace `modified` and `reviewed` with `seen` content hashes on `depends` entries. An entry is stale when `seen` is missing or differs from the target's current hash.
- Address sections by explicit `{#id}` anchors in `section`, `local`, and `path#id`, instead of heading text. Anchors and assertion IDs share one namespace per file.

### Added

- `context`: a reading list with no staleness weight.
- `code`: implementation globs for spec-to-code navigation, plus an advisory version-control drift signal.
- `satisfies`: the assertions a PLAN or ISSUE will make true.
- `version` in `special.conf.toml`.
- Navigation queries over frontmatter (summaries, frontmatter, section, reverse dependencies, reading set, stale, assertions).
- Content hash procedure (L2-files) with a reference implementation and test vectors (L3-files-hashing).
- L1-documentation-style: abstract first, contract first, size budgets per scope.
- `path[#id][@seen]` shorthand for `depends` entries.
- Agent card (`special.md`) and full agent reference (`special-reference.md`), replacing the single agent reference.

### Changed

- Depend on the narrowest target that can invalidate a file; the root index is not a dependency target.
- Split typed-document fields (lifecycle, type, status, satisfies) into L1-files-typed.
- Remove the convention of copying dependents' summaries into a body; query frontmatter instead.

### Fixed

- Resolve the standard's own root dependencies, which pointed at `index` instead of `docs/index`.
- Add frontmatter to the agent setup page and rename it to `L1-agent-setup`.

### Migrating from 0.1

1. Add `version = "0.2"` to `special.conf.toml`.
2. Give every heading referenced by `section` or `local` an explicit `{#id}` anchor, and replace those values with the IDs.
3. Remove `modified` and `reviewed` from every file.
4. Remove `depends` edges on the root index; move edges that only aid understanding to `context`.
5. Verify each file against its dependencies and record `seen` hashes, with the SPECial CLI or the `spechash` function in the agent reference.
