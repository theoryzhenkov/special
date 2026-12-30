---
scope: L2
summary: "Content hashing procedure, Markdown and code extraction, @seen stripping for non-cascading reviews, reference implementation, and test vectors."
depends:
  - docs/L1-graph#regions@9c5998ffaf2d
  - docs/L1-graph#staleness@93a5a2668a30
see:
  - cli/src/hash.rs#normalize
  - cli/src/hash.rs#seen-strip-regex
code:
  - cli/src/hash.rs
  - theornet/hash.ts
---

# Content hashing

Every implementation must compute the same 12-character hex hash for the same file, section, or region. Markdown file and heading hashes stay byte-for-byte compatible with SPECial v0.2.

## 1. Procedure {#procedure}

1. **Extract target text** (after converting CRLF and CR line endings to LF).
2. **Strip `@seen` suffixes** from `@special:` inline link directives so reviewing a file never alters its hash.
3. **Normalize whitespace:** strip trailing ASCII spaces and tabs from every line, collapse consecutive blank lines into one, drop leading and trailing blank lines, and end with a single LF.
4. **Hash:** take the SHA-256 of the normalized UTF-8 bytes and keep the first 12 lowercase hex digits.

## 2. Extraction rules {#extraction}

- **Markdown file (`path`):** body after frontmatter. Frontmatter opens with `---` on line 1 and closes at the next `---` line. An empty body normalizes to `"\n"`.
- **Markdown heading (`path#id`):** the ATX heading line (`#` to `######`, up to 3 leading spaces) carrying `{#id}` through the line before the next heading of the same or higher level (or EOF). Lines inside CommonMark fenced code blocks (` ``` ` or `~~~`) are ignored.
- **Region (`path#id` in code or Markdown):** lines strictly between the `@special:start <id>` line and its matching `@special:end` line. Marker lines themselves are excluded from the hashed text. In Markdown, markers inside fenced code blocks are ignored.
- **Code file (`path`):** entire file content.
- **Ambiguity:** if `id` matches zero or more than one heading/region in a file, extraction returns `None` (no hash; reported as `dangling-link` or `duplicate-id`).

## 3. Stripping `@seen` before hashing {#seen-stripping}

Before normalization, any `@special:` link directive inside the extracted text has its `@seen` suffix removed:

- `@special: docs/auth#tokens@a1b2c3d4e5f6` → `@special: docs/auth#tokens`
- `@special: docs/auth#tokens@` → `@special: docs/auth#tokens`

Only the `@` and optional 12-hex hash on `@special:` link directives are stripped; surrounding code on the same line is untouched. Running `special review` therefore never changes any file or region hash.

## 4. Reference implementation {#reference}

```python
import hashlib
import re

FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
HEADING = re.compile(
    r"^ {0,3}(#{1,6})(?:[ \t].*?)?(?:\{\s*#([A-Za-z0-9_-]+)\s*\})?[ \t]*$"
)
REGION_START = re.compile(
    r"^[ \t]*(?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:start[ \t]+([A-Za-z0-9_-]+)[ \t]*(?:\*/|-->)?[ \t]*$"
)
REGION_END = re.compile(
    r"^[ \t]*(?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:end(?:[ \t]+([A-Za-z0-9_-]+))?[ \t]*(?:\*/|-->)?[ \t]*$"
)
INLINE_LINK_SEEN = re.compile(
    r"((?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:[ \t]+[^\s@*]+?)@(?:[0-9a-f]{12})?(?=[ \t]|$|\*/|-->)"
)


def lf(text: str) -> str:
    return text.replace("\r\n", "\n").replace("\r", "\n")


def split_frontmatter(text: str) -> tuple[str, str]:
    text = lf(text)
    if text.startswith("---\n"):
        end = text.find("\n---\n", 3)
        if end != -1:
            return text[4:end], text[end + 5 :]
        if text.endswith("\n---"):
            return text[4:-4], ""
    return "", text


def strip_inline_seen(text: str) -> str:
    return "\n".join(INLINE_LINK_SEEN.sub(r"\1", line) for line in lf(text).split("\n"))


def normalize(text: str) -> str:
    lines = [line.rstrip(" \t") for line in strip_inline_seen(text).split("\n")]
    out: list[str] = []
    for line in lines:
        if line == "" and (not out or out[-1] == ""):
            continue
        out.append(line)
    while out and out[-1] == "":
        out.pop()
    return "\n".join(out) + "\n"


def content_hash(text: str) -> str:
    return hashlib.sha256(normalize(text).encode("utf-8")).hexdigest()[:12]


def extract(text: str, ident: str, *, is_markdown: bool) -> str | None:
    lines = lf(text).split("\n")
    fence = None
    hits: list[tuple[str, int, int]] = []  # ("heading", start, level) | ("region", start, end)
    stack: list[tuple[str, int]] = []

    for i, line in enumerate(lines):
        if is_markdown:
            f = FENCE.match(line)
            if fence:
                if f and f.group(1)[0] == fence[0] and len(f.group(1)) >= len(fence) and not f.group(2).strip():
                    fence = None
                continue
            if f:
                fence = f.group(1)
                continue
            m = HEADING.match(line)
            if m and m.group(2) == ident:
                hits.append(("heading", i, len(m.group(1))))

        rs = REGION_START.match(line)
        if rs:
            stack.append((rs.group(1), i))
            continue
        re_end = REGION_END.match(line)
        if re_end and stack:
            name, start = stack.pop()
            if (re_end.group(1) is None or re_end.group(1) == name) and name == ident:
                hits.append(("region", start + 1, i))

    if len(hits) != 1:
        return None
    kind, start, param = hits[0]
    if kind == "region":
        return "\n".join(lines[start:param])

    # Heading section extent
    level = param
    fence = None
    for i in range(start + 1, len(lines)):
        line = lines[i]
        f = FENCE.match(line)
        if fence:
            if f and f.group(1)[0] == fence[0] and len(f.group(1)) >= len(fence) and not f.group(2).strip():
                fence = None
            continue
        if f:
            fence = f.group(1)
            continue
        m = HEADING.match(line)
        if m and len(m.group(1)) <= level:
            return "\n".join(lines[start:i])
    return "\n".join(lines[start:])
```

## 5. Test vectors {#test-vectors}

Markdown sample body:

~~~markdown
## 1. Tokens {#tokens}
Tokens expire.

```
## not a heading
```
### 1.1. Fields {#fields}
user_id, expiry
## 2. Sessions {#sessions}
<!-- @special:start session-ttl -->
Default TTL is 24h.
<!-- @special:end -->
~~~

Code sample (`src/auth.rs`):

```rust
// @special:start refresh
// @special: docs/auth#tokens@a1b2c3d4e5f6
fn refresh() -> bool {
    true
}
// @special:end
```

| Vector | Target / Input | Expected hash |
| --- | --- | --- |
| `empty` | `""` (empty body) | `01ba4719c80b` |
| `normalize` | `"a\nb"` and `"a\r\nb  \n\n\n"` | `911169ddaaf1` |
| `tabs-nbsp` | `"a\t \nb"` → `911169ddaaf1`; `"a\u00a0\nb"` | `fc35aeda82cb` |
| `crlf-fm` | `"---\r\nscope: L1\r\n---\r\nBody\r\n"` | `421dc617d921` |
| `section` | Markdown sample `#tokens` | `fdcf94805adc` |
| `nested` | Markdown sample `#fields` | `d22e64c18700` |
| `md-region` | Markdown sample `#session-ttl` | `b42fa2da450a` |
| `code-region` | Code sample `#refresh` (with `@a1b2c3d4e5f6`, with `@`, or without `@`) | `a0f876e52425` |
| `duplicate` | ID matching two headings or a heading and a region | `None` (no hash) |
