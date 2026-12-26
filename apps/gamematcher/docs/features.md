# What Game Matcher does

## Planning, reports, and delivery status

- **Best times:** ranks definite attendance, then flexibility; shows who cannot
  attend and leaves missing answers unknown. Host conflicts sort last.
- **Recurring plans:** weekly, fortnightly, or monthly; 2–12 occurrences created
  atomically, within the 16-active-plan limit. Dates follow household wall time,
  preserve duration, and clamp monthly dates without drifting. DST gaps are
  rejected. Each occurrence has its own RSVPs and can be edited/cancelled.
- **Reports:** after the confirmed start, the host/admin can record a summary,
  games played, and winners (ties/teams or no winner). Saving marks that occurrence
  played. Reports remain editable in history.
- **Status:** admins open /status for both bots' and email delivery queues,
  errors, attempt counts, next retry times, and manual retries. Sent means
  provider acceptance, not that the recipient read it.
- **Two bots:** Admin has separate household and public configurations. Existing
  household settings stay intact. Each plan has separate announcement checkboxes;
  public summaries include only plans explicitly shared to the public bot.
  Reminders and comment DMs route through the appropriate bot.
- **Reply to RSVP:** tokens need write:statuses, read:accounts, read:notifications.
  Enable incoming RSVPs in the bot settings, and link each person's account in
  Profile. Reply **in**, **maybe**, or **out** to a plan post, or mention the bot
  with **in 42** for plan #42. Accepted RSVPs get a private confirmation.
  Polling runs every minute with a durable inbox and replay protection.
  Only linked identities native to that bot's instance are accepted: mastomini
  users via mastomini, mastodon.social users via mastodon.social. The first poll
  skips historical mentions. Website/calendar links still require home access.

Use tools/features_walk.py against a fresh, isolated desktop server to exercise
the recurring/ranking/report/status/two-bot UI flow.
