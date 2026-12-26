# Checks and experiments

## Checks and experiments

| Git Bash command | Effect |
| --- | --- |
| `make probe` | Read-only HTTPS, certificate, browser, owner and Shoji checks |
| `make run` | Start the simulator on http://127.0.0.1:3187/ |
| `make pair-local` | Get a simulator code in another shell |
| `make check` | Format, lint, offline Rust tests and temporary simulator tests on Windows |
| `make ui-test` | Chromium pairing, workspace separation, DAG and mobile layout test |
| `make bench` | Synthetic, scripted five-case harness test. No network or model ranking |
| `cargo run --locked --example evaluate -- --live` | Paid PC-only trial on fictional inputs, capped locally at $0.01 per invocation with a separate environment key |
| `make trust HOST=garden` | Permit fixed health and description reads from garden.local in Operations |
| `make forget HOST=garden` | Withdraw that peer grant |

Run tests with port 3187 free. The UI test uses an installed Playwright Chromium build. Keep provider credentials out of shell history, screenshots, issue text and the journal. Use TSUKU_HELDOUT=1 for the second set. The paid trial uses an isolated state directory, a synthetic peer and five test cases per candidate. Compare the number of perfect traces, spend and latency. A passing toy benchmark cannot establish operational reliability.
