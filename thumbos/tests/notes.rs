#![cfg(feature = "desktop")]
use thumbos::{desk::Board, transport::Result};

#[test]
#[ignore = "requires Chonkster and creates one example note on flash with a revision in Trash"]
fn live_note() -> Result<()> {
    let board = Board::connect()?;
    let name = "Shoji Notepad sample.txt";
    let path = format!("/flash/{name}");
    let start = "Welcome to Shoji Notepad.\r\n";
    let end = format!("{start}\r\nPress Ctrl+S to save. Change the path to save a new copy.\r\n");
    if board
        .list("/flash")?
        .iter()
        .any(|r| r.name.eq_ignore_ascii_case(name))
    {
        if board.read(&path)? != end {
            return Err("Existing sample differs. Left untouched.".into());
        }
        return Ok(());
    }
    let old = board.save(&path, start, None)?;
    board.save(&path, &end, Some(&old))?;
    let stale = board.save(&path, "obsolete", Some(&old)).unwrap_err();
    assert!(stale.to_string().contains("409"));
    assert!(board.read(&path)? == end);
    Ok(())
}
