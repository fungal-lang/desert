use desert::json_serializer::JsonSerializer;
use desert::serialization::{Serialize, Serializer};

#[derive(Debug)]
struct SimpleStruct {
    name: String,
    age: i32,
}

impl Serialize for SimpleStruct {
    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
        format!(
            "{{\"name\": {}, \"age\": {}}}",
            serializer.serialize_string(&self.name),
            serializer.serialize(&self.age)
        )
    }
}

#[test]
fn test_serialize_struct() {
    let serializer = JsonSerializer::new();
    let simple = SimpleStruct {
        name: "Alice".to_string(),
        age: 30,
    };

    let result = simple.serialize(&serializer);
    assert_eq!(result, "{\"name\": \"Alice\", \"age\": 30}");
}
