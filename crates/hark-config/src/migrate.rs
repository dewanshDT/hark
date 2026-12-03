//! Brings an existing config up to date with new defaults without changing anything the user set.
//! Mirrors `hark/setup.py::update_text`.

use std::str::FromStr;

use toml_edit::{Array, DocumentMut, Item, Key, Table, Value};

use crate::ConfigError;
use crate::defaults::{DEFAULT_REPLACE, DEFAULT_WORDS, default_toml, toml_str};
use crate::edit::parse;

/// The result of [`migrate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    /// The updated text (the input unchanged when `changes` is empty).
    pub text: String,
    /// One line per change, e.g. `added [memory]`.
    pub changes: Vec<String>,
}

/// Updates `text` to the current defaults:
///
/// - tables that are missing are appended, with their default comments;
/// - `[vocabulary] words` is filled only when it is empty;
/// - default replacements are added only for heard-words the user has not mapped (case-insensitive);
/// - nothing the user set is changed, and comments and formatting survive.
///
/// Running it again on its output changes nothing. The result is re-parsed before returning.
pub fn migrate(text: &str) -> Result<Migration, ConfigError> {
    let mut doc = parse(text)?;
    let mut changes = Vec::new();

    fill_words(&mut doc, &mut changes)?;
    add_replacements(&mut doc, &mut changes)?;

    let mut out = doc.to_string();
    for (name, block) in default_blocks() {
        if !has_section(&doc, &name) {
            out = if out.trim().is_empty() {
                block
            } else {
                format!("{}\n\n{block}", out.trim_end())
            };
            changes.push(format!("added [{name}]"));
        }
    }

    if changes.is_empty() {
        return Ok(Migration {
            text: text.to_owned(),
            changes,
        });
    }
    let out = format!("{}\n", out.trim_end());
    parse(&out)?;
    Ok(Migration { text: out, changes })
}

fn section<'a>(doc: &'a mut DocumentMut, path: &[&str]) -> Option<&'a mut Table> {
    let mut table = doc.as_table_mut();
    for part in path {
        table = table.get_mut(part)?.as_table_mut()?;
    }
    (!table.is_implicit() && !table.is_dotted()).then_some(table)
}

fn has_section(doc: &DocumentMut, name: &str) -> bool {
    let mut table = doc.as_table();
    for part in name.split('.') {
        match table.get(part).and_then(Item::as_table) {
            Some(t) => table = t,
            None => return false,
        }
    }
    !table.is_implicit() && !table.is_dotted()
}

fn fill_words(doc: &mut DocumentMut, changes: &mut Vec<String>) -> Result<(), ConfigError> {
    let Some(vocab) = section(doc, &["vocabulary"]) else {
        return Ok(());
    };
    let has_words = match vocab.get("words") {
        None => false,
        Some(item) => item
            .as_array()
            .ok_or_else(|| ConfigError::invalid("vocabulary.words", "expected a list"))?
            .iter()
            .any(|v| v.as_str().is_none_or(|s| !s.trim().is_empty())),
    };
    if has_words {
        return Ok(());
    }
    let mut words: Array = DEFAULT_WORDS.iter().copied().collect();
    if let Some(old) = vocab.get("words").and_then(Item::as_value) {
        *words.decor_mut() = old.decor().clone();
    }
    vocab.insert("words", Item::Value(Value::Array(words)));
    let list = DEFAULT_WORDS
        .iter()
        .map(|w| toml_str(w))
        .collect::<Vec<_>>()
        .join(", ");
    changes.push(format!("[vocabulary] words = [{list}]"));
    Ok(())
}

fn add_replacements(doc: &mut DocumentMut, changes: &mut Vec<String>) -> Result<(), ConfigError> {
    let Some(table) = section(doc, &["vocabulary", "replace"]) else {
        return Ok(());
    };
    let mapped: Vec<String> = table.iter().map(|(k, _)| k.to_lowercase()).collect();
    for (heard, meant) in DEFAULT_REPLACE {
        if mapped.contains(&heard.to_lowercase()) {
            continue;
        }
        let key = Key::from_str(&toml_str(heard)).map_err(|_| {
            ConfigError::invalid("vocabulary.replace", format!("cannot quote {heard}"))
        })?;
        table.insert_formatted(&key, Item::Value(Value::from(meant)));
        changes.push(format!("[vocabulary.replace] {heard} → {meant}"));
    }
    Ok(())
}

fn header_name(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix('[')?;
    if rest.starts_with('[') {
        return None;
    }
    let (name, tail) = rest.split_once(']')?;
    let tail = tail.trim();
    (tail.is_empty() || tail.starts_with('#')).then_some(name.trim())
}

fn default_blocks() -> Vec<(String, String)> {
    let text = default_toml();
    let mut blocks: Vec<(String, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        match header_name(line) {
            Some(name) => blocks.push((name.to_owned(), vec![line])),
            None => {
                if let Some((_, lines)) = blocks.last_mut() {
                    lines.push(line);
                }
            }
        }
    }
    blocks
        .into_iter()
        .map(|(n, l)| (n, l.join("\n").trim_end().to_owned()))
        .collect()
}
