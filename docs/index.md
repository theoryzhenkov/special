---
scope: root
summary: "SPECial standard"
---

# SPECial

## 1. Overview {#overview}

SPECial is a specification standard for spec-driven development. This is version 0.2; the [changelog](https://github.com/theoryzhenkov/SPECial/blob/main/CHANGELOG.md) lists what changed and how to migrate. It provides a file structure, an assertion requirement, and an operational pipeline that help human and LLM agents manage context, navigate documentation, and keep specifications consistent with code.

## 1.1. When to use SPECial {#when-to-use-special}

Use SPECial when a project has several interconnected domains whose documentation changes over time. It is built for projects where LLM agents contribute and maintain code, and works just as well for human-only teams.

SPECial's main implementation uses Markdown files as a basis of its [file structure](files/L0-files.md). You can use other file formats provided you have some metadata storage solution (either built-in into the file format, or external). 

## 2. Quickstart {#quickstart}

### 2.1. Add your domain files {#add-your-domain-files}

Create an L0 file for each major domain in your project. The file name prefix encodes its scope level. 

```
docs/
  auth/L0-auth.md        # context & motivation for the auth domain
  payments/L0-payments.md
```

Each file requires frontmatter with at minimum `scope` and `summary`.

```yaml
---
scope: L0
summary: "Auth domain — purpose, constraints, and threat model"
---
```

Add deeper files as the domain grows: `L1-` for contracts and invariants, `L2-` for structure and flows, `L3-` for implementation details. See [Scope](files/L1-files.md#scope) for the full description.

### 2.2. Link files with depends and dependents {#linking}

When changes to file X can make file Y stale, declare the relationship in Y's frontmatter.

```yaml
# docs/auth/L1-auth.md
---
scope: L1
summary: "Auth contracts and session invariants"
depends:
  - docs/auth/L0-auth@7d2f0c4e9a1b
---
```

Add the matching `dependents` entry in `docs/auth/L0-auth.md` pointing back to `docs/auth/L1-auth`. The `@7d2f0c4e9a1b` suffix is a content hash of `L0-auth` as it was when `L1-auth` was last verified against it. When `L0-auth` changes, the hash no longer matches and `L1-auth` is flagged for verification. A new entry without a hash starts out stale until you check the file and record the hash, with the `spechash` function from the agent reference until the SPECial CLI exists. See [File contracts](files/L1-files.md#staleness) for the staleness rules and [Depends](files/L1-files.md#depends) for the shorthand syntax.

### 2.3. What next? {#what-next}

The full standard is covered across its L0 and L1 documents. [Files](files/L0-files.md) explains why SPECial files carry metadata. [File contracts](files/L1-files.md) defines the frontmatter schema and staleness invariants. [File structure](files/L2-files.md) covers naming, domain structure, configuration, and path resolution. [Documentation style](L0-documentation-style.md) covers writing conventions for the file bodies themselves.

To make specs testable, see [Assertions](files/L1-files-assertions.md) — the per-section requirement for declaring verifiable claims and linking them to tests; assertion coverage is also how SPECial tracks [realization](files/L1-files-assertions.md#realization). To record intentional divergences between spec and implementation, see [Divergence](L0-divergence.md). For AI agent integration, see [Agent setup](L1-agent-setup.md).

---

SPECial was designed by [Theo Ryzhenkov](https://home.theor.net) and is distributed under MIT license. Documentation for SPECial follows SPECial standard.
