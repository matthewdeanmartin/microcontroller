use std::{env, fs, net::TcpListener, path::PathBuf};
use thumbos::{
    protocol::PORT,
    storage::Drive,
    transport::{Result, serve},
};
fn main() -> Result<()> {
    let root = env::var_os("THUMBOS_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".local/chonkster"));
    let port = env::var("SHOJI_PORT").map_or(Ok(PORT), |s| s.parse())?;
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let fresh = !root.exists();
    let drive = Drive::create(&root)?;
    if fresh {
        let files = root.join("Files");
        for folder in ["Documents", "Pictures", "Transfers"] {
            fs::create_dir(files.join(folder))?;
        }
        fs::write(
            files.join("Welcome.txt"),
            "Welcome to thumbOS!\r\n\r\nThis is Chonkster's simulated SSD. Import a file, move it into Documents, then open a second display. Both displays share one drive.\r\n\r\nEject and write protection affect this simulator only.\r\n",
        )?;
    }
    println!(
        "thumbOS / Chonkster • SSD at {}\nShoji/1 + browser at http://{}/",
        root.display(),
        listener.local_addr()?
    );
    serve(listener, drive)?;
    Ok(())
}
