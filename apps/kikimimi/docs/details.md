# Kikimimi in detail

## Experimental alarm sounds

**Keep working smoke alarms. This experiment can miss alarms and can mistake other sounds for one. Never rely on it for a warning or wait for a notification.** If a smoke alarm sounds, get outside and call emergency services from outside. See [NFPA guidance](https://www.nfpa.org/education-and-research/home-fire-safety/smoke-alarms).

While listening, the detector runs independently of the wake word. It looks for two repeating groups of three half-second beeps with a longer gap between groups, following the [CPSC timing description](https://www.cpsc.gov/s3fs-public/pdfs/blk_media_audibility.pdf#page=14). It tests narrow tonal peaks in the 450–600 Hz and 2600–3700 Hz ranges, with timing tolerances and a short dropout allowance. A typical pattern takes roughly eight seconds to identify. This does not detect smoke, carbon monoxide, low-battery chirps or arbitrary sirens. A TV or another speaker can reproduce the same pattern.

## Private delivery

The default is Windows plus a connected Neonleaf. An on-screen notice lasts 30 seconds or until tapped. The reader retains its page and does not add a book. Delivery is best effort. The panel shows failures in the event list.

For optional Gmail delivery to yourself, run `make -C apps/kikimimi setup-gmail` once and enter a [Google app password](https://support.google.com/accounts/answer/185833?hl=en) locally. The address can be prefilled in ignored `.local/gmail-address`. Setup authenticates without sending mail and stores the credential in Windows Credential Manager under `Kikimimi/GmailSelf`. Launch with `make -C apps/kikimimi gmail` to explicitly enable sending. **Send a notification**, a completed timer and a detected pattern can send mail. A test notice never does. Mail is rate limited per type, five minutes for alarm sounds and one minute for the other two. Use normal `ears` mode to disable email. To revoke access, remove the app password at Google and its entry in Windows Credential Manager.

## Development

Run `make -C apps/kikimimi check` for Windows route tests and the C recognizer tests. With the panel closed and the mic muted, run `make -C apps/kikimimi hardware-check` to feed synthetic samples to the P4 detector. This test is silent and does not exercise the room, microphone or email. See [Tsuku operations](../../tsukumogami/docs/operations.md) for the firmware and partition migration. Ears compiles as part of Tsuku's ESP-IDF component, with no separate factory app.

## Spoken replies

If [Kotodama](../../kotodama/README.md) is installed on this PC, the panel's **Speak replies via Kotodama** checkbox starts enabled. Time, timers, notifications, the health result and test notices use local, fixed sentences. The wake word itself and microphone audio never go to the synthesizer. The panel respects mute and quiet hours. The experimental alarm detector keeps its separate visual and optional mail paths.
