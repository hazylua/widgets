widget_shell::messages!("../locales/en.toml");

macro_rules! message {
    ($key:literal) => {
        $crate::messages::MESSAGES.text($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::messages::MESSAGES.filled($key, &[$((stringify!($name), $value.to_string())),+])
    };
}

pub(crate) use message;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn the_code_and_the_file_have_the_same_messages() {
        let code = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mismatches = widget_shell::messages::mismatches(&MESSAGES, &code).unwrap();
        assert!(mismatches.is_empty(), "{mismatches:#?}");
    }
}
