# Troubleshooting

## Troubleshooting

**Firefox: "CORS request did not succeed" from a web client hosted elsewhere**
(for example Mawkingbird). Firefox's Local Network Access checks each request
a public site makes to your home network; while a check is pending it can drop
a shared HTTP/2 connection and every request on it. Exempt only the board:
`about:config` → `network.lna.skip-domains` = `<board>.local` (comma-separate
several), then restart Firefox. Pages served by the board itself are not
affected.

If `/.well-known/incidents` on the board shows only `h2_peer_goaway`
(no `h2_goaway`), the browser closed the connections, not the board.
