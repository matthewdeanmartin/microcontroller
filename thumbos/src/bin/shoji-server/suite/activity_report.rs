//! A reviewed export contains counts and anonymous labels only. Nothing is uploaded.
use super::*;
use std::collections::{BTreeMap, HashSet};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn parse_date(v: &Value) -> Option<i64> {
    OffsetDateTime::parse(txt(v, "created_at"), &Rfc3339)
        .ok()
        .map(|d| d.unix_timestamp())
}
pub(in crate::suite) fn fetch(a: &mut Api, id: &str, hours: i64) -> Result<Value> {
    let target = enc(id);
    let rel = a.get(&format!("/api/v1/accounts/relationships?id%5B%5D={target}"))?;
    if !items(&rel)
        .iter()
        .any(|r| txt(r, "id") == id && r["following"] == true)
    {
        return Err("A following account is required for a private activity report.".into());
    }
    let since = OffsetDateTime::now_utc().unix_timestamp() - hours * 3600;
    let mut cursor = String::new();
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    let mut complete = false;
    let mut invalid = false;
    for _ in 0..64 {
        let data = a.get(&format!(
            "/api/v1/accounts/{target}/statuses?limit=20&exclude_reblogs=true{cursor}"
        ))?;
        let page = data.as_array().ok_or("Invalid activity response")?;
        if page.is_empty() {
            complete = true;
            break;
        }
        for p in page {
            if txt(&p["account"], "id") != id
                || p["reblog"].is_object()
                || txt(p, "visibility") == "direct"
                || !items(&p["filtered"]).is_empty()
            {
                continue;
            }
            let Some(at) = parse_date(p) else {
                invalid = true;
                continue;
            };
            if at < since {
                complete = true;
                continue;
            }
            if !seen.insert(txt(p, "id").to_owned()) {
                continue;
            }
            let text = if p["sensitive"] == true || !txt(p, "spoiler_text").is_empty() {
                String::new()
            } else {
                plain(txt(p, "content"))
            };
            rows.push((at, !p["in_reply_to_id"].is_null(), text));
        }
        if complete {
            break;
        }
        let last = txt(page.last().unwrap(), "id");
        let next = format!("&max_id={}", enc(last));
        if last.is_empty() || cursor == next {
            break;
        }
        cursor = next;
    }
    Ok(summary(rows, complete && !invalid, hours))
}
fn summary(mut rows: Vec<(i64, bool, String)>, complete: bool, hours: i64) -> Value {
    rows.sort_by_key(|r| r.0);
    let mut buckets = BTreeMap::new();
    let mut labels = BTreeMap::new();
    let mut open = BTreeMap::new();
    let mut transitions = vec![];
    let mut headlines = 0;
    let mut incidents = 0;
    for (at, reply, body) in &rows {
        let b = buckets.entry(at.div_euclid(3600) * 3600).or_insert([0, 0]);
        b[usize::from(*reply)] += 1;
        if !reply {
            headlines += 1;
        }
        let lower = body.to_lowercase();
        let opening = lower.starts_with("unreachable from sre");
        let restored = lower.starts_with("reachability restored after");
        let mut legacy = false;
        if opening {
            incidents += 1;
        }
        let list = if opening || restored {
            lower.split_once(':').map(|(_, s)| s)
        } else if let Some((_, s)) = lower.split_once("reachability restored:") {
            Some(s.split('.').next().unwrap_or(""))
        } else if lower.contains(" down") && *reply {
            legacy = true;
            lower.split_whitespace().next()
        } else {
            None
        };
        if let Some(names) = list {
            for n in names.trim_end_matches('.').split(',').take(12) {
                let key = n.trim().trim_end_matches(".local");
                if key.is_empty() {
                    continue;
                }
                let next = labels.len() + 1;
                let label = *labels.entry(key.to_owned()).or_insert(next);
                let duration = if opening || legacy {
                    if legacy && !open.contains_key(&label) {
                        incidents += 1;
                    }
                    open.entry(label).or_insert(*at);
                    None
                } else {
                    open.remove(&label).map(|start| (at - start) / 60)
                };
                transitions.push(json!({"board":label,"hour_utc":at.div_euclid(3600)*3600,"reason":if opening||legacy{"unreachable"}else{"restored"},"duration_minutes":duration}));
            }
        }
    }
    json!({"hours":hours,"boundary_reached":complete,"total":rows.len(),"headlines":headlines,"replies":rows.len()-headlines,"identified_incidents":incidents,"hourly_headlines_replies":buckets,"transitions":transitions})
}
fn stamp(t: i64) -> String {
    OffsetDateTime::from_unix_timestamp(t)
        .map(|d| format!("{} {:02}:00 UTC", d.date(), d.hour()))
        .unwrap_or_default()
}
pub(super) fn review(ui: &mut Ui, v: &Value) {
    if let Some(hours) = v["hourly_headlines_replies"].as_object() {
        section(ui, "Posts by hour");
        let peak = hours
            .values()
            .map(|n| n[0].as_u64().unwrap_or(0) + n[1].as_u64().unwrap_or(0))
            .max()
            .unwrap_or(1)
            .max(1);
        for (hour, n) in hours.iter().rev() {
            let total = n[0].as_u64().unwrap_or(0) + n[1].as_u64().unwrap_or(0);
            ui.label(format!(
                "{}   ·   {} headlines   ·   {} replies",
                stamp(hour.parse().unwrap_or_default()),
                n[0],
                n[1]
            ));
            ui.add(
                egui::ProgressBar::new(total as f32 / peak as f32).text(format!("{total} posts")),
            );
        }
    }
    if !items(&v["transitions"]).is_empty() {
        section(ui, "Incident history");
        for r in items(&v["transitions"]).iter().rev() {
            let duration = r["duration_minutes"]
                .as_i64()
                .map(|n| format!(" after {n} min"))
                .unwrap_or_default();
            ui.label(format!(
                "{}   ·   Board {}   ·   {}{duration}",
                stamp(r["hour_utc"].as_i64().unwrap_or_default()),
                r["board"],
                txt(r, "reason")
            ));
        }
    }
}
#[test]
fn activity_is_anonymous() {
    let mut rows = vec![];
    for i in 0..3 {
        rows.push((
            i * 3600,
            false,
            "Unreachable from SRE after three checks: private.local.".into(),
        ));
        rows.push((i * 3600 + 30, true, "extra confidential".into()));
        rows.push((
            i * 3600 + 600,
            true,
            "Reachability restored after 10 min: private.local.".into(),
        ));
    }
    let v = summary(rows, true, 24);
    assert_eq!(v["total"], 9);
    assert_eq!(v["headlines"], 3);
    assert_eq!(v["replies"], 6);
    assert_eq!(v["identified_incidents"], 3);
    assert_eq!(v["transitions"][1]["duration_minutes"], 10);
    assert!(!v.to_string().contains("private"));
    assert!(!v.to_string().contains("confidential"));
}
