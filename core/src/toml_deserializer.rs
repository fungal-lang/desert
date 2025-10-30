/// TOML deserialization for Desert
///
/// Provides TOML parsing WITHOUT requiring serde traits on user types.
///
/// Design Philosophy:
/// - Parse TOML to intermediate Value representation using custom parser
/// - Users manually extract values (no serde derives needed)
/// - Zero dependencies on external serialization libraries (serde, toml, etc.)
/// - Desert is fully independent and will port to Fungal
use crate::toml_parser;
use std::collections::HashMap;
use std::fmt;

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during TOML deserialization
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TomlDeserializationError {
    /// Failed to parse TOML syntax
    ParseError { message: String },

    /// Required field is missing
    MissingField { field: String },

    /// Type mismatch during value extraction
    TypeMismatch { expected: String, found: String },

    /// Invalid value for the target type
    InvalidValue { message: String },

    /// Custom error message
    Custom(String),
}

impl fmt::Display for TomlDeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TomlDeserializationError::ParseError { message } => {
                write!(f, "TOML parse error: {}", message)
            },
            TomlDeserializationError::MissingField { field } => {
                write!(f, "Missing required field '{}'", field)
            },
            TomlDeserializationError::TypeMismatch { expected, found } => {
                write!(f, "Type mismatch: expected {}, found {}", expected, found)
            },
            TomlDeserializationError::InvalidValue { message } => {
                write!(f, "Invalid value: {}", message)
            },
            TomlDeserializationError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for TomlDeserializationError {}

impl From<toml_parser::TomlParseError> for TomlDeserializationError {
    fn from(err: toml_parser::TomlParseError) -> Self {
        TomlDeserializationError::ParseError {
            message: err.to_string(),
        }
    }
}

// ============================================================================
// TOML Value Wrapper
// ============================================================================

/// Parsed TOML value that can be queried without serde traits
pub struct TomlValue {
    inner: toml_parser::TomlValue,
}

impl TomlValue {
    /// Parse TOML string into a value
    pub fn parse(input: &str) -> Result<Self, TomlDeserializationError> {
        let value = toml_parser::parse_toml(input)?;
        Ok(TomlValue { inner: value })
    }

    /// Get a string value
    pub fn as_str(&self) -> Option<&str> {
        self.inner.as_str()
    }

    /// Get an integer value
    pub fn as_integer(&self) -> Option<i64> {
        self.inner.as_integer()
    }

    /// Get a boolean value
    pub fn as_bool(&self) -> Option<bool> {
        self.inner.as_bool()
    }

    /// Get a float value
    pub fn as_float(&self) -> Option<f64> {
        self.inner.as_float()
    }

    /// Get a table (map) value
    pub fn as_table(&self) -> Option<&HashMap<String, toml_parser::TomlValue>> {
        self.inner.as_table()
    }

    /// Get an array value
    pub fn as_array(&self) -> Option<&Vec<toml_parser::TomlValue>> {
        self.inner.as_array()
    }

    /// Get a field from a table
    pub fn get(&self, key: &str) -> Option<TomlValue> {
        self.inner.get(key).map(|v| TomlValue { inner: v.clone() })
    }

    /// Get a required field
    pub fn get_required(&self, key: &str) -> Result<TomlValue, TomlDeserializationError> {
        self.get(key)
            .ok_or_else(|| TomlDeserializationError::MissingField {
                field: key.to_string(),
            })
    }

