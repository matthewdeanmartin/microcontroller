use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn npm(args: &[&str]) {
    let status = Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" })
        .args(args)
        .current_dir("web")
        .status()
        .expect("npm is required to build Home Mail");
    assert!(status.success(), "npm {args:?} failed");
}
fn main() {
    for input in [
        "src",
        "index.html",
        "angular.json",
        "tsconfig.json",
        "package.json",
        "package-lock.json",
    ] {
        println!("cargo:rerun-if-changed=web/{input}");
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let build_lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open("web/.homemail-build.lock")
        .unwrap();
    build_lock
        .lock()
        .expect("lock shared Angular build directory");
    let lock = fs::read("web/package-lock.json").unwrap();
    if !Path::new("web/node_modules/.bin/ng").exists()
        || fs::read("web/node_modules/.homemail-lock").ok().as_ref() != Some(&lock)
    {
        npm(&["ci", "--no-audit", "--no-fund"]);
        fs::write("web/node_modules/.homemail-lock", lock).unwrap();
    }
    npm(&["run", "build"]);
    let mut assets = String::from("&[");
    for item in fs::read_dir("web/dist/browser").unwrap() {
        let path = item.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let mime = match path.extension().and_then(|p| p.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript",
            Some("css") => "text/css",
            _ => continue,
        };
        let bytes = fs::read(&path).unwrap();
        let raw = out.join(name);
        fs::write(&raw, &bytes).unwrap();
        let compressed = out.join(format!("{name}.gz"));
        let mut gzip = flate2::write::GzEncoder::new(
            fs::File::create(&compressed).unwrap(),
            flate2::Compression::best(),
        );
        gzip.write_all(&bytes).unwrap();
        gzip.finish().unwrap();
        assets.push_str(&format!("miniframework::web::Asset{{path:{:?},mime:{mime:?},raw:include_bytes!({raw:?}),gzip:include_bytes!({compressed:?}),etag:{:?},immutable:{}}},",format!("/{name}"),format!("\"{:08x}\"",crc32fast::hash(&bytes)),name!="index.html"));
    }
    assets.push(']');
    fs::write(out.join("assets.rs"), assets).unwrap();
    #[cfg(feature = "esp32")]
    embuild::espidf::sysenv::output();
}
