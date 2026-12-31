---
scope: L1
summary: "SPECial v0.3 reference: task recipes, the ls/read/check/review commands, frontmatter and inline link syntax, regions, hashing, profiles, and check rules."
---

# SPECial: agent reference (v0.3)

Details behind the [agent card](L0-special.md). The complete specification is on GitHub: [graph model](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L1-graph.md), [profiles and configuration](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L1-profiles.md), [CLI](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L1-cli.md), [hashing](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L2-hashing.md).

## 1. Task recipes {#recipes}

**Build a new module.** Write its spec first: a doc in `docs/` with a `code` glob for the module and an `{#id}` on every contract. Write the code and tests with an `@special: …@` link above whatever carries out a contract, run `special review` on each file once it agrees with its targets, then `special check`. Link functions, types, and tests rather than the top of the file, so that a stale link points at the code to look at.

**Change a source file.** `special ls --for src/auth/token.rs` lists docs whose `code` globs cover the file, plus anything linked to or from it. Read the relevant sections, make the change, and run `special check`. If the file has a region that others track, editing inside it makes their links stale.

**Change a contract in a doc.** Find who relies on it with `special ls --inbound docs/auth/L1-auth#tokens`. Edit the section, run `special check`, and verify each stale link before running `special review` on the file that holds it.

**Clear a stale link.** `special check --diff` shows the target's changes since the recorded hash. If the source still holds, run `special review <path> --only <target>`; if not, fix it first. Without `--only`, `review` stamps every stale link in the file, including ones you haven't looked at.

**Link code to a doc.** Put `// @special: docs/auth/L1-auth#tokens@` above the code, check that the two agree, and run `special review <file>` to fill in the hash.

**Link a doc to code.** Wrap the code in a region, then add `src/auth/token.rs#refresh` to the doc's `depends`. Use a `code` glob instead when you want navigation without staleness.

## 2. Commands {#commands}

Only `review` writes files. Every command takes `--json`, which returns one object with `schema: 2`. Exit codes: 0 success, 1 check errors or a missing target, 2 usage, configuration, or I/O errors.

```text
special ls [path…] [--for <file>] [--inbound <target>] [--outbound <target>] [--stale]
           [--field <k=v>] [--sections] [--code] [--ephemeral | --all]
special read <target…> [--depth <N>] [--max-tokens <T>] [--paths | --meta]
special check [path…] [--strict] [--diff] [--ignore <rule>] [--no-ephemeral]
special review <path…> [--only <target>]
special review --all
```

**`ls`** prints path, tokens, scope, and summary. Its filters intersect.

- `--for` finds docs by source file; repeat it for several files.
- `--inbound` lists nodes that link to a target. A path without `#id` also matches links to its sections. `--outbound` lists what a target links to.
- `--stale` keeps nodes with at least one stale link; add `--code` to include code files.
- `--field scope=L1` matches any frontmatter field.
- `--sections` adds each `#id` with its size and hash.
- `--code` includes code files that carry markers.
- `--ephemeral` shows only ephemeral files, and `--all` shows them next to the rest.

**`read`** prints bodies without frontmatter. `--depth N` follows links up to N hops. `--max-tokens` limits what that adds, never the targets you named, and lists whatever it left out. `--paths` prints sizes and hashes only; `--meta` prints frontmatter and links.

**`check`** covers the whole project, or only findings in the given paths. `--strict` also fails on warnings.

**`review`** sets tracked links to their targets' current hashes and leaves everything else in the file untouched. If any link it would update is dangling, it writes nothing. Keep `--all` for migrations.

## 3. Frontmatter links {#frontmatter}

```yaml
---
scope: L1
summary: "Session token lifecycle"
depends:
  - docs/auth/L0-auth#threat-model@7d2f0c4e9a1b
  - src/auth/token.rs#refresh@91c0e5f3a2b8
  - path: docs/auth/L1-claims    # long form
    section: format              # target #id
    local: validation            # the #id in this file that relies on it
    seen: 4be1c09a77d2
see:
  - docs/auth/L2-flows#login
code:
  - src/auth/**
---
```

