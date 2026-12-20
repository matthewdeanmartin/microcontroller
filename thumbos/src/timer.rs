//! Board boot-relative time. No task polling, flash writes or wall-clock dependency.
use serde_json::{Value, json};

#[derive(Default)]
pub struct Timer {
    started: Option<u64>,
    elapsed: u64,
    deadline: Option<u64>,
}
impl Timer {
    pub fn apply(&mut self, now: u64, command: &str, seconds: u64) -> Result<Value, &'static str> {
        let elapsed = self.elapsed + self.started.map_or(0, |s| now.saturating_sub(s));
        match command {
            "status" => {}
            "start" => {
                self.started.get_or_insert(now);
            }
            "pause" => {
                self.started = None;
                self.elapsed = elapsed;
            }
            "reset" => {
                self.started = None;
                self.elapsed = 0;
            }
            "arm" if (1..=604800).contains(&seconds) => self.deadline = Some(now + seconds * 1000),
            "clear" => self.deadline = None,
            _ => return Err("Choose start, pause, reset, clear or arm for 1 second to 7 days."),
        }
        Ok(
            json!({"running":self.started.is_some(),"elapsed_ms":self.elapsed+self.started.map_or(0,|s|now.saturating_sub(s)),
 "remaining_ms":self.deadline.map(|d|d.saturating_sub(now))}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disconnected_timer() {
        let mut t = Timer::default();
        t.apply(30, "start", 0).unwrap();
        t.apply(40, "arm", 5).unwrap();
        let p = t.apply(1040, "pause", 0).unwrap();
        assert_eq!(p["remaining_ms"], 4000);
        let a = t.apply(6040, "status", 0).unwrap();
        assert_eq!(a["remaining_ms"], 0);
        assert_eq!(a["elapsed_ms"], 1010);
        t.apply(6100, "start", 0).unwrap();
        assert_eq!(t.apply(6200, "pause", 0).unwrap()["elapsed_ms"], 1110);
        assert!(t.apply(1, "arm", u64::MAX).is_err());
        assert!(t.apply(6300, "clear", 0).unwrap()["remaining_ms"].is_null());
    }
}
