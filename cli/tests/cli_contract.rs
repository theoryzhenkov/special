use serde_json::Value;
use special_cli::run_from;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn write_file(root: &Path, rel: &str, content: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(full, content).unwrap();
}

fn run(cwd: &Path, args: &[&str]) -> (String, String, i32) {
    let mut argv = vec!["special"];
    argv.extend_from_slice(args);
    run_from(argv, cwd)
}

fn make_sample_project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let r = dir.path();

    write_file(
        r,
        "special.conf.toml",
        "version = \"0.2\"\nroot = \"docs/index\"\npaths = [\"docs\"]\n",
    );
    write_file(
        r,
        "docs/index.md",
        "---\nscope: root\nsummary: \"Sample project\"\n---\n# Sample\n",
    );
    write_file(
        r,
        "docs/auth/L0-auth.md",
        "---\nscope: L0\nsummary: \"Auth motivation\"\n---\n# Auth\n\n## Goals {#goals}\nKeep users safe.\n",
    );
    let goals_hash = {
        let (out, _, code) = run(r, &["hash", "docs/auth/L0-auth#goals"]);
        assert_eq!(code, 0);
        out.trim().to_string()
    };
    write_file(
        r,
        "docs/auth/L1-auth.md",
        &format!(
            "---\nscope: L1\nsummary: \"Auth contract\"\ndepends:\n  - docs/auth/L0-auth#goals@{goals_hash}\ncontext:\n  - docs/auth/L0-auth\ncode:\n  - src/auth/**\n---\n# Auth contract\n\n## Assertions {{#assertions}}\n\n| ID | Sev. | Assertion |\n| --- | --- | --- |\n| token-fields | MUST | Tokens carry user_id and expiry |\n| audit-log | SHOULD | Invalid tokens are logged |\n\n## Details {{#details}}\nMore details here.\n"
        ),
    );
    write_file(
        r,
        "tests/auth_test.py",
        "# spec: docs/auth/L1-auth#token-fields\ndef test_token_fields():\n    assert True\n",
    );
    dir
}

// spec: docs/L1-tooling#project-discovery
// spec: docs/L1-tooling#output-paths
#[test]
fn project_discovery_walks_upward_and_normalizes_output_paths() {
    let dir = make_sample_project();
    let nested = dir.path().join("docs/auth");
    let (out, err, code) = run(&nested, &["ls"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("docs/auth/L1-auth\t"));
    assert!(!out.contains(".md\t"));
}

// spec: docs/L1-tooling#version-gate
// spec: docs/L1-tooling#exit-codes
#[test]
fn version_gate_rejects_missing_and_unsupported_versions() {
    let no_conf = TempDir::new().unwrap();
    let (_, err, code) = run(no_conf.path(), &["ls"]);
    assert_eq!(code, 2);
    assert!(err.contains("0.1"));

    let v01 = TempDir::new().unwrap();
    write_file(v01.path(), "special.conf.toml", "root = \"README\"\n");
    let (out, _, code) = run(v01.path(), &["ls", "--json"]);
    assert_eq!(code, 2);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed["schema"], 1);
    assert_eq!(parsed["command"], "ls");
    assert!(parsed["error"].as_str().unwrap().contains("0.1"));
}

// spec: docs/L1-tooling#scan-paths
#[test]
fn scan_paths_reads_only_configured_paths_and_external_edge_targets() {
    let dir = make_sample_project();
    write_file(
        dir.path(),
        "notes/extra.md",
        "# Unlisted markdown\n## Sec {#sec}\nHello\n",
    );
    let (out, _, code) = run(dir.path(), &["ls"]);
    assert_eq!(code, 0);
    assert!(!out.contains("notes/extra"));

    // Reading an external markdown file as a target still works when referenced.
    let (h, _, code) = run(dir.path(), &["hash", "notes/extra#sec"]);
    assert_eq!(code, 0);
    assert_eq!(h.trim().len(), 12);
}

