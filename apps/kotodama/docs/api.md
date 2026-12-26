# Speak from another app

## For other apps

Read `/.well-known/miniframework` and follow the `speak`, `shoji`, and `health` links. Do not trust a discovered hostname with a key until you have matched it to the intended service and verified TLS. The HTTPS API uses `Authorization: Bearer <app-specific key>` and `Content-Type: application/json`. Provision each application with its own token from the ignored host directory. Tokens exist for Tsuku, HouseMetrics, SRE, Neonleaf and Home Mail. They can submit speech only. Rotate a token by replacing its file with a new 32-byte random hex value, restarting the service and updating only the affected client. Keep the owner token local.

```http
POST /api/v1/speak
Content-Type: application/json
Authorization: Bearer <speech key>

{"text":"The laundry is done.","room":"Study"}
```

Room is optional. The service derives the sender from its token. Only SRE and paired operators can raise queue priority. No application key can preview, override quiet hours, change settings or inspect history. The server accepts one line of up to 240 characters and returns a receipt. A queued receipt confirms acceptance, not that sound was audible. Identical recent requests are deduplicated for eight seconds. The queue holds eight waiting items and expires stale items after 90 seconds. SAPI receives literal text. The wake phrase is filtered to reduce feedback, not to provide authentication or acoustic echo cancellation.
