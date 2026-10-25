//! The build machine's half of OTA (`spec/OTA.md`).
//!
//! ```text
//! ota_tool keygen <dir>         ota.seed (secret, never printed) + ota.pub
//! ota_tool bundle --seed <file> --app <app> --board <marker> --chip <chip>
//!                 --version <v> <image.bin> <out.mfw>
//! ```
use miniframework::ota::{bundle, public_key, sha256_hex, Manifest};
use std::path::PathBuf;
use std::process::exit;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn die(message: &str) -> ! {
    eprintln!("{message}");
    exit(2)
}

fn seed(path: &str) -> [u8; 32] {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    miniframework::ota::parse_key(&text)
        .unwrap_or_else(|| die(&format!("{path} is not a 64-digit hex seed")))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let dir = PathBuf::from(args.get(1).unwrap_or_else(|| die("keygen <dir>")));
            let seed_path = dir.join("ota.seed");
            if seed_path.exists() {
                die(&format!("{} exists; a new key would orphan every board that trusts it", seed_path.display()));
            }
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| die(&e.to_string()));
            let mut s = [0u8; 32];
            getrandom::getrandom(&mut s).unwrap_or_else(|e| die(&e.to_string()));
            std::fs::write(&seed_path, hex(&s) + "\n").unwrap_or_else(|e| die(&e.to_string()));
            std::fs::write(dir.join("ota.pub"), hex(&public_key(&s)) + "\n").unwrap_or_else(|e| die(&e.to_string()));
            println!("Update key made: {} (secret; keep it off every repo) and ota.pub", seed_path.display());
        }
        Some("bundle") => {
            let mut opt = std::collections::HashMap::new();
            let mut files = Vec::new();
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                if let Some(name) = a.strip_prefix("--") {
                    opt.insert(name.to_string(), it.next().cloned().unwrap_or_else(|| die(&format!("--{name} needs a value"))));
                } else {
                    files.push(a.clone());
                }
            }
            let need = |k: &str| opt.get(k).cloned().unwrap_or_else(|| die(&format!("--{k} is required")));
            let [input, output] = files.as_slice() else { die("bundle needs <image.bin> <out.mfw>") };
            let image = std::fs::read(input).unwrap_or_else(|e| die(&format!("{input}: {e}")));
            let manifest = Manifest {
                app: need("app"),
                board: need("board"),
                chip: need("chip"),
                version: need("version"),
                size: image.len() as u64,
                sha256: sha256_hex(&image),
            };
            let bytes = bundle(&manifest, &seed(&need("seed")), &image);
            std::fs::write(output, &bytes).unwrap_or_else(|e| die(&format!("{output}: {e}")));
            println!("{output}: {} bytes, version {}, sha256 {}", bytes.len(), manifest.version, manifest.sha256);
        }
        _ => die("usage: ota_tool keygen <dir> | bundle --seed F --app A --board MARKER --chip C --version V <image.bin> <out.mfw>"),
    }
}