    /// Get a string field
    pub fn get_string(&self, key: &str) -> Result<String, TomlDeserializationError> {
        let value = self.get_required(key)?;
        value
            .as_str()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "string".to_string(),
                found: format!("{:?}", value.inner),
            })
            .map(|s| s.to_string())
    }

    /// Get an optional string field
    pub fn get_string_opt(&self, key: &str) -> Option<String> {
        self.get(key)
            .and_then(|v| v.as_str().map(|s| s.to_string()))
    }

    /// Get an integer field
    pub fn get_integer(&self, key: &str) -> Result<i64, TomlDeserializationError> {
        let value = self.get_required(key)?;
        value
            .as_integer()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "integer".to_string(),
                found: format!("{:?}", value.inner),
            })
    }

    /// Get a boolean field
    pub fn get_bool(&self, key: &str) -> Result<bool, TomlDeserializationError> {
        let value = self.get_required(key)?;
        value
            .as_bool()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "boolean".to_string(),
                found: format!("{:?}", value.inner),
            })
    }

    /// Get an array of strings
    pub fn get_string_array(&self, key: &str) -> Result<Vec<String>, TomlDeserializationError> {
        let value = self.get_required(key)?;
        let array = value
            .as_array()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "array".to_string(),
                found: format!("{:?}", value.inner),
            })?;

        array
            .iter()
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                        expected: "string".to_string(),
                        found: format!("{:?}", v),
                    })
                    .map(|s| s.to_string())
            })
            .collect()
    }

    /// Get an optional array of strings
    pub fn get_string_array_opt(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).and_then(|v| {
            v.as_array().and_then(|arr| {
                arr.iter()
                    .map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
        })
    }

    /// Get array of tables
    pub fn get_table_array(&self, key: &str) -> Result<Vec<TomlValue>, TomlDeserializationError> {
        let value = self.get_required(key)?;
        let array = value
            .as_array()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "array".to_string(),
                found: format!("{:?}", value.inner),
            })?;

        Ok(array
            .iter()
            .map(|v| TomlValue { inner: v.clone() })
            .collect())
    }

    /// Get optional array of tables
    pub fn get_table_array_opt(&self, key: &str) -> Option<Vec<TomlValue>> {
        self.get(key).and_then(|v| {
            v.as_array().map(|arr| {
                arr.iter()
                    .map(|item| TomlValue {
                        inner: item.clone(),
                    })
                    .collect()
            })
        })
    }

    /// Get a hashmap field
    pub fn get_table_as_hashmap(
        &self,
        key: &str,
    ) -> Result<HashMap<String, TomlValue>, TomlDeserializationError> {
        let value = self.get_required(key)?;
        let table = value
            .as_table()
            .ok_or_else(|| TomlDeserializationError::TypeMismatch {
                expected: "table".to_string(),
                found: format!("{:?}", value.inner),
            })?;

        Ok(table
            .iter()
            .map(|(k, v)| (k.clone(), TomlValue { inner: v.clone() }))
            .collect())
    }

    /// Get optional hashmap field
    pub fn get_table_as_hashmap_opt(&self, key: &str) -> Option<HashMap<String, TomlValue>> {
        self.get(key).and_then(|v| {
            v.as_table().map(|table| {
                table
                    .iter()
                    .map(|(k, v)| (k.clone(), TomlValue { inner: v.clone() }))
                    .collect()
            })
        })
    }
}

