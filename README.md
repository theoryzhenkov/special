# SPECial

SPECial links sections of Markdown to regions of code, tells you when one side changes without the other, and prints just the parts you ask for.

## Install

```sh
cargo install --git https://github.com/theoryzhenkov/SPECial special-cli
```

With Nix, `nix run github:theoryzhenkov/SPECial -- ls` runs it without installing.

## Quickstart

Put a `special.conf.toml` at the project root:

```toml
version = "0.3"
paths = ["docs"]
```

Give a heading in `docs/auth.md` an anchor:

```markdown
## Tokens {#tokens}

Tokens expire after 24 hours.
```

Link to it from the code that implements it, here `src/token.rs`. The trailing `@` asks SPECial to track the target's content:

```rust
// @special: docs/auth#tokens@
const TTL_HOURS: u32 = 24;
```

Once you've checked that the two agree, record it:

```console
$ special review src/token.rs
src/token.rs:1	docs/auth#tokens	(none) -> 507baceebf7e
```

This writes the hash of the section into the comment. When someone changes the doc to 12 hours, `special check` fails until the code has been looked at again:

```console
$ special check
error	stale-link	src/token.rs:1	docs/auth#tokens	stale: seen 507baceebf7e, now bf33e0bf02d1
```

Links work in the other direction too. Mark a region in the code with `@special:start <id>` and `@special:end` comments, and list it under `depends` in a document's frontmatter:

```yaml
---
summary: "How sessions are issued and renewed"
depends:
  - src/token.rs#refresh
see:
  - docs/auth#tokens
code:
  - src/session/**
---
```

`depends` is tracked by hash, `see` is further reading, and `code` says which files the document is about.

## Commands

| Command | What it does |
| --- | --- |
| `special ls` | List documents with their size and summary. `--for <file>` finds the docs about a source file, `--inbound <target>` finds what links to a target. |
| `special read <target…>` | Print files, sections, or regions. `--depth 1` adds linked targets, `--max-tokens` limits how much. |
| `special check` | Report broken and stale links, duplicate IDs, and syntax errors. `--diff` shows what changed, `--strict` also fails on warnings. |
| `special review <path…>` | Record that a file has been verified against its targets. The only command that writes. |

All of them take `--json`. `special check` exits 1 when it finds errors, so it can run in CI as is.

## Profiles

By default SPECial checks only links and syntax. Setting `profile = "standard"` adds conventions for layered documentation: every file has a `summary` and a `scope` from L0 (why) to L3 (implementation), its name starts with the scope, and its size stays within a budget. You can also define your own fields and link kinds; see [profiles and configuration](https://theoryzhenkov.github.io/SPECial/L1-profiles/).

## Documentation

The [specification](https://theoryzhenkov.github.io/SPECial/L0-special/) covers the [graph model](https://theoryzhenkov.github.io/SPECial/L1-graph/), the [CLI](https://theoryzhenkov.github.io/SPECial/L1-cli/), and [hashing](https://theoryzhenkov.github.io/SPECial/L2-hashing/). For coding agents there is a one-page [agent card](https://theoryzhenkov.github.io/SPECial/special.md) to include in their instructions. To upgrade from 0.2, follow the migration guide in the [changelog](CHANGELOG.md).
