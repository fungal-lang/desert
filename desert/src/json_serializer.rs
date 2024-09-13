use crate::desert_display::DesertDisplay;
use crate::serialization::{Deserialize, Deserializer, Serialize, Serializer};
use std::num::{ParseFloatError, ParseIntError};
use std::str::ParseBoolError;
// Ensure DesertDisplay is imported

#[derive(Clone, Default)]
pub struct JsonSerializer;

impl JsonSerializer {
    pub fn new() -> Self {
        JsonSerializer {}
    }
}

// Implement `Serializer` for `JsonSerializer`
impl Serializer for JsonSerializer {
    fn serialize<T: Serialize>(&self, value: &T) -> String {
        value.serialize(self) // Delegates to the `Serialize` trait implementation
    }

    fn serialize_primitive<T: ToString>(&self, value: T) -> String {
        value.to_string()
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", self.escape_string(value))
    }
}

// Implement `Deserializer` for `JsonSerializer`
impl Deserializer for JsonSerializer {
    fn deserialize<T: Deserialize>(&self, input: &str) -> Result<T, String> {
        T::deserialize(self, input) // Delegates to the `Deserialize` trait implementation
    }

    fn deserialize_primitive<T: std::str::FromStr>(&self, input: &str) -> Result<T, String>
    where
        <T as std::str::FromStr>::Err: std::fmt::Debug + DesertDisplay, // Ensure the error type implements `Debug` and `DesertDisplay`
    {
        input
            .parse::<T>()
            .map_err(|e| format!("Failed to deserialize: {}", e.fmt())) // Use `DesertDisplay` formatting
    }

    fn deserialize_string(&self, input: &str) -> Result<String, String> {
        let unescaped = input
            .trim_matches('"')
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
        Ok(unescaped)
    }
}

// Helper function for deserializing lists
fn deserialize_list<T: Deserialize>(
    deserializer: &impl Deserializer,
    input: &str,
) -> Result<Vec<T>, String> {
    input
        .trim_matches(|c| c == '[' || c == ']')
        .split(',')
        .map(|item| deserializer.deserialize::<T>(item.trim()))
        .collect::<Result<Vec<T>, _>>()
}

// Additional Deserialization for Complex Types
impl JsonSerializer {
    pub fn deserialize_vec<T: Deserialize>(&self, input: &str) -> Result<Vec<T>, String> {
        deserialize_list(self, input)
    }

    pub fn deserialize_map<K: Deserialize, V: Deserialize>(
        &self,
        input: &str,
    ) -> Result<Vec<(K, V)>, String> {
        input
            .trim_matches(|c| c == '{' || c == '}')
            .split(',')
            .map(|pair| {
                let parts: Vec<&str> = pair.split(':').collect();
                if parts.len() != 2 {
                    return Err("Invalid map pair".to_string());
                }
                let key = self.deserialize::<K>(parts[0].trim().trim_matches('"'))?;
                let value = self.deserialize::<V>(parts[1].trim())?;
                Ok((key, value))
            })
            .collect()
    }

    pub fn deserialize_option<T: Deserialize>(&self, input: &str) -> Result<Option<T>, String> {
        if input.trim() == "null" {
            Ok(None)
        } else {
            self.deserialize::<T>(input).map(Some)
        }
    }

    pub fn deserialize_tuple<T: Deserialize + Clone>(&self, input: &str) -> Result<(T, T), String> {
        let items: Vec<T> = deserialize_list(self, input)?;
        if items.len() == 2 {
            Ok((items[0].clone(), items[1].clone()))
        } else {
            Err("Failed to deserialize tuple; incorrect number of elements".to_string())
        }
    }
}

// Generic implementation for Vec<T>
impl<T: Serialize> Serialize for Vec<T> {
    fn serialize<S: Serializer>(&self, serializer: &S) -> String {
        let serialized_items: Vec<String> =
            self.iter().map(|item| serializer.serialize(item)).collect();
        format!("[{}]", serialized_items.join(", "))
    }
}

impl<T: Deserialize> Deserialize for Vec<T> {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        let input = input.trim_matches(|c| c == '[' || c == ']');
        input
            .split(',')
            .map(|item| deserializer.deserialize::<T>(item.trim()))
            .collect::<Result<Vec<T>, _>>()
    }
}

// Generic implementation for Option<T>
impl<T: Serialize> Serialize for Option<T> {
    fn serialize<S: Serializer>(&self, serializer: &S) -> String {
        match self {
            Some(ref value) => serializer.serialize(value),
            None => "null".to_string(),
        }
    }
}

impl<T: Deserialize> Deserialize for Option<T> {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        if input.trim() == "null" {
            Ok(None)
        } else {
            deserializer.deserialize::<T>(input).map(Some)
        }
    }
}

// Implement `DesertDisplay` for error types
impl DesertDisplay for ParseIntError {
    fn fmt(&self) -> String {
        self.to_string()
    }
}

impl DesertDisplay for ParseBoolError {
    fn fmt(&self) -> String {
        self.to_string()
    }
}

impl DesertDisplay for ParseFloatError {
    fn fmt(&self) -> String {
        self.to_string()
    }
}

/// Various implementation we luckiliy did not forget to implement

impl Serialize for &str {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
        serializer.serialize_string(self)
    }
}

impl Serialize for i32 {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Serialize for bool {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Serialize for f64 {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
        serializer.serialize_primitive(*self)
    }
}

impl Deserialize for String {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_string(input)
    }
}

impl Deserialize for i32 {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}

impl Deserialize for bool {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}

impl Deserialize for f64 {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_primitive(input)
    }
}
