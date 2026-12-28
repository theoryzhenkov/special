use serde_json::Value;
use special_cli::run_from_args;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn write(root: &Path, rel: &str, content: &str) {
    let full = root.join(rel);
    if let Some(p) = full.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(full, content).unwrap();
}

fn run(root: &Path, args: &[&str]) -> (i32, String) {
    let mut full = vec!["special"];
    full.extend_from_slice(args);
    let out = run_from_args(full, root);
    (out.exit_code, out.stdout)
}

fn run_json(root: &Path, args: &[&str]) -> (i32, Value) {
    let mut full = vec!["special"];
    full.extend_from_slice(args);
    full.push("--json");
    let out = run_from_args(full, root);
    let v: Value = serde_json::from_str(&out.stdout)
        .unwrap_or_else(|e| panic!("invalid json ({e}):\n{}", out.stdout));
    assert_eq!(v["schema"], 2);
    (out.exit_code, v)
}

#[test]
fn version_gate_rejects_old_versions() {
    let tmp = TempDir::new().unwrap();
    write(tmp.path(), "special.conf.toml", "version = \"0.2\"\n");
    let (code, v) = run_json(tmp.path(), &["ls"]);
    assert_eq!(code, 2);
    assert!(v["error"].as_str().unwrap().contains("0.2"));
}

#[test]
fn bare_core_links_docs_and_code_end_to_end() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\ncode_paths = [\"src\"]\n",
    );
    write(
        tmp.path(),
        "docs/auth.md",
        "---\nsummary: \"Auth spec\"\ntriggers:\n  - auth\ncode:\n  - src/auth/**\n---\n# Auth\n\n## Tokens {#tokens}\nTokens expire in 1h.\n",
    );
    write(
        tmp.path(),
        "src/auth/token.rs",
        "// @special:start refresh\n// @special: docs/auth#tokens@\nfn refresh() -> bool { true }\n// @special:end\n",
    );
    write(
        tmp.path(),
        "src/session.rs",
        "// @special: src/auth/token.rs#refresh@\nfn session() {}\n",
    );

    // Initially stale because `@` has no hash yet.
    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    let findings = v["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|f| f["rule"] == "stale-link"));

    // Review stamps both code files.
    let (code, rev) = run_json(tmp.path(), &["review", "--all"]);
    assert_eq!(code, 0);
    assert_eq!(rev["updated"].as_array().unwrap().len(), 2);

    // Now check passes cleanly!
    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 0, "unexpected findings: {v}");
    assert!(v["findings"].as_array().unwrap().is_empty());

    // Verify no-review-cascade: edit docs/auth.md -> token.rs goes stale, review token.rs -> session.rs stays CLEAN!
    write(
        tmp.path(),
        "docs/auth.md",
        "---\nsummary: \"Auth spec\"\ntriggers:\n  - auth\ncode:\n  - src/auth/**\n---\n# Auth\n\n## Tokens {#tokens}\nTokens expire in 2h.\n",
    );
    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    assert_eq!(v["findings"].as_array().unwrap().len(), 1);
    assert_eq!(v["findings"][0]["file"], "src/auth/token.rs");

    let (code, _) = run_json(tmp.path(), &["review", "src/auth/token.rs"]);
    assert_eq!(code, 0);

    // session.rs must NOT have gone stale!
    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 0, "review cascaded unexpectedly: {v}");

    // Verify `--for` matches both globbed docs and linked code nodes, and `meta` passes arbitrary fields through.
    let (code, ls) = run_json(tmp.path(), &["ls", "--for", "src/auth/token.rs"]);
    assert_eq!(code, 0);
    let paths: Vec<&str> = ls["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"docs/auth"), "paths: {paths:?}");
    assert!(paths.contains(&"src/session.rs"), "paths: {paths:?}");
    let auth_node = ls["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["path"] == "docs/auth")
        .unwrap();
    assert_eq!(auth_node["meta"]["triggers"][0], "auth");
}

#[test]
fn ephemeral_visibility_and_no_link_prohibition() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(
        tmp.path(),
        "docs/eph/plan.md",
        "---\nsummary: \"Temp plan\"\n---\n# Plan\nShip it.\n",
    );
    // Permanent doc linking to ephemeral doc is allowed in v0.3!
    write(
        tmp.path(),
        "docs/main.md",
        "---\nsummary: \"Main\"\nsee:\n  - docs/eph/plan\n---\n# Main\nBody.\n",
    );

    let (code, _) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 0);

    // Default `ls` hides ephemeral.
    let (_, ls_default) = run_json(tmp.path(), &["ls"]);
    assert_eq!(ls_default["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(ls_default["nodes"][0]["path"], "docs/main");

    // `--ephemeral` lists only ephemeral.
    let (_, ls_eph) = run_json(tmp.path(), &["ls", "--ephemeral"]);
    assert_eq!(ls_eph["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(ls_eph["nodes"][0]["path"], "docs/eph/plan");
    assert_eq!(ls_eph["nodes"][0]["ephemeral"], true);

    // Explicit ephemeral path argument shows ephemeral.
    let (_, ls_dir) = run_json(tmp.path(), &["ls", "docs/eph"]);
    assert_eq!(ls_dir["nodes"].as_array().unwrap().len(), 1);

    // Deleting the ephemeral file triggers `dangling-link` in permanent doc.
    fs::remove_file(tmp.path().join("docs/eph/plan.md")).unwrap();
    let (code, chk) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    assert_eq!(chk["findings"][0]["rule"], "dangling-link");
}

#[test]
fn standard_profile_enforces_fields_prefix_and_budget() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\nprofile = \"standard\"\npaths = [\"docs\"]\n",
    );
    // Missing summary, invalid filename prefix, and over-budget L0 (> 2000t = > 8000 bytes).
    let huge = "x".repeat(8200);
    write(
        tmp.path(),
        "docs/bad.md",
        &format!("---\nscope: L0\n---\n# Bad\n{huge}\n"),
    );

    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    let rules: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"missing-field"), "rules: {rules:?}");
    assert!(rules.contains(&"filename-prefix"), "rules: {rules:?}");
    assert!(rules.contains(&"size-budget"), "rules: {rules:?}");

    // Ignore the two errors -> only warning remains -> exit 0 normally, exit 1 under --strict.
    let (code, _) = run(
        tmp.path(),
        &[
            "check",
            "--ignore",
            "missing-field",
            "--ignore",
            "filename-prefix",
        ],
    );
    assert_eq!(code, 0);

    let (code_strict, _) = run(
        tmp.path(),
        &[
            "check",
            "--strict",
            "--ignore",
            "missing-field",
            "--ignore",
            "filename-prefix",
        ],
    );
    assert_eq!(code_strict, 1);
}

