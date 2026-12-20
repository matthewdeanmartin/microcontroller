//! Desktop utilities and Git Bash share these authenticated Chonkster operations.
use crate::{
    player,
    protocol::{Disk, Row},
    storage,
    transport::Result,
};
use reqwest::{
    Method,
    blocking::{Client, RequestBuilder, Response},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, time::Duration};

pub const NOTE_LIMIT: usize = 65536;
pub fn resolve(cwd: &str, input: &str) -> Result<String> {
    let mut parts = vec![];
    let full = if input.starts_with('/') {
        input.to_string()
    } else {
        format!("{cwd}/{input}")
    };
    for part in full.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop();
            }
            s => {
                storage::valid(s)?;
                parts.push(s);
            }
        }
    }
    if !matches!(parts.first(), None | Some(&"flash") | Some(&"sd")) || parts.len() > 34 {
        return Err("Use a path under /flash or /sd.".into());
    }
    Ok(format!("/{}", parts.join("/")))
}
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Heap {
    pub free: u64,
    pub minimum: u64,
    pub largest: u64,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Resources {
    pub internal: Heap,
    pub dma: Heap,
    pub psram: Heap,
    pub uptime_seconds: u64,
    pub die_celsius: Option<f32>,
}
#[derive(Deserialize)]
struct Listing {
    entries: Vec<Row>,
    total: usize,
}
pub struct Board(Client);
fn send(req: RequestBuilder) -> Result<Response> {
    let res = req.send().map_err(reqwest::Error::without_url)?;
    if !res.status().is_success() {
        let code = res.status();
        let msg = res
            .json::<serde_json::Value>()
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "Check connection and access.".into());
        return Err(format!("{code} · {msg}").into());
    }
    Ok(res)
}
pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
impl Board {
    pub fn connect() -> Result<Self> {
        Ok(Self(player::client(player::file_address()?)?))
    }
    fn request(&self, method: Method, path: &str, resource: &str) -> Result<RequestBuilder> {
        let path = resolve("/", path)?;
        let (volume, name) = path[1..].split_once('/').unwrap_or((&path[1..], ""));
        if volume.is_empty() {
            return Err("Select /flash or /sd.".into());
        }
        let user = if method == Method::GET {
            volume.to_string()
        } else {
            format!("{volume}-edit")
        };
        let suffix = if resource.is_empty() {
            String::new()
        } else {
            format!("/{resource}")
        };
        let reuse = method == Method::GET;
        let mut req = self
            .0
            .request(method, format!("{}/api/v1/{volume}{suffix}", player::BASE))
            .basic_auth(&user, Some(player::setting(&format!("{user}.token"))?))
            .timeout(Duration::from_secs(35))
            .header("X-ThumbOS", "1");
        if reuse {
            req = req.header("X-ThumbOS-Session", "reuse");
        }
        if !name.is_empty() {
            req = req.query(&[("path", name)]);
        }
        Ok(req)
    }
    pub fn telemetry(&self) -> Result<serde_json::Value> {
        Ok(send(self.request(Method::GET, "/flash", "resources")?)?
            .json()
            .map_err(reqwest::Error::without_url)?)
    }
    pub fn timer(&self, action: &str, seconds: u64) -> Result<serde_json::Value> {
        let req = if action == "status" {
            self.request(Method::GET, "/flash", "timer")?
        } else {
            self.request(Method::POST, "/flash", "timer")?
                .query(&[("action", action), ("seconds", &seconds.to_string())])
        };
        Ok(send(req)?.json().map_err(reqwest::Error::without_url)?)
    }
    pub fn binary(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        let res = send(self.request(Method::GET, path, "files")?)?;
        if res.content_length().is_some_and(|n| n > limit as u64) {
            return Err("File exceeds viewer limit.".into());
        }
        let mut bytes = vec![];
        res.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("File exceeds viewer limit.".into());
        }
        Ok(bytes)
    }
    pub fn resources(&self) -> Result<Resources> {
        Ok(send(self.request(Method::GET, "/flash", "resources")?)?
            .json()
            .map_err(reqwest::Error::without_url)?)
    }
    pub fn disk(&self, volume: &str) -> Result<Disk> {
        Ok(send(self.request(Method::GET, volume, "")?)?
            .json()
            .map_err(reqwest::Error::without_url)?)
    }
    pub fn list(&self, path: &str) -> Result<Vec<Row>> {
        if path == "/" {
            return Ok(["flash", "sd"]
                .into_iter()
                .map(|name| Row {
                    name: name.into(),
                    folder: true,
                    bytes: 0,
                    modified: 0,
                    revision: String::new(),
                })
                .collect());
        }
        let mut rows = vec![];
        for page in 0..64 {
            let req = self
                .request(Method::GET, path, "folders")?
                .query(&[("page", page)]);
            let result: Listing = send(req)?.json().map_err(reqwest::Error::without_url)?;
            rows.extend(result.entries);
            if rows.len() >= result.total {
                return Ok(rows);
            }
        }
        Err("Folder exceeds the 4,096-entry desktop limit.".into())
    }
    pub fn read(&self, path: &str) -> Result<String> {
        let mut data = Vec::new();
        let res = send(self.request(Method::GET, path, "files")?)?;
        if res.content_length().is_some_and(|n| n > NOTE_LIMIT as u64) {
            return Err("File exceeds 64 KiB.".into());
        }
        res.take(NOTE_LIMIT as u64 + 1).read_to_end(&mut data)?;
        if data.len() > NOTE_LIMIT || data.contains(&0) {
            return Err("Choose a UTF-8 text file up to 64 KiB.".into());
        }
        Ok(String::from_utf8(data).map_err(|_| "Choose UTF-8 text.")?)
    }
    pub fn save(&self, path: &str, text: &str, prior: Option<&str>) -> Result<String> {
        if text.len() > NOTE_LIMIT || text.contains('\0') {
            return Err("Notes must be UTF-8 text up to 64 KiB.".into());
        }
        let expected = digest(text.as_bytes());
        let mut request = self
            .request(Method::PUT, path, "files")?
            .header("X-SHA256", &expected);
        if let Some(hash) = prior {
            request = request.header("X-Previous-SHA256", hash);
        }
        let receipt: serde_json::Value = send(request.body(text.to_string()))?
            .json()
            .map_err(reqwest::Error::without_url)?;
        if receipt["sha256"] != expected
            || receipt["bytes"] != text.len()
            || self.read(path)? != text
        {
            return Err("Readback verification failed. Reopen before retrying.".into());
        }
        Ok(expected)
    }
    fn change(&self, path: &str, resource: &str, name: Option<&str>) -> Result<()> {
        let mut req = self.request(Method::POST, path, resource)?;
        if let Some(name) = name {
            storage::valid(name)?;
            req = req.query(&[("name", name)]);
        }
        send(req)?;
        Ok(())
    }
}

