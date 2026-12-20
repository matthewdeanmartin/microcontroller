use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use thumbos::{
    protocol::*,
    transport::{Link, Result},
};

pub enum Task {
    Login(String, String),
    Put(PathBuf, String),
    Visit {
        from: std::sync::Arc<View>,
        to: std::sync::Arc<View>,
        transfer: Option<Event>,
    },
    Action(Event),
    Cross(Event, u64, std::sync::Arc<std::sync::atomic::AtomicBool>),
    Import(PathBuf),
    Export(String, PathBuf),
}
pub enum Update {
    SignedOut(String),
    Panels {
        active: Box<View>,
        other: std::sync::Arc<View>,
        swap: bool,
        error: Option<String>,
    },
    Reply(Reply),
    Offline(String),
    Progress(String),
}

pub fn spawn(ctx: egui::Context, port: u16) -> (Sender<Task>, Receiver<Update>) {
    let board = super::fusuma::embedded(&ctx) || std::env::args().any(|a| a == "--chonkster");
    let (tx, rx) = mpsc::channel();
    let (out, inbox) = mpsc::channel();
    thread::spawn(move || {
        let notify = |update| {
            let ok = out.send(update).is_ok();
            ctx.request_repaint();
            ok
        };
        loop {
            let result: Result<()> = (|| {
                let mut link = Link::connect(port)?;
                let reply = link.request(&Event::new("hello"))?;
                if !matches!(&reply,Reply::View(v) if v.version==VERSION) {
                    return Err("Unsupported Shoji version".into());
                }
                if board && !matches!(&reply,Reply::View(v) if v.disk.on_device) {
                    return Err("Expected the P4 bridge. Check BOARD_PORT.".into());
                }
                notify(Update::Reply(reply));
                loop {
                    let task = match rx.recv_timeout(Duration::from_secs(60)) {
                        Ok(task) => task,
                        Err(mpsc::RecvTimeoutError::Timeout) => Task::Action(Event::new("refresh")),
                        Err(_) => return Ok(()),
                    };
                    let reply = match task {
                        Task::Login(..) | Task::Put(..) => {
                            return Err("Operation needs remoteStorage".into());
                        }
                        Task::Visit { from, to, transfer } => {
                            let update = visit(&mut link, from, to, transfer)?;
                            if !notify(update) {
                                return Ok(());
                            }
                            continue;
                        }
                        Task::Action(e) => link.request(&e)?,
                        Task::Cross(e, size, stop) => {
                            let mut reply = link.request(&e)?;
                            while let Reply::Ack { offset } = reply {
                                let (phase, n) = if offset < size {
                                    ("Copying", offset)
                                } else {
                                    ("Verifying", offset - size)
                                };
                                if !notify(Update::Progress(format!(
                                    "{phase}   {n} / {size} bytes"
                                ))) {
                                    return Ok(());
                                }
                                let cancel = stop.load(std::sync::atomic::Ordering::Relaxed);
                                reply = link.request(&Event::new(if cancel {
                                    "cancel"
                                } else {
                                    "copy_step"
                                }))?;
                            }
                            reply
                        }
                        transfer => {
                            let progress = |n: u64, total: u64| {
                                notify(Update::Progress(format!(
                                    "Transferring   {} / {} bytes",
                                    n, total
                                )));
                            };
                            let result = match transfer {
                                Task::Import(path) => upload(&mut link, path, progress),
                                Task::Export(name, path) => {
                                    download(&mut link, name, path, progress)
                                }
                                _ => unreachable!(),
                            };
                            match result {
                                Ok(()) => {
                                    let mut r = link.request(&Event::new("refresh"))?;
                                    if let Reply::View(v) = &mut r {
                                        v.status = "Transfer complete".into();
                                    }
                                    r
                                }
                                Err(e) => {
                                    link.request(&Event::new("cancel"))?;
                                    Reply::Error {
                                        message: e.to_string(),
                                    }
                                }
                            }
                        }
                    };
                    if !notify(Update::Reply(reply)) {
                        return Ok(());
                    }
                }
            })();
            let Err(err) = result else { break };
            if !notify(Update::Offline(err.to_string())) {
                break;
            }
            while rx.try_recv().is_ok() {}
            thread::sleep(Duration::from_secs(2));
        }
    });
    (tx, inbox)
}