#[test]
fn read_depth_cycles_and_max_tokens() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(
        tmp.path(),
        "docs/a.md",
        "---\nsee:\n  - docs/b\n---\nShort A.\n",
    );
    let big_b = "b".repeat(400); // 100 tokens
    write(
        tmp.path(),
        "docs/b.md",
        &format!("---\nsee:\n  - docs/a\n---\n{big_b}\n"),
    );

    // Cycle-safe expansion.
    let (code, v) = run_json(tmp.path(), &["read", "docs/a", "--depth", "5"]);
    assert_eq!(code, 0);
    assert_eq!(v["items"].as_array().unwrap().len(), 2);
    assert!(v["truncated"].as_array().unwrap().is_empty());

    // Tight max-tokens keeps depth-0 target and truncates depth-1 target.
    let (code, v) = run_json(
        tmp.path(),
        &["read", "docs/a", "--depth", "1", "--max-tokens", "20"],
    );
    assert_eq!(code, 0);
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    assert_eq!(v["truncated"].as_array().unwrap().len(), 1);
    assert_eq!(v["truncated"][0]["target"], "docs/b");
}

#[test]
fn review_is_atomic_on_dangling_target() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(tmp.path(), "docs/ok.md", "---\n---\nOk body.\n");
    let orig_a = "---\ndepends:\n  - docs/ok\n---\nA\n";
    let orig_b = "---\ndepends:\n  - docs/missing\n---\nB\n";
    write(tmp.path(), "docs/a.md", orig_a);
    write(tmp.path(), "docs/b.md", orig_b);

    let (code, _) = run(tmp.path(), &["review", "--all"]);
    assert_eq!(code, 1);
    // Neither file should have been modified.
    assert_eq!(
        fs::read_to_string(tmp.path().join("docs/a.md")).unwrap(),
        orig_a
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("docs/b.md")).unwrap(),
        orig_b
    );
}

#[test]
fn unindented_yaml_list_items_are_located_and_reviewed() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(tmp.path(), "docs/b.md", "B\n");
    write(tmp.path(), "docs/c.md", "C\n");
    // `see` follows directly, so its untracked item must not be stamped as part of `depends`.
    write(
        tmp.path(),
        "docs/a.md",
        "---\ndepends:\n\n- docs/b\n- path: docs/c\nsee:\n- docs/b\n---\nA\n",
    );

    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    let lines: Vec<u64> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [4, 5]);

    let (code, v) = run_json(tmp.path(), &["review", "docs/a.md"]);
    assert_eq!(code, 0);
    let hash_b = v["updated"][0]["new_seen"].as_str().unwrap();
    let hash_c = v["updated"][1]["new_seen"].as_str().unwrap();
    assert_eq!(
        fs::read_to_string(tmp.path().join("docs/a.md")).unwrap(),
        format!(
            "---\ndepends:\n\n- docs/b@{hash_b}\n- path: docs/c\n  seen: {hash_c}\nsee:\n- docs/b\n---\nA\n"
        )
    );
    assert_eq!(run(tmp.path(), &["check"]).0, 0);
}

