//! Short-lived, local-only network. No credentials on disk or in REST state.
use super::*;

pub const SSID: &str = "Neonleaf-CE28";
pub const SECONDS: u64 = 15 * 60;

#[derive(Default)]
pub struct Hotspot {
    pub(super) key: Option<String>,
    pub(super) online: bool,
    pub(super) changed: Option<Instant>,
    pub(super) last_minute: u64,
}
impl Reader {
    pub(crate) fn request_direct(&mut self, enable: bool) {
        if enable == self.hotspot.key.is_some() {
            return;
        }
        if enable {
            self.hotspot.key = Some(random()[..16].to_owned());
            self.pair();
        } else {
            self.hotspot.key = None;
            self.pairing = None;
        }
        self.hotspot.changed = Some(Instant::now());
        self.revision += 1;
    }
    fn expire_direct(&mut self) {
        if let Some(t) = self.hotspot.changed {
            let left = SECONDS.saturating_sub(t.elapsed().as_secs());
            if left == 0 {
                self.request_direct(false)
            }
            let mins = left.div_ceil(60);
            if self.hotspot.last_minute != mins {
                self.hotspot.last_minute = mins;
                self.revision += 1;
            }
        }
    }
    /// Some(None) returns the radio to the home network.
    pub fn direct_action(&mut self) -> Option<Option<String>> {
        self.expire_direct();
        (self.hotspot.online != self.hotspot.key.is_some()).then(|| self.hotspot.key.clone())
    }
    pub fn direct_result(&mut self, requested: bool, ok: bool) {
        self.hotspot.online = requested && ok;
        if !ok {
            self.hotspot = Hotspot::default();
            self.error = Some("Wi-Fi change failed".into());
            self.pairing = None;
        } else if !requested {
            self.hotspot.changed = None
        }
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotspot_is_explicit_transient_and_private() {
        let mut r = Reader::open(std::env::temp_dir().join(random())).unwrap();
        assert!(r.direct_action().is_none());
        r.tap(121, 291);
        assert!(r.pairing.is_some());
        r.tap(115, 222);
        let pass = r.direct_action().unwrap().unwrap();
        assert_eq!(pass.len(), 16);
        r.direct_result(true, true);
        assert!(!r.state().to_string().contains(&pass));
        assert!(!r
            .usb(br#"NL1 {"op":"probe","seq":4}"#)
            .unwrap()
            .to_string()
            .contains(&pass));
        assert_eq!(r.frame().len(), 153600);
        r.hotspot.changed = Some(Instant::now() - Duration::from_secs(SECONDS));
        assert_eq!(r.direct_action(), Some(None));
        r.direct_result(false, true);
        assert!(r.pairing.is_none());
        r.request_direct(true);
        assert_ne!(r.direct_action().unwrap().unwrap(), pass);
        r.direct_result(true, true);
        r.tap(125, 223);
        assert_eq!(r.direct_action(), Some(None));
        fs::remove_dir_all(r.dir).unwrap();
    }
}
