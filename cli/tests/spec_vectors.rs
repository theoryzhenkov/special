use special_cli::hash::{content_hash, extract, split_frontmatter};

const SAMPLE_BODY: &str = "\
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
| expired-reject | MUST | Expired tokens are rejected |";

// spec: docs/files/L3-files-hashing#vector-empty
#[test]
fn vector_empty() {
    assert_eq!(content_hash(""), "01ba4719c80b");
    let split = split_frontmatter("---\nscope: L1\n---\n");
    assert_eq!(content_hash(&split.body), "01ba4719c80b");
}

// spec: docs/files/L3-files-hashing#vector-normalize
#[test]
fn vector_normalize() {
    assert_eq!(content_hash("a\nb"), "911169ddaaf1");
    assert_eq!(content_hash("a\r\nb  \n\n\n"), "911169ddaaf1");
}

// spec: docs/files/L3-files-hashing#vector-tabs
#[test]
fn vector_tabs() {
    assert_eq!(content_hash("a\t \nb"), "911169ddaaf1");
    assert_eq!(content_hash("a\u{00a0}\nb"), "fc35aeda82cb");
}

// spec: docs/files/L3-files-hashing#vector-crlf
#[test]
fn vector_crlf() {
    let split = split_frontmatter("---\r\nscope: L1\r\n---\r\nBody\r\n");
    assert!(split.has_frontmatter);
    assert_eq!(content_hash(&split.body), "421dc617d921");
}

// spec: docs/files/L3-files-hashing#vector-duplicate
#[test]
fn vector_duplicate() {
    let dup_headings = "## One {#dup}\nA\n## Two {#dup}\nB\n";
    assert_eq!(extract(dup_headings, "dup"), None);

    let dup_heading_row = "\
## Rules {#shared}
| ID | Sev. | Assertion |
| --- | --- | --- |
| shared | MUST | Collides with heading |
";
    assert_eq!(extract(dup_heading_row, "shared"), None);
}

// spec: docs/files/L3-files-hashing#vector-section
#[test]
fn vector_section() {
    let text = extract(SAMPLE_BODY, "tokens").expect("section tokens should exist");
    assert_eq!(content_hash(&text), "fdcf94805adc");
}

// spec: docs/files/L3-files-hashing#vector-nested
#[test]
fn vector_nested() {
    let text = extract(SAMPLE_BODY, "fields").expect("section fields should exist");
    assert_eq!(content_hash(&text), "d22e64c18700");
}

// spec: docs/files/L3-files-hashing#vector-assertion
#[test]
fn vector_assertion() {
    let text =
        extract(SAMPLE_BODY, "expired-reject").expect("assertion expired-reject should exist");
    assert_eq!(content_hash(&text), "e5ed9eb762bf");
}

#[test]
fn nested_tilde_fence_and_empty_frontmatter() {
    let body = "\
## Outer {#outer}
~~~markdown
```
## not a heading
```
~~~
Still inside outer.
## Next {#next}
Done.
";
    let sec = extract(body, "outer").unwrap();
    assert!(sec.contains("Still inside outer."));
    assert!(!sec.contains("Done."));

    let empty_fm = split_frontmatter("---\n---\nHello\n");
    assert!(empty_fm.has_frontmatter);
    assert_eq!(empty_fm.frontmatter, "");
    assert_eq!(empty_fm.body, "Hello\n");
}
