use crate::{clip, Result, Scope};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn clock(t: u64) -> Result<()> {
    if !(1767225600..4102444800).contains(&t) {
        return Err("Waiting for a valid clock".into());
    }
    Ok(())
}
pub fn year(t: u64) -> u64 {
    let mut days = t / 86400;
    for y in 1970..2100 {
        let n = if y % 4 == 0 { 366 } else { 365 };
        if days < n {
            return y;
        }
        days -= n;
    }
    2100
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Entry {
    pub at: u64,
    pub scope: Scope,
    pub kind: String,
    pub text: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Alarm {
    pub id: u64,
    pub scope: Scope,
    pub at: u64,
    pub every: u64,
    pub task: String,
    pub text: String,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Bill {
    pub year: u64,
    pub spent_nano: u64,
    pub calls: u64,
    pub pending: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    pub seq: u64,
    #[serde(default)]
    pub receipts: Vec<crate::runs::Receipt>,
    pub soul: String,
    pub entries: Vec<Entry>,
    pub alarms: Vec<Alarm>,
    pub next: u64,
    pub model: String,
    #[serde(default = "crate::engine::initial_peers")]
    pub peers: Vec<String>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            seq: 0,
            receipts: vec![],
            soul: include_str!("../SOUL.md").trim().into(),
            entries: vec![],
            alarms: vec![],
            next: 1,
            peers: crate::engine::initial_peers(),
            model: crate::router::MODELS[1].into(),
        }
    }
}
impl State {
    pub fn log(&mut self, scope: Scope, kind: &str, text: &str) {
        let group = |k: &str| match k {
            "memory" => 0,
            "inbox" => 1,
            "audit" => 2,
            _ => 3,
        };
        let cap = [64, 24, 16, 40][group(kind)];
        let same = |e: &&Entry| e.scope == scope && group(&e.kind) == group(kind);
        if self.entries.iter().filter(same).count() >= cap {
            if let Some(i) = self.entries.iter().position(|e| same(&e)) {
                self.entries.remove(i);
            }
        }
        self.entries.push(Entry {
            at: now(),
            scope,
            kind: kind.into(),
            text: clip(text, if kind == "audit" { 260 } else { 900 }),
        });
    }
    pub fn find(&self, scope: Scope, q: &str, n: usize) -> Vec<&Entry> {
        let query = q.trim().to_lowercase();
        let mut terms: Vec<_> = query.split_whitespace().take(12).collect();
        terms.sort_unstable();
        terms.dedup();
        let mut hits = Vec::new();
        for (i, e) in self.entries.iter().enumerate().rev() {
            if e.scope != scope || e.kind == "audit" {
                continue;
            }
            let line = e.text.to_lowercase();
            let hits_count = terms.iter().filter(|t| line.contains(**t)).count();
            if hits_count > 0 || terms.is_empty() {
                let score = hits_count * 4 + usize::from(line.contains(&query)) * 5;
                hits.push((score, i, e));
            }
        }
        hits.sort_by_key(|(score, i, _)| std::cmp::Reverse((*score, *i)));
        hits.into_iter().take(n).map(|(_, _, e)| e).collect()
    }
    pub fn schedule(
        &mut self,
        scope: Scope,
        task: &str,
        at: u64,
        every: u64,
        text: &str,
        now: u64,
    ) -> Result<u64> {
        clock(now)?;
        clock(at)?;
        if self.alarms.len() >= 24
            || at <= now
            || every != 0 && !(3600..=31536000).contains(&every)
            || text.trim().is_empty()
            || text.len() > 320
            || !matches!(task, "reminder" | "review" | "watch")
            || task == "watch" && scope != Scope::Ops
        {
            return Err("Use a future time, at most 24 tasks and at least one hour between repeats. Watch needs operations.".into());
        }
        let id = self.next;
        self.next += 1;
        self.alarms.push(Alarm {
            id,
            scope,
            at,
            every,
            task: task.into(),
            text: text.into(),
        });
        Ok(id)
    }
    pub fn take_due(&mut self, t: u64) -> Option<Alarm> {
        let i = self.alarms.iter().position(|a| a.at <= t)?;
        let mut a = self.alarms.remove(i);
        let task = a.clone();
        if let Some(skipped) = (t - a.at).checked_div(a.every) {
            a.at += (skipped + 1) * a.every;
            self.alarms.push(a);
        }
        Some(task)
    }
}

// Two alternating snapshots. A partial write never replaces the active slot.
pub struct Vault {
    pub state: State,
    dir: PathBuf,
}
fn read(path: &Path) -> Option<State> {
    if fs::metadata(path).ok()?.len() > 1_800_000 {
        return None;
    }
    let b = fs::read(path).ok()?;
    let digest = b.get(..32)?;
    let data = &b[32..];
    if digest != &Sha256::digest(data)[..] {
        return None;
    }
    serde_json::from_slice(data).ok()
}
impl Vault {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).map_err(|_| "Cannot open data directory")?;
        let paths = [dir.join("tsuku0"), dir.join("tsuku1")];
        let best = paths.iter().filter_map(|p| read(p)).max_by_key(|s| s.seq);
        let existed = paths.iter().any(|p| p.exists());
        if best.is_none() && existed {
            return Err("State unreadable. Restore a snapshot.".into());
        }
        let mut vault = Self {
            state: best.unwrap_or_default(),
            dir: dir.into(),
        };
        if !existed {
            vault.save()?;
        }
        Ok(vault)
    }
    pub fn save(&mut self) -> Result<()> {
        let seq = self
            .state
            .seq
            .checked_add(1)
            .ok_or("Storage counter exhausted")?;
        self.state.seq = seq;
        let result = self.write(seq);
        if result.is_err() {
            self.state.seq -= 1;
        }
        result
    }
    fn write(&self, seq: u64) -> Result<()> {
        let path = self.dir.join(format!("tsuku{}", seq % 2));
        let bytes = serde_json::to_vec(&self.state).map_err(|_| "Invalid state")?;
        if bytes.len() > 1_799_968 {
            return Err("State full".into());
        }
        let mut f = fs::File::create(&path).map_err(|_| "Storage unavailable")?;
        f.write_all(&Sha256::digest(&bytes))
            .and_then(|_| f.write_all(&bytes))
            .and_then(|_| f.sync_all())
            .map_err(|_| "Storage write failed")?;
        drop(f);
        if read(&path).map(|v| v.seq) != Some(seq) {
            return Err("Storage verification failed".into());
        }
        Ok(())
    }
    pub fn commit<T>(&mut self, change: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let old = self.state.clone();
        let r = change(&mut self.state).and_then(|v| self.save().map(|_| v));
        if r.is_err() {
            self.state = old;
        }
        r
    }
}
