use crate::autostart::AT_LOGIN;

pub const UPDATED_FROM: &str = "--updated-from";
pub const PAUSED: &str = "--paused";
pub const VERSION: &str = "--version";

const QUIT: &str = "--quit";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub is_login: bool,
    pub is_paused: bool,
    pub quits: bool,
    pub shows_version: bool,
    pub updated_from: Option<String>,
}

impl Options {
    pub fn read(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                AT_LOGIN => options.is_login = true,
                PAUSED => options.is_paused = true,
                QUIT => options.quits = true,
                VERSION => options.shows_version = true,
                UPDATED_FROM => options.updated_from = arguments.next(),
                _ => {}
            }
        }
        options
    }

    pub fn is_by_hand(&self) -> bool {
        !self.is_login && self.updated_from.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Options {
        Options::read(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn reads_how_it_was_started() {
        assert_eq!(read(""), Options::default());
        assert!(read("").is_by_hand());
        assert!(read("--at-login").is_login && !read("--at-login").is_by_hand());
        let updated = read("--updated-from 0.1.1 --paused");
        assert_eq!(updated.updated_from.as_deref(), Some("0.1.1"));
        assert!(updated.is_paused && !updated.is_by_hand());
        assert!(read("--quit").quits);
    }
}
