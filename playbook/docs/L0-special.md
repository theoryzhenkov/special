---
scope: L0
summary: "SPECial v0.2 agent card: orienting via special.conf.toml, frontmatter, @seen staleness, assertions, and divergence."
modified: 2026-12-18
reviewed: 2026-12-18
---

# SPECial — agent card (v0.2)

This project documents itself with [SPECial](https://theoryzhenkov.github.io/SPECial/). The card covers everyday work. Read [`L1-special-reference.md`](L1-special-reference.md) for field details, task recipes, and shell fallbacks when the `special` CLI is unavailable.

**Orient.** `special.conf.toml` marks the project root: `root` is the entry file, `paths` the spec directories. List summaries before reading bodies (`special ls`, or `special ls --code <file>` when starting from code), then load the shallowest scope that answers the task: L0 why, L1 contracts, L2 structure and flows, L3 implementation. Use `special read <path> --depth 1` to bundle a file with its `depends` and `context`.

**Frontmatter.** Required: `scope`, `summary`. `depends` entries (`path[#id][@seen]`) name what can make this file wrong; reverse dependencies are derived from `depends`, not stored. `context` is a reading list and `code` holds implementation globs; both are navigation only. Typed docs add `type`, `lifecycle`, `status`, `satisfies`. Paths are project-root-relative without `.md`; `#id` is an explicit `{#id}` heading anchor or an assertion ID.

**Staleness.** `seen` is the content hash of the target when this file was last verified against it. Missing or different from the target's current hash: the file is potentially stale (`special stale --diff`). Verify it. If it still holds, run `special review <path>`; if not, fix the body first. There are no dates to bump.

**Editing a spec.** Depend on the narrowest section that can invalidate you, never on the root. Give every heading you reference a `{#id}` anchor. After an edit, find the files that went stale and verify each. Bodies open with a short abstract and put assertion tables before the prose; stay within the body size budget for the scope (root 1k, L0 2k, L1 3k, L2/L3 4k tokens).

**Assertions.** L1–L3 sections state testable rules in `| ID | Sev. | Assertion |` tables. Use them as acceptance criteria: write a test marked `# spec: path#id`, then implement. Every MUST needs a linked test.

**Code that differs from its spec.** A bug: fix the code. A wrong spec: fix the spec. An intentional, lasting difference: record it in a `type: DEVIATION` register, and never write the exception into the spec.