// Commander keeps just one live Shoji session and a snapshot of the inactive pane.
// Always resolve the destination again before issuing paste. Never replay writes.
fn navigate(link: &mut Link, to: &View) -> Result<Box<View>> {
    let mut reply = link.request(&Event::new(if to.trash { "bin" } else { "root" }))?;
    let mut commands = to
        .breadcrumbs
        .iter()
        .skip(1)
        .map(|name| Event::item("open", name))
        .chain((!to.filter.is_empty()).then(|| Event::new("search").with(&to.filter)))
        .chain((0..to.page).map(|_| Event::new("next")));
    loop {
        match reply {
            Reply::View(v) if v.disk.mounted && v.disk.sd == to.disk.sd => {
                if let Some(cmd) = commands.next() {
                    reply = link.request(&cmd)?;
                } else if v.breadcrumbs == to.breadcrumbs && v.trash == to.trash {
                    return Ok(v);
                } else {
                    return Err("Folder changed. Refresh and try again.".into());
                }
            }
            Reply::Error { message } => return Err(message.into()),
            _ => return Err("Folder unavailable".into()),
        }
    }
}

fn visit(
    link: &mut Link,
    from: std::sync::Arc<View>,
    mut to: std::sync::Arc<View>,
    transfer: Option<Event>,
) -> Result<Update> {
    let mut error = None;
    if let Some(cmd) = &transfer {
        if from.trash
            || to.trash
            || from.breadcrumbs == to.breadcrumbs
            || !matches!(cmd.op.as_str(), "copy" | "cut")
        {
            return Ok(Update::Reply(Reply::Error {
                message: "Choose two different regular folders.".into(),
            }));
        }
        match link.request(cmd)? {
            Reply::View(_) => {}
            r => return Ok(Update::Reply(r)),
        }
    }
    match navigate(link, &to) {
        Ok(target) if transfer.is_none() => {
            return Ok(Update::Panels {
                active: target,
                other: from,
                swap: true,
                error: None,
            });
        }
        Ok(target) => {
            to = target.into();
            match link.request(&Event::new("paste"))? {
                Reply::View(v) => to = v.into(),
                Reply::Error { message } => error = Some(message),
                _ => return Err("Unexpected paste response".into()),
            }
        }
        Err(e) => {
            let Reply::View(root) = link.request(&Event::new("root"))? else {
                return Err("Could not recover the other pane".into());
            };
            to = root.into();
            error = Some(format!("Other pane returned to root. {e}"));
        }
    }
    let mut active = match navigate(link, &from) {
        Ok(v) => v,
        Err(_) => {
            error = Some("Source folder changed. Returned to root. Check both panes.".into());
            let Reply::View(root) = link.request(&Event::new("root"))? else {
                return Err("Could not return to root".into());
            };
            root
        }
    };
    if error.is_none() {
        active.status = format!("Transferred to {}", to.path);
    }
    Ok(Update::Panels {
        active,
        other: to,
        swap: false,
        error,
    })
}

fn ack(link: &mut Link, e: Event) -> Result<u64> {
    match link.request(&e)? {
        Reply::Ack { offset } => Ok(offset),
        Reply::Error { message } => Err(message.into()),
        _ => Err("Unexpected acknowledgement".into()),
    }
}

fn upload(link: &mut Link, path: PathBuf, progress: impl Fn(u64, u64)) -> Result<()> {
    let mut file = File::open(&path)?;
    let size = file.metadata()?.len();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid name")?;
    let mut offset = ack(
        link,
        Event {
            size,
            ..Event::item("upload", name)
        },
    )?;
    let mut b = vec![0; CHUNK];
    let mut hash = Sha256::new();
    loop {
        let n = file.read(&mut b)?;
        if n == 0 {
            break;
        }
        hash.update(&b[..n]);
        offset = ack(
            link,
            Event {
                size: offset,
                value: STANDARD.encode(&b[..n]),
                ..Event::new("write")
            },
        )?;
        progress(offset, size);
    }
    ack(
        link,
        Event::new("finish").with(&format!("{:x}", hash.finalize())),
    )?;
    Ok(())
}

