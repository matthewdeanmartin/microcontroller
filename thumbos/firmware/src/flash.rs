//! FAT on the dedicated wear-levelled "thumb" partition. Never format at boot.
use esp_idf_sys as sys;
use std::{
    fs::{self, File},
    io::{Error, Result, Write},
    path::PathBuf,
};

pub fn mount() {
    let mut handle = -1;
    let config = sys::esp_vfs_fat_mount_config_t {
        format_if_mount_failed: false,
        max_files: 12,
        allocation_unit_size: 4096,
        ..Default::default()
    };
    unsafe {
        sys::esp!(sys::esp_vfs_fat_spiflash_mount_rw_wl(
            c"/ssd".as_ptr(),
            c"thumb".as_ptr(),
            &config,
            &mut handle
        ))
        .unwrap();
    }
}
pub fn space(root: &std::path::Path) -> Result<(u64, u64)> {
    let (mut total, mut free) = (0, 0);
    unsafe {
        sys::esp!(sys::esp_vfs_fat_info(
            if root.starts_with("/sd") {
                c"/sd"
            } else {
                c"/ssd"
            }
            .as_ptr(),
            &mut total,
            &mut free
        ))
        .map_err(Error::other)?;
    }
    Ok((total, free))
}
pub struct StagedFile {
    file: Option<File>,
    path: PathBuf,
}
impl StagedFile {
    pub fn new_in(dir: PathBuf) -> Result<Self> {
        let path = dir.join(format!("{:08x}.tmp", unsafe { sys::esp_random() }));
        let file = File::create_new(&path)?;
        Ok(Self {
            file: Some(file),
            path,
        })
    }
    pub fn as_file(&self) -> &File {
        self.file.as_ref().unwrap()
    }
    pub fn reopen_read_only(&mut self) -> Result<File> {
        drop(self.file.take());
        File::open(&self.path)
    }
    pub fn persist_noclobber(mut self, dest: PathBuf) -> Result<()> {
        drop(self.file.take());
        if dest.try_exists()? {
            return Err(Error::other("Name already exists"));
        }
        fs::rename(&self.path, dest)
    }
}
impl Write for StagedFile {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        self.file.as_mut().unwrap().write(b)
    }
    fn flush(&mut self) -> Result<()> {
        self.file.as_mut().unwrap().flush()
    }
}
impl Drop for StagedFile {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}
