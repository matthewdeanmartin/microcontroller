fn main() {
    embuild::espidf::sysenv::output();
    println!("cargo:rerun-if-env-changed=MINIFRAMEWORK_ENV");
    let config = std::env::var("MINIFRAMEWORK_ENV")
        .unwrap_or_else(|_| "../../../mastomini/mastomini_rs/.env".into());
    println!("cargo:rerun-if-changed={config}");
    let contents = std::fs::read_to_string(&config).unwrap_or_default();
    for key in ["SSID", "PASSWORD"] {
        let own = format!("THUMBOS_WIFI_{key}");
        println!("cargo:rerun-if-env-changed={own}");
        let value = std::env::var(&own)
            .ok()
            .or_else(|| {
                ["THUMBOS", "MINIFRAMEWORK", "MASTOMINI"]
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
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join(key);
        std::fs::write(path, value).unwrap();
    }
}
