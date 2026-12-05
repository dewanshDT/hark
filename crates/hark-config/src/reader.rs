//! Typed access to one TOML table with errors that name the key.

use toml_edit::{Array, Item, TableLike};

use crate::ConfigError;

pub(crate) struct Section<'a> {
    name: &'static str,
    table: Option<&'a dyn TableLike>,
}

impl<'a> Section<'a> {
    pub(crate) fn new(root: &'a dyn TableLike, name: &'static str) -> Result<Self, ConfigError> {
        let table = match root.get(name) {
            None => None,
            Some(item) => Some(
                item.as_table_like()
                    .ok_or_else(|| ConfigError::invalid(name, "expected a table"))?,
            ),
        };
        Ok(Self { name, table })
    }

    fn path(&self, key: &str) -> String {
        format!("{}.{key}", self.name)
    }

    fn item(&self, key: &str) -> Option<&Item> {
        self.table.and_then(|t| t.get(key))
    }

    fn bad(&self, key: &str, message: impl Into<String>) -> ConfigError {
        ConfigError::invalid(self.path(key), message)
    }

    pub(crate) fn table(&self, key: &str) -> Result<Option<&'a dyn TableLike>, ConfigError> {
        match self.table.and_then(|t| t.get(key)) {
            None => Ok(None),
            Some(item) => item
                .as_table_like()
                .map(Some)
                .ok_or_else(|| self.bad(key, "expected a table")),
        }
    }

    pub(crate) fn array(&self, key: &str) -> Result<Option<&Array>, ConfigError> {
        match self.item(key) {
            None => Ok(None),
            Some(item) => item
                .as_array()
                .map(Some)
                .ok_or_else(|| self.bad(key, "expected a list")),
        }
    }

    pub(crate) fn string(&self, key: &str, default: &str) -> Result<String, ConfigError> {
        match self.item(key) {
            None => Ok(default.to_owned()),
            Some(item) => item
                .as_str()
                .map(|s| s.trim().to_owned())
                .ok_or_else(|| self.bad(key, "expected a string")),
        }
    }

    pub(crate) fn hex_color(&self, key: &str, default: &str) -> Result<String, ConfigError> {
        let v = self.string(key, default)?;
        match crate::model::parse_hex_color(&v) {
            Some(_) => Ok(v.to_ascii_uppercase()),
            None => Err(self.bad(key, format!("expected a colour like #RRGGBB, got {v:?}"))),
        }
    }

    pub(crate) fn string_or_int(&self, key: &str, default: &str) -> Result<String, ConfigError> {
        match self.item(key).and_then(Item::as_integer) {
            Some(n) => Ok(n.to_string()),
            None => self.string(key, default),
        }
    }

    pub(crate) fn boolean(&self, key: &str, default: bool) -> Result<bool, ConfigError> {
        match self.item(key) {
            None => Ok(default),
            Some(item) => item
                .as_bool()
                .ok_or_else(|| self.bad(key, "expected true or false")),
        }
    }

    pub(crate) fn float(&self, key: &str, default: f64) -> Result<f64, ConfigError> {
        match self.item(key) {
            None => Ok(default),
            Some(item) => item
                .as_float()
                .or_else(|| item.as_integer().map(|n| n as f64))
                .filter(|v| v.is_finite())
                .ok_or_else(|| self.bad(key, "expected a number")),
        }
    }

    pub(crate) fn int(&self, key: &str, default: i64) -> Result<i64, ConfigError> {
        match self.item(key) {
            None => Ok(default),
            Some(item) => item
                .as_integer()
                .ok_or_else(|| self.bad(key, "expected a whole number")),
        }
    }

    pub(crate) fn int_in(
        &self,
        key: &str,
        default: i64,
        min: i64,
        max: i64,
    ) -> Result<i64, ConfigError> {
        let v = self.int(key, default)?;
        if (min..=max).contains(&v) {
            Ok(v)
        } else {
            Err(self.bad(key, format!("must be between {min} and {max}, got {v}")))
        }
    }

    pub(crate) fn float_in(
        &self,
        key: &str,
        default: f64,
        min: f64,
        max: f64,
    ) -> Result<f64, ConfigError> {
        let v = self.float(key, default)?;
        if (min..=max).contains(&v) {
            Ok(v)
        } else {
            Err(self.bad(key, format!("must be between {min} and {max}, got {v}")))
        }
    }

    pub(crate) fn choice<T: Copy>(
        &self,
        key: &str,
        default: T,
        options: &[(&str, T)],
    ) -> Result<T, ConfigError> {
        let Some(item) = self.item(key) else {
            return Ok(default);
        };
        let text = item
            .as_str()
            .ok_or_else(|| self.bad(key, "expected a string"))?;
        let wanted = text.trim().to_lowercase();
        if wanted.is_empty() {
            return Ok(default);
        }
        options
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|&(_, v)| v)
            .ok_or_else(|| {
                let names: Vec<&str> = options.iter().map(|(n, _)| *n).collect();
                self.bad(
                    key,
                    format!("unknown value {text:?} (expected {})", names.join(" | ")),
                )
            })
    }
}
