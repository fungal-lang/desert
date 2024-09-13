use desert::json_serializer::JsonSerializer;
use desert::serialization::{Deserialize, Deserializer, Serialize, Serializer};
use rand::Rng;
use std::iter;

#[derive(Debug, PartialEq, Clone)]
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

impl Deserialize for SimpleStruct {
    fn deserialize<D: Deserializer + ?Sized>(
        deserializer: &D,
        input: &str,
    ) -> Result<Self, String> {
        let input = input.trim_matches(|c| c == '{' || c == '}').trim();

        let (name, age) = input
            .split(',')
            .map(|pair| {
                let parts: Vec<&str> = pair
                    .split(':')
                    .map(|s| s.trim().trim_matches('"'))
                    .collect();
                if parts.len() != 2 {
                    return Err("Invalid input format".to_string());
                }
                Ok((parts[0], parts[1]))
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .fold((None, None), |(name, age), (key, value)| match key {
                "name" => (
                    Some(
                        deserializer
                            .deserialize::<String>(value)
                            .unwrap_or_else(|_| "".to_string()),
                    ),
                    age,
                ),
                "age" => (
                    name,
                    Some(deserializer.deserialize::<i32>(value).unwrap_or_else(|_| 0)),
                ),
                _ => (name, age),
            });

        let name = name.ok_or_else(|| "Missing field: name".to_string())?;
        let age = age.ok_or_else(|| "Missing field: age".to_string())?;

        Ok(SimpleStruct { name, age })
    }
}

fn random_string(length: usize) -> String {
    iter::repeat(())
        .map(|()| rand::thread_rng().sample(rand::distr::Alphanumeric))
        .map(char::from)
        .take(length)
        .collect()
}

fn random_simple_struct() -> SimpleStruct {
    let name_len = rand::thread_rng().gen_range(1..=10);
    let name = rand::thread_rng()
        .sample_iter(&rand::distr::Alphanumeric)
        .take(name_len)
        .map(char::from)
        .collect();
    let age = rand::thread_rng().gen_range(0..=100);
    SimpleStruct { name, age }
}

#[test]
fn test_round_trip_serialization() {
    let serializer = JsonSerializer::new();
    let deserializer = JsonSerializer::new();

    for _ in 0..100 {
        let original = random_simple_struct();
        let serialized = original.serialize(&serializer);
        let deserialized =
            SimpleStruct::deserialize(&deserializer, &serialized).unwrap_or_else(|err| {
                panic!("Failed to deserialize: {}", err);
            });

        assert_eq!(original, deserialized);
    }
}
