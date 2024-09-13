use desert::json_serializer::JsonSerializer;
use desert::serialization::{Deserializer, Serializer};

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

// Update other tests similarly...
