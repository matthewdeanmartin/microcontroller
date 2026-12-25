//! Calendar feeds.
use super::*;

impl App {
    /// `/cal/<token>.ics` (a person's feed) and `/cal/house/<token>.ics`.
    /// The token is the credential: calendar apps can't sign in.
    pub(super) fn feed_route(&self, rest: &str, reply: &mut Reply<'_>) -> Result<(), ApiError> {
        let (house, token) = match rest.strip_prefix("house/") {
            Some(t) => (true, t),
            None => (false, rest),
        };
        let token = token
            .strip_suffix(".ics")
            .ok_or_else(|| ApiError::not_found("No such calendar"))?;
        let hash = hash_hex(token);
        let now = wall().unwrap_or(0);
        let inner = self.lock();
        let st = &inner.state;
        let body = if house {
            if st.house_feed_hash.is_empty() || !same_hex(&st.house_feed_hash, &hash) {
                return Err(ApiError::not_found("No such calendar"));
            }
            ics::feed(st, None, now)
        } else {
            let account = st
                .accounts
                .iter()
                .find(|a| !a.disabled && !a.feed_hash.is_empty() && same_hex(&a.feed_hash, &hash))
                .ok_or_else(|| ApiError::not_found("No such calendar"))?;
            ics::feed(st, Some(account.id), now)
        };
        reply.bytes(200, "text/calendar; charset=utf-8", body.as_bytes());
        reply.header("Cache-Control", "no-cache");
        Ok(())
    }
}