pub const COMMANDS: &[&str] = &[
    "help", "pwd", "cd", "ls", "cat", "mkdir", "rename", "trash", "restore", "df", "sys", "temp",
    "echo", "history", "clear", "exit",
];
pub const HELP: &str = "Paths start at /flash or /sd. Quote names with spaces.\nls [-l] [path]    cd [path]    pwd    cat file    echo words\nmkdir path    rename path new-name    trash path    restore /volume/name\ndf    sys    temp     (window only) history    clear    exit";
pub fn words(line: &str) -> Result<Vec<String>> {
    let mut result = vec![];
    let mut buf = String::new();
    let mut quote = None;
    let mut escape = false;
    let mut started = false;
    for c in line.chars() {
        if escape {
            buf.push(c);
            escape = false;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escape = true;
            started = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q { quote = None } else { buf.push(c) }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
            started = true
        } else if c.is_whitespace() {
            if started {
                result.push(std::mem::take(&mut buf));
                started = false;
            }
        } else if matches!(c, '|' | '>' | '<' | '&' | ';' | '$' | '\x60') {
            return Err("No pipes, expansion or redirection. Quote literal punctuation.".into());
        } else {
            started = true;
            buf.push(c)
        }
    }
    if escape || quote.is_some() {
        return Err("Finish the quote or escape.".into());
    }
    if started {
        result.push(buf);
    }
    Ok(result)
}
pub fn complete(line: &str, cwd: &str) -> Result<(String, String)> {
    let Some((prefix, last)) = line.rsplit_once(' ') else {
        return Ok(choices(
            "",
            line,
            COMMANDS.iter().map(|s| s.to_string()).collect(),
        ));
    };
    let (base, fragment) = last
        .rsplit_once('/')
        .map_or(("", last), |(p, f)| (&last[..p.len() + 1], f));
    let dir = resolve(cwd, base)?;
    let rows = if dir == "/" {
        vec!["flash/".into(), "sd/".into()]
    } else {
        Board::connect()?
            .list(&dir)?
            .into_iter()
            .map(|r| r.name + if r.folder { "/" } else { "" })
            .collect()
    };
    Ok(choices(&format!("{prefix} {base}"), fragment, rows))
}
fn choices(prefix: &str, fragment: &str, names: Vec<String>) -> (String, String) {
    let matches = names
        .into_iter()
        .filter(|n| n.starts_with(fragment))
        .collect::<Vec<_>>();
    if let [one] = matches.as_slice() {
        let mut s = prefix.to_string();
        for c in one.chars() {
            if !c.is_alphanumeric() && !"-_/.".contains(c) {
                s.push('\\');
            }
            s.push(c);
        }
        if !one.ends_with('/') {
            s.push(' ')
        }
        return (s, String::new());
    }
    (format!("{prefix}{fragment}"), matches.join("  "))
}

