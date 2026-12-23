use serde_json::Value;

use crate::error::AssetError;
use crate::path::AssetPath;

pub struct Node<'a> {
    pub file: &'a AssetPath,
    at: String,
    value: &'a Value,
}

pub fn parse(file: &AssetPath, bytes: &[u8]) -> Result<Value, AssetError> {
    serde_json::from_slice(bytes)
        .map_err(|e| AssetError::malformed(file, format!("is not valid JSON: {e}")))
}

impl<'a> Node<'a> {
    pub fn root(file: &'a AssetPath, value: &'a Value) -> Self {
        Node {
            file,
            at: "the top level".to_string(),
            value,
        }
    }

    pub fn error(&self, reason: impl std::fmt::Display) -> AssetError {
        AssetError::malformed(self.file, format!("{} {reason}", self.at))
    }

    fn wanted(&self, kind: &str) -> AssetError {
        let found = match self.value {
            Value::Null => "null",
            Value::Bool(_) => "true or false",
            Value::Number(_) => "a number",
            Value::String(_) => "text",
            Value::Array(_) => "a list",
            Value::Object(_) => "an object",
        };
        self.error(format!("should be {kind}, found {found}"))
    }

    pub fn get(&self, key: &str) -> Option<Node<'a>> {
        self.value.get(key).map(|value| Node {
            file: self.file,
            at: format!("{:?} of {}", key, self.at),
            value,
        })
    }

    pub fn need(&self, key: &str) -> Result<Node<'a>, AssetError> {
        self.fields()?;
        self.get(key)
            .ok_or_else(|| self.error(format!("has no {key:?}")))
    }

    pub fn fields(&self) -> Result<Vec<(&'a str, Node<'a>)>, AssetError> {
        let object = self.value.as_object();
        let object = object.ok_or_else(|| self.wanted("an object"))?;
        Ok(object
            .iter()
            .filter_map(|(name, _)| Some((name.as_str(), self.get(name)?)))
            .collect())
    }

    pub fn items(&self) -> Result<Vec<Node<'a>>, AssetError> {
        let list = self.value.as_array().ok_or_else(|| self.wanted("a list"))?;
        Ok(list
            .iter()
            .enumerate()
            .map(|(index, value)| Node {
                file: self.file,
                at: format!("item {index} of {}", self.at),
                value,
            })
            .collect())
    }

    pub fn is_list(&self) -> bool {
        self.value.is_array()
    }

    pub fn text(&self) -> Result<&'a str, AssetError> {
        self.value.as_str().ok_or_else(|| self.wanted("text"))
    }

    pub fn number(&self) -> Result<f64, AssetError> {
        self.value.as_f64().ok_or_else(|| self.wanted("a number"))
    }

    pub fn count(&self) -> Result<u64, AssetError> {
        self.value
            .as_u64()
            .ok_or_else(|| self.wanted("a whole number"))
    }

    pub fn flag(&self) -> Result<bool, AssetError> {
        self.value
            .as_bool()
            .ok_or_else(|| self.wanted("true or false"))
    }
}