fn download(
    link: &mut Link,
    name: String,
    path: PathBuf,
    progress: impl Fn(u64, u64),
) -> Result<()> {
    if path.try_exists()? {
        return Err("Choose a new file name. Export never overwrites.".into());
    }
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Select a destination folder")?)?;
    let size = ack(link, Event::item("download", &name))?;
    let mut received = 0;
    loop {
        match link.request(&Event::new("read"))? {
            Reply::Chunk { data, offset, done } => {
                let b = STANDARD.decode(data)?;
                file.write_all(&b)?;
                received += b.len() as u64;
                if offset != received || received > size {
                    return Err("Unexpected file offset".into());
                }
                progress(offset, size);
                if done {
                    break;
                }
            }
            Reply::Error { message } => return Err(message.into()),
            _ => return Err("Unexpected download response".into()),
        }
    }
    if received != size {
        return Err("Incomplete download".into());
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, net::TcpListener, sync::Arc};
    use thumbos::{storage::Drive, transport::serve};
    fn simulator() -> (tempfile::TempDir, Link) {
        let tmp = tempfile::tempdir().unwrap();
        let drive = Drive::create(&tmp.path().join("drive")).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || serve(listener, drive).unwrap());
        (tmp, Link::connect(port).unwrap())
    }

    fn view(link: &mut Link, event: Event) -> Arc<View> {
        let Reply::View(v) = link.request(&event).unwrap() else {
            panic!("Expected a directory")
        };
        v.into()
    }

    #[test]
    fn commander_switches_and_transfers_without_overwriting_or_redirecting() {
        let (tmp, mut link) = simulator();
        let files = tmp.path().join("drive/Files");
        let dest = files.join("Dest");
        fs::create_dir(&dest).unwrap();
        fs::write(files.join("A.txt"), b"original").unwrap();
        fs::write(files.join("B.txt"), b"second").unwrap();
        let root = view(&mut link, Event::new("hello"));
        let folder = view(&mut link, Event::item("open", "Dest"));
        let Update::Panels {
            active,
            other,
            swap,
            error,
        } = visit(&mut link, folder.clone(), root.clone(), None).unwrap()
        else {
            panic!()
        };
        assert!(swap && error.is_none());
        assert_eq!(active.path, root.path);
        assert_eq!(other.path, folder.path);
        for (op, name, fail) in [
            ("copy", "A.txt", false),
            ("cut", "A.txt", true),
            ("cut", "B.txt", false),
        ] {
            let Update::Panels {
                active,
                other,
                swap,
                error,
            } = visit(
                &mut link,
                root.clone(),
                folder.clone(),
                Some(Event::item(op, name)),
            )
            .unwrap()
            else {
                panic!()
            };
            assert!(!swap);
            assert_eq!(error.is_some(), fail);
            assert_eq!(active.path, root.path);
            assert!(other.rows.iter().any(|r| r.name == name));
            assert_eq!(view(&mut link, Event::new("refresh")).path, root.path);
            if op == "copy" {
                fs::write(files.join(name), b"new contents").unwrap();
            }
        }
        assert_eq!(fs::read(dest.join("A.txt")).unwrap(), b"original");
        assert_eq!(fs::read(dest.join("B.txt")).unwrap(), b"second");
        assert!(!files.join("B.txt").exists());
        fs::rename(&dest, files.join("Renamed")).unwrap();
        let Update::Panels {
            active,
            other,
            error,
            ..
        } = visit(
            &mut link,
            root.clone(),
            folder,
            Some(Event::item("cut", "A.txt")),
        )
        .unwrap()
        else {
            panic!()
        };
        assert!(error.is_some());
        assert_eq!(active.path, root.path);
        assert_eq!(other.path, root.path);
        assert_eq!(fs::read(files.join("A.txt")).unwrap(), b"new contents");
    }
    #[test]
    fn classic_import_export_preserves_bytes_and_refuses_to_clobber() {
        let (tmp, mut link) = simulator();
        let source = tmp.path().join("from Windows.bin");
        let output = tmp.path().join("out.bin");
        let bytes = vec![0xa7; CHUNK * 3 + 27];
        fs::write(&source, &bytes).unwrap();
        upload(&mut link, source.clone(), |_, _| {}).unwrap();
        assert!(upload(&mut link, source, |_, _| {}).is_err());
        download(
            &mut link,
            "from Windows.bin".into(),
            output.clone(),
            |_, _| {},
        )
        .unwrap();
        assert!(
            download(
                &mut link,
                "from Windows.bin".into(),
                output.clone(),
                |_, _| {}
            )
            .is_err()
        );
        assert_eq!(fs::read(output).unwrap(), bytes);
    }
}
