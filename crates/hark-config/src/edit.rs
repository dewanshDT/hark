use toml_edit::{DocumentMut, Item, Table, Value};

use crate::ConfigError;

pub(crate) fn parse(text: &str) -> Result<DocumentMut, ConfigError> {
    text.parse()
        .map_err(|e: toml_edit::TomlError| ConfigError::Parse(e.to_string()))
}

/// Sets `key` in `section` (a dotted table path such as `vocabulary.replace`) and returns the
/// new text. Comments, ordering and spacing around other keys are untouched, and an existing
/// value keeps its trailing comment. The table is created at the end of the file if missing.
pub fn set_value(
    text: &str,
    section: &str,
    key: &str,
    value: impl Into<Value>,
) -> Result<String, ConfigError> {
    let mut doc = parse(text)?;
    let mut table = doc.as_table_mut();
    for part in section.split('.') {
        let entry = table
            .entry(part)
            .or_insert_with(|| Item::Table(Table::new()));
        table = entry
            .as_table_mut()
            .ok_or_else(|| ConfigError::invalid(section, "expected a table"))?;
        table.set_implicit(false);
    }
    let mut value = value.into();
    if let Some(old) = table.get(key).and_then(Item::as_value) {
        *value.decor_mut() = old.decor().clone();
    }
    table.insert(key, Item::Value(value));
    Ok(doc.to_string())
}

/// Replaces the string-to-string table at `section` with `entries`, keeping the rest of the file.
pub fn set_string_table(
    text: &str,
    section: &str,
    entries: &[(String, String)],
) -> Result<String, ConfigError> {
    let mut doc = parse(text)?;
    let mut table = doc.as_table_mut();
    for part in section.split('.') {
        let entry = table
            .entry(part)
            .or_insert_with(|| Item::Table(Table::new()));
        table = entry
            .as_table_mut()
            .ok_or_else(|| ConfigError::invalid(section, "expected a table"))?;
        table.set_implicit(false);
    }
    table.clear();
    for (heard, meant) in entries {
        table.insert(heard, Item::Value(Value::from(meant.as_str())));
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    const SRC: &str = "# mine\n[behaviour]\nafter = \"insert\"   # or review\nundo_seconds = 5\n";

    #[test]
    fn edit_keeps_comments_and_neighbours() {
        let out = set_value(SRC, "behaviour", "after", "review").unwrap();
        assert_eq!(
            out,
            "# mine\n[behaviour]\nafter = \"review\"   # or review\nundo_seconds = 5\n"
        );
        assert_eq!(
            Config::parse(&out).unwrap().behaviour.after,
            hark_core::session::AfterMode::Review
        );
    }

    #[test]
    fn edit_creates_missing_section_and_key() {
        let out = set_value(SRC, "memory", "unload_after_s", 60).unwrap();
        assert!(out.starts_with(SRC));
        assert_eq!(Config::parse(&out).unwrap().memory.unload_after_s, 60);
    }

    #[test]
    fn string_table_is_replaced() {
        let src = "[vocabulary.replace]\n\"a\" = \"b\"\n\"c\" = \"d\"\n";
        let out = set_string_table(src, "vocabulary.replace", &[("x".into(), "y".into())]).unwrap();
        assert_eq!(
            Config::parse(&out).unwrap().vocabulary.replace,
            vec![("x".to_owned(), "y".to_owned())]
        );
    }

    #[test]
    fn edit_reports_parse_errors() {
        assert!(matches!(
            set_value("[x", "a", "b", 1),
            Err(ConfigError::Parse(_))
        ));
    }
}