// spec: docs/L1-tooling#target-syntax
// spec: docs/L1-tooling#hash-vectors
#[test]
fn target_syntax_normalizes_dot_slash_and_md_and_matches_hash_vectors() {
    let dir = make_sample_project();
    let (h1, _, c1) = run(dir.path(), &["hash", "docs/auth/L0-auth#goals"]);
    let (h2, _, c2) = run(dir.path(), &["hash", "./docs/auth/L0-auth.md#goals"]);
    assert_eq!(c1, 0);
    assert_eq!(c2, 0);
    assert_eq!(h1, h2);

    // Check sample vector from L3-files-hashing via CLI `hash`.
    write_file(
        dir.path(),
        "docs/L3-vec.md",
        "---\nscope: L3\nsummary: \"vec\"\n---\n## 1. Tokens {#tokens}\nTokens expire.\n\n```\n## not a heading\n```\n### 1.1. Fields {#fields}\nuser_id, expiry\n## 2. Sessions {#sessions}\n| ID | Sev. | Assertion |\n| --- | --- | --- |\n| expired-reject | MUST | Expired tokens are rejected |\n",
    );
    let (sec_h, _, _) = run(dir.path(), &["hash", "docs/L3-vec#tokens"]);
    let (nest_h, _, _) = run(dir.path(), &["hash", "docs/L3-vec#fields"]);
    let (row_h, _, _) = run(dir.path(), &["hash", "docs/L3-vec#expired-reject"]);
    assert_eq!(sec_h.trim(), "fdcf94805adc");
    assert_eq!(nest_h.trim(), "d22e64c18700");
    assert_eq!(row_h.trim(), "e5ed9eb762bf");
}

