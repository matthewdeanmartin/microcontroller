# Home Mail deployment log

## December 25, 2026 · Latest framework

App-only update over COM24, app and framework `c66c09ec57`, 2,477,888 bytes. The storage code is unchanged since December 20.
SMTP, IMAP and POP3 greeted over TLS, and `/setup` answered 409, so the owner's account is still on the volume. The strict probe passed.

## December 20, 2026

Thunderbird 160 account verification has been tested on the S3 with SSL/TLS, Normal Password and a username ending in `@homemail.local`. One cold run took 50.6 seconds from client startup through IMAP verification. A repeat took 5.7 seconds.

The 2026-12-20 update verified 2,462,992 bytes. The original owner was still configured, all three TLS mail listeners greeted the client, the web UI loaded and the LED task reported healthy. Physical brightness and wiring require visual confirmation.

The second December 20 app-only update used 2,476,432 bytes of the 4 MiB slot. The S3 retained owner setup and served the website, catalogue, guest view and health check. IMAP, POP3 and SMTP returned their TLS greetings.
