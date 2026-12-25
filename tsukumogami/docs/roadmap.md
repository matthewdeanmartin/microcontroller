# Tsukumogami • roadmap

A small household agent that belongs to one board. Tsuku keeps its own work, preferences and deadlines. Fusuma and a browser are terminals. A PC may be switched off. A model may be unavailable. Neither condition should prevent a local workflow from running.

## Sprint plan

| Sprint | Outcome | Acceptance |
| --- | --- | --- |
| 1 • A home | P4 build, host simulator, protected installation, TLS and discovery | Identify the new device independently of COM numbers. Preserve the factory image and survive reboot. |
| 2 • A self | SOUL.md, distinct personal and operations journals, bounded conversation recall | Find an older memory by terms, preserve dates and sources, isolate workspaces. |
| 3 • Hands | Register typed tools once. Derive model menu and UI inventory from the same registry | Unknown tools and out-of-scope arguments fail closed. No system shell, arbitrary HTTP or path tool. |
| 4 • Guided work | Validate a whole DAG before executing it. Capture dependencies, guidance, results and errors | Run a fan-out and join, reject cycles, missing inputs and excessive work. |
| 5 • Agency | Let a model select tools one step at a time within explicit grants | Simulate a multi-step conversation, malformed actions, injection, loops and unavailable providers. |
| 6 • Economics | Use OpenRouter with limited contexts, provider price limits, per-run and durable calendar budgets | Reserve before sending. A lost bill stays charged. A cold start spends nothing. |
| 7 • Waking | One-shot reminders, recurring local routines and durable inbox | Survive downtime without a catch-up storm. No autonomous spending by default. |
| 8 • Two faces | One API, device-owned Shoji forms and a browser workbench | Pair without usernames. Ask, recall, run and inspect work on the actual board. |
| 9 • Trust | Enroll a revocable identity per machine, issue short-lived capability grants and rotate credentials | Revoking a laptop leaves the desktop working. Test expiry, clock loss and replay. |
| 10 • Neighbors | Discover miniframework services via mDNS and read their well-known catalogues | Add one household service without writing pairwise client code. Discovery can suggest access. Only a human can grant it. |
| 11 • Archives | Optional SD journal, lexical index, retention, deletion and encrypted export | Card removal preserves reminders. Verify restore on a spare board. |
| 12 • Evaluations | Replay synthetic personal and SRE tasks across candidate models, including hostile tool output | Compare cost per successful task, p95, loops and factual errors. Reject every model that fails a containment or factual SRE case. |
| 13 • Workflows at scale | Saved, versioned guided plans, conditionals, restart checkpoints and safe retries | Resume a stopped plan without duplicating a reminder or paid call. |
| 14 • Household operator | Compare incidents, changes and prior resolutions. Draft a proposed issue or runbook change | Source every claim. No authority to post, deploy, mutate a peer, approve or suppress incidents. |
| 15 • Personal assistant | Weekly planning, follow-ups, private offline notebooks and opt-in context selection | Show exactly what leaves the board, support corrections and forgetting. |
| 16 • Recovery | Signed updates, rollback, watchdog drills, measured flash wear and budget audit | A damaged journal, failed update or outage never silently re-enables spending. |

## Design rules

- A workflow is for known steps. Rust validates it, joins only declared results, and runs local steps without a model. A model step gets its instructions and inputs. An agent receives a goal and chooses among a bounded menu on each turn. Both hit the same dispatcher.
- The trusted part includes firmware, transport, clock, storage, policy and workstation credentials. Model text, board replies, memory, documents and tool arguments are untrusted. Nothing returned by a tool can grant a capability. Physical access and firmware vulnerabilities remain risks. Logical isolation is no proof against arbitrary firmware compromise.
- Prefer an enrolled machine with temporary grants, like a workload role. No LAN identity inferred from IP, host name, serial number or MAC. No provider keys in conversation, Shoji screens or logs. No browser access to the owner credential.
- Keep changing memories separate from the operator-written soul. Preserve source and distinguish user facts from assistant output. Never train an operational rule from a model's own assessment of its performance.
- Investigate ambiguity with a model. Compute thresholds, deadlines, votes and budgets in Rust. Drafts live locally. Evaluate creative usefulness separately from strict operational correctness.
- Begin with small, consented summaries. Truncate by byte budget on character boundaries. Track model, billed cost and tool names. A remote model necessarily receives its prompt. Do not send sensitive personal information merely because the interface is local.
- Keep the initial SRE tools read-only. Treat a simultaneous loss of several endpoints as an observation from one vantage point. A suggestion is never a diagnosis or a maintenance authorization.
