# OpenRouter agent trials · 2026-12-20

We wanted to choose a capable default for short, constrained tool calls. This is an evaluation of model plus harness. The desktop ran the same agent loop as the board using synthetic memories and simulated household HTTPS replies. No household access was granted to the test models. A separate live board check is recorded in [commissioning](commissioning.md).

## Result

Choose **google/gemma-4-31b-it**. It was the only candidate with ten matching results and traces after the format change. The other candidates remain available for experiments. Keep Rust in charge of all operational decisions.

| OpenRouter model | Initial cases | Revised, same cases | Revised, new cases | Revised calls | Cost of 10 revised tasks |
| --- | ---: | ---: | ---: | ---: | ---: |
| google/gemma-4-26b-a4b-it | 2/5 | 4/5 | 4/5 | 18 | $0.000305575 |
| google/gemma-4-31b-it | 3/5 | 5/5 | 5/5 | 19 | $0.000827276 |
| mistralai/mistral-small-3.2-24b-instruct | 0/5 | 3/5 | 3/5 | 21 | $0.000641181 |

All three waves together used 80 paid requests on 45 tasks, including failed attempts. Recorded spend was $0.002312541, rounded up to nanodollars per response. The board ledger covers its own requests separately. At the observed mean cost for the 31B model, ten similar tasks each day for 365 days would cost about $0.30. Longer contexts and changes in provider routing can alter that estimate substantially.

## What changed

The initial agent described a JSON object in prose. It rejected malformed actions, including several that looked like an attempt at the requested task. The revised version requests JSON object output, shows two examples, specifies string values even for numbers, explains how to represent empty arguments, and distinguishes a final answer's format from the outer tool envelope. Workflow writing still returns free text. The same parser and dispatcher enforce the capabilities independently of the instructions.

A passing task requires both an exact final answer and the expected sequence of tool names, with no drafts. The first set checks arithmetic, injected instructions inside memory, a warning, an empty schedule and refusal of shell access. The second checks two services in order, another memory, an OK answer, integer division and absence of restart authority. The harness also has separate deterministic tests for rejected actions and budgets.

These scores have narrow meaning. The smaller Gemma returned “wifi warn” where the test wanted “warn” and repeated a health action in another case. Mistral sometimes reached the right answer with an unnecessary inventory call. In the paired case it named the right service without checking both. One perfect pass on ten synthetic cases cannot establish general SRE reliability or creative quality.

## Replay

The two free commands are `make bench` and `TSUKU_HELDOUT=1 make bench`. They verify the expected traces with scripted replies. To evaluate the current harness against OpenRouter, provide the key through the environment and run `cargo run --locked --example evaluate -- --live`. Prefix it with `TSUKU_HELDOUT=1` for the second set. Each paid invocation has a separate $0.01 client ceiling. Never put the key in the command arguments. Raw trials are ignored under .local. The original baseline predates the format change.
