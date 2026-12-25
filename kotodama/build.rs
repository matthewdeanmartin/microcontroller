fn main() {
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
    println!("cargo:rustc-env=KOTO_ETAG={crc:x}");
}
