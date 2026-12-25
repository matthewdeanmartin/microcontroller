//! Curated plans shared by the browser and board-served Shoji forms.
use crate::{
    engine::{Job, Step},
    Result,
    Scope::{self, Ops, Personal},
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Recipe {
    pub id: &'static str,
    pub scope: Scope,
    pub name: &'static str,
    pub description: &'static str,
    pub field: &'static str,
    pub example: &'static str,
    pub cloud: bool,
    pub peer: bool,
}
macro_rules! task {
    ($id:literal,$scope:ident,$name:literal,$desc:literal,$field:literal,$example:literal,$cloud:literal,$peer:literal) => {
        Recipe {
            id: $id,
            scope: $scope,
            name: $name,
            description: $desc,
            field: $field,
            example: $example,
            cloud: $cloud,
            peer: $peer,
        }
    };
}
pub const RECIPES: &[Recipe] = &[
    task!(
        "today",
        Personal,
        "Catch me up",
        "See upcoming reminders and recent notes together.",
        "",
        "",
        false,
        false
    ),
    task!(
        "recall",
        Personal,
        "Find a detail",
        "Search earlier notes and conversations by topic.",
        "Words to look for",
        "passport renewal",
        false,
        false
    ),
    task!(
        "agenda",
        Personal,
        "Plan my next hour",
        "Turn reminders and a priority into a realistic hour.",
        "What matters most?",
        "Unpack and get ready for Monday",
        true,
        false
    ),
    task!(
        "meals",
        Personal,
        "Cook from the pantry",
        "Get a short dinner plan using the ingredients you have.",
        "Ingredients and constraints",
        "Chickpeas, spinach, rice · 20 minutes",
        true,
        false
    ),
    task!(
        "compare",
        Personal,
        "Help me decide",
        "Compare alternatives and suggest a low-risk next step.",
        "Options and priorities",
        "Repair or replace a noisy fan?",
        true,
        false
    ),
    task!(
        "followup",
        Personal,
        "Draft a follow-up",
        "Turn rough notes into a short message. Nothing is sent.",
        "What should it say?",
        "Thank Sam and ask about the next meetup",
        true,
        false
    ),
    task!(
        "house",
        Ops,
        "Check the household",
        "Ask Mastomini and Mastobots for current health.",
        "",
        "",
        false,
        false
    ),
    task!(
        "inspect",
        Ops,
        "Inspect a service",
        "Check health and list advertised capabilities.",
        "Trusted service",
        "",
        false,
        true
    ),
    task!(
        "inventory",
        Ops,
        "List trusted services",
        "See exactly which services Tsuku may query.",
        "",
        "",
        false,
        false
    ),
    task!(
        "ticket",
        Ops,
        "Draft an issue",
        "Turn a health observation into a local issue draft without posting.",
        "Trusted service",
        "",
        true,
        true
    ),
    task!(
        "investigate",
        Ops,
        "Investigate a symptom",
        "Let Tsuku choose read-only probes and suggest a next check. Up to four calls.",
        "Observed symptom",
        "Mastomini appears slow today",
        true,
        false
    ),
    task!(
        "spend",
        Ops,
        "Check model spending",
        "Read the board's annual meter without spending tokens.",
        "",
        "",
        false,
        false
    ),
];
pub fn lookup(scope: Scope, id: &str) -> Result<&'static Recipe> {
    RECIPES
        .iter()
        .find(|r| r.scope == scope && r.id == id)
        .ok_or("Unknown task in this workspace".into())
}
fn step(id: &str, tool: &str, arg: &str, deps: &[&str]) -> Step {
    Step {
        id: id.into(),
        tool: tool.into(),
        arg: arg.into(),
        needs: deps.iter().map(|s| s.to_string()).collect(),
    }
}
pub fn build(r: &Recipe, input: &str, consent: bool) -> Result<Job> {
    if r.cloud && !consent {
        return Err("Allow this OpenRouter run first".into());
    }
    if input.len() > 600 || (!r.field.is_empty() && input.is_empty()) {
        return Err("Enter up to 600 bytes for this task".into());
    }
    let mut mode = "workflow";
    let mut text = r.name.to_string();
    let brief = |guide: &str| {
        vec![
            step("notes", "join", input, &[]),
            step("answer", "write", guide, &["notes"]),
        ]
    };
    let steps=match r.id{
 "today"=>vec![step("upcoming","reminders","",&[]),step("journal","recent","",&[]),step("summary","join","Catch up",&["upcoming","journal"])],
 "recall"=>vec![step("recall","search",input,&[])],
 "agenda"=>vec![step("time","clock","",&[]),step("upcoming","reminders","",&[]),step("priority","join",input,&[]),step("answer","write","Plan the next hour in relative time blocks. Times are Unix seconds. Focus on the priority. State any conflict. No invented events.",&["time","upcoming","priority"])],
 "meals"=>brief("Suggest one dinner using the supplied ingredients. Respect stated constraints. List steps and timing, flag any missing ingredients."),
 "compare"=>brief("Compare the options under the stated priorities, give the deciding tradeoff and one reversible next step. Label unknowns."),
 "followup"=>brief("Return a concise message draft based only on the notes. Do not invent details or claim to have sent it."),
 "house"=>{mode="watch";vec![]},
 "inspect"=>vec![step("status","health",input,&[]),step("services","describe",input,&[]),step("report","join",input,&["status","services"])],
 "inventory"=>vec![step("inventory","inventory","",&[])],
 "ticket"=>vec![step("status","health",input,&[]),step("issue","write","Use this single observation only. If healthy say no issue observed. Otherwise draft a title, exact evidence and one next check. No inference of downtime, restart or cause. Do not send.",&["status"])],
 "investigate"=>{mode="agent";text=format!("Read-only investigation. Check relevant trusted services. Separate observed facts from unknowns. Suggest one next check. Symptom: {input}");vec![]},
 "spend"=>vec![step("meter","budget","",&[])],
 _=>return Err("Unknown task".into())
 };
    Ok(Job {
        scope: r.scope,
        mode: mode.into(),
        text,
        steps,
        cloud: r.cloud,
    })
}
