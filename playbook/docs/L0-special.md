---
scope: L0
summary: "SPECial v0.3 agent card: starting a project or module with its spec, linking code and tests to it, orienting with special ls and read, verifying stale links, and handling divergence."
---

# SPECial: agent card (v0.3)

A project with `special.conf.toml` links its docs and code with [SPECial](https://github.com/theoryzhenkov/SPECial/blob/main/docs/L0-special.md). This card covers everyday work; [`L1-special-reference.md`](L1-special-reference.md) has the syntax, configuration, and check rules.

**Start with the spec.** Before you write a module, write down what it must do. Under `standard`, an L0 doc says why the project exists and what it leaves out, and an L1 doc holds each module's contracts. Give every rule the code has to follow its own `{#id}` heading, and list the module's files under `code`. Then write the code, put `@special: docs/auth/L1-auth#tokens@` above each function, type, or test that carries out a rule, compare the two, and run `special review` on the file. An `EPH-` plan is not a spec, because it gets deleted. If the code came first, write down what it is meant to do, not what it happens to do, and ask about the differences.

**Coverage.** `special check` only looks at the docs and links that exist, so it passes in a project that has none. `special ls --code` lists the code files that carry links or regions; a module missing from it is not covered.

**Orient.** List summaries before reading bodies: `special ls`, or `special ls --for <file>` to find the docs about a source file. Then read only what you need: `special read docs/auth/L1-auth#tokens` prints one section, and `--depth 1 --max-tokens 4000` adds the targets it links to within a budget. `--paths` shows the token cost first.

**Addresses.** `path` is a whole file and `path#id` a part of it. Paths are relative to the project root, and Markdown paths drop `.md`. An `id` is a heading anchor (`## Tokens {#tokens}`) or a region between `@special:start <id>` and `@special:end` comments, in code or Markdown.

**Links.** In Markdown frontmatter, `depends` lists targets whose changes can make this file wrong, `see` lists further reading, and `code` holds globs of the files the doc governs. In code, a comment `@special: docs/auth/L1-auth#tokens@` links to a target. Point at the narrowest section that matters.

**Staleness.** `@<hash>` on a link records the target's content when someone last checked the two against each other. `depends` entries are always tracked; an inline link is tracked if it has an `@`. When the target changes, `special check` reports `stale-link`, and `--diff` shows what changed. Read the change, fix this side if it no longer holds, then run `special review <path>`. Running `review` without checking erases the warning. It never makes other links stale.

**After editing.** Run `special check`. Your edit may have made links to the changed text stale; `special ls --inbound <path>` lists the files that link to it. Verify each one.

**When code and docs disagree.** Tell the user and ask which one to change. Don't pick silently, and don't stamp the link until they agree.

**Conventions.** The project's profile decides which frontmatter fields, filename prefixes, and size budgets apply. Under `standard`, every doc needs `scope` and `summary`, and its filename starts with its scope: L0 why, L1 contracts, L2 structure, L3 implementation. Files matching the `ephemeral` globs (`**/eph/**`, `**/EPH-*` by default) are working notes that `ls` hides unless you pass `--all`.
