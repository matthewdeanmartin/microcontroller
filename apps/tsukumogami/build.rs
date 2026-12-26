#[cfg(not(feature = "board"))]
fn firmware() {}
#[cfg(feature = "board")]
fn firmware() {
    embuild::espidf::sysenv::output();
    println!("cargo:rerun-if-env-changed=MINIFRAMEWORK_ENV");
    let config = std::env::var("MINIFRAMEWORK_ENV")
        .unwrap_or_else(|_| "../../../mastomini/mastomini_rs/.env".into());
    println!("cargo:rerun-if-changed={config}");
    let contents = std::fs::read_to_string(&config).unwrap_or_default();
    for key in ["SSID", "PASSWORD"] {
        let own = format!("TSUKU_WIFI_{key}");
        println!("cargo:rerun-if-env-changed={own}");
        let value = std::env::var(&own)
            .ok()
            .or_else(|| {
                ["TSUKU", "MINIFRAMEWORK", "MASTOMINI"]
                    .iter()
                    .find_map(|prefix| {
                        contents.lines().find_map(|line| {
                            let (k, v) = line.trim().split_once('=')?;
                            if k.trim() != format!("{prefix}_WIFI_{key}") {
                                return None;
                            }
                            let v = v.trim();
                            let v = if v.starts_with(['"', '\'']) {
                                v.trim_matches(['"', '\''])
                            } else {
                                v.split('#').next()?.trim()
                            };
                            Some(v.to_owned())
                        })
                    })
            })
            .unwrap_or_default();
        assert!(!value.is_empty(), "missing Wi-Fi {key}");
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join(key);
        std::fs::write(path, value).unwrap();
    }
}

fn main() {
    firmware();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("espidf") {
        // MultiNet pulls in Flite's C++ hash table after IDF's archive list.
        println!("cargo:rustc-link-arg=-lstdc++");
    }
    println!("cargo:rerun-if-changed=index.html");
    let b = std::fs::read("index.html").unwrap();
    let crc = crc32fast::hash(&b);
    let mut gz = vec![31u8, 139, 8, 0, 0, 0, 0, 0, 0, 255];
    gz.extend(miniz_oxide::deflate::compress_to_vec(&b, 8));
    gz.extend(crc.to_le_bytes());
    gz.extend((b.len() as u32).to_le_bytes());
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("index.gz"),
        gz,
    )
    .unwrap();
    println!("cargo:rustc-env=TSUKU_ETAG={crc:x}");
}
