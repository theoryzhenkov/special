---
scope: L1
summary: "Body rules that let agents read less: abstract first, contract first, size budgets per scope"
depends:
  - docs/L0-documentation-style@8f55a45a2b8a
  - docs/files/L1-files#scope@5f6d181f1aff
context:
  - docs/files/L2-files#queries
---

# Documentation style rules

Scope levels decide how deep an agent reads across files; these rules do the same within one file. The opening paragraph says what the file covers, the contract comes before the reasoning, and no file grows past what a single reading should cost. General writing conventions are in [L0-documentation-style](L0-documentation-style.md).

## Assertions {#assertions}

| ID                | Sev.   | Assertion                                                                                       |
| ----------------- | ------ | ----------------------------------------------------------------------------------------------- |
| abstract-first    | SHOULD | The first paragraph after the title is an abstract of at most four sentences stating what the file covers. |
| contract-first    | SHOULD | In L1–L3 files, an assertion table precedes the prose it governs: a file-level table follows the abstract, a section-level table follows the section's first paragraph. |
| size-budget       | SHOULD | A file stays within its scope's size budget.                                                    |
| split-over-budget | SHOULD | A file over budget is split by subdomain or concern rather than stripped of rationale.          |
| no-history        | SHOULD | Spec bodies state current rules; change history lives in version control and the changelog.     |

## 1. Abstract first {#abstracts}

An agent deciding whether to read a file has its `summary` and then whatever it reads first. Make that count: open with an abstract of up to four sentences naming what the file defines and where neighbouring topics live. Reading the first lines of each candidate then costs a fraction of loading the bodies.

## 2. Contract first {#contracts}

In L1–L3 files the assertions are the contract and the prose is the reasoning behind it, so the contract goes where a reader meets it first. A file with one cohesive contract keeps a single table directly after the abstract. A file with per-section tables opens each section with one paragraph, then its table. An agent that only needs the rules can stop at the table.

## 3. Size budgets {#size-budgets}

Budgets are in approximate tokens, measured as the body's UTF-8 byte count divided by 4, rounded up. Frontmatter is excluded so adding edges is never penalized:

| Scope | Budget |
| ----- | ------ |
| root  | 1,000  |
| L0    | 2,000  |
| L1    | 3,000  |
| L2    | 4,000  |
| L3    | 4,000  |

Deeper files get more room because fewer, more targeted tasks read them. A budget is a ceiling, not a quota. A file that outgrows it usually covers two concerns: split it by subdomain or concern, the way [L1-files-typed](files/L1-files-typed.md) split from [L1-files](files/L1-files.md), instead of cutting the rationale that makes its rules usable. History is the cheapest thing to cut, since it never belonged in the body: version control and the changelog keep it.

Tooling reports sizes alongside summaries in the [list query](files/L2-files.md#queries), so an agent sees the cost before it reads.
