//! The issues and the rules for changing them. Nothing here knows who the
//! reporters are: SRE findings, a board's own bug reports and a person's
//! to-do look the same (title, body, labels, an optional fingerprint).
//!
//! - **Dedup:** filing a fingerprint that an issue already has is a repeat:
//!   the count and `last_seen` move, a short occurrence comment is added (at
//!   most one an hour), and a closed issue reopens unless it was closed as
//!   `wontfix` or `duplicate`.
//! - Every change is journaled before it is answered; a failed write turns
//!   the tracker read-only (503) rather than answering with lost data.
use crate::messages::*;
use crate::store::Store;
use miniframework::ApiError;
use std::collections::BTreeMap;

const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 16 * 1024;
const MAX_COMMENT: usize = 4 * 1024;
const MAX_LABELS: usize = 16;
const MAX_COMMENTS: usize = 200;
const OCCURRENCE_EVERY_MS: u64 = 3_600_000;
pub const RESOLUTIONS: [&str; 4] = ["fixed", "wontfix", "duplicate", "stale"];
const PRIORITIES: [&str; 5] = ["", "p0", "p1", "p2", "p3"];

pub struct Tracker {
    issues: BTreeMap<u32, Issue>,
    next_id: u32,
    store: Store,
    /// Set by the first failed write.
    pub read_only: Option<String>,
}

fn bad(message: impl Into<String>) -> ApiError {
    ApiError::bad_request(message)
}

fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

fn check_labels(labels: &[String]) -> Result<Vec<String>, ApiError> {
    if labels.len() > MAX_LABELS {
        return Err(bad(format!("at most {MAX_LABELS} labels")));
    }
    let mut out: Vec<String> = Vec::new();
    for l in labels {
        let l = l.trim().to_ascii_lowercase();
        let ok = !l.is_empty()
            && l.len() <= 64
            && l.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c));
        if !ok {
            return Err(bad(format!("label {l:?}: 1 to 64 of a-z 0-9 - _ . : /")));
        }
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out.sort();
    Ok(out)
}

fn check_priority(p: &str) -> Result<String, ApiError> {
    let p = p.trim().to_ascii_lowercase();
    if PRIORITIES.contains(&p.as_str()) {
        Ok(p)
    } else {
        Err(bad("priority is p0, p1, p2, p3 or empty"))
    }
}

fn summary(i: &Issue) -> IssueSummary {
    IssueSummary {
        id: i.id,
        title: i.title.clone(),
        state: i.state.clone(),
        resolution: i.resolution.clone(),
        labels: i.labels.clone(),
        assignee: i.assignee.clone(),
        priority: i.priority.clone(),
        reporter: i.reporter.clone(),
        created: i.created,
        updated: i.updated,
        fingerprint: i.fingerprint.clone(),
        count: i.count,
        last_seen: i.last_seen,
        comments: i.comments.iter().filter(|c| c.kind == "comment").count() as u32,
    }
}

fn push_comment(issue: &mut Issue, c: Comment) {
    issue.comments.push(c);
    // Occurrences go first when full: they repeat; people's words do not.
    while issue.comments.len() > MAX_COMMENTS {
        let i = issue
            .comments
            .iter()
            .position(|c| c.kind == "occurrence")
            .unwrap_or(0);
        issue.comments.remove(i);
    }
}

/// What to list.
#[derive(Default)]
pub struct Filter {
    /// `open` (default), `closed` or `all`.
    pub state: String,
    /// Every one must be present.
    pub labels: Vec<String>,
    pub assignee: Option<String>,
    pub priority: Option<String>,
    pub fingerprint: Option<String>,
    /// Case-insensitive, in the title or body.
    pub q: Option<String>,
    pub limit: usize,
    pub offset: usize,
}

impl Tracker {
    pub fn open(store: Store, issues: BTreeMap<u32, Issue>, next_id: u32) -> Self {
        Self {
            issues,
            next_id: next_id.max(1),
            store,
            read_only: None,
        }
    }

