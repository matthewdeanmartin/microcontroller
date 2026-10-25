//! Every message the tracker sends, accepts or stores. Tags are protobuf
//! field numbers and CBOR integer keys: add new fields with new numbers,
//! never renumber (the journal on the card is protobuf).
use miniframework::message;

message! {
    /// A comment, an occurrence (a repeat report of the same fingerprint) or
    /// an event (state, label or assignee change).
    pub struct Comment {
        1 at: u64,
        /// A token's name, or `admin`.
        2 author: String,
        /// `comment`, `occurrence` or `event`.
        3 kind: String,
        4 body: String,
    }
}

message! {
    pub struct Issue {
        1 id: u32,
        2 title: String,
        /// Markdown.
        3 body: String,
        /// `open` or `closed`.
        4 state: String,
        /// When closed: `fixed`, `wontfix`, `duplicate` or `stale`.
        5 resolution: String,
        6 labels: Vec<String>,
        7 assignee: String,
        /// `p0` (drop everything) to `p3`, or "" (unset).
        8 priority: String,
        /// Who filed it: a token's name, or `admin`.
        9 reporter: String,
        /// Unix ms.
        10 created: u64,
        11 updated: u64,
        12 closed: u64,
        /// The reporter's dedup key: filing the same one again is a repeat
        /// of this issue, not a new one.
        13 fingerprint: String,
        /// Reports, the first included.
        14 count: u32,
        15 first_seen: u64,
        16 last_seen: u64,
        17 comments: Vec<Comment>,
    }
}

message! {
    /// An issue in a list: no body or comments.
    pub struct IssueSummary {
        1 id: u32,
        2 title: String,
        3 state: String,
        4 resolution: String,
        5 labels: Vec<String>,
        6 assignee: String,
        7 priority: String,
        8 reporter: String,
        9 created: u64,
        10 updated: u64,
        11 fingerprint: String,
        12 count: u32,
        13 last_seen: u64,
        14 comments: u32,
    }
}

message! {
    pub struct IssueList {
        1 issues: Vec<IssueSummary>,
        /// Matches before `limit` and `offset`.
        2 total: u32,
    }
}

message! {
    /// `POST /api/v1/issues`.
    pub struct NewIssue {
        1 title: String,
        2 body: String,
        3 labels: Vec<String>,
        4 assignee: String,
        5 priority: String,
        /// Optional dedup key, e.g. `gamematcher.local|crash`.
        6 fingerprint: String,
    }
}

message! {
    /// The answer to a filing.
    pub struct Filed {
        1 id: u32,
        /// The fingerprint matched an existing issue.
        2 deduped: bool,
        /// That issue was closed and is open again.
        3 reopened: bool,
        4 count: u32,
        5 state: String,
    }
}

message! {
    /// `PATCH /api/v1/issues/{id}`: only the fields present change.
    pub struct IssuePatch {
        1 title: Option<String>,
        2 state: Option<String>,
        3 resolution: Option<String>,
        4 labels: Option<Vec<String>>,
        5 assignee: Option<String>,
        6 priority: Option<String>,
        /// Added as a comment with the change.
        7 comment: Option<String>,
    }
}

message! {
    /// `GET /api/v1/ota`: can this board update over the network, and how
    /// did the last attempt go.
    pub struct OtaStatus {
        1 available: bool,
        /// Why not, when not.
        2 reason: String,
        /// The running app slot (`ota_0`).
        3 running: String,
        /// The running image is new and not yet kept (first minute).
        4 trial: bool,
        5 version: String,
        6 last: String,
    }
}

message! {
    /// `POST /api/v1/import`: what an export put back.
    pub struct Imported {
        1 added: u32,
        /// Already here (same id): left alone.
        2 skipped: u32,
    }
}

message! {
    pub struct OtaInstalled {
        1 version: String,
        2 restarting: bool,
    }
}

message! {
    /// `GET /api/v1/whoami`: who the bearer is.
    pub struct Whoami {
        /// A token's name, or `admin`.
        1 name: String,
        /// `report`, `triage` or `admin`.
        2 scope: String,
    }
}

message! {
    pub struct NewComment {
        1 body: String,
    }
}

message! {
    pub struct LabelCount {
        1 label: String,
        2 open: u32,
        3 total: u32,
    }
}

message! {
    pub struct LabelList {
        1 labels: Vec<LabelCount>,
    }
}

message! {
    pub struct Token {
        1 id: u32,
        2 name: String,
        /// `report` (file and comment) or `triage` (also change issues).
        3 scope: String,
        4 created: u64,
        /// The first characters, to tell tokens apart.
        5 prefix: String,
        6 last_used: u64,
    }
}

message! {
    pub struct TokenList {
        1 tokens: Vec<Token>,
    }
}

message! {
    pub struct NewToken {
        1 name: String,
        2 scope: String,
    }
}

message! {
    /// The secret is shown once, here.
    pub struct TokenCreated {
        1 token: Token,
        2 secret: String,
    }
}

message! {
    pub struct StoredToken {
        1 id: u32,
        2 name: String,
        3 scope: String,
        4 created: u64,
        5 prefix: String,
        /// SHA-256 of the secret, hex.
        6 hash: String,
    }
}

message! {
    pub struct StoredTokens {
        1 tokens: Vec<StoredToken>,
        2 next_id: u32,
    }
}

message! {
    /// Every issue at one moment: the journal starts again after it.
    pub struct Snapshot {
        1 issues: Vec<Issue>,
        2 next_id: u32,
    }
}
