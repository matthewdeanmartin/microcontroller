use super::*;
use std::collections::BTreeMap;

pub(super) fn valid(m: &Mailbox) -> Option<String> {
    let n = std::str::from_utf8(name(m)).ok()?.trim_end_matches('/');
    (n.len() <= 128
        && n.split('/')
            .all(|p| !p.is_empty() && p.bytes().all(|b| (32..127).contains(&b))))
    .then(|| n.to_owned())
}
// Modified UTF-7 uses case-sensitive base64 between '&' and '-'.
pub(super) fn folded(name: &[u8]) -> Vec<u8> {
    let mut shifted = false;
    name.iter()
        .map(|&b| {
            let key = if shifted { b } else { b.to_ascii_lowercase() };
            if b == b'&' {
                shifted = true;
            }
            if b == b'-' {
                shifted = false;
            }
            key
        })
        .collect()
}
fn descendant(child: &str, parent: &str) -> bool {
    child.as_bytes().get(parent.len()) == Some(&b'/')
        && folded(&child.as_bytes()[..parent.len()]) == folded(parent.as_bytes())
}
pub(super) fn rename(
    folders: &mut [Folder],
    from: &Mailbox,
    to: &Mailbox,
) -> Result<(), &'static str> {
    let n = valid(to).ok_or("NO invalid folder name")?;
    let old = std::str::from_utf8(name(from)).map_err(|_| "NO invalid folder name")?;
    if STANDARD.iter().any(|s| s.eq_ignore_ascii_case(old)) {
        return Err("NO reserved folder");
    }
    if descendant(&n, old) {
        return Err("NO destination is inside source");
    }
    let mut changed = false;
    let mut seen = std::collections::BTreeSet::new();
    for f in folders {
        if folded(f.name.as_bytes()) == folded(old.as_bytes()) || descendant(&f.name, old) {
            f.name = format!("{n}{}", &f.name[old.len()..]);
            changed = true;
        }
        if f.name.len() > 128 || !seen.insert(folded(f.name.as_bytes())) {
            return Err("NO destination conflicts with a folder");
        }
    }
    if changed {
        Ok(())
    } else {
        Err("NO unknown mailbox")
    }
}
pub(super) fn list(
    w: &mut impl Write,
    folders: &[Folder],
    pattern: &[u8],
    lsub: bool,
) -> io::Result<()> {
    let mut nodes = BTreeMap::new();
    for f in folders.iter().filter(|f| !lsub || f.subscribed) {
        for (i, _) in f.name.match_indices('/') {
            let parent = &f.name[..i];
            nodes
                .entry(folded(parent.as_bytes()))
                .or_insert((parent, false));
        }
        nodes.insert(folded(f.name.as_bytes()), (&f.name, true));
    }
    for (_, (n, selectable)) in nodes {
        if !list_matches(pattern, n.as_bytes()) {
            continue;
        }
        let mut attrs = Vec::new();
        if !selectable {
            attrs.push("\\Noselect");
        }
        match n {
            "Sent" => attrs.push("\\Sent"),
            "Drafts" => attrs.push("\\Drafts"),
            "Trash" => attrs.push("\\Trash"),
            _ => (),
        }
        write!(
            w,
            "* {} ({}) \"/\" {}\r\n",
            if lsub { "LSUB" } else { "LIST" },
            attrs.join(" "),
            commands::quoted(n)
        )?;
    }
    Ok(())
}