#[test]
fn check_diff_resolves_git_history() {
    check_diff_in_git("");
}

#[test]
fn check_diff_works_in_a_subfolder_of_the_repository() {
    check_diff_in_git("packages/app");
}

/// The project is in `folder` of a git repository.
fn check_diff_in_git(folder: &str) {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().join(folder);
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(tmp.path())
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };

    git(&["init", "-q"]);
    git(&["config", "commit.gpgsign", "false"]);
    write(
        &project,
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(&project, "docs/base.md", "---\n---\nLine one.\n");
    write(
        &project,
        "docs/child.md",
        "---\ndepends:\n  - docs/base\n---\nChild.\n",
    );
    let (code, _) = run(&project, &["review", "--all"]);
    assert_eq!(code, 0);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "init"]);

    // Modify base.md without reviewing child.md.
    write(&project, "docs/base.md", "---\n---\nLine one changed.\n");
    let (code, v) = run_json(&project, &["check", "--diff"]);
    assert_eq!(code, 1);
    let diff = v["findings"][0]["diff"].as_str().unwrap();
    assert!(diff.contains("-Line one."), "diff was:\n{diff}");
    assert!(diff.contains("+Line one changed."), "diff was:\n{diff}");
}

#[test]
fn custom_profile_file_and_local_override() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "docs/profile.toml",
        "[fields.kind]\nrequired = true\nvalues = [\"tool\", \"guide\"]\n\n[links.refs]\nseen = false\nbundle = true\n",
    );
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\nprofile = \"docs/profile.toml\"\npaths = [\"docs\"]\n\n[fields.kind]\nrequired = true\nvalues = [\"tool\", \"guide\", \"card\"]\n",
    );
    write(
        tmp.path(),
        "docs/page.md",
        "---\nkind: card\nsummary: \"Live browser page\"\n---\n# page\n",
    );
    write(
        tmp.path(),
        "docs/bad.md",
        "---\nkind: unknown\n---\n# bad\n",
    );

    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    let findings = v["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], "docs/bad");
    assert_eq!(findings[0]["rule"], "invalid-field");

    // `--field kind=card` filters cleanly.
    let (code, ls) = run_json(tmp.path(), &["ls", "--field", "kind=card"]);
    assert_eq!(code, 0);
    assert_eq!(ls["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(ls["nodes"][0]["path"], "docs/page");
}

#[test]
fn syntax_errors_and_duplicate_region_ids() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\ncode_paths = [\"src\"]\n",
    );
    write(
        tmp.path(),
        "src/bad.rs",
        "// @special:start a\nfn x() {}\n// @special:end b\n// @special:start dup\n// @special:end\n// @special:start dup\n// @special:end\n",
    );

    let (code, v) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    let rules: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"invalid-syntax"), "rules: {rules:?}");
    assert!(rules.contains(&"duplicate-id"), "rules: {rules:?}");
}

#[test]
fn ls_inbound_outbound_stale_and_review_only() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "special.conf.toml",
        "version = \"0.3\"\npaths = [\"docs\"]\n",
    );
    write(tmp.path(), "docs/x.md", "---\n---\nX\n");
    write(tmp.path(), "docs/y.md", "---\n---\nY\n");
    write(
        tmp.path(),
        "docs/z.md",
        "---\ndepends:\n  - docs/x\n  - docs/y\n---\nZ\n",
    );

    let (_, stale) = run_json(tmp.path(), &["ls", "--stale"]);
    assert_eq!(stale["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(stale["nodes"][0]["path"], "docs/z");

    let (_, inbound) = run_json(tmp.path(), &["ls", "--inbound", "docs/x"]);
    assert_eq!(inbound["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(inbound["nodes"][0]["path"], "docs/z");

    let (_, outbound) = run_json(tmp.path(), &["ls", "--outbound", "docs/z"]);
    let out_paths: Vec<&str> = outbound["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert_eq!(out_paths, vec!["docs/x", "docs/y"]);

    // Review only docs/x -> docs/y remains stale.
    let (code, rev) = run_json(tmp.path(), &["review", "docs/z", "--only", "docs/x"]);
    assert_eq!(code, 0);
    assert_eq!(rev["updated"].as_array().unwrap().len(), 1);
    assert_eq!(rev["updated"][0]["target"], "docs/x");

    let (code, chk) = run_json(tmp.path(), &["check"]);
    assert_eq!(code, 1);
    assert_eq!(chk["findings"].as_array().unwrap().len(), 1);
    assert_eq!(chk["findings"][0]["target"], "docs/y");
}
