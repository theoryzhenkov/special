use special_cli::hash::{content_hash, extract, split_frontmatter, strip_inline_seen};

const MD_SAMPLE: &str = "\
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
<!-- @special:end -->";

const CODE_SAMPLE: &str = "\
// @special:start refresh
// @special: docs/auth#tokens@a1b2c3d4e5f6
fn refresh() -> bool {
    true
}
// @special:end";

#[test]
fn vector_empty() {
    assert_eq!(content_hash(""), "01ba4719c80b");
}

#[test]
fn vector_normalize() {
    assert_eq!(content_hash("a\nb"), "911169ddaaf1");
    assert_eq!(content_hash("a\r\nb  \n\n\n"), "911169ddaaf1");
}

#[test]
fn vector_tabs_and_nbsp() {
    assert_eq!(content_hash("a\t \nb"), "911169ddaaf1");
    assert_eq!(content_hash("a\u{00a0}\nb"), "fc35aeda82cb");
}

#[test]
fn vector_crlf_frontmatter() {
    let split = split_frontmatter("---\r\nscope: L1\r\n---\r\nBody\r\n");
    assert!(split.has_frontmatter);
    assert_eq!(content_hash(&split.body), "421dc617d921");
}

#[test]
fn vector_section_and_nested() {
    let tokens = extract(MD_SAMPLE, "tokens", true).expect("tokens section");
    assert_eq!(content_hash(&tokens), "fdcf94805adc");

    let fields = extract(MD_SAMPLE, "fields", true).expect("fields section");
    assert_eq!(content_hash(&fields), "d22e64c18700");
}

#[test]
fn vector_md_region() {
    let reg = extract(MD_SAMPLE, "session-ttl", true).expect("session-ttl region");
    assert_eq!(content_hash(&reg), "b42fa2da450a");
}

#[test]
fn vector_code_region_and_no_review_cascade() {
    let with_hash = extract(CODE_SAMPLE, "refresh", false).expect("refresh region");
    let with_at = extract(&CODE_SAMPLE.replace("@a1b2c3d4e5f6", "@"), "refresh", false)
        .expect("refresh region with @");
    let without_at = extract(&CODE_SAMPLE.replace("@a1b2c3d4e5f6", ""), "refresh", false)
        .expect("refresh region without @");

    assert_eq!(content_hash(&with_hash), "a0f876e52425");
    assert_eq!(content_hash(&with_at), "a0f876e52425");
    assert_eq!(content_hash(&without_at), "a0f876e52425");
}

#[test]
fn vector_duplicate_returns_none() {
    let dup_headings = "## A {#same}\nx\n## B {#same}\ny\n";
    assert_eq!(extract(dup_headings, "same", true), None);

    let dup_mixed = "## A {#same}\nx\n<!-- @special:start same -->\ny\n<!-- @special:end -->\n";
    assert_eq!(extract(dup_mixed, "same", true), None);
}

#[test]
fn strip_inline_seen_handles_comment_styles() {
    assert_eq!(
        strip_inline_seen("/* @special: docs/a#b@a1b2c3d4e5f6 */"),
        "/* @special: docs/a#b */"
    );
    assert_eq!(
        strip_inline_seen("<!-- @special: docs/a#b@a1b2c3d4e5f6 -->"),
        "<!-- @special: docs/a#b -->"
    );
    assert_eq!(
        strip_inline_seen("fn f() { // @special: docs/a#b@a1b2c3d4e5f6  # note"),
        "fn f() { // @special: docs/a#b  # note"
    );
    assert_eq!(
        strip_inline_seen("fn f() { // @special: docs/a#b@"),
        "fn f() { // @special: docs/a#b"
    );
}
