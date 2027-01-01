use crate::wire::{Entry, Report, Tool};

pub struct Shown {
    pub tool: Tool,
    pub message: String,
    pub is_failure: bool,
    pub has_failed: bool,
    pub entries: Vec<Entry>,
    pub version: u64,
}

#[derive(Default)]
pub struct Tools {
    pub list: Vec<Shown>,
    pub picked: usize,
}

impl Tools {
    pub fn hear(&mut self, report: Report) {
        match report {
            Report::Tools { tools } => {
                let mut known = std::mem::take(&mut self.list);
                self.list = tools
                    .into_iter()
                    .map(|tool| {
                        let place = known.iter().position(|shown| shown.tool.id == tool.id);
                        match place.map(|place| known.swap_remove(place)) {
                            Some(shown) => Shown { tool, ..shown },
                            None => Shown::new(tool),
                        }
                    })
                    .collect();
                self.picked = self.picked.min(self.list.len().saturating_sub(1));
            }
            Report::Message { tool, text, is_failure, is_passing } => {
                if let Some(shown) = self.find(&tool) {
                    (shown.message, shown.is_failure) = (text, is_failure);
                    if !is_passing {
                        shown.has_failed = is_failure;
                    }
                }
            }
            Report::Entries { tool, entries } => {
                if let Some(shown) = self.find(&tool) {
                    shown.entries = entries;
                    shown.version += 1;
                }
            }
        }
    }

    pub fn picked(&self) -> Option<&Shown> {
        self.list.get(self.picked)
    }

    fn find(&mut self, id: &str) -> Option<&mut Shown> {
        self.list.iter_mut().find(|shown| shown.tool.id == id)
    }
}

impl Shown {
    fn new(tool: Tool) -> Self {
        Self {
            tool,
            message: String::new(),
            is_failure: false,
            has_failed: false,
            entries: Vec::new(),
            version: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(id: &str, key: &str) -> Tool {
        Tool {
            id: id.to_owned(),
            section: "Game".to_owned(),
            name: id.to_owned(),
            key_label: String::new(),
            when_empty: String::new(),
            is_on: true,
            key: key.to_owned(),
            free_keys: Vec::new(),
            buttons: Vec::new(),
        }
    }

    fn message(tool: &str, text: &str, is_failure: bool, is_passing: bool) -> Report {
        Report::Message { tool: tool.to_owned(), text: text.to_owned(), is_failure, is_passing }
    }

    #[test]
    fn a_passing_message_does_not_hide_that_a_tool_failed() {
        let mut tools = Tools::default();
        tools.hear(Report::Tools { tools: vec![tool("a", "F1")] });
        tools.hear(message("a", "Not running", true, false));
        tools.hear(message("a", "Playing", false, true));
        let shown = tools.picked().unwrap();
        assert!(!shown.is_failure && shown.has_failed);
    }

    #[test]
    fn a_changed_tool_keeps_its_message_and_entries() {
        let mut tools = Tools::default();
        tools.hear(Report::Tools { tools: vec![tool("a", "F1"), tool("b", "F2")] });
        tools.hear(message("b", "Busy", true, false));
        let rage = Entry { name: "Rage".into(), picture: None, is_on: true };
        tools.hear(Report::Entries { tool: "b".into(), entries: vec![rage] });
        tools.hear(Report::Tools { tools: vec![tool("a", "F1"), tool("b", "F9")] });
        tools.picked = 1;
        let shown = tools.picked().unwrap();
        assert_eq!((shown.tool.key.as_str(), shown.message.as_str()), ("F9", "Busy"));
        assert_eq!(shown.entries.len(), 1);
    }

    #[test]
    fn leaves_out_news_about_a_tool_it_does_not_know() {
        let mut tools = Tools::default();
        tools.hear(message("x", "Hi", false, false));
        assert!(tools.picked().is_none());
    }
}
