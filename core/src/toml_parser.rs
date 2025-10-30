/// Custom TOML parser for Desert
///
/// A lightweight TOML parser with zero dependencies on external serialization libraries.
/// This will be ported to Fungal when self-hosting.
///
/// Supports TOML spec subset sufficient for configuration files:
/// - Basic types: strings, integers, floats, booleans
/// - Collections: arrays, tables, inline tables
/// - Array of tables (e.g., [[bin]])
use std::collections::HashMap;
use std::fmt;

// ============================================================================
// Error Types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TomlParseError {
    UnexpectedChar { ch: char, position: usize },
    UnexpectedEof,
    InvalidEscape { sequence: String, position: usize },
    InvalidNumber { value: String, position: usize },
    InvalidKey { message: String, position: usize },
    DuplicateKey { key: String, position: usize },
    Custom(String),
}

impl fmt::Display for TomlParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            TomlParseError::UnexpectedChar { ch, position } => {
                write!(f, "Unexpected character '{}' at position {}", ch, position)
            },
            TomlParseError::UnexpectedEof => write!(f, "Unexpected end of input"),
            TomlParseError::InvalidEscape { sequence, position } => {
                write!(
                    f,
                    "Invalid escape sequence '{}' at position {}",
                    sequence, position
                )
            },
            TomlParseError::InvalidNumber { value, position } => {
                write!(f, "Invalid number '{}' at position {}", value, position)
            },
            TomlParseError::InvalidKey { message, position } => {
                write!(f, "Invalid key: {} at position {}", message, position)
            },
            TomlParseError::DuplicateKey { key, position } => {
                write!(f, "Duplicate key '{}' at position {}", key, position)
            },
            TomlParseError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for TomlParseError {}

// ============================================================================
// TOML Value Types
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TomlValue {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Array(Vec<TomlValue>),
    Table(HashMap<String, TomlValue>),
}

