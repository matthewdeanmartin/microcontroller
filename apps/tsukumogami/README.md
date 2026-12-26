# Tsukumogami

Tsuku is an AI agent that lives on an [ESP32-P4 board](../../boards/BOARD_SKILL_ESP32_P4_WIFI6.md). It keeps a journal,
sets reminders, checks the other boards in the house and runs small workflows, whether or not a PC is on.

The board runs the agent: it chooses tools, keeps the records and counts the money. The language model runs elsewhere,
through [OpenRouter](https://openrouter.ai/), and only when you allow it. Everything else works without one.

## Install

On a PC, with Rust, `make`, Bash and Python 3:

```sh
cd apps/tsukumogami
make run            # http://127.0.0.1:3187
make pair-local     # in a second shell: prints the code to sign in
```

For a board, follow [Install an app](../../miniframework/docs/INSTALL.md), then run `make firmware`. **`make install` is
tied to the author's unit**: it checks that board's MAC, USB adapter and factory backup. Change those in `boards.py` and
`scripts/deploy.py` for your own.

## Use

Open https://tsuku.local and enter a code from `make pair`. There are two workspaces, **Personal** and **Operations**,
with separate histories.

- **Start with the Gallary**, a menu of ready-made tasks. The free ones run on the board: *Catch me up*, *Find a detail*,
  *Check the household*.
- **Build a workflow** from up to twelve steps, and run it now or on a schedule.
- **Allow the model** with `make arm`, using your own `OPENROUTER_API_KEY`. Each run that spends money asks first.
  `make lock` removes the key.
- **Talk to it** with [Kikimimi](../kikimimi/), and let it answer through [Kotodama](../kotodama/).

[Using Tsuku](docs/using.md) · [Operations and trust](docs/operations.md) · [Development](docs/development.md) ·
[Its personality](SOUL.md)

## Prior art

- **[MimiClaw](https://github.com/memovai/mimiclaw)** is a personal agent for a cheaper ESP32-S3, reached through chat.
  Tsuku has its own site, spends only with permission and has no chat app connection.
- **[Home Assistant's Assist](https://www.home-assistant.io/voice_control/)** is the better choice for controlling a
  home. Tsuku only reads from the devices it knows.

## Limits

- **The model can be wrong.** It can draft, but it can't send messages, change its own permissions or schedule itself.
- **What you include in a cloud task goes to the model's provider.** Leave private notes out.
- The API key is stored unencrypted on the board. Anyone holding the board could read it.
- One owner, and a small journal in the board's flash. No automatic backup.
- It is a hobby agent. Don't rely on its reminders or checks for anything important.
