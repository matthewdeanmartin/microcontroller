//! `miniframework::draw::text` with this app's glyph atlases, made by
//! build.rs from Atkinson Hyperlegible (SIL OFL 1.1).
pub use miniframework::draw::text::*;

include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlases_have_what_the_cards_need() {
        for face in [&SMALL, &BODY, &BOLD, &MID, &TITLE] {
            for ch in "Aaé0·–“”…".chars() {
                assert!(face.find(ch).is_some(), "{ch:?}");
            }
            assert!(
                face.glyphs.windows(2).all(|w| w[0].ch < w[1].ch),
                "sorted for binary search"
            );
        }
        assert!(HUGE.find('7').is_some() && HUGE.find(':').is_some());
        let total: usize = [&SMALL, &BODY, &BOLD, &MID, &TITLE, &HUGE]
            .iter()
            .map(|f| f.bits.len())
            .sum();
        assert!(total < 60_000, "atlases are {total} bytes of flash");
    }

    #[test]
    fn squeeze_shrinks_before_it_cuts() {
        let short = squeeze("Catan", 200, 30, &[&TITLE, &MID, &BOLD]);
        assert!(std::ptr::eq(short.face, &TITLE) && short.lines == ["Catan"]);
        // Two lines at a smaller size rather than losing words.
        let long = "Saturday afternoon game night with the cousins";
        let f = squeeze(long, 200, 44, &[&TITLE, &MID, &BOLD, &SMALL]);
        assert_eq!(f.lines.join(" "), long, "every word kept");
        assert!(f.lines.len() <= 2);
        // Only when nothing fits is it cut, at the smallest size.
        let novel = "word ".repeat(80);
        let f = squeeze(&novel, 200, 30, &[&TITLE, &SMALL]);
        assert!(std::ptr::eq(f.face, &SMALL) && f.lines.last().unwrap().ends_with('…'));
    }

    #[test]
    fn lists_say_how_many_more() {
        let names = ["Dad", "Mom", "Sam", "Alex", "Jordan"];
        assert_eq!(list_fit(&BODY, &names, 1000), "Dad, Mom, Sam, Alex, Jordan");
        let some = list_fit(&BODY, &names, 110);
        assert!(some.starts_with("Dad, ") && some.contains(" +"), "{some}");
        assert!(BODY.width(&some) <= 110);
    }

    #[test]
    fn fit_and_wrap() {
        let long = "A very long plan title that will not fit on the screen at all";
        let cut = TITLE.fit(long, 200);
        assert!(cut.ends_with('…') && TITLE.width(&cut) <= 200, "{cut}");
        let lines = BODY.wrap(long, 150, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| BODY.width(l) <= 150));
        assert!(lines[1].ends_with('…'));
    }
}
