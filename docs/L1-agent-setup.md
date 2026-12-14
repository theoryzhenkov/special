---
scope: L1
summary: "How to give AI agents the SPECial card, and where the full reference lives"
depends:
  - docs/L3-agent-reference@5262dd1d9844
---

# Agent setup

SPECial ships two files for AI agents. The **card** (`special.md`, about 550 tokens) is meant to be loaded in every session: it holds the rules an agent needs for everyday work. The **reference** (`special-reference.md`, about 2,800 tokens) holds task recipes, shell queries, and a summary of each part of the standard; agents fetch it, or the one section they need, only when the card is not enough.

## Install {#install}

Install the card where your agent loads its instructions, and point it at the reference:

```bash
# Claude Code: download the card, then import it from CLAUDE.md so every session loads it
curl -o .claude/docs/SPECial.md https://theoryzhenkov.github.io/SPECial/special.md
echo '@.claude/docs/SPECial.md' >> CLAUDE.md
```

The card links the reference by URL, so an agent with web access fetches it when needed. For offline agents, download it next to the card without adding it to the always-loaded instructions:

```bash
curl -o .claude/docs/SPECial-reference.md https://theoryzhenkov.github.io/SPECial/special-reference.md
```

## What each file covers {#reference-contents}

The card covers orientation, the frontmatter fields, the staleness rule and how to resolve it, the rules for editing specs, assertions as acceptance criteria, and what to do when code and spec disagree.

The reference adds task recipes (orienting, fixing a bug, changing a contract, implementing a plan), shell queries that work without the SPECial CLI, including a content-hash function, and a section per part of the standard with links to the complete text.

## Keeping it up to date {#keeping-it-up-to-date}

Both files track the current SPECial version, named in their titles. Re-download them when a project moves to a new version.
