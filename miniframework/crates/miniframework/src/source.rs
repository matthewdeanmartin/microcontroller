//! Which source a firmware image was built from.
//!
//! `build.rs` records two commits: the app's and this framework's. A `+` means
//! uncommitted changes were built in. The board reports both in `/api/v1/sys`,
//! and `tools/boardsafe` reads them from the image, so it can refuse to install
//! firmware that no commit could reproduce.

/// `MFW-SOURCE:<app commit>:<framework commit>;`, as it appears in the image.
#[used]
static MARK: &str = env!("MFW_SOURCE");

fn part(index: usize) -> &'static str {
    MARK.trim_end_matches(';')
        .split(':')
        .nth(index)
        .unwrap_or("")
}

/// The app's commit, `+` if modified; `desktop` for a desktop build.
pub fn app() -> &'static str {
    part(1)
}

/// The framework's commit, `+` if modified; `desktop` for a desktop build.
pub fn framework() -> &'static str {
    part(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_desktop_build_says_so() {
        assert_eq!((super::app(), super::framework()), ("desktop", "desktop"));
        assert!(super::MARK.starts_with("MFW-SOURCE:") && super::MARK.ends_with(';'));
    }
}
