/// TOML deserialization for Desert
///
/// Provides TOML parsing and deserialization. Currently uses the `toml` crate
/// for parsing, but provides a clean desert API that can be replaced with a
/// custom implementation when self-hosting Fungal.
///
/// Design Philosophy:
/// - Pragmatic: Use `toml` crate for Phase 2 integration with Cap
/// - Future-proof: API designed to allow custom parser replacement
/// - Consistent: Matches desert's binary deserialization API pattern
use serde::Deserialize;
use std::fmt;

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during TOML deserialization
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TomlDeserializationError {
    /// Failed to parse TOML syntax
    ParseError {
        message: String,
        line: Option<usize>,
        column: Option<usize>,
    },

    /// Required field is missing
    MissingField { field: String, type_name: String },

    /// Type mismatch during deserialization
    TypeMismatch { expected: String, found: String },

    /// Invalid value for the target type
    InvalidValue { type_name: String, message: String },

    /// Custom error message
    Custom(String),
}

impl fmt::Display for TomlDeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TomlDeserializationError::ParseError {
                message,
                line,
                column,
            } => {
                write!(f, "TOML parse error: {}", message)?;
                if let (Some(l), Some(c)) = (line, column) {
                    write!(f, " at line {}, column {}", l, c)?;
                }
                Ok(())
            },
            TomlDeserializationError::MissingField { field, type_name } => {
                write!(
                    f,
                    "Missing required field '{}' for type '{}'",
                    field, type_name
                )
            },
            TomlDeserializationError::TypeMismatch { expected, found } => {
                write!(f, "Type mismatch: expected {}, found {}", expected, found)
            },
            TomlDeserializationError::InvalidValue { type_name, message } => {
                write!(f, "Invalid value for {}: {}", type_name, message)
            },
            TomlDeserializationError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for TomlDeserializationError {}

impl From<toml::de::Error> for TomlDeserializationError {
    fn from(err: toml::de::Error) -> Self {
        // toml 0.8 doesn't expose position info directly, just the message
        let message = err.to_string();

        TomlDeserializationError::ParseError {
            message,
            line: None,
            column: None,
        }
    }
}

// ============================================================================
// Deserialization Function
// ============================================================================

