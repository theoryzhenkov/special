---
scope: L1
summary: "SPECial v0.2 full reference: task recipes, CLI and shell queries, frontmatter, scopes, @seen staleness, assertions, typed docs, deviations, and writing rules."
modified: 2026-12-18
reviewed: 2026-12-18
---

# SPECial — agent reference (v0.2)

The full reference behind the [agent card](L0-special.md). It opens with task recipes and CLI/shell queries, then summarizes each part of the standard with a link to the complete text. Load the section you need, not the whole file.

## 1. Task recipes {#recipes}

**Orient in an unfamiliar project.** Read `special.conf.toml`, then the root file's body. List summaries for the spec directories (§2), narrowed to one domain directory once you know where to look. Read the L0 of each candidate domain only if its summary leaves relevance unclear.

**Fix a bug in domain X.** Summaries of X's directory → the L1 assertion tables (the contract the fix must keep) → the L3 for implementation detail. The spec's `code` globs point at the files. If the bug is a spec violation, add or fix the test for the violated assertion first.

**Change a contract.** Edit the L1 section and its assertion table. Then list reverse dependencies of the file (§2) and verify each one that went stale, including test sentinels. Update linked tests for changed assertions. Never leave a MUST without a test.

**Implement a plan.** Load the PLAN, its `depends` sections, and its `context`; nothing else should be needed. Its `satisfies` list is the definition of done. Write tests for those assertions, implement, and set `status: done` only once every listed assertion has a passing linked test. Ephemeral docs are deleted after their work merges.

**Find that code and spec disagree.** Decide which is wrong. Code wrong: fix the code. Spec wrong: fix the spec and verify its dependents. Both intentionally kept: add a row to a `DEVIATION` register (§9).

## 2. CLI and shell queries {#queries}

When the `special` CLI is installed, use its single-word commands (`--json` for structured output): `special ls [dir…] [--scope S] [--type T] [--code <path>…]`, `special read <target…> [--depth N] [--paths] [--meta]`, `special check [--strict] [--no-coverage]`, `special stale [--diff] [--code]`, `special review <path…> [--only <target>…]`, `special dependents <target>`, `special deviations [--all] [target…]`, `special assertions [--uncovered]`, `special hash <target>`.

Without the CLI, these shell one-liners cover the [navigation queries](https://theoryzhenkov.github.io/SPECial/files/L2-files/#queries) that don't need a graph walk (using grep, sed, awk, perl, and shasum):

```sh
# summaries, narrowed by directory and scope glob
grep -r -m1 -H '^summary:' docs/auth --include='L1-*.md'

# sizes before reading (approximate tokens = bytes / 4)
wc -c docs/auth/*.md | sort -n

# frontmatter only
sed -n '2,/^---$/{/^---$/!p;}' docs/auth/L1-auth.md

# one section by anchor
awk -v id=token-schema '/^(```|~~~)/{fz=!fz} !fz && /^#+ /{match($0,/^#+/); l=RLENGTH; if(p && l<=lv) exit; if(index($0,"{#" id "}")){p=1; lv=l}} p' docs/auth/L1-auth.md

# reverse dependencies, computed from depends
awk -v t=docs/auth/L1-auth 'FNR==1{fm=($0=="---");d=0;next} fm&&/^---$/{fm=0} !fm{next}
  /^[a-z_]+:/{d=/^depends:/} d&&$0~("(- |path: *)"t"([#@ ]|$)"){print FILENAME;nextfile}' $(find docs -name '*.md')

# every MUST assertion as path#id (skips code fences)
awk '/^(```|~~~)/{fz=!fz;next} !fz && /^\| *[A-Za-z0-9_-]+ *\| *MUST *\|/{split($0,c,"|"); gsub(/ /,"",c[2]);
  f=FILENAME; sub(/\.md$/,"",f); print f "#" c[2]}' $(find docs -name '*.md')

# tests linked to an assertion
grep -rnE '(#|//) spec: docs/auth/L1-auth#token-fields([^A-Za-z0-9_-]|$)' tests