impl TomlValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            TomlValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            TomlValue::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            TomlValue::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            TomlValue::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<TomlValue>> {
        match self {
            TomlValue::Array(arr) => Some(arr),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&HashMap<String, TomlValue>> {
        match self {
            TomlValue::Table(table) => Some(table),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&TomlValue> {
        match self {
            TomlValue::Table(table) => table.get(key),
            _ => None,
        }
    }
}

// ============================================================================
// Lexer / Tokenizer
// ============================================================================

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    position: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Lexer {
            chars: input.char_indices().peekable(),
            position: 0,
        }
    }

    fn peek_char(&mut self) -> Option<char> {
        self.chars.peek().map(|(_, ch)| *ch)
    }

    fn next_char(&mut self) -> Option<char> {
        if let Some((pos, ch)) = self.chars.next() {
            self.position = pos;
            Some(ch)
        } else {
            None
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.next_char();
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        // Skip until end of line
        while let Some(ch) = self.next_char() {
            if ch == '\n' {
                break;
            }
        }
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            self.skip_whitespace();
            if self.peek_char() == Some('#') {
                self.skip_comment();
            } else {
                break;
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, TomlParseError> {
        // Consume opening quote
        self.next_char();

        let mut result = String::new();
        loop {
            match self.next_char() {
                Some('"') => return Ok(result),
                Some('\\') => {
                    // Handle escape sequence
                    match self.next_char() {
                        Some('n') => result.push('\n'),
                        Some('t') => result.push('\t'),
                        Some('r') => result.push('\r'),
                        Some('\\') => result.push('\\'),
                        Some('"') => result.push('"'),
                        Some(ch) => {
                            return Err(TomlParseError::InvalidEscape {
                                sequence: format!("\\{}", ch),
                                position: self.position,
                            })
                        },
                        None => return Err(TomlParseError::UnexpectedEof),
                    }
                },
                Some(ch) => result.push(ch),
                None => return Err(TomlParseError::UnexpectedEof),
            }
        }
    }

    fn parse_bare_key(&mut self) -> Result<String, TomlParseError> {
        let mut key = String::new();
        while let Some(ch) = self.peek_char() {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                key.push(ch);
                self.next_char();
            } else {
                break;
            }
        }
        if key.is_empty() {
            Err(TomlParseError::InvalidKey {
                message: "Empty key".to_string(),
                position: self.position,
            })
        } else {
            Ok(key)
        }
    }

    fn parse_number(&mut self) -> Result<TomlValue, TomlParseError> {
        let mut num_str = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek_char() {
            if ch.is_numeric() || ch == '-' || ch == '+' || ch == '_' {
                if ch != '_' {
                    num_str.push(ch);
                }
                self.next_char();
            } else if ch == '.' {
                is_float = true;
                num_str.push(ch);
                self.next_char();
            } else {
                break;
            }
        }

        if is_float {
            num_str.parse::<f64>().map(TomlValue::Float).map_err(|_| {
                TomlParseError::InvalidNumber {
                    value: num_str,
                    position: self.position,
                }
            })
        } else {
            num_str.parse::<i64>().map(TomlValue::Integer).map_err(|_| {
                TomlParseError::InvalidNumber {
                    value: num_str,
                    position: self.position,
                }
            })
        }
    }

    fn parse_boolean(&mut self) -> Result<TomlValue, TomlParseError> {
        let start_pos = self.position;
        let mut word = String::new();
        while let Some(ch) = self.peek_char() {
            if ch.is_alphabetic() {
                word.push(ch);
                self.next_char();
            } else {
                break;
            }
        }

        match word.as_str() {
            "true" => Ok(TomlValue::Boolean(true)),
            "false" => Ok(TomlValue::Boolean(false)),
            _ => Err(TomlParseError::Custom(format!(
                "Expected boolean, got '{}' at position {}",
                word, start_pos
            ))),
        }
    }
}

// ============================================================================
// Parser
// ============================================================================

pub struct TomlParser<'a> {
    lexer: Lexer<'a>,
}

impl<'a> TomlParser<'a> {
    pub fn new(input: &'a str) -> Self {
        TomlParser {
            lexer: Lexer::new(input),
        }
    }

    pub fn parse(&mut self) -> Result<TomlValue, TomlParseError> {
        let mut root = HashMap::new();
        let mut current_table: Vec<String> = Vec::new();

        loop {
            self.lexer.skip_whitespace_and_comments();

            match self.lexer.peek_char() {
                None => break,
                Some('[') => {
                    // Table header
                    self.lexer.next_char();

                    // Check for array of tables [[...]]
                    let is_array = if self.lexer.peek_char() == Some('[') {
                        self.lexer.next_char();
                        true
                    } else {
                        false
                    };

                    // Parse table name
                    let table_name = self.parse_key()?;

                    // Consume closing bracket(s)
                    self.expect_char(']')?;
                    if is_array {
                        self.expect_char(']')?;
                    }

                    current_table = table_name.split('.').map(|s| s.to_string()).collect();

                    // Create table if it doesn't exist
                    self.ensure_table_exists(&mut root, &current_table, is_array)?;
                },
                Some(_) => {
                    // Key-value pair
                    let key = self.parse_key()?;
                    self.lexer.skip_whitespace_and_comments();
                    self.expect_char('=')?;
                    self.lexer.skip_whitespace_and_comments();
                    let value = self.parse_value()?;

                    // Insert into current table
                    self.insert_value(&mut root, &current_table, key, value)?;
                },
            }
        }

        Ok(TomlValue::Table(root))
    }

    fn parse_key(&mut self) -> Result<String, TomlParseError> {
        self.lexer.skip_whitespace();
        match self.lexer.peek_char() {
            Some('"') => self.lexer.parse_string(),
            Some(_) => self.lexer.parse_bare_key(),
            None => Err(TomlParseError::UnexpectedEof),
        }
    }

    fn parse_value(&mut self) -> Result<TomlValue, TomlParseError> {
        match self.lexer.peek_char() {
            Some('"') => self.lexer.parse_string().map(TomlValue::String),
            Some('[') => self.parse_array(),
            Some('{') => self.parse_inline_table(),
            Some('t') | Some('f') => self.lexer.parse_boolean(),
            Some(ch) if ch.is_numeric() || ch == '-' || ch == '+' => self.lexer.parse_number(),
            Some(ch) => Err(TomlParseError::UnexpectedChar {
                ch,
                position: self.lexer.position,
            }),
            None => Err(TomlParseError::UnexpectedEof),
        }
    }

    fn parse_array(&mut self) -> Result<TomlValue, TomlParseError> {
        self.expect_char('[')?;
        let mut items = Vec::new();

        loop {
            self.lexer.skip_whitespace_and_comments();
            if self.lexer.peek_char() == Some(']') {
                self.lexer.next_char();
                break;
            }

            items.push(self.parse_value()?);

            self.lexer.skip_whitespace_and_comments();
            match self.lexer.peek_char() {
                Some(',') => {
                    self.lexer.next_char();
                },
                Some(']') => {},
                _ => {},
            }
        }

        Ok(TomlValue::Array(items))
    }

    fn parse_inline_table(&mut self) -> Result<TomlValue, TomlParseError> {
        self.expect_char('{')?;
        let mut table = HashMap::new();

        loop {
            self.lexer.skip_whitespace();
            if self.lexer.peek_char() == Some('}') {
                self.lexer.next_char();
                break;
            }

            let key = self.parse_key()?;
            self.lexer.skip_whitespace();
            self.expect_char('=')?;
            self.lexer.skip_whitespace();
            let value = self.parse_value()?;

            table.insert(key, value);

            self.lexer.skip_whitespace();
            match self.lexer.peek_char() {
                Some(',') => {
                    self.lexer.next_char();
                },
                Some('}') => {},
                _ => {},
            }
        }

        Ok(TomlValue::Table(table))
    }

    fn expect_char(&mut self, expected: char) -> Result<(), TomlParseError> {
        match self.lexer.next_char() {
            Some(ch) if ch == expected => Ok(()),
            Some(ch) => Err(TomlParseError::UnexpectedChar {
                ch,
                position: self.lexer.position,
            }),
            None => Err(TomlParseError::UnexpectedEof),
        }
    }

    fn ensure_table_exists(
        &mut self,
        root: &mut HashMap<String, TomlValue>,
        path: &[String],
        is_array: bool,
    ) -> Result<(), TomlParseError> {
        if path.is_empty() {
            return Ok(());
        }

        Self::ensure_table_exists_recursive(root, path, is_array, 0)
    }

    fn ensure_table_exists_recursive(
        current: &mut HashMap<String, TomlValue>,
        path: &[String],
        is_array: bool,
        depth: usize,
    ) -> Result<(), TomlParseError> {
        if depth >= path.len() {
            return Ok(());
        }

        let segment = &path[depth];
        let is_last = depth == path.len() - 1;

        if is_last && is_array {
            // Array of tables - create or append to array
            let entry = current
                .entry(segment.clone())
                .or_insert_with(|| TomlValue::Array(vec![]));

            match entry {
                TomlValue::Array(arr) => {
                    arr.push(TomlValue::Table(HashMap::new()));
                    Ok(())
                },
                _ => Err(TomlParseError::Custom("Expected array".to_string())),
            }
        } else {
            // Regular table navigation
            let entry = current
                .entry(segment.clone())
                .or_insert_with(|| TomlValue::Table(HashMap::new()));

            match entry {
                TomlValue::Table(table) => {
                    Self::ensure_table_exists_recursive(table, path, is_array, depth + 1)
                },
                _ => Err(TomlParseError::Custom("Expected table".to_string())),
            }
        }
    }

    fn insert_value(
        &mut self,
        root: &mut HashMap<String, TomlValue>,
        table_path: &[String],
        key: String,
        value: TomlValue,
    ) -> Result<(), TomlParseError> {
        Self::insert_value_recursive(root, table_path, key, value, self.lexer.position, 0)
    }

    fn insert_value_recursive(
        current: &mut HashMap<String, TomlValue>,
        path: &[String],
        key: String,
        value: TomlValue,
        position: usize,
        depth: usize,
    ) -> Result<(), TomlParseError> {
        // Base case: we've reached the target table
        if depth >= path.len() {
            if current.contains_key(&key) {
                return Err(TomlParseError::DuplicateKey { key, position });
            }
            current.insert(key, value);
            return Ok(());
        }

        // Navigate deeper
        let segment = &path[depth];

        match current.get_mut(segment) {
            Some(TomlValue::Table(table)) => {
                Self::insert_value_recursive(table, path, key, value, position, depth + 1)
            },
            Some(TomlValue::Array(arr)) => {
                // Get last table in array (for [[table]] syntax)
                match arr.last_mut() {
                    Some(TomlValue::Table(table)) => {
                        Self::insert_value_recursive(table, path, key, value, position, depth + 1)
                    },
                    _ => Err(TomlParseError::Custom(
                        "Invalid table structure".to_string(),
                    )),
                }
            },
            _ => Err(TomlParseError::Custom("Invalid table path".to_string())),
        }
    }
}

/// Parse TOML string into TomlValue
pub fn parse_toml(input: &str) -> Result<TomlValue, TomlParseError> {
    let mut parser = TomlParser::new(input);
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_key_value() {
        let toml = r#"
            name = "test"
            age = 42
        "#;

        let value = parse_toml(toml).unwrap();
        assert_eq!(value.get("name").unwrap().as_str(), Some("test"));
        assert_eq!(value.get("age").unwrap().as_integer(), Some(42));
    }

    #[test]
    fn test_parse_table() {
        let toml = r#"
            [package]
            name = "myproject"
            version = "0.1.0"
        "#;

        let value = parse_toml(toml).unwrap();
        let package = value.get("package").unwrap();
        assert_eq!(package.get("name").unwrap().as_str(), Some("myproject"));
    }

    #[test]
    fn test_parse_array() {
        let toml = r#"
            authors = ["Alice", "Bob"]
        "#;

        let value = parse_toml(toml).unwrap();
        let authors = value.get("authors").unwrap().as_array().unwrap();
        assert_eq!(authors.len(), 2);
    }

    #[test]
    fn test_parse_boolean() {
        let toml = r#"
            enabled = true
            disabled = false
        "#;

        let value = parse_toml(toml).unwrap();
        assert_eq!(value.get("enabled").unwrap().as_bool(), Some(true));
        assert_eq!(value.get("disabled").unwrap().as_bool(), Some(false));
    }

    #[test]
    fn test_parse_numbers() {
        let toml = r#"
            integer = 42
            float = 3.14
            negative = -10
        "#;

        let value = parse_toml(toml).unwrap();
        assert_eq!(value.get("integer").unwrap().as_integer(), Some(42));
        assert_eq!(value.get("float").unwrap().as_float(), Some(3.14));
        assert_eq!(value.get("negative").unwrap().as_integer(), Some(-10));
    }

    #[test]
    fn test_parse_inline_table() {
        let toml = r#"
            dependency = { path = "../utils", version = "1.0" }
        "#;

        let value = parse_toml(toml).unwrap();
        let dep = value.get("dependency").unwrap().as_table().unwrap();
        assert_eq!(dep.get("path").unwrap().as_str(), Some("../utils"));
        assert_eq!(dep.get("version").unwrap().as_str(), Some("1.0"));
    }

    #[test]
    fn test_parse_array_of_tables() {
        let toml = r#"
            [[bin]]
            name = "app1"
            path = "src/main.rs"

            [[bin]]
            name = "app2"
            path = "src/bin/app2.rs"
        "#;

        let value = parse_toml(toml).unwrap();
        let bins = value.get("bin").unwrap().as_array().unwrap();
        assert_eq!(bins.len(), 2);

        let bin1 = bins[0].as_table().unwrap();
        assert_eq!(bin1.get("name").unwrap().as_str(), Some("app1"));

        let bin2 = bins[1].as_table().unwrap();
        assert_eq!(bin2.get("name").unwrap().as_str(), Some("app2"));
    }

    #[test]
    fn test_parse_comments() {
        let toml = r#"
            # This is a comment
            name = "test" # inline comment
            # Another comment
            version = "0.1.0"
        "#;

        let value = parse_toml(toml).unwrap();
        assert_eq!(value.get("name").unwrap().as_str(), Some("test"));
        assert_eq!(value.get("version").unwrap().as_str(), Some("0.1.0"));
    }

    #[test]
    fn test_parse_cap_manifest() {
        let toml = r#"
            [package]
            name = "my-project"
            version = "0.1.0"
            authors = ["Alice <alice@example.com>"]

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

        let manifest = parse_toml(toml).unwrap();

        // Validate package
        let package = manifest.get("package").unwrap().as_table().unwrap();
        assert_eq!(package.get("name").unwrap().as_str(), Some("my-project"));
        assert_eq!(package.get("version").unwrap().as_str(), Some("0.1.0"));

        // Validate lib
        let lib = manifest.get("lib").unwrap().as_table().unwrap();
        assert_eq!(lib.get("path").unwrap().as_str(), Some("src/lib.fungal"));

        // Validate bins
        let bins = manifest.get("bin").unwrap().as_array().unwrap();
        assert_eq!(bins.len(), 2);

        // Validate dependencies
        let deps = manifest.get("dependencies").unwrap().as_table().unwrap();
        let utils = deps.get("utils").unwrap().as_table().unwrap();
        assert_eq!(utils.get("path").unwrap().as_str(), Some("../utils"));
    }

    #[test]
    fn test_parse_escape_sequences() {
        let toml = r#"
            text = "line1\nline2\ttabbed"
            quote = "He said \"Hello\""
            backslash = "path\\to\\file"
        "#;

        let value = parse_toml(toml).unwrap();
        assert_eq!(
            value.get("text").unwrap().as_str(),
            Some("line1\nline2\ttabbed")
        );
        assert_eq!(
            value.get("quote").unwrap().as_str(),
            Some("He said \"Hello\"")
        );
        assert_eq!(
            value.get("backslash").unwrap().as_str(),
            Some("path\\to\\file")
        );
    }
}