pub fn execute(cwd: &mut String, args: &[String]) -> Result<String> {
    use std::fmt::Write;
    let parts = args.iter().map(String::as_str).collect::<Vec<_>>();
    let path = |s: &str| resolve(cwd, s);
    let result = match parts.as_slice() {
        [] => String::new(),
        ["help" | "--help" | "-h"] => HELP.to_owned(),
        ["echo", rest @ ..] => rest.join(" "),
        ["pwd"] => cwd.clone(),
        ["cd"] => {
            *cwd = "/".into();
            String::new()
        }
        ["cd", name] => {
            let target = path(name)?;
            if target != "/" {
                Board::connect()?.list(&target)?;
            }
            *cwd = target;
            String::new()
        }
        ["ls", rest @ ..] => {
            let (long, rest) = if rest.first() == Some(&"-l") {
                (true, &rest[1..])
            } else {
                (false, rest)
            };
            if rest.len() > 1 {
                return Err("Usage ls [-l] [path]".into());
            }
            let target = path(rest.first().copied().unwrap_or(""))?;
            if target == "/" {
                return Ok("flash/\nsd/".into());
            }
            let rows = Board::connect()?.list(&target)?;
            let mut out = String::new();
            for row in rows {
                if long {
                    write!(
                        out,
                        "{:>12}  ",
                        if row.folder {
                            "<DIR>".into()
                        } else {
                            row.bytes.to_string()
                        }
                    )?;
                }
                writeln!(out, "{}{}", row.name, if row.folder { "/" } else { "" })?;
            }
            out.trim_end().into()
        }
        ["cat", name] => Board::connect()?.read(&path(name)?)?,
        ["mkdir" | "trash" | "restore", name] => {
            let target = path(name)?;
            let action = if parts[0] == "mkdir" {
                "folders"
            } else {
                parts[0]
            };
            Board::connect()?.change(&target, action, None)?;
            format!("{}  {target}", parts[0])
        }
        ["rename", name, to] => {
            let target = path(name)?;
            Board::connect()?.change(&target, "rename", Some(to))?;
            format!("{target} → {to}")
        }
        ["df"] => {
            let api = Board::connect()?;
            let mut s = String::new();
            for volume in ["/flash", "/sd"] {
                match api.disk(volume) {
                    Ok(d) => writeln!(
                        s,
                        "{volume:7} {:>12} free of {:>12} bytes  {}",
                        d.free,
                        d.capacity,
                        if !d.mounted {
                            "ejected"
                        } else if d.read_only {
                            "read only"
                        } else {
                            "mounted"
                        }
                    )?,
                    Err(e) => writeln!(s, "{volume:7} {e}")?,
                }
            }
            s.trim_end().into()
        }
        ["temp" | "sys"] => {
            let r = Board::connect()?.resources()?;
            let t = r
                .die_celsius
                .map(|v| format!("{v:.1} °C"))
                .unwrap_or_else(|| "unavailable".into());
            if parts[0] == "temp" {
                format!("ESP32-P4 die  {t}")
            } else {
                format!(
                    "Uptime {} s    ESP32-P4 die {t}\nFree bytes    Internal {}    DMA {}    PSRAM {}",
                    r.uptime_seconds, r.internal.free, r.dma.free, r.psram.free
                )
            }
        }
        _ => return Err("Unknown command or arguments. Type help.".into()),
    };
    Ok(result)
}
#[test]
#[ignore = "Live Chonkster only. Requires an idle timer and the desktop flash grants."]
fn live_board_timer() -> Result<()> {
    let board = Board::connect()?;
    let t = board.telemetry()?;
    assert!(t["uptime_ms"].is_u64());
    assert!(t["reset_reason"].is_string());
    let idle = board.timer("status", 0)?;
    if idle["remaining_ms"] != serde_json::Value::Null
        || idle["running"] != false
        || idle["elapsed_ms"] != 0
    {
        return Err("Timer in use, preserving it.".into());
    }
    let denied = board
        .0
        .post(format!("{}/api/v1/flash/timer", player::BASE))
        .header("X-ThumbOS", "1")
        .timeout(Duration::from_secs(12))
        .basic_auth("flash", Some(player::setting("flash.token")?))
        .query(&[("action", "status")])
        .send()?;
    assert_eq!(denied.status(), reqwest::StatusCode::FORBIDDEN);
    board.timer("arm", 1)?;
    std::thread::sleep(Duration::from_millis(1100));
    let v = board.timer("status", 0)?;
    assert_eq!(board.timer("clear", 0)?, idle);
    assert_eq!(v["remaining_ms"], 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_paths_and_quotes() {
        assert_eq!(
            resolve("/sd/home", "../Documents/./todo.txt").unwrap(),
            "/sd/Documents/todo.txt"
        );
        assert!(resolve("/", "/Restricted/x").is_err());
        assert!(resolve("/flash", "C:/Windows").is_err());
        assert_eq!(
            words(r#"echo "abc def" g\ h '' 'it$s'"#).unwrap(),
            ["echo", "abc def", "g h", "", "it$s"]
        );
        assert!(words("ls | pwd").is_err());
        assert!(words("ls 'dangling").is_err());
        assert_eq!(complete("cd /fl", "/").unwrap().0, "cd /flash/");
        assert_eq!(complete("pw", "/").unwrap().0, "pwd ");
        assert_eq!(
            execute(&mut "/".into(), &words("ls /").unwrap()).unwrap(),
            "flash/\nsd/"
        );
    }
}
