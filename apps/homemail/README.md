# Home Mail

A private mail server for one household, on an ESP32-S3 board. People in the house mail each other from Thunderbird or
from a small webmail page, and nothing leaves the house.

**It doesn't exchange mail with the internet.** Addresses only work between its own accounts.

## Install

On a PC, with Rust, Node.js 24, `make`, Bash and a
[certificate authority](../../miniframework/docs/INSTALL.md#make-a-certificate-authority):

```sh
cd apps/homemail
bash ../../miniframework/tools/certs.sh . homemail
cargo run -- add-user alice --generate      # prints a password once
cargo run -- add-user bob --generate
cargo run                                   # https://localhost:8443
```

For a board, follow [Install an app](../../miniframework/docs/INSTALL.md) and then [DEPLOY.md](DEPLOY.md). It needs an
[S3 N16R8](../../boards/BOARD_SKILL_ESP32_S3_N16R8.md). Its Wi-Fi settings have their own names, `HOMEMAIL_SSID` and
`HOMEMAIL_WIFI_PASSWORD`.

## Use

On a new board, open https://homemail.local/setup and create the owner. Then sign in to the webmail with a short name
and password, or set up a mail client:

| | Server | Port | Security |
|---|---|---|---|
| IMAP | `homemail.local` | 993 | SSL/TLS, normal password |
| POP3 | `homemail.local` | 995 | SSL/TLS, normal password |
| SMTP | `homemail.local` | 465 | SSL/TLS, normal password |

IMAP has folders, flags, search, tags that follow a message, and instant delivery of new mail.
[Accounts, webmail and mail clients](docs/clients.md) · [How it works](docs/internals.md)

## Prior art

- **[Stalwart](https://stalw.art/)** and **[maddy](https://maddy.email/)** are complete mail servers that also handle
  internet mail. **[Dovecot](https://www.dovecot.org/)** is the standard IMAP server. Use one of these on a real computer
  if mail matters to you.
- **[Mailpit](https://github.com/axllent/mailpit)** is for developers: it catches test mail and never delivers it.

## Limits

- **There is no backup.** Mail exists only on the board, unless a mail client keeps a copy.
- Messages are limited to 64 KB, and webmail attachments to 24 KB each.
- Three IMAP clients, one POP3 and one SMTP client at a time.
- Deleting a message doesn't free its space yet.
- A password you choose yourself takes about 43 seconds to check the first time on the board. `--generate` avoids that.
- Webmail shows plain text only, and never loads remote images.
