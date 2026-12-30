---
scope: L1
summary: "Graph model: addressable files, headings, and code regions; frontmatter and inline code links; content-hashed staleness; ephemeral paths."
depends:
  - docs/L0-special#boundary@e5780bd1e965
see:
  - docs/L2-hashing#extraction
code:
  - cli/src/graph.rs
  - cli/src/model.rs
---

# Graph model

A SPECial repository is a directed graph whose nodes are files, Markdown sections, and named code regions. Edges are links declared in Markdown frontmatter or inline comments. Every node has a stable address, a token size, and a content hash.

## 1. Discovery and node kinds {#discovery}

A project root is the nearest ancestor directory containing `special.conf.toml`, or the current working directory with default settings if none exists.

The scanner collects two node kinds while respecting `.gitignore`, `ignore` globs, and default skipped directories (`.git`, `.jj`, `.venv`, `node_modules`, `target`, `dist`, `build`, `__pycache__`, `site`):

- **Document nodes (`doc`):** Markdown files (`.md`) under `paths` (default `["."]`). Frontmatter is optional in bare core; a profile may require fields.
- **Code nodes (`code`):** non-binary files under `code_paths` (default: all non-ignored files outside `paths`) that declare at least one `@special:` marker or region, or that are targeted by a link.

Any file inside the project root can be targeted by a link even if it sits outside `paths` and `code_paths`.

## 2. Addresses {#addresses}

An address has the form `path` (whole file) or `path#id` (a section or region inside that file).

- Paths are relative to the project root, use `/` separators, and drop any leading `./`.
- Markdown paths omit `.md` in canonical form (`docs/auth/L1-auth`, `docs/auth/L1-auth#tokens`). Inputs carrying `.md` normalize to the extensionless form.
- Non-Markdown paths keep their extension (`src/auth/token.rs`, `src/auth/token.rs#refresh`).
- IDs match `[A-Za-z0-9_-]+` and share one namespace per file across all Markdown headings and `@special:start` regions. Two definitions of the same ID in one file produce `duplicate-id`.

## 3. Anchors and regions {#regions}

Sub-file targets are defined in two ways:

### Markdown heading anchors {#heading-anchors}

An ATX heading (`#` to `######`, up to three leading spaces) ending with `{#id}` defines section `path#id`. The section spans from that heading line through the line before the next heading of the same or higher level (or EOF). Lines inside CommonMark fenced code blocks (` ``` ` or `~~~`) are ignored.

```markdown
## Token schema {#token-schema}
```

### Region markers {#region-markers}

Any file (code or Markdown) can delimit an addressable region with comment markers:

```rust
// @special:start token-refresh
fn refresh_token(tok: &Token) -> Result<Token> {
    ...
}
// @special:end
```

```markdown
<!-- @special:start rate-limit-table -->
| Tier | Requests/min |
| --- | --- |
| free | 60 |
<!-- @special:end -->
```

Recognized comment openers are `//`, `#`, `--`, `/*`, `<!--`, `;`, and `%` (with optional closing `*/` or `-->` on the same line). Region markers must appear on comment-only lines (leading whitespace allowed). Regions may nest; `@special:end` with no ID closes the innermost open region, while `@special:end <id>` must match the innermost open region. Unclosed or mismatched markers report `invalid-syntax`. In Markdown, markers inside fenced code blocks are ignored.

## 4. Links {#links}

Links connect a source node to a target address. They come from three places:

### Frontmatter link fields {#frontmatter-links}

YAML frontmatter opens with `---` on line 1 and closes at the next `---` line. Configured link fields (by default `depends` and `see`) hold lists of entries in shorthand or object form:

```yaml
---
summary: "Session token lifecycle"
depends:
  - docs/auth/L0-auth#threat-model@7d2f0c4e9a1b
  - src/auth/token.rs#token-refresh@91c0e5f3a2b8
  - path: docs/auth/L1-tokens
    section: claims
    local: validation
    seen: 4be1c09a77d2
see:
  - docs/auth/L2-flows#login
code:
  - src/auth/**
---
```

Shorthand entries use `path[#id][@[hash]]`. Object form supports `path` (required), `section` (target `#id`), `local` (source `#id` in the current file; must exist), and `seen` (12-hex hash). Every other frontmatter key is preserved verbatim in `meta` for downstream tooling.

### Inline code links {#code-links}

Any code file can emit outgoing links in a comment using `@special:` (full-line or trailing comment on a code line):

```rust
// @special: docs/auth/L1-auth#token-schema@a1b2c3d4e5f6
// @special: src/session.rs#store@
// @special: docs/auth/L2-flows#login
```

- `target` (no `@`): untracked link — checked for `dangling-link`, never stale.
- `target@` (trailing `@`): tracked link, unreviewed — flagged `stale-link` until `special review` stamps the hash.
- `target@<12-hex>`: tracked link — flagged `stale-link` when the target's current hash differs.

If an inline link sits inside a `@special:start <id>` region, its source address is `path#<id>`; otherwise its source address is `path`.

### Code globs {#code-globs}

A Markdown file's `code` field (configurable via profile) lists project-relative globs for implementation files the document governs. Globs are never hashed and never trigger staleness; they power reverse file lookup (`special ls --for <file>`).

## 5. Staleness and non-cascading reviews {#staleness}

Each link kind has a `seen` flag (`true` for `depends`, `false` for `see`).

- A link carrying `@<hash>` is **stale** when `<hash>` differs from the target's current content hash.
- A link carrying trailing `@`, or any entry in a `seen = true` link field with no hash, is **stale** (never verified).
- A link with no `@` in a `seen = false` field or inline comment is never stale.

**No review cascade:** updating `@seen` never changes the hash of the file being reviewed. Frontmatter is excluded from Markdown hashes, and `@seen` suffixes on `@special:` inline directives are stripped before hashing code files and regions (see [L2-hashing](L2-hashing.md#seen-stripping)).

## 6. Ephemeral files {#ephemeral}

Ephemeral status is determined solely by path globs configured in `ephemeral` (default `["**/eph/**", "**/EPH-*"]`). There is no separate frontmatter field.

Ephemeral nodes participate in the graph without link restrictions: permanent and ephemeral nodes may link in either direction. When an ephemeral file is deleted, any remaining link to it fails `dangling-link`. By default, `special ls` hides ephemeral nodes unless `--ephemeral`, `--all`, or a path inside an ephemeral directory is requested, keeping orientation listings concise.

## 7. Token size {#token-size}

Every node and section reports an approximate token size: `ceil(utf8_bytes / 4)`. For Markdown files, only the body after frontmatter is counted so adding links or metadata never inflates reported size.
