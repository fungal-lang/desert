// core/src/lib.rs

pub mod desert_display;
pub mod json_serializer;
pub mod serialization;

pub use json_serializer::JsonSerializer;
// Re-exporting core traits for easier access
pub use serialization::{Deserializable, Serializable, Serializer};
