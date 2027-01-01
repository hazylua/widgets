use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Report {
    Tools { tools: Vec<Tool> },
    Message { tool: String, text: String, is_failure: bool, is_passing: bool },
    Entries { tool: String, entries: Vec<Entry> },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tool {
    pub id: String,
    pub section: String,
    pub name: String,
    pub key_label: String,
    pub when_empty: String,
    pub is_on: bool,
    pub key: String,
    pub free_keys: Vec<String>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Button {
    pub label: String,
    pub glyph: Glyph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Glyph {
    Folder,
    Tune,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub name: String,
    pub picture: Option<String>,
    pub is_on: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Choose { tool: String, is_on: bool, key: String },
    Press { tool: String, button: usize },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_the_same_lines_as_python() {
        let choose = Request::Choose { tool: "grabber".into(), is_on: true, key: "F7".into() };
        let line = r#"{"type":"choose","tool":"grabber","is_on":true,"key":"F7"}"#;
        assert_eq!(serde_json::to_string(&choose).unwrap(), line);
        let press = Request::Press { tool: "grabber".into(), button: 1 };
        let line = r#"{"type":"press","tool":"grabber","button":1}"#;
        assert_eq!(serde_json::to_string(&press).unwrap(), line);
        let line = r#"{"type": "entries", "tool": "buffs", "entries": [{"name": "Rage", "picture": null, "is_on": true}]}"#;
        let rage = Entry { name: "Rage".into(), picture: None, is_on: true };
        let report = Report::Entries { tool: "buffs".into(), entries: vec![rage] };
        assert_eq!(serde_json::from_str::<Report>(line).unwrap(), report);
    }
}
