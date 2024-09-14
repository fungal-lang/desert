use crate::desert_display::DesertDisplay;

pub trait Serializable {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String;
}

pub trait Deserializable {
    fn deserialize<D>(deserializer: &D, input: &str) -> Result<Self, String>
    where
        D: Deserializer,
        Self: Sized;
}

pub trait Serializer {
    fn serialize<T: Serializable + ?Sized>(&self, value: &T) -> String;

    fn serialize_primitive<T: ToString>(&self, value: T) -> String {
        value.to_string()
    }

    fn serialize_string(&self, value: &str) -> String {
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
pub trait Deserializer {
    fn deserialize<T: Deserializable>(&self, input: &str) -> Result<T, String>;

    fn deserialize_primitive<T>(&self, input: &str) -> Result<T, String>
    where
        T: std::str::FromStr,
        <T as std::str::FromStr>::Err: DesertDisplay + std::fmt::Debug,
    {
        input
            .parse::<T>()
            .map_err(|e| format!("Failed to deserialize: {}", e.fmt()))
    }

    fn deserialize_string(&self, input: &str) -> Result<String, String> {
        Ok(input.trim_matches('"').to_string())
    }

    fn deserialize_list<T: Deserializable>(&self, input: &str) -> Result<Vec<T>, String>;
}

// Implementations for Primitive Types

impl Serializable for String {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_string(self)
    }
}

impl Serializable for &str {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_string(self)
    }
}

impl Serializable for &String {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_string(self)
    }
}

impl Serializable for i32 {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Serializable for &i32 {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Serializable for bool {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Serializable for f64 {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Deserializable for String {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_string(input)
    }
}

impl Deserializable for i32 {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}

impl Deserializable for bool {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}

impl Deserializable for f64 {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}