| Field | Tracked | Use it for |
| --- | --- | --- |
| `depends` | always | Text or code whose changes can make this file wrong |
| `see` | only with `@` | Further reading |
| `code` | never | Globs of governed files, matched by `ls --for` |

Leave the hash off a new `depends` entry; it counts as stale until `review` fills it in. A project can define more link fields in its configuration. All other frontmatter is free-form and appears under `meta` in `--json`.

## 4. Anchors, regions, and inline links {#markers}

A heading ending in `{#id}` defines a section that runs to the next heading of the same or higher level. Comment markers define a region in any text file:

```rust
// @special:start refresh
// @special: docs/auth/L1-auth#tokens@a1b2c3d4e5f6
fn refresh(token: &Token) -> Result<Token> { ... }
// @special:end
```

Start and end markers each need a line of their own. Regions can nest, and `@special:end refresh` names the region it closes. IDs use letters, digits, `_`, and `-`, and are unique within a file across headings and regions. Comments can open with `//`, `#`, `--`, `/*`, `<!--`, `;`, or `%`.

An inline link inside a region belongs to that region; outside one, it belongs to the file. Its ending decides how it is tracked:

| Form | Meaning |
| --- | --- |
| `@special: path#id` | Must exist, never stale |
| `@special: path#id@` | Tracked, not yet reviewed, so stale |
| `@special: path#id@a1b2c3d4e5f6` | Tracked, stale once the target's hash differs |

## 5. What a hash covers {#hashing}

A hash is the first 12 hex digits of a SHA-256 over the text, after line endings, trailing whitespace, and runs of blank lines are normalized. For Markdown files it covers the body without frontmatter, for sections the heading and its content, and for regions the lines between the markers. Hashes on inline links are removed first, so `review` never changes a hash and one review never triggers another.

`special read <target> --paths` prints a target's current hash. Without the CLI, use the [reference implementation](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L2-hashing.md#reference) in Python.

## 6. Configuration and profiles {#profiles}

```toml
version = "0.3"
profile = "standard"      # "none" (default), "standard", or a path to a .toml file
root = "docs/L0-special"  # optional entry document
paths = ["docs"]          # where Markdown docs live
code_paths = ["src"]      # where markers are read; default: everything outside paths
ephemeral = ["**/eph/**", "**/EPH-*"]
ignore = ["fixtures/**"]
ignore_rules = []         # check rules to switch off
```

`none` checks only links and syntax. `standard` also requires `summary` and `scope` (`root`, `L0`–`L3`), a filename that starts with the scope (`L1-auth.md`, `EPH-L1-auth.md`; `root` is exempt), and body sizes within 1,000 tokens for `root`, 2,000 for L0, 3,000 for L1, and 4,000 for L2 and L3. A token is estimated as 4 bytes.

Projects add fields and link kinds as data, in the configuration or in a profile file:

```toml
[fields.status]
values = ["draft", "accepted", "done"]

[links.implements]
seen = true     # an entry without a hash is stale
bundle = false  # read --depth doesn't follow it
```

A definition replaces the profile's definition of the same name completely, so repeat the properties you want to keep. Profiles have no rule language. For other policies, such as test coverage, write a script over `special ls --json`.

## 7. Check rules {#rules}

| Rule | Severity | Fix |
| --- | --- | --- |
| `dangling-link` | error | Correct the path or `#id`, or remove the link |
| `stale-link` | error | Verify against the target, then `special review` |
| `duplicate-id` | error | Rename one of the headings or regions |
| `invalid-syntax` | error | Repair the YAML frontmatter or the region markers |
| `missing-field` | error | Add the frontmatter field the profile requires |
| `invalid-field` | error | Use one of the profile's allowed values |
| `filename-prefix` | error | Rename the file or correct the field |
| `size-budget` | warning | Split the file by topic |

Ephemeral files can link to permanent ones and the reverse. Deleting one leaves any links to it dangling, so clear those first: `special ls --all --inbound <path>`.
