mod uses;

use std::collections::HashMap;

use toml::{Table, Value};

pub use uses::{Mismatch, mismatches};

pub struct Messages(HashMap<String, String>);

impl Messages {
    pub fn read(file: &str) -> Result<Self, toml::de::Error> {
        let mut messages = HashMap::new();
        flatten("", toml::from_str(file)?, &mut messages);
        Ok(Self(messages))
    }

    pub fn text(&'static self, key: &'static str) -> &'static str {
        self.0.get(key).map_or(key, String::as_str)
    }

    pub fn filled(&'static self, key: &'static str, values: &[(&str, String)]) -> String {
        let count = values.iter().find(|(name, _)| *name == "count");
        let plural = count.and_then(|(_, count)| {
            let form = if count == "1" { "one" } else { "other" };
            self.0.get(&format!("{key}.{form}"))
        });
        fill(plural.map_or_else(|| self.text(key), String::as_str), values)
    }
}

#[macro_export]
macro_rules! messages {
    ($file:literal) => {
        pub(crate) static MESSAGES: std::sync::LazyLock<$crate::messages::Messages> =
            std::sync::LazyLock::new(|| {
                $crate::messages::Messages::read(include_str!($file))
                    .expect("the tests read this file")
            });
    };
}

fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, name, after)) = next_placeholder(rest) {
        filled.push_str(before);
        match values.iter().find(|(given, _)| *given == name) {
            Some((_, value)) => filled.push_str(value),
            None => filled.push_str(&format!("{{{name}}}")),
        }
        rest = after;
    }
    filled.push_str(rest);
    filled
}

fn next_placeholder(text: &str) -> Option<(&str, &str, &str)> {
    let (before, opened) = text.split_once('{')?;
    let (name, after) = opened.split_once('}')?;
    Some((before, name, after))
}

fn flatten(prefix: &str, table: Table, messages: &mut HashMap<String, String>) {
    for (name, value) in table {
        match value {
            Value::Table(table) => flatten(&format!("{prefix}{name}."), table, messages),
            Value::String(text) => {
                messages.insert(format!("{prefix}{name}"), text);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_with_braces_is_left_alone() {
        let values = [("title", "{length}".to_owned()), ("length", "1:10".to_owned())];
        assert_eq!(fill("{length} of {title}", &values), "1:10 of {length}");
    }
}
