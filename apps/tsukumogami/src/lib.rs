pub mod access;
#[cfg(target_os = "espidf")]
pub mod board;
pub mod engine;
pub mod gallary;
pub mod router;
pub mod runs;
pub mod state;
pub mod web;

pub type Result<T> = std::result::Result<T, String>;
#[derive(serde::Deserialize, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Personal,
    Ops,
}
pub fn clip(s: &str, bytes: usize) -> String {
    let mut n = bytes.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    s[..n].into()
}
