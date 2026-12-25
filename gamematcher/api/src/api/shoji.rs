//! The Shoji reader screens.
use super::*;

impl App {
    pub(super) fn shoji(&self, req: &Request<'_>) -> Result<shoji_ui::Screen, ApiError> {
        let mut screen = shoji_ui::Screen::new(
            "Game Matcher",
            &[("Game nights", "?page=home"), ("Account", "?page=account")],
        );
        let Ok(caller) = self.caller(req) else {
            if self.status(req).setup_needed {
                screen.text(
                    "Setup",
                    "Create the first account in the Game Matcher website.",
                );
            } else {
                screen.text("Game nights", "Sign in to see the upcoming plans.");
                screen.field("Email", "email", false);
                screen.field("PIN", "pin", true);
                screen.submit("Sign in", "/api/v1/auth/pin");
            }
            return Ok(screen);
        };
        let inner = self.lock();
        screen.account = Self::me(&inner.state, caller.id)?.display_name;
        if req.param("page").as_deref() == Some("account") {
            screen.text("Signed in", screen.account.clone());
            screen.submit("Sign out", "/api/v1/auth/logout");
            return Ok(screen);
        }
        let id = req.param_num::<u32>("id")?;
        let offset = req.param_num::<usize>("offset")?.unwrap_or(0);
        let list = views::plans(&inner.state, caller.id, "open,on");
        if let Some(id) = id {
            if let Some(plan) = list.plans.iter().find(|p| p.id == id) {
                screen.text("Plan", &plan.title);
                screen.text("Host", &plan.host_name);
                screen.text("Games", plan.games.join(", "));
                screen.date(
                    if plan.status == "on" {
                        "Starts"
                    } else {
                        "First option"
                    },
                    plan.start,
                );
                screen.text("Going", plan.in_count);
                screen.text("Maybe", plan.maybe_count);
                screen.text(
                    "Your response",
                    if plan.answered {
                        "Recorded"
                    } else {
                        "Open Game Matcher in the browser to reply"
                    },
                );
            } else {
                screen.text("Plan", "No longer open");
            }
        } else {
            if list.plans.is_empty() {
                screen.text("Plans", "No upcoming game nights");
            }
            if offset > 0 {
                screen.go("Previous", &format!("?offset={}", offset.saturating_sub(8)));
            }
            for plan in list.plans.iter().skip(offset).take(8) {
                screen.row(
                    &plan.title,
                    &plan.host_name,
                    plan.start,
                    &format!("?id={}", plan.id),
                );
            }
            if offset.saturating_add(8) < list.plans.len() {
                screen.go("Next", &format!("?offset={}", offset + 8));
            }
        }
        Ok(screen)
    }
}
