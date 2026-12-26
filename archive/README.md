# Archive

Retired NanaCoin code and docs. Nothing here is built, tested or deployed. NanaCoin now lives in
[its own repo](https://github.com/matthewdeanmartin/nanacoin), on Rust and miniframework.

| Folder | What it was | Use instead |
|---|---|---|
| [`nanacoin`](nanacoin/) | The original server in Go, built with TinyGo for the ESP32-S3, and its Angular client | `nanacoin_rs` and `nanacoin_ui` in the nanacoin repo |
| [`nanacoin_rs`](nanacoin_rs/) | The first Rust port | `nanacoin_rs` there |
| [`nanacoin_web`](nanacoin_web/) | A separate board that served only the website | `nanacoin_web` there |
| [`nanacoin_load`](nanacoin_load/) | Load tests, with [findings](nanacoin_load/FINDINGS.md) | `nanacoin_load` there |
| [`docs/tinygo`](docs/tinygo/index.md), [`docs/rust`](docs/rust/index.md) | Guides to the two versions | `docs/` there |

**Why TinyGo was dropped:** on the ESP32-S3 its garbage collector let the heap fill almost completely
before collecting, so the server had to force a collection between connections. Running out of memory
aborts the program, and Go's `recover` cannot catch that. The measurements are in the
[hardware history](nanacoin/HARDWARE_HISTORY.md).

The READMEs inside describe the code as it was. Paths in them may be out of date.
