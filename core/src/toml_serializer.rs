/// TOML serialization for Desert
///
/// Provides TOML output format support. TOML is human-readable and commonly
/// used for configuration files (like Cap.toml).
///
/// Design Philosophy:
/// - Simple, manual implementation (no external parser dependencies)
/// - Supports subset of TOML sufficient for configuration files
/// - Can be extended as needed
/// - Portable to Fungal when self-hosting
use crate::serialization::{Serializable, Serializer};
use std::collections::HashMap;

/// TOML serializer
///
/// Generates TOML formatted strings from Rust data structures.
/// Supports primitives, strings, arrays, and tables (maps).
pub struct TomlSerializer {
    indent_level: usize,
    indent_size: usize,
}

impl TomlSerializer {
    /// Create a new TOML serializer with default settings
    pub fn new() -> Self {
        Self {
            indent_level: 0,
            indent_size: 2,
        }
    }

    /// Create a TOML serializer with custom indentation
    pub fn with_indent(indent_size: usize) -> Self {
        Self {
            indent_level: 0,
            indent_size,
        }
    }

    fn indent(&self) -> String {
        " ".repeat(self.indent_level * self.indent_size)
    }

    /// Serialize a table (HashMap) to TOML format
    pub fn serialize_table<K, V>(&mut self, table: &HashMap<K, V>) -> String
    where
        K: ToString + Ord + std::hash::Hash + Eq,
        V: Serializable,
    {
        let mut output = String::new();
        let mut sorted_keys: Vec<_> = table.keys().collect();
        sorted_keys.sort();

        for key in sorted_keys {
            let key_str = key.to_string();
            let value = &table[key];
            let serialized = value.serialize(self);

            // Simple values go inline
            output.push_str(&format!("{}{} = {}\n", self.indent(), key_str, serialized));
        }

        output
    }

    /// Serialize an array to TOML format
    pub fn serialize_array<T: Serializable>(&self, items: &[T]) -> String {
        if items.is_empty() {
            return "[]".to_string();
        }

        let mut output = String::from("[");
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                output.push_str(", ");
            }
            output.push_str(&item.serialize(self));
        }
        output.push(']');
        output
    }
}

impl Default for TomlSerializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Serializer for TomlSerializer {
    fn serialize<T: Serializable + ?Sized>(&self, value: &T) -> String {
        value.serialize(self)
    }

    fn serialize_primitive<T: ToString>(&self, value: T) -> String {
        value.to_string()
    }

    fn serialize_string(&self, value: &str) -> String {
        // TOML strings are quoted and escaped
        format!("\"{}\"", self.escape_string(value))
    }

    fn escape_string(&self, input: &str) -> String {
        input
            .chars()
            .map(|c| match c {
                '"' => "\\\"".to_string(),
                '\\' => "\\\\".to_string(),
                '\n' => "\\n".to_string(),
                '\r' => "\\r".to_string(),
                '\t' => "\\t".to_string(),
                '\x08' => "\\b".to_string(),
                '\x0C' => "\\f".to_string(),
                c if c.is_control() => format!("\\u{:04x}", c as u32),
                _ => c.to_string(),
            })
            .collect::<String>()
    }
}

// Note: Vec<T> already implements Serializable in serialization.rs
// For TOML-specific array formatting, use serialize_array() directly

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_primitives() {
        let serializer = TomlSerializer::new();

        assert_eq!(serializer.serialize_primitive(42), "42");
        assert_eq!(serializer.serialize_primitive(true), "true");
        assert_eq!(serializer.serialize_primitive(12.5), "12.5");
    }

    #[test]
    fn test_serialize_string() {
        let serializer = TomlSerializer::new();

        assert_eq!(serializer.serialize_string("hello"), "\"hello\"");
        assert_eq!(
            serializer.serialize_string("hello\nworld"),
            "\"hello\\nworld\""
        );
        assert_eq!(
            serializer.serialize_string("path\\to\\file"),
            "\"path\\\\to\\\\file\""
        );
    }

    #[test]
    fn test_serialize_array() {
        let serializer = TomlSerializer::new();

        let numbers = vec![1, 2, 3, 4, 5];
        assert_eq!(serializer.serialize_array(&numbers), "[1, 2, 3, 4, 5]");

        let empty: Vec<i32> = vec![];
        assert_eq!(serializer.serialize_array(&empty), "[]");
    }

    #[test]
    fn test_serialize_table() {
        let mut serializer = TomlSerializer::new();
        let mut table = HashMap::new();

        table.insert("name", "Alice");
        table.insert("age", "30");

        let result = serializer.serialize_table(&table);
        assert!(result.contains("age = "));
        assert!(result.contains("name = "));
    }

    #[test]
    fn test_escape_special_characters() {
        let serializer = TomlSerializer::new();

        assert_eq!(serializer.escape_string("tab\there"), "tab\\there");
        assert_eq!(serializer.escape_string("quote\"test"), "quote\\\"test");
    }
}
