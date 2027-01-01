use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use super::{Messages, next_placeholder};

#[derive(Debug)]
pub enum Mismatch {
    MissingFromFile { key: String },
    DifferentValues { key: String, in_call: BTreeSet<String>, in_file: BTreeSet<String> },
    UnusedByCode { key: String },
}

pub fn mismatches(messages: &Messages, code: &Path) -> io::Result<Vec<Mismatch>> {
    let mut uses = Vec::new();
    uses_below(code, &mut uses)?;
    let mut unused: BTreeSet<&String> = messages.0.keys().collect();
    let mut found = Vec::new();
    for Use { key, values } in &uses {
        for form in forms_of(messages, key) {
            unused.remove(&form);
            let Some(text) = messages.0.get(&form) else {
                found.push(Mismatch::MissingFromFile { key: form });
                continue;
            };
            let in_file = placeholders(text);
            if in_file != *values {
                let in_call = values.clone();
                found.push(Mismatch::DifferentValues { key: form, in_call, in_file });
            }
        }
    }
    found.extend(unused.into_iter().map(|key| Mismatch::UnusedByCode { key: key.clone() }));
    Ok(found)
}

struct Use {
    key: String,
    values: BTreeSet<String>,
}

fn uses_below(folder: &Path, uses: &mut Vec<Use>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            uses_below(&path, uses)?;
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            uses_in(&fs::read_to_string(&path)?, uses);
        }
    }
    Ok(())
}

fn uses_in(code: &str, uses: &mut Vec<Use>) {
    for call in code.split(concat!("message", "!(")).skip(1) {
        let Some(after_quote) = call.trim_start().strip_prefix('"') else { continue };
        let Some((key, rest)) = after_quote.split_once('"') else { continue };
        uses.push(Use { key: key.to_owned(), values: names_of_values(rest) });
    }
}

fn names_of_values(rest: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let (mut depth, mut argument) = (0, String::new());
    for c in rest.chars() {
        match c {
            ')' if depth == 0 => break,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => names.extend(name_of(&std::mem::take(&mut argument))),
            _ if depth == 0 => argument.push(c),
            _ => {}
        }
    }
    names.extend(name_of(&argument));
    names
}

fn name_of(argument: &str) -> Option<String> {
    argument.split_once('=').map(|(name, _)| name.trim().to_owned())
}

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some((_, name, after)) = next_placeholder(rest) {
        names.insert(name.to_owned());
        rest = after;
    }
    names
}

fn forms_of(messages: &Messages, key: &str) -> Vec<String> {
    let plural = [format!("{key}.one"), format!("{key}.other")];
    if plural.iter().all(|form| messages.0.contains_key(form)) {
        plural.into()
    } else {
        vec![key.to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_values_a_call_passes() {
        let mut uses = Vec::new();
        let call =
            concat!("message", "!(\n \"a.b\",\n one = f(x, y = 2),\n two = z,\n), three = 4");
        uses_in(call, &mut uses);
        assert_eq!(uses[0].key, "a.b");
        assert_eq!(uses[0].values, BTreeSet::from(["one".to_owned(), "two".to_owned()]));
    }
}
