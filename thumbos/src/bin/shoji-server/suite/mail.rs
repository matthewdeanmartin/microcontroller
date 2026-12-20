use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use mailparse::{MailHeaderMap, ParsedMail};
use reqwest::Method;
#[derive(Default, Clone, PartialEq)]
struct Draft {
    to: String,
    subject: String,
    parent: String,
    body: String,
    files: Vec<(String, Vec<u8>)>,
    previous: u64,
}
#[derive(Default)]
pub(super) struct Mail {
    acct: Value,
    folder: String,
    rows: Vec<Value>,
    validity: u64,
    selected: Value,
    view: Draft,
    compose: Option<Draft>,
    search: String,
    retry: Option<(Draft, bool, String, Vec<u8>)>,
    confirm: bool,
}
fn addresses(to: &str) -> Result<String> {
    let mut out = vec![];
    for v in to
        .split([',', ';'])
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        if v.split('@').count() > 2
            || v.split('@').any(|p| {
                p.is_empty()
                    || !p
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            })
        {
            return Err("Use household names separated by commas.".into());
        }
        out.push(if v.contains('@') {
            v.to_string()
        } else {
            format!("{v}@home.local")
        });
    }
    Ok(out.join(","))
}
fn wrap(b: &[u8]) -> String {
    let s = STANDARD.encode(b);
    s.as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join("\r\n")
}
fn encode_subject(s: &str) -> String {
    let mut words = vec![];
    let mut word = String::new();
    for c in s.chars() {
        if word.len() + c.len_utf8() > 42 {
            words.push(std::mem::take(&mut word));
        }
        word.push(c);
    }
    words.push(word);
    words
        .into_iter()
        .map(|w| format!("=?UTF-8?B?{}?=", STANDARD.encode(w)))
        .collect::<Vec<_>>()
        .join("\r\n ")
}
fn compose(d: &Draft, owner: &str, save: bool) -> Result<(String, Vec<u8>)> {
    let to = addresses(&d.to)?;
    if !save && to.is_empty() {
        return Err("Choose at least one recipient.".into());
    }
    if [owner, &d.subject, &d.parent]
        .iter()
        .any(|s| s.contains(['\n', '\r', '\0']))
    {
        return Err("Invalid mail header".into());
    }
    let token = client::random()?[..18]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let now = time::OffsetDateTime::now_utc();
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][now.month() as usize - 1];
    let date = format!(
        "{:02} {} {} {:02}:{:02}:{:02} +0000",
        now.day(),
        month,
        now.year(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let mut msg = format!(
        "From: {owner}\r\nTo: {to}\r\nSubject: {}\r\nDate: {date}\r\nMessage-ID: <{token}@home.local>\r\nMIME-Version: 1.0\r\n",
        encode_subject(&d.subject)
    );
    if !d.parent.is_empty() {
        msg += &format!("In-Reply-To: {}\r\nReferences: {}\r\n", d.parent, d.parent);
    }
    let boundary = format!("home-{token}");
    if !d.files.is_empty() {
        msg += &format!(
            "Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n--{boundary}\r\n"
        );
    }
    msg += &format!(
        "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        wrap(d.body.as_bytes())
    );
    for (name, data) in &d.files {
        if data.len() > 24576 {
            return Err("Attachment exceeds 24 KiB.".into());
        }
        msg += &format!(
            "--{boundary}\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
            enc(name),
            wrap(data)
        );
    }
    if !d.files.is_empty() {
        msg += &format!("--{boundary}--\r\n");
    }
    if msg.len() > 65536 {
        return Err("Encoded message exceeds 64 KiB.".into());
    }
    Ok((
        format!(
            "/mail-api/{}?token={token}&to={}&previous={}",
            if save { "draft" } else { "send" },
            enc(&to),
            d.previous
        ),
        msg.into_bytes(),
    ))
}
fn parts(m: &ParsedMail<'_>, d: &mut Draft) -> Result<()> {
    let disp = m.get_content_disposition();
    if disp.disposition == mailparse::DispositionType::Attachment
        || disp.params.contains_key("filename")
    {
        let name = disp
            .params
            .get("filename")
            .cloned()
            .unwrap_or_else(|| "attachment.bin".into());
        d.files.push((name, m.get_body_raw()?));
    } else if m.ctype.mimetype == "text/plain" {
        d.body = m.get_body()?;
    } else if m.ctype.mimetype == "text/html" && d.body.is_empty() {
        d.body = town::plain(&m.get_body()?);
    } else {
        for p in &m.subparts {
            parts(p, d)?;
        }
    }
    Ok(())
}
fn parse(bytes: &[u8]) -> Result<Draft> {
    if bytes
        .split(|c| *c == 10)
        .filter(|line| line.starts_with(b"--"))
        .count()
        > 64
    {
        return Err("Too many MIME boundaries.".into());
    }
    let m = mailparse::parse_mail(bytes)?;
    let header = |k: &str| m.headers.get_first_value(k).unwrap_or_default();
    let mut d = Draft {
        subject: header("Subject"),
        to: header("To"),
        parent: header("In-Reply-To"),
        ..Default::default()
    };
    parts(&m, &mut d)?;
    Ok(d)
}
fn number(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}
pub(super) fn sync(a: &mut Api, folder: &str) -> Result<Value> {
    let (mut after, mut validity, mut until) = (0, 0, 0);
    let mut rows = vec![];
    loop {
        let extra = if after > 0 {
            format!("&until={until}")
        } else {
            String::new()
        };
        let page = a.get(&format!(
            "/mail-api/sync?folder={}&since=0&after={after}&validity={validity}{extra}",
            enc(folder)
        ))?;
        if after > 0 && (validity != number(&page, "validity") || until != number(&page, "until")) {
            return Err("Folder changed. Refresh again.".into());
        }
        validity = number(&page, "validity");
        until = number(&page, "until");
        rows.extend(
            items(&page["items"])
                .iter()
                .filter(|v| v["removed"] != true)
                .cloned(),
        );
        let Some(next) = page["next"].as_u64() else {
            break;
        };
        if next <= after || rows.len() >= 4096 {
            return Err("Invalid or very large folder. Use webmail.".into());
        }
        after = next;
    }
    rows.sort_by_key(|r| std::cmp::Reverse(number(r, "uid")));
    Ok(json!({"folder":folder,"validity":validity,"rows":rows}))
}
impl Mail {
    pub fn dirty(&self) -> bool {
        self.compose.is_some()
    }
    pub fn start(&mut self, l: &mut Link) {
        if l.preview {
            self.acct = json!({"folders":["INBOX","Sent","Drafts","Trash"]});
            self.folder = "INBOX".into();
            self.rows=["A letter from the greenhouse","Weekend pictures","Recipe for Sunday","Welcome to Home Mail"].iter().enumerate().map(|(i,s)|json!({"subject":s,"from":(["sam","alex","jo","postmaster"][i]),"date":"20 Dec 2026","uid":4-i,"flags":1})).collect();
            self.selected = self.rows[0].clone();
            self.view.body="Good morning!\n\nThe basil has finally sprouted. I left a few pictures in the shared folder on Chonkster.\n\nSam".into();
            l.status = "Offline sample · 4 messages".into();
        } else {
            l.run("Mailboxes", |a| a.get("/mail-api/account"));
        }
    }
    fn load(l: &mut Link, folder: String) {
        l.run("Open folder", move |a| sync(a, &folder));
    }
    pub fn receive(&mut self, l: &mut Link, tag: &str, v: Value) -> Result<()> {
        match tag {
            "Mailboxes" => {
                self.acct = v;
                Self::load(l, "INBOX".into());
            }
            "Open folder" => {
                self.folder = txt(&v, "folder").into();
                self.validity = number(&v, "validity");
                self.rows = items(&v["rows"]).to_vec();
                self.selected = Value::Null;
                self.view = Draft::default();
                l.status = format!("{}  ·  {} messages", self.folder, self.rows.len());
            }
            "Read message" => {
                let bytes = STANDARD.decode(txt(&v, "data"))?;
                self.view = parse(&bytes)?;
                self.selected = v["row"].clone();
            }
            "Send" | "Save draft" => {
                self.retry = None;
                self.compose = None;
                self.confirm = false;
                Self::load(l, if tag == "Send" { "Sent" } else { "Drafts" }.into());
            }
            "Move" | "Read state" => Self::load(l, self.folder.clone()),
            _ => {}
        }
        Ok(())
    }
    fn params(&self, row: &Value) -> String {
        format!(
            "folder={}&uid={}&validity={}",
            enc(&self.folder),
            number(row, "uid"),
            self.validity
        )
    }
    fn submit(&mut self, l: &mut Link, save: bool) -> Result<()> {
        let draft = self.compose.as_ref().unwrap();
        if !self
            .retry
            .as_ref()
            .is_some_and(|(d, s, _, _)| d == draft && save == *s)
        {
            let (path, data) = compose(draft, &l.owner, save)?;
            self.retry = Some((draft.clone(), save, path, data));
        }
        let (_, _, path, data) = self.retry.clone().unwrap();
        self.confirm = false;
        l.run(if save { "Save draft" } else { "Send" }, move |a| {
            let bytes = a.bytes(Method::POST, &path, Some(("message/rfc822", data)), 4096)?;
            Ok(serde_json::from_slice(&bytes)?)
        });
        Ok(())
    }
    fn editor(&mut self, ui: &mut Ui, l: &mut Link) {
        let d = self.compose.as_mut().unwrap();
        let mut send = None;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                if self.confirm {
                    "Confirm send"
                } else {
                    "Send…"
                },
                !l.preview,
            )
            .clicked()
            {
                if self.confirm {
                    send = Some(false)
                } else {
                    self.confirm = true;
                }
            }
            if button(ui, "Save draft", !l.preview).clicked() {
                send = Some(true);
            }
            if click(ui, "Add file…")
                && let Some(path) = rfd::FileDialog::new().pick_file()
            {
                use std::io::Read;
                let mut data = vec![];
                match std::fs::File::open(&path).and_then(|f| f.take(24577).read_to_end(&mut data))
                {
                    Ok(n)
                        if n <= 24576
                            && d.files.iter().map(|x| x.1.len()).sum::<usize>() + n <= 49152 =>
                    {
                        d.files.push((
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            data,
                        ))
                    }
                    _ => l.status =
                        "Choose a readable file up to 24 KiB. The whole message must fit 64 KiB."
                            .into(),
                }
                self.confirm = false;
            }
            cancel = click(ui, "Discard");
        });
        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                if !items(&self.acct["people"]).is_empty() {
                    ui.menu_button("To…", |ui| {
                        for p in items(&self.acct["people"]).iter().filter_map(Value::as_str) {
                            if ui.button(p).clicked() {
                                if !d.to.is_empty() {
                                    d.to.push_str(", ");
                                }
                                d.to.push_str(p);
                                self.confirm = false;
                                ui.close();
                            }
                        }
                    });
                }
                if edit(ui, &mut d.to, "To    ·    household names, comma separated") {
                    self.confirm = false;
                }
            });
            if edit(ui, &mut d.subject, "Subject") {
                self.confirm = false;
            }
            d.files.retain(|(n, b)| {
                let keep = !click(ui, &format!("Remove   {n}   ({} bytes)", b.len()));
                if !keep {
                    self.confirm = false;
                }
                keep
            });
            if ui
                .add(
                    TextEdit::multiline(&mut d.body)
                        .desired_rows(12)
                        .desired_width(f32::INFINITY)
                        .char_limit(65536),
                )
                .changed()
            {
                self.confirm = false;
            }
        });
        if cancel {
            self.compose = None;
            self.retry = None;
            self.confirm = false;
        }
        if let Some(save) = send
            && let Err(e) = self.submit(l, save)
        {
            l.status = e.to_string();
        }
    }
    pub fn ui(&mut self, ui: &mut Ui, l: &mut Link) {
        if self.compose.is_some() {
            self.editor(ui, l);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if click(ui, "Write…") {
                self.compose = Some(Draft::default());
            }
            if click(ui, "Refresh") {
                if self.folder.is_empty() {
                    self.start(l)
                } else {
                    Self::load(l, self.folder.clone());
                }
            }
            for f in items(&self.acct["folders"])
                .iter()
                .filter_map(Value::as_str)
            {
                if ui.selectable_label(self.folder == f, f).clicked() {
                    Self::load(l, f.into());
                }
            }
        });
        ui.separator();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            edit(ui, &mut self.search, "Filter sender, recipient or subject…");
            let q = self.search.to_lowercase();
            ScrollArea::vertical()
                .id_salt(("mail", &self.folder))
                .show(ui, |ui| {
                    for r in self.rows.iter().filter(|r| {
                        ["subject", "from", "to"]
                            .iter()
                            .any(|k| txt(r, k).to_lowercase().contains(&q))
                    }) {
                        let unread = number(r, "flags") & 1 == 0;
                        let addr = if matches!(self.folder.as_str(), "Sent" | "Drafts") {
                            "to"
                        } else {
                            "from"
                        };
                        if row(
                            ui,
                            &format!("{}{}", if unread { "• " } else { "" }, txt(r, "subject")),
                            &format!("{}   {}", txt(r, addr), txt(r, "date")),
                            r == &self.selected,
                            if unread { NAVY } else { Color32::GRAY },
                            None,
                        )
                        .clicked()
                        {
                            let row = r.clone();
                            let p = self.params(r);
                            l.run("Read message", move |a| {
                                let bytes = a.bytes(
                                    Method::GET,
                                    &format!("/mail-api/raw?{p}"),
                                    None,
                                    65536,
                                )?;
                                Ok(json!({"row":row,"data":STANDARD.encode(bytes)}))
                            });
                        }
                    }
                });
            let ui = &mut cols[1];
            let r = &self.selected;
            let params = self.params(r);
            if r.is_null() {
                ui.label("Select a message to read it.");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if self.folder == "Drafts" {
                    if click(ui, "Edit draft") {
                        self.compose = Some(Draft {
                            previous: number(r, "uid"),
                            ..self.view.clone()
                        });
                    }
                } else if click(ui, "Reply") {
                    let from = txt(r, "from");
                    self.compose = Some(Draft {
                        to: from
                            .rsplit('<')
                            .next()
                            .unwrap_or("")
                            .trim_end_matches('>')
                            .into(),
                        parent: txt(r, "id").into(),
                        subject: format!("Re: {}", txt(r, "subject")),
                        ..Default::default()
                    });
                }
                let unread = number(r, "flags") & 1 == 0;
                if click(ui, if unread { "Mark read" } else { "Mark unread" }) {
                    let p = params.clone();
                    l.run("Read state", move |a| {
                        a.post(&format!("/mail-api/seen?{p}&seen={unread}"), json!({}))
                    });
                }
                let target = if self.folder == "Trash" {
                    "INBOX"
                } else {
                    "Trash"
                };
                if click(ui, &format!("Move to {target}")) {
                    let p = params.clone();
                    l.run("Move", move |a| {
                        a.post(&format!("/mail-api/move?{p}&to={target}"), json!({}))
                    });
                }
            });
            ScrollArea::vertical()
                .id_salt(("read", number(r, "uid")))
                .show(ui, |ui| {
                    ui.heading(txt(r, "subject"));
                    ui.label(format!(
                        "From   {}     To   {}",
                        txt(r, "from"),
                        txt(r, "to")
                    ));
                    ui.small(txt(r, "date"));
                    ui.separator();
                    for (n, data) in &self.view.files {
                        let name = n
                            .rsplit(['/', '\\', ':'])
                            .next()
                            .unwrap_or("attachment.bin");
                        if click(ui, &format!("Save {name}…"))
                            && let Some(path) =
                                rfd::FileDialog::new().set_file_name(name).save_file()
                        {
                            l.status = match std::fs::write(path, data) {
                                Ok(_) => "Saved attachment".into(),
                                Err(e) => e.to_string(),
                            };
                        }
                    }
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(10)
                        .stroke(Stroke::new(1_f32, Color32::GRAY))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(&self.view.body);
                        });
                });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let d = Draft {
            to: "sam, jo".into(),
            subject: "é月".repeat(30),
            parent: "<123@home.local>".into(),
            body: "one\n二".into(),
            files: vec![("photo.jpg".into(), vec![0, 1, 2, 255])],
            previous: 3,
        };
        let (url, bytes) = compose(&d, "test@home.local", false).unwrap();
        assert!(url.ends_with("previous=3"));
        if let Some(dir) = std::env::var_os("SHOJI_CONTRACT_DIR") {
            std::fs::write(std::path::PathBuf::from(dir).join("message.eml"), &bytes).unwrap();
        }
        let p = parse(&bytes).unwrap();
        assert_eq!(p.body, d.body);
        assert_eq!(p.subject, d.subject);
        assert_eq!(p.files, d.files);
        assert_eq!(p.parent, d.parent);
    }
    #[test]
    fn limits() {
        let mut d = Draft::default();
        assert!(compose(&d, "a", false).is_err());
        assert!(compose(&d, "a", true).is_ok());
        d.to = "jo".into();
        d.subject = "\r\nBcc: everyone".into();
        assert!(compose(&d, "a", false).is_err());
        d.subject.clear();
        d.files.push(("large".into(), vec![1; 24577]));
        assert!(compose(&d, "a", true).is_err());
    }
}
