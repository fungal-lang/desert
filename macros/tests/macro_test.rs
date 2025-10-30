use desert::serialization::Deserializer;
use desert::{Deserializable, Serializable, Serializer};

#[derive(PartialEq, Debug)]
struct TestStruct {
    name: String,
    age: i32,
}

struct JsonSerializer;

impl Serializer for JsonSerializer {
    fn serialize<T>(&self, value: &T) -> String
    where
        T: Serializable + ?Sized,
    {
        value.serialize(self)
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", value)
    }
}

impl Deserializer for JsonSerializer {
    fn deserialize<T>(&self, input: &str) -> Result<T, String>
    where
        T: Deserializable,
    {
        T::deserialize(self, input)
    }

    fn deserialize_list<T: Deserializable>(&self, input: &str) -> Result<Vec<T>, String> {
        input
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|item| self.deserialize(item))
            .collect()
    }
}

impl Serializer for &JsonSerializer {
    fn serialize<T>(&self, value: &T) -> String
    where
        T: Serializable + ?Sized,
    {
        value.serialize(*self)
    }

    fn serialize_string(&self, value: &str) -> String {
        format!("\"{}\"", value)
    }
}

impl Deserializer for &JsonSerializer {
    fn deserialize<T>(&self, input: &str) -> Result<T, String>
    where
        T: Deserializable,
    {
        T::deserialize(*self, input)
    }

    fn deserialize_list<T: Deserializable>(&self, input: &str) -> Result<Vec<T>, String> {
        input
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|item| self.deserialize(item))
            .collect()
    }
}

impl Deserializable for TestStruct {
    fn deserialize<D>(_: &D, input: &str) -> Result<Self, String>
    where
        D: Deserializer,
    {
        let parts: Vec<&str> = input
            .trim_matches(|c| c == '{' || c == '}')
            .split(',')
            .collect();
        if parts.len() != 2 {
            return Err("Invalid input".to_string());
        }

        let name_part = parts[0].split(':').nth(1).ok_or("Invalid name part")?;
        let age_part = parts[1].split(':').nth(1).ok_or("Invalid age part")?;

        let name = name_part.trim_matches('"').to_string();
        let age = age_part.parse::<i32>().map_err(|_| "Invalid age")?;

        Ok(TestStruct { name, age })
    }
}
impl Serializable for TestStruct {
    fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
        format!(
            "{{\"name\":{},\"age\":{}}}",
            serializer.serialize_string(&self.name),
            self.age
        )
    }
}

#[test]
fn test_serialize_deserialize() {
    let serializer = JsonSerializer;
    let deserializer = JsonSerializer;

    let original = TestStruct {
        name: "Alice".to_string(),
        age: 30,
    };

    let serialized = serializer.serialize(&original);
    let deserialized: TestStruct = deserializer.deserialize(&serialized).unwrap();

    assert_eq!(original, deserialized);
}
