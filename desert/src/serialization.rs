use crate::desert_display::DesertDisplay;

pub trait Serialize {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String;
}

pub trait Deserialize: Sized {
    fn deserialize<D: Deserializer + ?Sized>(deserializer: &D, input: &str)
        -> Result<Self, String>;
}

pub trait Serializer {
    // General serialize method for any type implementing `Serialize`
    fn serialize<T: Serialize>(&self, value: &T) -> String;

    // Helper methods for primitive types to avoid overhead
    fn serialize_primitive<T: ToString>(&self, value: T) -> String {
        value.to_string()
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", self.escape_string(value))
    }

    // Additional helper for escaping strings, generalized here
    fn escape_string(&self, input: &str) -> String {
        input
            .chars()
            .map(|c| match c {
                '"' => "\\\"".to_string(),
                '\\' => "\\\\".to_string(),
                '\n' => "\\n".to_string(),
                '\r' => "\\r".to_string(),
                '\t' => "\\t".to_string(),
                '\x08' => "\\b".to_string(), // Backspace
                '\x0C' => "\\f".to_string(), // Formfeed
                c if c.is_control() => format!("\\u{:04x}", c as u32), // Unicode escape for control characters
                _ => c.to_string(),
            })
            .collect::<String>()
    }
}

pub trait Deserializer {
    // General deserialize method for any type implementing `Deserialize`
    fn deserialize<T: Deserialize>(&self, input: &str) -> Result<T, String>;

    // Helper methods for primitive types to avoid overhead
    fn deserialize_primitive<T>(&self, input: &str) -> Result<T, String>
    where
        T: std::str::FromStr,
        <T as std::str::FromStr>::Err: DesertDisplay + std::fmt::Debug, // Add `std::fmt::Debug` requirement
    {
        input
            .parse::<T>()
            .map_err(|e| format!("Failed to deserialize: {}", e.fmt())) // Use `fmt` from `DesertDisplay`
    }

    fn deserialize_string(&self, input: &str) -> Result<String, String> {
        Ok(input.trim_matches('"').to_string())
    }
}
