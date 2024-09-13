use desert::serialization::{Deserialize, Deserializer};
use desert::JsonSerializer;

#[derive(Debug, PartialEq)]
struct SimpleStruct {
    name: String,
    age: i32,
}

impl Deserialize for SimpleStruct {
    fn deserialize<D: Deserializer + ?Sized>(
        _deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        if input == "{\"name\": \"Alice\", \"age\": 30}" {
            Ok(SimpleStruct {
                name: "Alice".to_string(),
                age: 30,
            })
        } else {
            Err("Deserialization error".to_string())
        }
    }
}

#[test]
fn test_invalid_deserialize() {
    let deserializer = JsonSerializer::new();
    let invalid_input = "{\"name\": 123, \"age\": \"Alice\"}";
    assert!(SimpleStruct::deserialize(&deserializer, invalid_input).is_err());
}
