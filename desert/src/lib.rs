// desert/src/lib.rs

mod desert_display;
pub mod json_serializer;
pub mod serialization;

pub use json_serializer::JsonSerializer;
// Re-exporting core traits for easier access
pub use serialization::{Deserialize, Serialize, Serializer};