// spec: docs/L1-tooling#code-lookup
// spec: docs/L1-tooling#compact-text
#[test]
fn ls_code_lookup_matches_globs_and_emits_compact_text() {
    let dir = make_sample_project();
    let (out, _, code) = run(dir.path(), &["ls", "--code", "./src/auth/jwt/verify.py"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("docs/auth/L1-auth\tL1\t"));

    let (empty, _, code2) = run(dir.path(), &["ls", "--code", "src/payments/stripe.py"]);
    assert_eq!(code2, 0);
    assert!(empty.is_empty());
}

// spec: docs/L1-tooling#read-depth
// spec: docs/L1-tooling#size-tokens
#[test]
fn read_depth_bundles_deduplicates_handles_cycles_and_reports_token_sizes() {
    let dir = make_sample_project();
    // Add a cycle between two docs to ensure `--depth` never infinite-loops.
    write_file(
        dir.path(),
        "docs/L1-a.md",
        "---\nscope: L1\nsummary: \"A\"\ncontext:\n  - docs/L1-b\n---\nBody A\n",
    );
    write_file(
        dir.path(),
        "docs/L1-b.md",
        "---\nscope: L1\nsummary: \"B\"\ncontext:\n  - docs/L1-a\n---\nBody B\n",
    );

    let (paths_out, _, code) = run(
        dir.path(),
        &[
            "read",
            "docs/auth/L1-auth",
            "--depth",
            "1",
            "--paths",
            "--json",
        ],
    );
    assert_eq!(code, 0);
    let parsed: Value = serde_json::from_str(&paths_out).unwrap();
    assert_eq!(parsed["mode"], "paths");
    let items = parsed["items"].as_array().unwrap();
    // L1-auth + L0-auth#goals + L0-auth (deduplicated)
    assert!(items.len() >= 2);
    assert!(parsed["total_tokens"].as_u64().unwrap() > 0);

    // Cycle termination at high depth
    let (cycle_out, _, code2) = run(dir.path(), &["read", "docs/L1-a", "--depth", "5"]);
    assert_eq!(code2, 0);
    assert!(cycle_out.contains("Body A"));
    assert!(cycle_out.contains("Body B"));

    // Frontmatter-only read
    let (meta_out, _, code3) = run(dir.path(), &["read", "docs/L1-a", "--meta"]);
    assert_eq!(code3, 0);
    assert!(meta_out.contains("summary: \"A\""));
    assert!(!meta_out.contains("Body A"));
}

// spec: docs/L1-tooling#rdeps-from-depends
#[test]
fn dependents_computed_strictly_from_depends() {
    let dir = make_sample_project();
    let (out, _, code) = run(dir.path(), &["dependents", "docs/auth/L0-auth"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "docs/auth/L1-auth");

    let (sec_out, _, code2) = run(dir.path(), &["dependents", "docs/auth/L0-auth#goals"]);
    assert_eq!(code2, 0);
    assert_eq!(sec_out.trim(), "docs/auth/L1-auth");
}

// spec: docs/L1-tooling#finding-cites-rule
// spec: docs/L1-tooling#finding-severity
// spec: docs/L1-tooling#strict-warnings
// spec: docs/L1-tooling#check-filtering
// spec: docs/L1-tooling#json-flag
// spec: docs/L1-tooling#json-stable
#[test]
fn check_rules_severity_strict_and_filtering() {
    let dir = make_sample_project();
    // Clean project passes with exit 0
    let (out, _, code) = run(dir.path(), &["check", "--json"]);
    assert_eq!(code, 0, "unexpected findings: {out}");
    let clean: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(clean["schema"], 1);
    assert_eq!(clean["command"], "check");
    assert_eq!(clean["findings"].as_array().unwrap().len(), 0);

    // Add a root-index warning (narrow-depends) and verify normal vs --strict vs --ignore.
    let root_hash = run(dir.path(), &["hash", "docs/index"])
        .0
        .trim()
        .to_string();
    write_file(
        dir.path(),
        "docs/L1-warn.md",
        &format!(
            "---\nscope: L1\nsummary: \"Warns on root dep\"\ndepends:\n  - docs/index@{root_hash}\n---\nBody\n"
        ),
    );
    let (w_out, _, w_code) = run(dir.path(), &["check", "--json"]);
    assert_eq!(w_code, 0, "warnings alone should exit 0 without --strict");
    let w_json: Value = serde_json::from_str(&w_out).unwrap();
    let f = &w_json["findings"][0];
    assert_eq!(f["rule"], "docs/files/L1-files#narrow-depends");
    assert_eq!(f["severity"], "warning");

    let (_, _, strict_code) = run(dir.path(), &["check", "--strict"]);
    assert_eq!(strict_code, 1);

    let (ign_out, _, ign_code) = run(
        dir.path(),
        &["check", "--strict", "--ignore", "narrow-depends", "--json"],
    );
    assert_eq!(ign_code, 0);
    let ign_json: Value = serde_json::from_str(&ign_out).unwrap();
    assert!(ign_json["findings"].as_array().unwrap().is_empty());

    // Add an uncovered MUST assertion and verify --no-coverage suppresses it.
    write_file(
        dir.path(),
        "docs/L1-uncov.md",
        "---\nscope: L1\nsummary: \"Uncovered\"\n---\n## Assertions {#assertions}\n| ID | Sev. | Assertion |\n| --- | --- | --- |\n| must-fail | MUST | Uncovered |\n",
    );
    let (_, _, cov_code) = run(dir.path(), &["check"]);
    assert_eq!(cov_code, 1);
    let (_, _, nocov_code) = run(dir.path(), &["check", "--no-coverage"]);
    assert_eq!(nocov_code, 0);
}

// spec: docs/L1-tooling#coverage-discovery
#[test]
fn coverage_recognizes_comments_and_file_convention() {
    let dir = make_sample_project();
    write_file(
        dir.path(),
        "docs/L1-pay.md",
        "---\nscope: L1\nsummary: \"Payments\"\n---\n## Assertions {#assertions}\n| ID | Sev. | Assertion |\n| --- | --- | --- |\n| charge-once | MUST | Idempotent charge |\n| refund-ok | MUST | Refund works |\n",
    );
    // File convention with test_ prefix and underscores
    write_file(
        dir.path(),
        "tests/spec/L1-pay/test_charge_once.py",
        "def test_it(): assert True\n",
    );
    // Block/JS comment syntax
    write_file(
        dir.path(),
        "tests/refund.ts",
        "// spec: docs/L1-pay#refund-ok\ntest('refund', () => {});\n",
    );

    let (out, _, code) = run(dir.path(), &["assertions", "docs/L1-pay", "--uncovered"]);
    assert_eq!(code, 0);
    assert!(out.is_empty(), "all assertions should be covered: {out}");

    let (check_out, _, check_code) = run(dir.path(), &["check"]);
    assert_eq!(check_code, 0, "check should pass: {check_out}");
}

// spec: docs/L1-tooling#read-only
// spec: docs/L1-tooling#review-explicit
// spec: docs/L1-tooling#review-seen-only
// spec: docs/L1-tooling#review-entry-form
// spec: docs/L1-tooling#review-atomic
#[test]
fn review_explicit_seen_only_entry_form_and_atomic() {
    let dir = make_sample_project();

    // No args and no --all => exit 2
    let (_, _, code) = run(dir.path(), &["review"]);
    assert_eq!(code, 2);

    // Create a file with both shorthand (missing seen, with inline comment) and full-form (missing seen).
    let original = "\
---
# keep this comment verbatim
scope: L1
summary: \"Review target\"
depends:
  - docs/auth/L0-auth#goals   # trailing comment
  - path: docs/auth/L0-auth
    section: goals
    local: details
---
# Body

## Details {#details}
Keep every byte!
";
    write_file(dir.path(), "docs/L1-rev.md", original);

    // Read-only commands never modify files
    let _ = run(dir.path(), &["check", "--no-coverage"]);
    let _ = run(dir.path(), &["stale"]);
    assert_eq!(
        fs::read_to_string(dir.path().join("docs/L1-rev.md")).unwrap(),
        original
    );

    // Run review on docs/L1-rev
    let (rev_out, rev_err, rev_code) = run(dir.path(), &["review", "docs/L1-rev"]);
    assert_eq!(rev_code, 0, "stderr: {rev_err}");
    assert_eq!(rev_out.lines().count(), 2);

    let updated = fs::read_to_string(dir.path().join("docs/L1-rev.md")).unwrap();
    assert!(updated.contains("# keep this comment verbatim"));
    assert!(updated.contains("# trailing comment"));
    assert!(updated.contains("    seen: "));
    assert!(updated.contains("Keep every byte!"));

    // Atomicity: a missing target causes review to write nothing
    write_file(
        dir.path(),
        "docs/L1-bad.md",
        "---\nscope: L1\nsummary: \"Bad\"\ndepends:\n  - docs/auth/L0-auth#goals\n  - docs/does-not-exist\n---\nBody\n",
    );
    let before = fs::read_to_string(dir.path().join("docs/L1-bad.md")).unwrap();
    let (_, _, bad_code) = run(dir.path(), &["review", "docs/L1-bad"]);
    assert_eq!(bad_code, 1);
    assert_eq!(
        fs::read_to_string(dir.path().join("docs/L1-bad.md")).unwrap(),
        before
    );
}

// spec: docs/L1-tooling#stale-local-and-diff
#[test]
fn stale_emits_local_and_diffs_via_git_history_or_degrades_gracefully() {
    let dir = make_sample_project();
    let r = dir.path();

    // Outside VCS: stale --diff degrades gracefully
    let goals_hash = run(r, &["hash", "docs/auth/L0-auth#goals"])
        .0
        .trim()
        .to_string();
    write_file(
        r,
        "docs/L1-local.md",
        &format!(
            "---\nscope: L1\nsummary: \"Local dep\"\ndepends:\n  - path: docs/auth/L0-auth\n    section: goals\n    local: my-sec\n    seen: {goals_hash}\n---\n## My sec {{#my-sec}}\nHello\n"
        ),
    );

    // Init git repo and commit baseline, then mutate L0-auth#goals.
    let git_ok = Command::new("git")
        .current_dir(r)
        .args(["init", "-q"])
        .status()
        .is_ok_and(|s| s.success());
    if git_ok {
        let _ = Command::new("git")
            .current_dir(r)
            .args(["config", "user.email", "test@example.com"])
            .status();
        let _ = Command::new("git")
            .current_dir(r)
            .args(["config", "user.name", "Test"])
            .status();
        let _ = Command::new("git")
            .current_dir(r)
            .args(["add", "."])
            .status();
        let _ = Command::new("git")
            .current_dir(r)
            .args(["commit", "-q", "-m", "baseline"])
            .status();

        write_file(
            r,
            "docs/auth/L0-auth.md",
            "---\nscope: L0\nsummary: \"Auth motivation\"\n---\n# Auth\n\n## Goals {#goals}\nKeep users super safe.\n",
        );

        let (stale_json, _, code) = run(r, &["stale", "docs/L1-local", "--diff", "--json"]);
        assert_eq!(code, 0);
        let parsed: Value = serde_json::from_str(&stale_json).unwrap();
        let item = &parsed["stale"][0];
        assert_eq!(item["local"], "my-sec");
        let diff = item["diff"].as_str().expect("should compute git diff");
        assert!(diff.contains("-Keep users safe."));
        assert!(diff.contains("+Keep users super safe."));
    }

    // Outside git (fresh dir): diff_unavailable is reported cleanly
    let non_vcs = make_sample_project();
    write_file(
        non_vcs.path(),
        "docs/auth/L0-auth.md",
        "---\nscope: L0\nsummary: \"Auth motivation\"\n---\n# Auth\n\n## Goals {#goals}\nChanged without git.\n",
    );
    let (nv_out, _, nv_code) = run(non_vcs.path(), &["stale", "--diff", "--json"]);
    assert_eq!(nv_code, 0);
    let nv_parsed: Value = serde_json::from_str(&nv_out).unwrap();
    assert!(nv_parsed["stale"][0]["diff_unavailable"].is_string());
}

#[test]
fn deviation_register_validation() {
    let dir = make_sample_project();
    let auth_hash = run(dir.path(), &["hash", "docs/auth/L1-auth#assertions"])
        .0
        .trim()
        .to_string();

    write_file(
        dir.path(),
        "docs/DEVIATION-L1-dev.md",
        &format!(
            "---\ntype: DEVIATION\nscope: L1\nstatus: open\nsummary: \"Deviations\"\ndepends:\n  - docs/auth/L1-auth#assertions@{auth_hash}\n---\n## Deviations\n| Ref | Spec says | Reality | Rationale | Disposition |\n| --- | --- | --- | --- | --- |\n| docs/auth/L1-auth#token-fields | signature | mac | legacy | accepted |\n| docs/auth/L0-auth#goals | safe | yolo | bad | bogus |\n"
        ),
    );

    let (out, _, code) = run(dir.path(), &["check", "--no-coverage", "--json"]);
    assert_eq!(code, 1);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let rules: Vec<&str> = parsed["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"docs/L1-divergence#no-register-status"));
    assert!(rules.contains(&"docs/L1-divergence#depends-on-cited"));
    assert!(rules.contains(&"docs/L1-divergence#disposition-values"));
}

#[test]
fn remaining_check_rules_and_review_flags() {
    let dir = make_sample_project();
    let r = dir.path();

    // Missing frontmatter
    write_file(r, "docs/L1-nofm.md", "# No frontmatter\n");

    // Scope disagrees with filename + duplicate anchor + oversized body (> 3000 tokens = > 12000 bytes)
    let big_body = "x".repeat(12_100);
    write_file(
        r,
        "docs/L2-mismatch.md",
        &format!(
            "---\nscope: L1\nsummary: \"Mismatch\"\n---\n## A {{#dup}}\n## B {{#dup}}\n{big_body}\n"
        ),
    );

    // Ephemeral PLAN with dangling satisfies
    write_file(
        r,
        "docs/PLAN-L1-work.md",
        "---\ntype: PLAN\nscope: L1\nstatus: draft\nsummary: \"Plan\"\nsatisfies:\n  - docs/auth/L1-auth#no-such-assertion\n---\nPlan body\n",
    );
    let plan_hash = run(r, &["hash", "docs/PLAN-L1-work"]).0.trim().to_string();

    // Permanent file depending on ephemeral PLAN + dangling context
    write_file(
        r,
        "docs/L1-perm.md",
        &format!(
            "---\nscope: L1\nsummary: \"Perm\"\ndepends:\n  - docs/PLAN-L1-work@{plan_hash}\ncontext:\n  - docs/missing-context\n---\nBody\n"
        ),
    );

    let (out, _, code) = run(r, &["check", "--no-coverage", "--json"]);
    assert_eq!(code, 1);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let rules: Vec<&str> = parsed["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"docs/files/L2-files#frontmatter-yaml"));
    assert!(rules.contains(&"docs/files/L2-files#scope-prefix"));
    assert!(rules.contains(&"docs/files/L1-files#anchor-namespace"));
    assert!(rules.contains(&"docs/L1-documentation-style#size-budget"));
    assert!(rules.contains(&"docs/files/L1-files-typed#satisfies-ids-exist"));
    assert!(rules.contains(&"docs/files/L1-files-typed#no-permanent-on-ephemeral"));
    assert!(rules.contains(&"docs/files/L1-files#dangling-ref"));

    // review --only updates only the targeted dependency
    write_file(
        r,
        "docs/L1-two-deps.md",
        "---\nscope: L1\nsummary: \"Two deps\"\ndepends:\n  - docs/auth/L0-auth#goals\n  - docs/auth/L1-auth#details\n---\nBody\n",
    );
    let (only_out, _, only_code) = run(
        r,
        &[
            "review",
            "docs/L1-two-deps",
            "--only",
            "docs/auth/L0-auth#goals",
        ],
    );
    assert_eq!(only_code, 0);
    assert_eq!(only_out.lines().count(), 1);
    assert!(only_out.contains("docs/auth/L0-auth#goals"));

    // review --all updates the remaining stale entry cleanly
    let (all_out, _, all_code) = run(r, &["review", "--all"]);
    assert_eq!(all_code, 0);
    assert!(all_out.contains("docs/auth/L1-auth#details"));
}

// spec: docs/L1-tooling#deviations-query
#[test]
fn deviations_query_filters_standing_and_target_rows() {
    let dir = make_sample_project();
    let r = dir.path();
    let auth_hash = run(r, &["hash", "docs/auth/L1-auth#assertions"])
        .0
        .trim()
        .to_string();

    write_file(
        r,
        "docs/DEVIATION-L1-dev.md",
        &format!(
            "---\ntype: DEVIATION\nscope: L1\nsummary: \"Deviations\"\ndepends:\n  - docs/auth/L1-auth#assertions@{auth_hash}\n---\n## Deviations\n| Ref | Spec says | Reality | Rationale | Disposition |\n| --- | --- | --- | --- | --- |\n| docs/auth/L1-auth#token-fields | signature | mac | legacy clients | accepted |\n| docs/auth/L1-auth#audit-log | log warns | silent | old daemon | reconciled-into-spec |\n"
        ),
    );

    // Default returns only standing (accepted) deviations
    let (out, _, code) = run(r, &["deviations", "docs/auth/L1-auth", "--json"]);
    assert_eq!(code, 0);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let rows = parsed["deviations"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["ref"], "docs/auth/L1-auth#token-fields");
    assert_eq!(rows[0]["reality"], "mac");

    // --all includes reconciled-into-spec
    let (all_out, _, all_code) = run(r, &["deviations", "--all", "--json"]);
    assert_eq!(all_code, 0);
    let all_parsed: Value = serde_json::from_str(&all_out).unwrap();
    assert_eq!(all_parsed["deviations"].as_array().unwrap().len(), 2);

    // Non-matching target returns empty
    let (none_out, _, none_code) = run(r, &["deviations", "docs/auth/L0-auth"]);
    assert_eq!(none_code, 0);
    assert!(none_out.is_empty());
}

#[test]
fn stale_code_reports_advisory_vcs_drift() {
    let dir = make_sample_project();
    let r = dir.path();
    write_file(r, "src/auth/token.py", "def issue(): return 1\n");

    let git_ok = Command::new("git")
        .current_dir(r)
        .args(["init", "-q"])
        .status()
        .is_ok_and(|s| s.success());
    if !git_ok {
        return;
    }
    let _ = Command::new("git")
        .current_dir(r)
        .args(["config", "user.email", "test@example.com"])
        .status();
    let _ = Command::new("git")
        .current_dir(r)
        .args(["config", "user.name", "Test"])
        .status();
    let _ = Command::new("git")
        .current_dir(r)
        .args(["add", "."])
        .status();
    let _ = Command::new("git")
        .current_dir(r)
        .args(["commit", "-q", "-m", "baseline"])
        .status();

    // Modify code file in working tree without touching spec
    write_file(r, "src/auth/token.py", "def issue(): return 2\n");

    let (out, _, code) = run(r, &["stale", "--code", "--json"]);
    assert_eq!(code, 0);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let drift = parsed["code_drift"].as_array().unwrap();
    assert_eq!(drift.len(), 1);
    assert_eq!(drift[0]["file"], "docs/auth/L1-auth");
    assert_eq!(drift[0]["code_file"], "src/auth/token.py");
}
