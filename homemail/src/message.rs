use mailparse::{addrparse_header, MailAddr, MailHeaderMap, ParsedMail};
pub const MAX_MESSAGE: usize = 64 * 1024;
pub const MAX_ATTACHMENT: usize = 24 * 1024;
pub fn validate(data: &[u8], sender: &str) -> Result<(), &'static str> {
    validate_from(data, |from| from.eq_ignore_ascii_case(sender))
}
pub(crate) fn validate_from(
    data: &[u8],
    matches_sender: impl FnOnce(&str) -> bool,
) -> Result<(), &'static str> {
    if data.len() > MAX_MESSAGE {
        return Err("message too large");
    }
    // Bound recursion before invoking the recursive MIME parser.
    if data
        .split(|b| *b == b'\n')
        .filter(|l| l.starts_with(b"--"))
        .count()
        > 64
    {
        return Err("too many MIME boundaries");
    }
    let m = mailparse::parse_mail(data).map_err(|_| "invalid MIME")?;
    let from = m.headers.get_all_headers("From");
    if from.len() != 1 {
        return Err("one From required");
    }
    let addresses = addrparse_header(from[0]).map_err(|_| "invalid From")?;
    if !matches!(&addresses[..],[MailAddr::Single(a)] if matches_sender(&a.addr)) {
        return Err("From differs from account");
    }
    check(&m, 0, &mut 0)
}
fn check(m: &ParsedMail<'_>, depth: usize, count: &mut usize) -> Result<(), &'static str> {
    *count += 1;
    if depth > 8
        || *count > 32
        || m.headers.len() > 100
        || m.get_headers().get_raw_bytes().len() > 8192
    {
        return Err("MIME structure too large");
    }
    let encoding = m
        .headers
        .get_first_value("Content-Transfer-Encoding")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        encoding.trim(),
        "" | "base64" | "quoted-printable" | "7bit" | "8bit" | "binary"
    ) {
        return Err("unsupported transfer encoding");
    }
    if m.ctype.mimetype.starts_with("multipart/") && m.subparts.is_empty() {
        return Err("invalid multipart");
    }
    let attachment = m.headers.get_first_header("Content-Disposition").is_some()
        || m.ctype.params.contains_key("name")
        || !(m.ctype.mimetype.starts_with("text/") || m.ctype.mimetype.starts_with("multipart/"));
    if attachment
        && m.get_body_raw()
            .map_err(|_| "invalid attachment encoding")?
            .len()
            > MAX_ATTACHMENT
    {
        return Err("attachment too large");
    }
    for p in &m.subparts {
        check(p, depth + 1, count)?
    }
    Ok(())
}
