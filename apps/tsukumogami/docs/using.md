# Using Tsuku

## Gallary

Choose **Personal** or **Operations**, then **Gallary** in the browser or Shoji. Both read the same [task definitions](../src/gallary.rs) from the P4. Choose **Go** for a local task, or fill in the short form. A cloud task needs permission for each run. Drafts stay on the board.

| Workspace | Free local tools | OpenRouter |
| --- | --- | --- |
| Personal | Catch me up, Find a detail | Plan my next hour, Cook from the pantry, Help me decide, Draft a follow-up |
| Operations | Check the household, Inspect a service, List trusted services, Check model spending | Draft an issue, Investigate a symptom |

Try **Operations → Gallary → List trusted services** first. In the browser the run panel shows a short ID, activity, outcome, answer and recorded spend. Reloading the same tab follows the pending ID. In Shoji, refresh the journal to see the latest result. A connection loss can hide a successful submission. Check status before starting another run.

## Build your own task

1. In **Personal**, select **Remember a fact** and enter a useful note.
2. Run **Local review** with a matching word. The join combines dated recall and pending reminders.
3. Switch to **Operations** and choose **Check the household**. Tsuku reads Mastomini and Mastomini Bots over HTTPS. It will report its own observations. Absence of a reply cannot establish that a device is down.
4. Use **Guided workflow** to edit the example graph below. A single run takes the output of the last node in stable topological order. Put a join at the end when several results matter.
5. Schedule a local review or a household check, or set a reminder. Results appear in the journal's inbox. Refresh the journal to see new entries. No messages are sent.

## A guided workflow

Paste this into the steps editor in Operations. The first two nodes are independent. They execute sequentially on one worker to limit memory use. The dependency edges determine the join.

```json
[
  {"id":"inventory", "tool":"describe", "arg":"mastomini-bots"},
  {"id":"current", "tool":"health", "arg":"mastomini-bots"},
  {"id":"brief", "tool":"join", "arg":"Bot farm preflight", "needs":["current","inventory"]}
]
```

Change the final tool to `write` and give it editorial guidance for one optional model call. Only join, draft and write consume predecessor outputs. For other tools edges control ordering and the argument is literal. The dispatcher validates the whole graph before execution. Loops, arbitrary addresses, duplicate IDs, unknown dependencies, impossible calculations, cross-workspace tools and more than twelve steps are refused.

## Agentic work

Gemma 4 31B is the default. A model picks one tool and a string argument at a time or returns a final answer. Tsuku supplies the allowed menu for that workspace, the goal, the last three entries in brief, and bounded observations. Every action is validated again. Drafts are staged until a final answer arrives. The agent cannot change the soul, schedule itself, change permissions, access credentials or send messages. Tool observations are untrusted. Sensitive material can still be disclosed to the model if you authorize cloud work in that workspace.

On this P4 the owner chose to save the household provider key. With `OPENROUTER_API_KEY` set on the owner PC, `make arm` saves it over pinned HTTPS. It survives unplugging. `make arm-once` replaces any saved key with a RAM-only key. `make lock` removes both. Client sessions still expire on restart, so use `make pair` to sign back in.

The provider credential is held separately in unencrypted NVS. Physical access can expose it. The model and tools have no reader for this store. Only the HTTP client uses it for the fixed OpenRouter authorization header. The two workspaces share an owner, a soul and a spending ledger. Each keeps its own history. The desktop simulator stays local through this CLI.

A useful sample goal is “Check the bot farm, find my most recent note about its Wi-Fi, and draft one possible follow-up. Distinguish measurements from guesses.” Read the draft before acting on it.
