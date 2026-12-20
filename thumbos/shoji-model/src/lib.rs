//! Shoji/1. The display owns geometry and selection; the application owns commands and state.
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;
pub const CHUNK: usize = 48 * 1024;
pub const PAGE: usize = 64;
pub const PORT: u16 = 3110;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Event {
    pub op: String,
    pub name: String,
    pub value: String,
    pub size: u64,
}
impl Event {
    pub fn new(op: &str) -> Self {
        Self {
            op: op.into(),
            ..Self::default()
        }
    }
    pub fn item(op: &str, name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::new(op)
        }
    }
    pub fn with(mut self, value: &str) -> Self {
        self.value = value.into();
        self
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Action {
    pub op: String,
    pub label: String,
    pub group: String,
    pub input: String,
    pub enabled: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Row {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revision: String,
    pub name: String,
    pub folder: bool,
    pub bytes: u64,
    pub modified: u64,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Disk {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_device: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sd: bool,
    pub mounted: bool,
    pub read_only: bool,
    pub capacity: u64,
    pub free: u64,
    pub scan: String,
    pub scanning: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct View {
    pub version: u8,
    pub title: String,
    pub path: String,
    pub breadcrumbs: Vec<String>,
    pub rows: Vec<Row>,
    pub actions: Vec<Action>,
    pub disk: Disk,
    pub page: usize,
    pub total: usize,
    pub filter: String,
    pub status: String,
    pub trash: bool,
    pub clipboard: String,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    View(Box<View>),
    Error {
        message: String,
    },
    Ack {
        offset: u64,
    },
    Chunk {
        data: String,
        offset: u64,
        done: bool,
    },
    Preview {
        name: String,
        text: String,
        truncated: bool,
    },
}
