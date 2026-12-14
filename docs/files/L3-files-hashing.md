---
scope: L3
summary: "Reference implementation, edge cases, and test vectors for SPECial content hashes"
depends:
  - docs/files/L2-files#content-hashes@3dd484da0c0c
---

# Content hashing

This document pins down the [content hash](L2-files.md#content-hashes) procedure precisely enough that two independent implementations agree on every `seen` value. It gives a reference implementation in Python, the edge cases it settles, and test vectors that any implementation must reproduce.

## 1. Reference implementation {#reference-implementation}

`content_hash(extract(body, id))` gives the hash of a section or assertion; `content_hash(body)` gives the hash of a whole file. The functions use only the Python standard library.

```python
import hashlib
import re

FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
HEADING = re.compile(r"^(#{1,6})\s.*?(?:\{#([A-Za-z0-9_-]+)\})?\s*$")
ROW = re.compile(r"^\|\s*([A-Za-z0-9_-]+)\s*\|\s*(MUST|SHOULD|MAY)\s*\|")


def split_frontmatter(text):
    """Return (frontmatter, body). Body is everything after the closing delimiter."""
    if text.startswith("---\n"):
        end = text.find("\n---\n", 4)
        if end != -1:
            return text[4:end], text[end + 5:]
    return "", text


def normalize(text):
    lines = [l.rstrip(" \t") for l in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    out = []
    for l in lines:
        if l == "" and (not out or out[-1] == ""):
            continue  # collapse blank runs, drop leading blanks
        out.append(l)
    while out and out[-1] == "":
        out.pop()
    return "\n".join(out) + "\n"


def extract(body, ident):
    """Text of the section anchored {#ident}, or the assertion row with ID ident."""
    lines = body.split("\n")
    fence = None  # opening fence string while inside a fenced block (CommonMark)
    start = level = None
    for i, l in enumerate(lines):
        f = FENCE.match(l)
        if fence:
            if f and f.group(1)[0] == fence[0] and len(f.group(1)) >= len(fence) and not f.group(2).strip():
                fence = None
            continue
        if f:
            fence = f.group(1)
            continue
        m = HEADING.match(l)
        if m and start is not None and len(m.group(1)) <= level:
            return "\n".join(lines[start:i])
        if m and m.group(2) == ident and start is None:
            start, level = i, len(m.group(1))
        r = ROW.match(l)
        if r and r.group(1) == ident and start is None:
            return l
    if start is not None:
        return "\n".join(lines[start:])
    return None


def content_hash(text):
    return hashlib.sha256(normalize(text).encode("utf-8")).hexdigest()[:12]
```

## 2. Edge cases {#edge-cases}

Fenced code blocks follow CommonMark: a fence opens with three or more backticks or tildes and closes only on a line with the same character, at least as many of them, and nothing else. A `~~~` block can therefore contain a ```` ``` ```` block, and neither the inner fence nor any heading-like line inside ends a section.

Any heading of the same or a higher level ends a section, whether or not it carries an anchor. An anchor on an `#` title therefore covers the rest of the document. A heading without an anchor cannot be a `section` target, but its text is still part of whatever section contains it.

An assertion row matches when its first cell is the ID and its second cell is `MUST`, `SHOULD`, or `MAY`. Only the row is hashed, not the table around it, so rewording one assertion leaves dependents of its neighbours untouched.

An empty body hashes like an empty string: normalization produces a single LF. A frontmatter-only file still has a well-defined hash, which only changes once a body is added.

If an ID resolves to nothing, or to more than one heading or row (a violation of the `anchor-namespace` assertion in [L1-files](L1-files.md#assertions)), the hash is undefined and tooling reports the reference as dangling rather than guessing.

## 3. Test vectors {#test-vectors}

The section vectors use this sample body:

~~~markdown
## 1. Tokens {#tokens}
Tokens expire.

```
## not a heading
```
### 1.1. Fields {#fields}
user_id, expiry
## 2. Sessions {#sessions}
| ID | Sev. | Assertion |
| --- | --- | --- |
| expired-reject | MUST | Expired tokens are rejected |
~~~

### Assertions {#assertions}

| ID               | Sev. | Assertion                                                                                              |
| ---------------- | ---- | ------------------------------------------------------------------------------------------------------ |
| vector-empty     | MUST | An empty body hashes to `01ba4719c80b`.                                                                |
| vector-normalize | MUST | `"a\nb"` and `"a\r\nb  \n\n\n"` both hash to `911169ddaaf1`.                                           |
| vector-tabs      | MUST | `"a\t \nb"` hashes to `911169ddaaf1`, like `"a\nb"`; a trailing no-break space is kept, so `"a\u00a0\nb"` hashes to `fc35aeda82cb`. |
| vector-section   | MUST | In the sample, `#tokens` hashes to `fdcf94805adc`: the fenced `##` line does not end it, and `### 1.1. Fields` belongs to it. |
| vector-nested    | MUST | In the sample, `#fields` hashes to `d22e64c18700`.                                                     |
| vector-assertion | MUST | In the sample, `#expired-reject` hashes to `e5ed9eb762bf`.                                             |
