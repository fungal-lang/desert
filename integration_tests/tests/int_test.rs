use core::serialization::{
    Deserializable as DeserializeTrait, Deserializer, Serializable as SerializeTrait, Serializer,
};
use macros::{Deserialize, Serialize}; // Import the procedural macros

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct TestStruct {
    field1: String,
    field2: i32,
}

struct JsonSerializer;

impl Serializer for JsonSerializer {
    fn serialize<T: SerializeTrait + ?Sized>(&self, value: &T) -> String {
        value.serialize(self)
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", value)
    }
}

impl Deserializer for JsonSerializer {
    fn deserialize<T: DeserializeTrait>(&self, input: &str) -> Result<T, String> {
        T::deserialize(self, input)
    }

    fn deserialize_list<T: DeserializeTrait>(&self, input: &str) -> Result<Vec<T>, String> {
        input
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|item| self.deserialize(item))
            .collect()
    }
}

#[test]
fn test_derive_macros() {
    let serializer = JsonSerializer;
    let deserializer = JsonSerializer;

    let original = TestStruct {
        field1: "Test".to_string(),
        field2: 42,
    };

    let serialized = serializer.serialize(&original);
    let deserialized: TestStruct = deserializer.deserialize(&serialized).unwrap();

    assert_eq!(original, deserialized);
}
