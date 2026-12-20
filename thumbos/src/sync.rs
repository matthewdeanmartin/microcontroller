//! Private Windows companion to the P4 media service.
use crate::{media, storage, transport::Result};
use reqwest::blocking::{Body, Client};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant},
};

use crate::player::BASE;
pub enum Progress {
    Hashing,
    Checking,
    Check,
    Verifying,
    Bytes(u64, u64, f64),
}
pub fn sync_file(
    client: Option<&Client>,
    token: &str,
    path: &Path,
    control: impl Fn(Progress) -> bool,
) -> Result<()> {
    let batch = env::var("MEDIA_BATCH_KIB")
        .unwrap_or_else(|_| if client.is_none() { "128" } else { "4096" }.into())
        .parse::<u64>()?;
    if !(32..=4096).contains(&batch) {
        return Err("MEDIA_BATCH_KIB must be from 32 to 4096".into());
    }
    transfer(client, token, path, control, BASE, batch * 1024)
}

fn transfer(
    client: Option<&Client>,
    token: &str,
    path: &Path,
    control: impl Fn(Progress) -> bool,
    base: &str,
    mut chunk: u64,
) -> Result<()> {
    if !control(Progress::Hashing) {
        return Err("Paused".into());
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid filename")?;
    storage::valid(name)?;
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    if total == 0 || total > i32::MAX as u64 {
        return Err("File must be between 1 and 2147483647 bytes".into());
    }
    let mut hash = Sha256::new();
    let mut block = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut block)?;
        if n == 0 {
            break;
        }
        hash.update(&block[..n]);
        if !control(Progress::Check) {
            return Err("Paused".into());
        }
    }
    let hash = format!("{:x}", hash.finalize());
    let uri = format!("{base}/api/sync/{}", media::id(name));
    let mut usb = if client.is_none() {
        let u = crate::bulk::Usb::connect()?;
        println!("Connected at 921600 baud");
        Some(u)
    } else {
        None
    };
    let started = Instant::now();
    let mut sent = 0;
    let mut retries = 0;
    println!("Checking for a matching file or an unfinished transfer on SD…");
    let mut offset: Option<u64> = None;
    loop {
        if !control(Progress::Check) {
            return Err("Paused".into());
        }
        let mut attempt = || -> Result<String> {
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            let verifying = offset.is_some_and(|start| total - start <= chunk);
            if (verifying || offset.is_none())
                && !control(if verifying {
                    Progress::Verifying
                } else {
                    Progress::Checking
                })
            {
                return Err("Paused".into());
            }
            if let Some(u) = usb.as_mut() {
                let (method, start, n) = if let Some(start) = offset {
                    ("PUT", start, (total - start).min(chunk))
                } else {
                    ("GET", 0, 0)
                };
                let mut packet=format!("{method} /api/sync/{} HTTP/1.1\r\nAuthorization: Bearer {token}\r\nX-Time: {t}\r\nX-SHA256: {hash}\r\nX-Offset: {start}\r\nX-Total: {total}\r\nContent-Length: {n}\r\n\r\n",media::id(name)).into_bytes();
                let header = packet.len();
                if n > 0 {
                    file.seek(SeekFrom::Start(start))?;
                    packet.resize(header + n as usize, 0);
                    file.read_exact(&mut packet[header..])?;
                }
                if verifying {
                    println!("Sending final piece and verifying on SD…");
                }
                return u.send(&packet, verifying || offset.is_none());
            }
            let client = client.ok_or("Missing transfer channel")?;

            let mut req = if let Some(start) = offset {
                let n = (total - start).min(chunk);
                if n == total - start {
                    println!(
                        "Sending the final piece. Chonkster will read back and verify the file before publishing."
                    );
                }
                file.seek(SeekFrom::Start(start))?;
                client
                    .put(&uri)
                    .header("X-Offset", start)
                    .header("X-Total", total)
                    .body(Body::sized(file.try_clone()?.take(n), n))
            } else {
                client.get(&uri)
            };
            req = req
                .bearer_auth(token)
                .header("X-SHA256", &hash)
                .header("X-Time", t);
            if offset.is_some() && !verifying {
                req = req.timeout(Duration::from_secs(120));
            }
            let res = req.send().map_err(reqwest::Error::without_url)?;
            if !res.status().is_success() {
                let status = res.status();
                let msg = res.text().unwrap_or_default();
                return Err(format!("Sync refused ({status}) {msg}").into());
            }
            Ok(res.text().map_err(reqwest::Error::without_url)?)
        };
        let reply = match attempt() {
            Ok(s) => s,
            Err(e) if retries < 3 && e.is::<reqwest::Error>() => {
                retries += 1;
                chunk = (chunk / 2).max(32768);
                offset = None;
                eprintln!("Connection interrupted. Checking SD offset ({retries}/3).");
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            Err(e) => return Err(e),
        };
        if reply == "complete" {
            if let Some(start) = offset {
                sent += total - start;
            }
            println!(
                "Verified {total} bytes on Chonkster. Sent {sent} bytes in {:.1}s.",
                started.elapsed().as_secs_f64()
            );
            return Ok(());
        }
        let next = reply.parse::<u64>()?;
        if next > total || offset.is_some_and(|start| next <= start) {
            return Err("Unexpected SD offset".into());
        }
        if let Some(start) = offset {
            sent += next - start;
            retries = 0;
        }
        offset = Some(next);
        let rate = sent as f64 / started.elapsed().as_secs_f64();
        if !control(Progress::Bytes(next, total, rate)) {
            return Err("Paused".into());
        }
        if rate == 0.0 {
            println!("Continuing at SD offset {next} of {total}");
            continue;
        }
        let remaining = ((total - next) as f64 / rate).round() as u64;
        println!(
            "SD {:5.1}%  {next}/{total} bytes    {:.2} Mbit/s    ~{}m {:02}s remaining",
            next as f64 * 100. / total as f64,
            rate * 8e-6,
            remaining / 60,
            remaining % 60
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        fs,
        io::BufReader,
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    #[test]
    fn resume_private_upload_from_confirmed_block_over_http() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.mp4");
        let bytes = (0..81019).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        fs::write(&path, &bytes).unwrap();
        let card = dir.path().join("card");
        let drive = storage::Drive::create(&card).unwrap();
        drive.lock().unwrap().prepare_library().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let rack = Arc::new(Mutex::new(Some(drive)));
            // Check and stage. Check and resume with two blocks. Check existing.
            for _ in 0..6 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut input = BufReader::new(&mut socket);
                let header = media::read_header(&mut input).unwrap();
                media::serve_request(input, &header, &rack, "read", "write", ["r", "w"]).unwrap();
            }
        });
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let dest = card.join("Restricted/example.mp4");
        assert!(
            transfer(
                Some(&client),
                "w",
                &path,
                |p| !matches!(p,Progress::Bytes(n,_,_) if n>0),
                &base,
                32768
            )
            .is_err()
        );
        assert!(!dest.exists());
        let resumed = Cell::new(None);
        transfer(
            Some(&client),
            "w",
            &path,
            |p| {
                if resumed.get().is_none()
                    && let Progress::Bytes(n, _, _) = p
                {
                    resumed.set(Some(n));
                }
                true
            },
            &base,
            32768,
        )
        .unwrap();
        assert_eq!(resumed.get(), Some(32768));
        assert_eq!(fs::read(&dest).unwrap(), bytes);
        assert!(!card.join("Files/Media/example.mp4").exists());
        transfer(
            Some(&client),
            "w",
            &path,
            |p| !matches!(p, Progress::Bytes(..)),
            &base,
            32768,
        )
        .unwrap();
        server.join().unwrap();
    }
}