# content hash of a file or section: compare with an entry's @seen
spechash() { perl -0777 -pe 's/\r\n?/\n/g' "$1.md" | awk 'NR==1 && !/^---$/{n=2} n>=2; /^---$/ && n<2 {n++}' |
  if [ -n "$2" ]; then awk -v id="$2" '/^(```|~~~)/{fz=!fz} !fz && /^#+ /{match($0,/^#+/); l=RLENGTH; if(p && l<=lv) exit; if(index($0,"{#" id "}")){p=1; lv=l}} p'; else cat; fi |
  perl -0777 -pe 's/\r\n?/\n/g; s/[ \t]+$//mg; s/\n{3,}/\n\n/g; s/\A\n+//; s/\n*\z/\n/' | shasum -a 256 | cut -c1-12; }
spechash docs/auth/L1-auth token-schema
```

`spechash` does not hash assertion rows, expects anchors written exactly as `{#id}`, and handles fences more simply than CommonMark, so a section with a fence nested inside another fence hashes differently. A result of `01ba4719c80b` is the hash of empty text: the anchor was not found.

## 3. Frontmatter {#frontmatter}

> Complete reference: [File contracts](https://theoryzhenkov.github.io/SPECial/files/L1-files/)

```yaml
---
scope: L1
summary: "OAuth2/OIDC flows, token lifecycle, session management"
depends:
  - docs/auth/L0-auth@7d2f0c4e9a1b                    # file-level
  - docs/auth/L2-user-model#token-schema@91c0e5f3a2b8 # section-level
  - path: docs/auth/L2-user-model                     # full form, for local
    section: token-schema
    local: validation-rules
    seen: 91c0e5f3a2b8
context:
  - docs/auth/L1-session#token-refresh
code:
  - src/auth/**
---
```

| Field        | Req. | Meaning                                                                         |
| ------------ | ---- | ------------------------------------------------------------------------------- |
| `scope`      | yes  | `root`, `L0`–`L3`; also the filename prefix                                     |
| `summary`    | yes  | One line, used to decide whether to load the body                               |
| `depends`    | no   | Targets whose changes can make this file wrong; carries `seen` hashes            |
| `context`    | no   | Reading list beyond `depends`; never makes the file stale                       |
| `code`       | no   | Implementation globs; navigation only                                           |
| `lifecycle`  | no   | `permanent` (default) or `ephemeral`                                            |
| `type`       | no   | `PLAN`, `ISSUE`, `RFC`, `DEVIATION`, or custom                                  |
| `status`     | no   | Life-cycle state of a typed doc                                                 |
| `satisfies`  | no   | Assertions a typed doc will make true, as `path#id`                             |

Reverse dependencies are derived from `depends`, not stored in frontmatter. Sections are referenced by explicit anchors (`## 2.3. Token schema {#token-schema}`), never by heading text. Anchors and assertion IDs share one namespace per file. Domain has no field: it comes from the directory.

## 4. Scope levels {#scopes}

| Level  | Answers                                          | Read it to                               |
| ------ | ------------------------------------------------ | ---------------------------------------- |
| `root` | What domains exist?                              | Orient and pick a domain                 |
| `L0`   | Why does this domain exist, what is at stake?    | Decide whether the domain is relevant    |
| `L1`   | Interfaces, invariants, rules                    | Work *with* the domain                   |
| `L2`   | Components, interactions, key sequences          | Modify or extend the domain              |
| `L3`   | Implementation patterns, edge cases, performance | Debug or optimize inside the domain      |

## 5. Staleness {#staleness}

> Complete reference: [Staleness](https://theoryzhenkov.github.io/SPECial/files/L1-files/#staleness), [Content hashes](https://theoryzhenkov.github.io/SPECial/files/L2-files/#content-hashes)

A `depends` entry is stale when its `seen` is missing or differs from the target's current content hash. Verify the file against the changed target. If it still holds, set `seen` to the current hash. If not, edit the body, then set `seen`.

Hashes cover the body only (a file) or the anchored section through the next heading of the same or higher level, after normalizing line endings, trailing spaces and tabs, and blank-line runs. `seen` is the first 12 hex digits of SHA-256. Frontmatter is never hashed, so updating `seen`, a summary, or a status stales nobody, while any body edit stales every entry pointing at that text.

Keep `depends` narrow: a section, not a file, when one section matters. The root is not a dependency, and files needed only for understanding go in `context`.

## 6. Naming and layout {#naming}

> Complete reference: [File structure](https://theoryzhenkov.github.io/SPECial/files/L2-files/)

The scope is always the filename prefix (`L1-auth.md`). Type and lifecycle can be uppercase prefixes or lowercase directories, in the order set by `naming_order`: `EPH-PLAN-L1-auth-refactor.md` and `eph/plan/L1-auth-refactor.md` are the same file. Domain and subdomain come from directories (`docs/auth/oidc/`) and may be mirrored in the name. `special.conf.toml` sets `version`, `root`, `paths`, `naming_order`, and optional `tests`, `ignore`, and `ignore_rules`.

## 7. Assertions and tests {#assertions}

> Complete reference: [Assertions](https://theoryzhenkov.github.io/SPECial/files/L1-files-assertions/), [Assertion format](https://theoryzhenkov.github.io/SPECial/files/L2-files-assertions/)

```markdown
| ID             | Sev.   | Assertion                                    |
| -------------- | ------ | -------------------------------------------- |
| token-fields   | MUST   | Valid tokens contain user_id, expiry, signature |
| expired-reject | MUST   | Expired tokens are rejected with HTTP 401    |
```

Every L1–L3 section that states testable behavior has a table; L0 is exempt. Tests link with `# spec: docs/auth/L1-auth#token-fields` above the test (any comment syntax), or by path: `tests/spec/<spec-name>/<assertion-id>.<ext>`. Every MUST needs a linked test. Realization is derived from coverage, never stored. Code may carry `spec:` comments too, as navigation only. A test sentinel (`tests/spec/L1-auth/SPEC.md`) depending on `docs/auth/L1-auth#assertions` flags the suite when the assertions change.

## 8. Typed and ephemeral docs {#typed}

> Complete reference: [Typed documents](https://theoryzhenkov.github.io/SPECial/files/L1-files-typed/)

`PLAN`, `ISSUE`, and `RFC` default to `ephemeral`; `DEVIATION` and custom types to `permanent`. An ephemeral file may depend on permanent ones, but a permanent file never depends on an ephemeral one. Status values: PLAN `draft → accepted → in-progress → done | abandoned`, RFC `draft → accepted → superseded`, ISSUE `open → resolved | wont-fix`. A terminal status marks an ephemeral doc for deletion. `satisfies` lists the assertions a plan or issue will make true; they should all have passing tests before a plan reaches `done` or an issue `resolved`.

## 9. Divergence {#divergence}

> Complete reference: [Divergence](https://theoryzhenkov.github.io/SPECial/L0-divergence/), [Deviation registers](https://theoryzhenkov.github.io/SPECial/L1-divergence/)

An intentional, lasting difference between spec and code goes in a `type: DEVIATION` register with a table of `Ref | Spec says | Reality | Rationale | Disposition` (`accepted`, `superseded`, `reconciled-into-spec`). The register depends on each spec it cites, so spec changes flag it. Bugs, missing features, and wrong specs are not deviations.

## 10. Writing rules {#style}

> Complete reference: [Documentation style rules](https://theoryzhenkov.github.io/SPECial/L1-documentation-style/)

Open each body with an abstract of at most four sentences. In L1–L3 files, put assertion tables before the prose they govern. Stay within the scope's body size budget in approximate tokens (body bytes ÷ 4, rounded up): root 1,000, L0 2,000, L1 3,000, L2 and L3 4,000. Split an oversized file by concern rather than cutting rationale. Keep history out of spec bodies; version control and the changelog hold it.
