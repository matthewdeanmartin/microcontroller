//! Small wire model for board-owned, read-only Shoji screens. Times are Unix seconds.
use miniframework::message;

pub const PATH: &str = "/api/v1/shoji";
pub const LINKS: &[(&str, &str)] = &[("shoji", PATH)];

message! {
 pub struct Screen{
  1 schema:String,
  2 heading:String,
  3 account:String,
  4 navigation:Vec<Control>,
  5 controls:Vec<Control>,
 }
}
message! {
 pub struct Control{
  1 kind:String,
  2 label:String,
  3 value:String,
  4 target:String,
  5 method:String,
  6 time:u64,
  7 name:String,
  8 next:String,
 }
}
fn link(label: &str, target: &str) -> Control {
    Control {
        kind: "link".into(),
        label: label.into(),
        method: "GET".into(),
        target: target.into(),
        ..Default::default()
    }
}
impl Screen {
    pub fn field(&mut self, label: &str, name: &str, password: bool) {
        self.controls.push(Control {
            kind: if password { "password" } else { "text_input" }.into(),
            label: label.into(),
            name: name.into(),
            ..Default::default()
        });
    }
    pub fn submit(&mut self, label: &str, target: &str) {
        self.controls.push(Control {
            kind: "submit".into(),
            method: "POST".into(),
            label: label.into(),
            target: target.into(),
            next: "?page=home".into(),
            ..Default::default()
        });
    }
    pub fn new(title: &str, tabs: &[(&str, &str)]) -> Self {
        Self {
            schema: "shoji.ui/1".into(),
            heading: title.into(),
            account: String::new(),
            navigation: tabs
                .iter()
                .map(|(label, target)| link(label, target))
                .collect(),
            controls: Vec::new(),
        }
    }
    pub fn text(&mut self, label: &str, value: impl ToString) {
        self.controls.push(Control {
            kind: "text".into(),
            label: label.into(),
            value: value.to_string(),
            ..Default::default()
        });
    }
    pub fn date(&mut self, label: &str, time: u64) {
        if time > 0 {
            self.controls.push(Control {
                kind: "date".into(),
                label: label.into(),
                time,
                ..Default::default()
            });
        }
    }
    pub fn row(&mut self, label: &str, value: impl ToString, time: u64, target: &str) {
        self.controls.push(Control {
            kind: "row".into(),
            value: value.to_string(),
            time,
            ..link(label, target)
        });
    }
    pub fn go(&mut self, label: &str, target: &str) {
        self.controls.push(link(label, target));
    }
}
