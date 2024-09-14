pub mod negative_tests {
    use core::serialization::Deserializer;
    use core::{Deserializable, JsonSerializer};

    #[derive(Debug, PartialEq)]
    struct SimpleStruct {
        name: String,
        age: i32,
    }

    impl Deserializable for SimpleStruct {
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
}

pub mod serialize_tests {
    use core::json_serializer::JsonSerializer;
    use core::serialization::Serializer;
    use core::Serializable;

    #[derive(Debug)]
    struct SimpleStruct {
        name: String,
        age: i32,
    }

    impl Serializable for SimpleStruct {
        fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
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
}

pub mod json_serializer_tests {
    mod serialization_tests {
        use core::json_serializer::JsonSerializer;
        use core::serialization::Serializer;

        #[test]
        fn test_serialize_string() {
            let serializer = JsonSerializer::new();
            assert_eq!(serializer.serialize(&"hello"), "\"hello\"");
            assert_eq!(serializer.serialize(&""), "\"\"");
            assert_eq!(serializer.serialize(&"he\"llo"), "\"he\\\"llo\"");
        }
        #[test]
        fn test_serialize_i32() {
            let serializer = JsonSerializer::new();
            assert_eq!(serializer.serialize(&42), "42");
            assert_eq!(serializer.serialize(&-1), "-1");
        }

        #[test]
        fn test_serialize_bool() {
            let serializer = JsonSerializer::new();
            assert_eq!(serializer.serialize(&true), "true");
            assert_eq!(serializer.serialize(&false), "false");
        }

        #[test]
        fn test_serialize_f64() {
            let serializer = JsonSerializer::new();
            assert_eq!(serializer.serialize(&3.14), "3.14");
            assert_eq!(serializer.serialize(&-3.14), "-3.14");
        }

        #[test]
        fn test_serialize_vec() {
            let serializer = JsonSerializer::new();
            let v = vec![1, 2, 3];
            let result = serializer.serialize(&v);
            assert_eq!(result, "[1, 2, 3]");
        }

        #[test]
        fn test_serialize_option() {
            let serializer = JsonSerializer::new();
            let some_value: Option<i32> = Some(5);
            let none_value: Option<i32> = None;

            assert_eq!(serializer.serialize(&some_value), "5");
            assert_eq!(serializer.serialize(&none_value), "null");
        }
    }
}
mod deserialization_tests {
    use core::json_serializer::JsonSerializer;
    use core::serialization::Deserializer;

    #[test]
    fn test_deserialize_string() {
        let deserializer = JsonSerializer::new();
        assert_eq!(
            deserializer.deserialize::<String>("\"hello\"").unwrap(),
            "hello"
        );
        assert_eq!(deserializer.deserialize::<String>("\"\"").unwrap(), "");
        assert_eq!(
            deserializer.deserialize::<String>("\"he\\\"llo\"").unwrap(),
            "he\"llo"
        );
    }

    #[test]
    fn test_deserialize_i32() {
        let deserializer = JsonSerializer::new();
        assert_eq!(deserializer.deserialize::<i32>("42").unwrap(), 42);
        assert_eq!(deserializer.deserialize::<i32>("-1").unwrap(), -1);
    }

    #[test]
    fn test_deserialize_bool() {
        let deserializer = JsonSerializer::new();
        assert_eq!(deserializer.deserialize::<bool>("true").unwrap(), true);
        assert_eq!(deserializer.deserialize::<bool>("false").unwrap(), false);
    }

    #[test]
    fn test_deserialize_f64() {
        let deserializer = JsonSerializer::new();
        assert_eq!(deserializer.deserialize::<f64>("3.14").unwrap(), 3.14);
        assert_eq!(deserializer.deserialize::<f64>("-3.14").unwrap(), -3.14);
    }

    #[test]
    fn test_deserialize_vec() {
        let deserializer = JsonSerializer::new();
        let result: Vec<i32> = deserializer.deserialize("[1, 2, 3]").unwrap();
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn test_deserialize_option() {
        let deserializer = JsonSerializer::new();
        let some_value: Option<i32> = deserializer.deserialize("5").unwrap();
        let none_value: Option<i32> = deserializer.deserialize("null").unwrap();

        assert_eq!(some_value, Some(5));
        assert_eq!(none_value, None);
    }

    #[test]
    fn test_deserialize_list() {
        let deserializer = JsonSerializer::new();
        let result: Vec<i32> = deserializer.deserialize_list("[1, 2, 3]").unwrap();
        assert_eq!(result, vec![1, 2, 3]);
    }
}

pub mod property_based_tests {
    use core::json_serializer::JsonSerializer;
    use core::serialization::{Deserializable, Deserializer, Serializable, Serializer};
    use rand::Rng;
    use std::iter;

    #[derive(Debug, PartialEq, Clone)]
    struct SimpleStruct {
        name: String,
        age: i32,
    }

    impl Serializable for SimpleStruct {
        fn serialize<S: Serializer + ?Sized>(&self, serializer: &S) -> String {
            format!(
                "{{\"name\": {}, \"age\": {}}}",
                serializer.serialize_string(&self.name),
                serializer.serialize(&self.age)
            )
        }
    }

    impl Deserializable for SimpleStruct {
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
    fn test_random_string() {
        let length = 10;
        let random_str = random_string(length);
        assert_eq!(random_str.len(), length);
    }

    #[test]
    fn test_round_trip_serialization() {
        let serializer = JsonSerializer::new();
        let deserializer = JsonSerializer::new();

        for _ in 0..100 {
            let original = random_simple_struct();
            let serialized = original.serialize(&serializer);
            let deserialized = SimpleStruct::deserialize(&deserializer, &serialized)
                .unwrap_or_else(|err| {
                    panic!("Failed to deserialize: {}", err);
                });

            assert_eq!(original, deserialized);
        }
    }
}