/// Convenience function to parse TOML
pub fn parse_toml(input: &str) -> Result<TomlValue, TomlDeserializationError> {
    TomlValue::parse(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_toml() {
        let toml_str = r#"
            name = "test-project"
            version = "0.1.0"
        "#;

        let value = parse_toml(toml_str).unwrap();
        assert_eq!(value.get_string("name").unwrap(), "test-project");
        assert_eq!(value.get_string("version").unwrap(), "0.1.0");
    }

    #[test]
    fn test_parse_with_optional_fields() {
        let toml_str = r#"
            name = "test"
        "#;

        let value = parse_toml(toml_str).unwrap();
        assert_eq!(value.get_string("name").unwrap(), "test");
        assert_eq!(value.get_string_opt("description"), None);
    }

    #[test]
    fn test_parse_nested_table() {
        let toml_str = r#"
            [package]
            name = "myproject"
            version = "0.1.0"
        "#;

        let value = parse_toml(toml_str).unwrap();
        let package = value.get_required("package").unwrap();
        assert_eq!(package.get_string("name").unwrap(), "myproject");
        assert_eq!(package.get_string("version").unwrap(), "0.1.0");
    }

    #[test]
    fn test_parse_array() {
        let toml_str = r#"
            authors = ["Alice", "Bob"]
        "#;

        let value = parse_toml(toml_str).unwrap();
        let authors = value.get_string_array("authors").unwrap();
        assert_eq!(authors, vec!["Alice", "Bob"]);
    }

    #[test]
    fn test_parse_array_of_tables() {
        let toml_str = r#"
            [[bin]]
            name = "app1"
            path = "src/main.rs"

            [[bin]]
            name = "app2"
            path = "src/bin/app2.rs"
        "#;

        let value = parse_toml(toml_str).unwrap();
        let bins = value.get_table_array("bin").unwrap();
        assert_eq!(bins.len(), 2);
        assert_eq!(bins[0].get_string("name").unwrap(), "app1");
        assert_eq!(bins[1].get_string("name").unwrap(), "app2");
    }

    #[test]
    fn test_parse_hashmap() {
        let toml_str = r#"
            [dependencies]
            utils = { path = "../utils" }
            helpers = { version = "1.0" }
        "#;

        let value = parse_toml(toml_str).unwrap();
        let deps = value.get_table_as_hashmap("dependencies").unwrap();
        assert_eq!(deps.len(), 2);
        assert!(deps.contains_key("utils"));
        assert!(deps.contains_key("helpers"));
    }

    #[test]
    fn test_missing_field_error() {
        let toml_str = r#"
            name = "test"
        "#;

        let value = parse_toml(toml_str).unwrap();
        let result = value.get_required("missing");
        assert!(result.is_err());
        match result {
            Err(TomlDeserializationError::MissingField { field }) => {
                assert_eq!(field, "missing");
            },
            _ => panic!("Expected MissingField error"),
        }
    }

    #[test]
    fn test_type_mismatch_error() {
        let toml_str = r#"
            value = "not a number"
        "#;

        let value = parse_toml(toml_str).unwrap();
        let result = value.get_integer("value");
        assert!(result.is_err());
    }

    #[test]
    fn test_cap_manifest_structure() {
        // Test with Cap.toml-like structure WITHOUT requiring serde derives
        let toml_str = r#"
            [package]
            name = "my-project"
            version = "0.1.0"
            authors = ["Alice <alice@example.com>"]
            description = "A test project"

            [lib]
            path = "src/lib.fungal"

            [[bin]]
            name = "my-project"
            path = "src/main.fungal"

            [[bin]]
            name = "tool"
            path = "src/bin/tool.fungal"

            [dependencies]
            utils = { path = "../utils" }
        "#;

        let manifest = parse_toml(toml_str).unwrap();

        // Extract package
        let package = manifest.get_required("package").unwrap();
        assert_eq!(package.get_string("name").unwrap(), "my-project");
        assert_eq!(package.get_string("version").unwrap(), "0.1.0");
        let authors = package.get_string_array("authors").unwrap();
        assert_eq!(authors.len(), 1);

        // Extract lib
        let lib = manifest.get_required("lib").unwrap();
        assert_eq!(lib.get_string("path").unwrap(), "src/lib.fungal");

        // Extract bins
        let bins = manifest.get_table_array("bin").unwrap();
        assert_eq!(bins.len(), 2);
        assert_eq!(bins[0].get_string("name").unwrap(), "my-project");
        assert_eq!(bins[1].get_string("name").unwrap(), "tool");

        // Extract dependencies
        let deps = manifest.get_table_as_hashmap("dependencies").unwrap();
        assert_eq!(deps.len(), 1);
        let utils = deps.get("utils").unwrap();
        assert_eq!(utils.get_string("path").unwrap(), "../utils");
    }
}