/// Deserialize a value from TOML format
///
/// Convenience function that parses TOML text and deserializes it into the
/// target type.
///
/// # Example
///
/// ```ignore
/// use desert::toml_deserializer::deserialize_toml;
///
/// #[derive(Debug, serde::Deserialize)]
/// struct Config {
///     name: String,
///     version: String,
/// }
///
/// let toml_str = r#"
///     name = "my-project"
///     version = "0.1.0"
/// "#;
///
/// let config: Config = deserialize_toml(toml_str).unwrap();
/// assert_eq!(config.name, "my-project");
/// ```
pub fn deserialize_toml<T>(input: &str) -> Result<T, TomlDeserializationError>
where
    T: for<'de> Deserialize<'de>,
{
    toml::from_str(input).map_err(TomlDeserializationError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn test_deserialize_simple_struct() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct Simple {
            name: String,
            value: i32,
        }

        let toml = r#"
            name = "test"
            value = 42
        "#;

        let result: Simple = deserialize_toml(toml).unwrap();
        assert_eq!(result.name, "test");
        assert_eq!(result.value, 42);
    }

    #[test]
    fn test_deserialize_with_optional_fields() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct WithOptional {
            name: String,
            description: Option<String>,
        }

        let toml = r#"
            name = "test"
        "#;

        let result: WithOptional = deserialize_toml(toml).unwrap();
        assert_eq!(result.name, "test");
        assert_eq!(result.description, None);

        let toml_with_desc = r#"
            name = "test"
            description = "A test project"
        "#;

        let result: WithOptional = deserialize_toml(toml_with_desc).unwrap();
        assert_eq!(result.description, Some("A test project".to_string()));
    }

    #[test]
    fn test_deserialize_nested_tables() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct Package {
            name: String,
            version: String,
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct Manifest {
            package: Package,
        }

        let toml = r#"
            [package]
            name = "myproject"
            version = "0.1.0"
        "#;

        let result: Manifest = deserialize_toml(toml).unwrap();
        assert_eq!(result.package.name, "myproject");
        assert_eq!(result.package.version, "0.1.0");
    }

    #[test]
    fn test_deserialize_array() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct WithArray {
            items: Vec<String>,
        }

        let toml = r#"
            items = ["one", "two", "three"]
        "#;

        let result: WithArray = deserialize_toml(toml).unwrap();
        assert_eq!(result.items, vec!["one", "two", "three"]);
    }

    #[test]
    fn test_deserialize_array_of_tables() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct Binary {
            name: String,
            path: String,
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct Config {
            bin: Vec<Binary>,
        }

        let toml = r#"
            [[bin]]
            name = "app1"
            path = "src/main.rs"

            [[bin]]
            name = "app2"
            path = "src/bin/app2.rs"
        "#;

        let result: Config = deserialize_toml(toml).unwrap();
        assert_eq!(result.bin.len(), 2);
        assert_eq!(result.bin[0].name, "app1");
        assert_eq!(result.bin[1].name, "app2");
    }

    #[test]
    fn test_parse_error_handling() {
        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct Simple {
            name: String,
        }

        let invalid_toml = r#"
            name = "unclosed string
        "#;

        let result: Result<Simple, TomlDeserializationError> = deserialize_toml(invalid_toml);
        assert!(result.is_err());

        match result {
            Err(TomlDeserializationError::ParseError { message, .. }) => {
                assert!(message.contains("string") || message.contains("quote"));
            },
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_type_mismatch_error() {
        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct ExpectNumber {
            value: i32,
        }

        let invalid_toml = r#"
            value = "not a number"
        "#;

        let result: Result<ExpectNumber, TomlDeserializationError> = deserialize_toml(invalid_toml);
        assert!(result.is_err());
    }

    #[test]
    fn test_cap_manifest_structure() {
        // Test with a structure similar to Cap.toml from the fungal project
        use std::collections::HashMap;

        #[derive(Debug, Deserialize, PartialEq)]
        struct Package {
            name: String,
            version: String,
            #[serde(default)]
            authors: Vec<String>,
            #[serde(default)]
            description: Option<String>,
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct LibTarget {
            #[serde(default = "default_lib_path")]
            path: String,
        }

        fn default_lib_path() -> String {
            "src/lib.fungal".to_string()
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct BinTarget {
            name: String,
            path: String,
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct Dependency {
            #[serde(default)]
            path: Option<String>,
            #[serde(default)]
            version: Option<String>,
        }

        #[derive(Debug, Deserialize, PartialEq)]
        struct Manifest {
            package: Package,
            #[serde(default)]
            lib: Option<LibTarget>,
            #[serde(default)]
            bin: Vec<BinTarget>,
            #[serde(default)]
            dependencies: HashMap<String, Dependency>,
        }

        let toml = r#"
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
            helpers = { version = "1.0" }
        "#;

        let manifest: Manifest = deserialize_toml(toml).unwrap();

        // Verify package metadata
        assert_eq!(manifest.package.name, "my-project");
        assert_eq!(manifest.package.version, "0.1.0");
        assert_eq!(manifest.package.authors.len(), 1);
        assert_eq!(
            manifest.package.description,
            Some("A test project".to_string())
        );

        // Verify library target
        assert!(manifest.lib.is_some());
        assert_eq!(manifest.lib.unwrap().path, "src/lib.fungal");

        // Verify binary targets
        assert_eq!(manifest.bin.len(), 2);
        assert_eq!(manifest.bin[0].name, "my-project");
        assert_eq!(manifest.bin[1].name, "tool");

        // Verify dependencies
        assert_eq!(manifest.dependencies.len(), 2);
        assert_eq!(
            manifest.dependencies.get("utils").unwrap().path,
            Some("../utils".to_string())
        );
        assert_eq!(
            manifest.dependencies.get("helpers").unwrap().version,
            Some("1.0".to_string())
        );
    }
}
