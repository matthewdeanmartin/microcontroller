use hmac::{Hmac, Mac};
use pbkdf2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Pbkdf2,
};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, sync::Mutex};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn address(input: &str) -> Option<String> {
    let input = input.trim();
    let (local, domain) = input.split_once('@').unwrap_or((input, "home.local"));
    let atom = |c: u8| c.is_ascii_alphanumeric() || b"._-".contains(&c);
    (local.len() + 1 + domain.len() <= 254
        && !local.is_empty()
        && !domain.is_empty()
        && local.bytes().all(atom)
        && domain.bytes().all(atom))
    .then(|| {
        format!(
            "{}@{}",
            local.to_ascii_lowercase(),
            domain.to_ascii_lowercase()
        )
    })
}
pub fn household_address(input: &str) -> Option<String> {
    address(input).filter(|id| id.ends_with("@home.local"))
}
pub fn password_long_enough(password: &str) -> bool {
    password.chars().nth(3).is_some()
}
pub struct Accounts {
    dir: PathBuf,
    cache_key: [u8; 32],
    recent: Mutex<VecDeque<[u8; 32]>>,
}
impl Accounts {
    // The owner file publishes identity and verifier together. An interrupted
    // write to owner.tmp is safe to overwrite on the next setup attempt.
    fn owner(&self) -> io::Result<Option<(String, String)>> {
        let record = match fs::read_to_string(self.dir.join("owner")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let (id, hash) = record.split_once('\n').ok_or(io::ErrorKind::InvalidData)?;
        if address(id).as_deref() != Some(id) || PasswordHash::new(hash).is_err() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some((id.into(), hash.into())))
    }
    pub fn has_owner(&self) -> io::Result<bool> {
        Ok(self.owner()?.is_some())
    }
    // Called under the web handler's provisioning lock. The running server
    // holds the exclusive mail journal lock for this volume.
    pub(crate) fn provision(&self, id: &str, password: &str) -> io::Result<()> {
        use std::io::Write;
        let id = household_address(id).ok_or(io::ErrorKind::InvalidInput)?;
        if self.has_owner()? || self.lookup(&id)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let verifier = Self::verifier(password, pbkdf2::Params::default())?;
        let pending = self.dir.join("owner.tmp");
        let mut f = fs::File::create(&pending)?;
        write!(f, "{id}\n{verifier}")?;
        f.sync_all()?;
        drop(f);
        fs::rename(pending, self.dir.join("owner"))?;
        self.remember(self.login_mac(&id, &verifier, password.as_bytes()));
        Ok(())
    }
    pub fn open(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut cache_key = [0; 32];
        OsRng
            .try_fill_bytes(&mut cache_key)
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            dir: dir.to_owned(),
            cache_key,
            recent: Mutex::default(),
        })
    }
    fn path(&self, id: &str) -> PathBuf {
        self.dir
            .join(format!("{:x}", Sha256::digest(id.as_bytes())))
    }
    pub fn add(&self, id: &str, password: &str) -> io::Result<()> {
        self.create(id, password, pbkdf2::Params::default())
    }
    /// A machine-generated 256-bit secret can use a cheaper verifier on the S3.
    pub fn add_generated(&self, id: &str) -> io::Result<String> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
        use rand_core::RngCore;
        let mut bytes = [0; 32];
        OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let password = URL_SAFE_NO_PAD.encode(bytes);
        self.create(
            id,
            &password,
            pbkdf2::Params {
                rounds: 1000,
                output_length: 32,
            },
        )?;
        Ok(password)
    }
    fn create(&self, id: &str, password: &str, params: pbkdf2::Params) -> io::Result<()> {
        use std::io::Write;
        let id = household_address(id).ok_or(io::ErrorKind::InvalidInput)?;
        if self.lookup(&id)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let verifier = Self::verifier(password, params)?;
        self.record_name(&id)?;
        let mut f = fs::File::create_new(self.path(&id))?;
        f.write_all(verifier.as_bytes())?;
        f.sync_all()
    }
    pub(crate) fn record_name(&self, id: &str) -> io::Result<()> {
        let dir = self.dir.join("names");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{:x}", Sha256::digest(id.as_bytes())));
        if !path.exists() {
            fs::write(path, id)?;
        }
        Ok(())
    }
    pub(crate) fn directory(&self, mut names: Vec<String>) -> io::Result<Vec<String>> {
        if let Some((owner, _)) = self.owner()? {
            names.push(owner);
        }
        match fs::read_dir(self.dir.join("names")) {
            Ok(files) => {
                for f in files {
                    names.push(fs::read_to_string(f?.path())?);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        names.sort();
        names.dedup();
        names.retain(|n| self.exists(n));
        Ok(names)
    }
    fn verifier(password: &str, params: pbkdf2::Params) -> io::Result<String> {
        if !password_long_enough(password) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let verifier = Pbkdf2
            .hash_password_customized(
                password.as_bytes(),
                None,
                None,
                params,
                &SaltString::generate(&mut OsRng),
            )
            .map_err(|e| io::Error::other(e.to_string()))?
            .to_string();
        Ok(verifier)
    }
    fn lookup(&self, input: &str) -> io::Result<Option<String>> {
        let Some(id) = address(input) else {
            return Ok(None);
        };
        let owner = self.owner()?;
        let present = |id: &str| -> io::Result<bool> {
            Ok(owner.as_ref().is_some_and(|(o, _)| o == id) || self.path(id).try_exists()?)
        };
        if present(&id)? {
            return Ok(Some(id));
        }
        // Old journal envelopes and password files keep their original identity.
        if let Some(name) = id
            .strip_suffix("@home.local")
            .or_else(|| id.strip_suffix("@homemail.local"))
        {
            for domain in ["home.local", "home.test", "homemail.local"] {
                let legacy = format!("{name}@{domain}");
                if present(&legacy)? {
                    return Ok(Some(legacy));
                }
            }
        }
        Ok(None)
    }
    pub fn resolve(&self, id: &str) -> Option<String> {
        self.lookup(id).ok().flatten()
    }
    pub fn exists(&self, id: &str) -> bool {
        self.resolve(id).is_some()
    }
    // A changed on-disk verifier or a reboot invalidates prior successful logins.
    fn login_mac(&self, id: &str, verifier: &str, password: &[u8]) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.cache_key).expect("fixed HMAC key");
        for field in [id.as_bytes(), verifier.as_bytes(), password] {
            mac.update(&(field.len() as u64).to_be_bytes());
            mac.update(field)
        }
        mac
    }
    fn remember(&self, mac: Hmac<Sha256>) {
        let mut recent = self.recent.lock().unwrap();
        if recent.len() == 16 {
            recent.pop_front();
        }
        recent.push_back(mac.finalize().into_bytes().into());
    }
    pub fn verify(&self, id: &str, password: &[u8]) -> bool {
        let Some(id) = self.resolve(id) else {
            return false;
        };
        let verifier = self
            .owner()
            .ok()
            .flatten()
            .filter(|(owner, _)| owner == &id)
            .map(|(_, hash)| hash)
            .or_else(|| fs::read_to_string(self.path(&id)).ok());
        verifier.is_some_and(|s| {
            let mac = self.login_mac(&id, &s, password);
            if self
                .recent
                .lock()
                .unwrap()
                .iter()
                .any(|tag| mac.clone().verify_slice(tag).is_ok())
            {
                return true;
            }
            if PasswordHash::new(&s)
                .is_ok_and(|hash| Pbkdf2.verify_password(password, &hash).is_ok())
            {
                self.remember(mac);
                true
            } else {
                false
            }
        })
    }
    pub(crate) fn authenticate_plain(&self, data: &[u8]) -> Option<String> {
        let mut fields = data.split(|b| *b == 0);
        let authorization = fields.next()?;
        let id = self.resolve(std::str::from_utf8(fields.next()?).ok()?)?;
        let password = fields.next()?;
        (fields.next().is_none()
            && (authorization.is_empty()
                || self
                    .resolve(std::str::from_utf8(authorization).ok()?)
                    .as_ref()
                    == Some(&id))
            && self.verify(&id, password))
        .then_some(id)
    }
}
