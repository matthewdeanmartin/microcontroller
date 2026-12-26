# thumbOS roadmap

## After sprint 47

1. Resume sprint 38 when the SD card is available in the PC adapter. Keep restricted and shared imports separate.
2. Measure a small sample on Chonkster-Direct with the client joined locally. Confirm board wiring before attempting native USB.
3. Keep CLI transfers distinct from the saved desktop queue until there is a common job owner. Check simultaneous household clients with short read-only requests.

Keep WebDAV on hold. Schedule unattended background jobs last. The SRE and HouseMetrics adapters demonstrate why a native interface can reuse existing REST services. Reserve a custom wire representation for cases where measurements or board constraints justify it.

## Household bot roadmap

The detailed plan lives in the sibling Mastomini checkout at `mastomini_bots/ROADMAP.md`. B1–B5 shipped on December 20. B6 is proposed. [See the client instructions](../docs/household-apps.md#household-bot-controls). Keep bot logic and state on the S3 and poll rules on Mastomini. Fusuma and the web app share the same board services.

| Sprint | First useful result |
| --- | --- |
| B1 | TownSquare exports a follower-authorized summary of SRE traffic. Bot Manager explains the cause of each post or skip. |
| B2 | SRE groups flapping boards into incidents and sends one planned daily report. |
| B3 | Shoebox waits for a vote. An empty seven-day poll reopens without advancing the story or using OpenRouter. |
| B4 | Preview four, six and eight aquarium residents and compare visible bubble trails on the same dates. |
| B5 | Use the offline replay harness and budgeted live comparison to evaluate an exact Qwen 35B variant and configured OpenRouter choices. |
| B6 | Prototype Pocket Naturalist, an on-demand explanation of a fish's last three moves. Nine more ideas follow in the bot plan. |
