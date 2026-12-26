# Game Matcher

Helps a household decide what to play and when. Someone posts a plan, everyone ticks the games they'd play and the times
they can make, and the house sorts out the rest in person.

It runs on a Waveshare ESP32-C6 board with a small screen, at `gamematcher.local`. It never picks for you: it shows who
can come and leaves the deciding to people.

![The board's screen, showing who is coming to a game night](spec/display/4-rsvp.png)

## Install

On a PC, with Rust, Node.js 24, `make` and Bash:

```sh
cd apps/gamematcher
(cd ui && npm ci)
make run-bundle        # http://127.0.0.1:8088
```

For a board, follow [Install an app](../../miniframework/docs/INSTALL.md) and then [DEPLOY.md](DEPLOY.md). It needs the
[Waveshare C6 LCD 1.47](../../boards/BOARD_SKILL_ESP32_C6_LCD_1_47.md) with 8 MB of flash.

**Make the first account yourself, right after installing.** It becomes the admin.

## Use

1. Everyone signs in with an email address and a 4–8 digit PIN.
2. Add the games you own and star your favourites.
3. Post a plan with a few times. People answer for each time and tick the games they'd play.
4. Pick one of the best times, and lock it in.

It also does repeating plans, comments, a record of who won, and calendar feeds. A Mastodon bot can announce plans and
take replies, so people can answer from outside the house. [Everything it does](docs/features.md)

Invitations and "forgot PIN" codes by email need a [Brevo](https://www.brevo.com/) API key when you build the firmware.

## Prior art

- **[Rallly](https://rallly.co/) and [Doodle](https://doodle.com/)** find a time for a group and work over the internet.
  Use them if your players don't share a home. They don't know about games.
- **[BoardGameGeek](https://boardgamegeek.com/)** is the place to catalogue a collection and log plays.

## Limits

- Up to 32 accounts, 256 games and 16 active plans.
- **It works over plain HTTP**, so guests can join without installing a certificate. Anyone on your Wi-Fi could
  capture a PIN, so don't reuse one that matters.
- Anyone on your Wi-Fi can make an account until the admin closes sign-up.
- Accounts and plans are only on the board. There is no automatic backup.
