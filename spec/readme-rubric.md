# README rubric

A README is for someone who found the project on the web and doesn't know the household it runs in. Assume they
have read the [root README](../README.md) and, for a miniframework app, [miniframework's](../miniframework/README.md).

Score each item 0, 1 or 2. A README passes at 12 of 14 with no zeros.

| # | Item | 2 points |
|---|---|---|
| 1 | **What it is** | The first two sentences say what it does, for whom, and what it runs on |
| 2 | **Install** | Steps a stranger can follow, starting with the way that needs no board. Links to [INSTALL.md](../miniframework/docs/INSTALL.md) for what every app shares |
| 3 | **Use** | What to do once it runs |
| 4 | **Prior art** | What else does this, and how this differs. Says so when something else is the better choice |
| 5 | **Limits** | What will surprise you: data loss, security boundaries, missing features, parts tied to one unit |
| 6 | **Right place** | No repeats of a parent README, and no notes to the owner (see below) |
| 7 | **True and short** | Commands run, links resolve. Up to 300 words for a demo, 600 for an app, 900 for the root, miniframework and thumbOS |

## What goes where

| File | For |
|---|---|
| `README.md` | Strangers |
| `docs/` | Longer guides and references for users |
| `DEPLOY.md` | How to put it on a board |
| `AGENTS.md` | Rules for coding agents |
| `spec/` | Plans, decisions, sprint records, deployment logs and test receipts |

**Notes from a bot to the owner go in `spec/` or in the chat, never in a README or guide.** The signs: a date, a
sprint number, a hash, an image size, "verified", "deployed", "the owner approved", "remains untested".
