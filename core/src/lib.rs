// core/src/lib.rs

pub mod binary;
pub mod desert_display;
pub mod json_serializer;
pub mod serialization;
pub mod toml_deserializer;
pub mod toml_parser;
pub mod toml_serializer;
pub mod utils;
pub mod varint;

pub use json_serializer::JsonSerializer;
pub use toml_deserializer::{parse_toml, TomlDeserializationError, TomlValue};
pub use toml_serializer::TomlSerializer;
// Re-exporting core traits for easier access
pub use binary::{BinaryDeserializer, BinarySerializer};
pub use serialization::{Deserializable, Serializable, Serializer};
