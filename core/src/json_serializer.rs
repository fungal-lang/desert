use crate::desert_display::DesertDisplay;
use crate::serialization::{Deserializable, Deserializer, Serializable, Serializer};
use std::num::{ParseFloatError, ParseIntError};
use std::str::ParseBoolError;

// Ensure DesertDisplay is implemented for error types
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

#[derive(Clone, Default)]
pub struct JsonSerializer;

impl JsonSerializer {
    pub fn new() -> Self {
        JsonSerializer {}
    }
}

// Implement `Deserializer` for `JsonSerializer`
impl Serializer for JsonSerializer {
    fn serialize<T: Serializable + ?Sized>(&self, value: &T) -> String {
        value.serialize(self)
    }

    fn serialize_primitive<T: ToString>(&self, value: T) -> String {
        value.to_string()
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", self.escape_string(value))
    }
}

impl Deserializer for JsonSerializer {
    fn deserialize<T: Deserializable>(&self, input: &str) -> Result<T, String> {
        T::deserialize(self, input)
    }

    fn deserialize_primitive<T: std::str::FromStr>(&self, input: &str) -> Result<T, String>
    where
        <T as std::str::FromStr>::Err: std::fmt::Debug + DesertDisplay,
    {
        input
            .parse::<T>()
            .map_err(|e| format!("Failed to deserialize: {}", e.fmt()))
    }

    fn deserialize_string(&self, input: &str) -> Result<String, String> {
        let unescaped = input
            .trim_matches('"')
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
        Ok(unescaped)
    }

    fn deserialize_list<T: Deserializable>(&self, input: &str) -> Result<Vec<T>, String> {
        input
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .map(|item| self.deserialize::<T>(item.trim()))
            .collect::<Result<Vec<T>, _>>()
    }
}

// Generic implementation for Vec<T>
impl<T: Serializable> Serializable for Vec<T> {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        let serialized_items: Vec<String> =
            self.iter().map(|item| serializer.serialize(item)).collect();
        format!("[{}]", serialized_items.join(", "))
    }
}

impl<T: Deserializable> Deserializable for Vec<T> {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        deserializer.deserialize_list(input)
    }
}

// Generic implementation for Option<T>
impl<T: Serializable> Serializable for Option<T> {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        match self {
            Some(ref value) => serializer.serialize(value),
            None => "null".to_string(),
        }
    }
}

impl<T: Deserializable> Deserializable for Option<T> {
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

// Implementations for Primitive Types
// impl Serialize for &str {
//     fn serialize<S: Serializer>(&self, serializer: &S) -> String {
//         serializer.serialize_string(self)
//     }
// }
//
// impl Serialize for i32 {
//     fn serialize<S: Serializer>(&self, serializer: &S) -> String {
//         serializer.serialize_primitive(*self)
//     }
// }
//
// impl Serialize for bool {
//     fn serialize<S: Serializer>(&self, serializer: &S) -> String {
//         serializer.serialize_primitive(*self)
//     }
// }
//
// impl Serialize for f64 {
//     fn serialize<S: Serializer>(&self, serializer: &S) -> String {
//         serializer.serialize_primitive(*self)
//     }
// }
//
// impl Deserialize for String {
//     fn deserialize<D: Deserializer + ?Sized>(
//         deserializer: &D,
//         input: &str,
//     ) -> Result<Self, String> {
//         deserializer.deserialize_string(input)
//     }
// }
//
// impl Deserialize for i32 {
//     fn deserialize<D: Deserializer + ?Sized>(
//         deserializer: &D,
//         input: &str,
//     ) -> Result<Self, String> {
//         deserializer.deserialize_primitive(input)
//     }
// }
//
// impl Deserialize for bool {
//     fn deserialize<D: Deserializer + ?Sized>(
//         deserializer: &D,
//         input: &str,
//     ) -> Result<Self, String> {
//         deserializer.deserialize_primitive(input)
//     }
// }
//
// impl Deserialize for f64 {
//     fn deserialize<D: Deserializer + ?Sized>(
//         deserializer: &D,
//         input: &str,
//     ) -> Result<Self, String> {
//         deserializer.deserialize_primitive(input)
//     }
// }