    fn commit(&mut self, issue: Issue) -> Result<(), ApiError> {
        if let Some(why) = &self.read_only {
            return Err(ApiError::new(
                503,
                "read_only",
                format!("The tracker is read-only: {why}"),
            ));
        }
        if let Err(e) = self.store.append(&issue) {
            let why = format!("storage write failed ({e})");
            log::error!("{why}");
            self.read_only = Some(why.clone());
            return Err(ApiError::new(503, "storage_failed", why));
        }
        self.issues.insert(issue.id, issue);
        if self.store.needs_compaction() {
            if let Err(e) = self.store.compact(&self.issues, self.next_id) {
                // The journal still holds everything; compaction can wait.
                log::warn!("compaction failed: {e}");
            }
        }
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&Issue> {
        self.issues.get(&id)
    }

    pub fn journal_bytes(&self) -> u64 {
        self.store.journal_bytes()
    }

    pub fn counts(&self) -> (usize, usize) {
        let open = self.issues.values().filter(|i| i.state == "open").count();
        (open, self.issues.len())
    }

    pub fn file(&mut self, new: NewIssue, who: &str, now: u64) -> Result<Filed, ApiError> {
        let title = new.title.trim();
        if title.is_empty() || title.len() > MAX_TITLE {
            return Err(bad(format!("title: 1 to {MAX_TITLE} bytes")));
        }
        if new.body.len() > MAX_BODY {
            return Err(bad(format!("body: at most {MAX_BODY} bytes")));
        }
        let fingerprint = new.fingerprint.trim();
        if fingerprint.len() > 200 {
            return Err(bad("fingerprint: at most 200 bytes"));
        }
        let labels = check_labels(&new.labels)?;
        let priority = check_priority(&new.priority)?;
        let existing = (!fingerprint.is_empty())
            .then(|| {
                self.issues
                    .values()
                    .filter(|i| i.fingerprint == fingerprint)
                    .max_by_key(|i| i.id)
                    .map(|i| i.id)
            })
            .flatten();
        if let Some(id) = existing {
            let mut issue = self.issues[&id].clone();
            issue.count = issue.count.saturating_add(1);
            issue.last_seen = now;
            issue.updated = now;
            let reopened = issue.state == "closed"
                && !matches!(issue.resolution.as_str(), "wontfix" | "duplicate");
            if reopened {
                issue.state = "open".into();
                let body = format!(
                    "Reopened: reported again after it was closed as {}.",
                    issue.resolution
                );
                push_comment(
                    &mut issue,
                    Comment {
                        at: now,
                        author: who.into(),
                        kind: "event".into(),
                        body,
                    },
                );
                issue.resolution.clear();
                issue.closed = 0;
            }
            let last = issue
                .comments
                .iter()
                .rev()
                .find(|c| c.kind == "occurrence")
                .map_or(0, |c| c.at);
            if reopened || now.saturating_sub(last) >= OCCURRENCE_EVERY_MS {
                let mut body = format!("Seen again ({} reports). {}", issue.count, title);
                if !new.body.is_empty() {
                    body = format!("{body}\n\n{}", cut(&new.body, MAX_COMMENT));
                }
                push_comment(
                    &mut issue,
                    Comment {
                        at: now,
                        author: who.into(),
                        kind: "occurrence".into(),
                        body,
                    },
                );
            }
            for l in labels {
                if !issue.labels.contains(&l) {
                    issue.labels.push(l);
                }
            }
            issue.labels.sort();
            let filed = Filed {
                id,
                deduped: true,
                reopened,
                count: issue.count,
                state: issue.state.clone(),
            };
            self.commit(issue)?;
            return Ok(filed);
        }
        let id = self.next_id;
        let issue = Issue {
            id,
            title: title.into(),
            body: new.body,
            state: "open".into(),
            labels,
            assignee: new.assignee.trim().into(),
            priority,
            reporter: who.into(),
            created: now,
            updated: now,
            fingerprint: fingerprint.into(),
            count: 1,
            first_seen: now,
            last_seen: now,
            ..Default::default()
        };
        self.next_id += 1;
        self.commit(issue)?;
        Ok(Filed {
            id,
            deduped: false,
            reopened: false,
            count: 1,
            state: "open".into(),
        })
    }

    pub fn patch(
        &mut self,
        id: u32,
        p: IssuePatch,
        who: &str,
        now: u64,
    ) -> Result<Issue, ApiError> {
        let mut issue = self
            .issues
            .get(&id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("No such issue"))?;
        let mut changes = Vec::new();
        if let Some(t) = p.title {
            let t = t.trim().to_string();
            if t.is_empty() || t.len() > MAX_TITLE {
                return Err(bad(format!("title: 1 to {MAX_TITLE} bytes")));
            }
            if t != issue.title {
                changes.push("retitled".to_string());
                issue.title = t;
            }
        }
        if let Some(l) = p.labels {
            let l = check_labels(&l)?;
            if l != issue.labels {
                changes.push(format!(
                    "labels: {}",
                    if l.is_empty() {
                        "none".into()
                    } else {
                        l.join(", ")
                    }
                ));
                issue.labels = l;
            }
        }
        if let Some(a) = p.assignee {
            let a = a.trim().to_string();
            if a != issue.assignee {
                changes.push(if a.is_empty() {
                    "unassigned".into()
                } else {
                    format!("assigned to {a}")
                });
                issue.assignee = a;
            }
        }
        if let Some(pr) = p.priority {
            let pr = check_priority(&pr)?;
            if pr != issue.priority {
                changes.push(format!(
                    "priority: {}",
                    if pr.is_empty() { "none" } else { &pr }
                ));
                issue.priority = pr;
            }
        }
        match p.state.as_deref() {
            None => {}
            Some("closed") => {
                let resolution = p.resolution.clone().unwrap_or_else(|| "fixed".into());
                if !RESOLUTIONS.contains(&resolution.as_str()) {
                    return Err(bad("resolution is fixed, wontfix, duplicate or stale"));
                }
                if issue.state != "closed" || issue.resolution != resolution {
                    changes.push(format!("closed ({resolution})"));
                    issue.state = "closed".into();
                    issue.resolution = resolution;
                    issue.closed = now;
                }
            }
            Some("open") => {
                if issue.state != "open" {
                    changes.push("reopened".into());
                    issue.state = "open".into();
                    issue.resolution.clear();
                    issue.closed = 0;
                }
            }
            Some(_) => return Err(bad("state is open or closed")),
        }
        if !changes.is_empty() {
            push_comment(
                &mut issue,
                Comment {
                    at: now,
                    author: who.into(),
                    kind: "event".into(),
                    body: changes.join("; "),
                },
            );
        }
        if let Some(c) = p.comment.filter(|c| !c.trim().is_empty()) {
            if c.len() > MAX_COMMENT {
                return Err(bad(format!("comment: at most {MAX_COMMENT} bytes")));
            }
            push_comment(
                &mut issue,
                Comment {
                    at: now,
                    author: who.into(),
                    kind: "comment".into(),
                    body: c,
                },
            );
        }
        issue.updated = now;
        self.commit(issue.clone())?;
        Ok(issue)
    }

    pub fn comment(&mut self, id: u32, body: &str, who: &str, now: u64) -> Result<Issue, ApiError> {
        if body.trim().is_empty() || body.len() > MAX_COMMENT {
            return Err(bad(format!("body: 1 to {MAX_COMMENT} bytes")));
        }
        self.patch(
            id,
            IssuePatch {
                comment: Some(body.into()),
                ..Default::default()
            },
            who,
            now,
        )
    }

    pub fn list(&self, f: &Filter) -> IssueList {
        let q = f.q.as_ref().map(|q| q.to_lowercase());
        let mut hits: Vec<&Issue> = self
            .issues
            .values()
            .filter(|i| match f.state.as_str() {
                "all" => true,
                "closed" => i.state == "closed",
                _ => i.state == "open",
            })
            .filter(|i| f.labels.iter().all(|l| i.labels.contains(l)))
            .filter(|i| f.assignee.as_ref().is_none_or(|a| &i.assignee == a))
            .filter(|i| f.priority.as_ref().is_none_or(|p| &i.priority == p))
            .filter(|i| f.fingerprint.as_ref().is_none_or(|fp| &i.fingerprint == fp))
            .filter(|i| {
                q.as_ref().is_none_or(|q| {
                    i.title.to_lowercase().contains(q) || i.body.to_lowercase().contains(q)
                })
            })
            .collect();
        hits.sort_by_key(|i| std::cmp::Reverse((i.updated.max(i.last_seen), i.id)));
        IssueList {
            total: hits.len() as u32,
            issues: hits
                .into_iter()
                .skip(f.offset)
                .take(f.limit.max(1))
                .map(summary)
                .collect(),
        }
    }

    pub fn labels(&self) -> LabelList {
        let mut counts: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for i in self.issues.values() {
            for l in &i.labels {
                let c = counts.entry(l).or_default();
                c.1 += 1;
                c.0 += u32::from(i.state == "open");
            }
        }
        LabelList {
            labels: counts
                .into_iter()
                .map(|(l, (open, total))| LabelCount {
                    label: l.into(),
                    open,
                    total,
                })
                .collect(),
        }
    }

    /// Puts back an exported issue (a backup, or a move to a new board)
    /// under its own id. An id already here is left alone: importing the
    /// same export twice changes nothing. Returns whether it was added.
    pub fn restore(&mut self, issue: Issue) -> Result<bool, ApiError> {
        if issue.id == 0 || issue.title.is_empty() {
            return Err(bad("an exported issue needs an id and a title"));
        }
        if self.issues.contains_key(&issue.id) {
            return Ok(false);
        }
        self.next_id = self.next_id.max(issue.id + 1);
        self.commit(issue)?;
        Ok(true)
    }

    pub fn all(&self) -> impl Iterator<Item = &Issue> {
        self.issues.values()
    }
}
