// use core::serialization::{
//     Deserializable as DeserializeTrait, Deserializer, Serializable as SerializeTrait, Serializer,
// };
// use core::utils::parse_str_to_map;
// use macros::{Deserialize, Serialize};
//
// #[derive(Serialize, Deserialize, PartialEq, Debug)]
// struct TestStruct {
//     field1: String,
//     field2: i32,
//     field3: bool,
//     field4: f64,
// }
//
// #[derive(Serialize, Deserialize, PartialEq, Debug)]
// enum TestEnum {
//     VariantA { x: i32, y: i32 },
//     VariantB(String, i32),
//     VariantC,
// }
//
// struct JsonSerializer;
//
// impl Serializer for JsonSerializer {
//     fn serialize<T: SerializeTrait + ?Sized>(&self, value: &T) -> String {
//         value.serialize(self)
//     }
//
//     fn serialize_string(&self, value: &str) -> String {
//         format!("\"{}\"", value)
//     }
// }
//
// impl Deserializer for JsonSerializer {
//     fn deserialize<T: DeserializeTrait>(&self, input: &str) -> Result<T, String> {
//         T::deserialize(self, input)
//     }
//
//     fn deserialize_list<T: DeserializeTrait>(&self, input: &str) -> Result<Vec<T>, String> {
//         input
//             .trim_matches(|c| c == '[' || c == ']')
//             .split(", ")
//             .map(|item| self.deserialize(item))
//             .collect()
//     }
// }
//
// #[test]
// fn test_derive_macros() {
//     let serializer = JsonSerializer;
//     let deserializer = JsonSerializer;
//
//     // Test serialization and deserialization of TestStruct
//     let original_struct = TestStruct {
//         field1: "Test".to_string(),
//         field2: 42,
//         field3: false,
//         field4: 0.0,
//     };
//
//     let serialized_struct = serializer.serialize(&original_struct);
//     let deserialized_struct: TestStruct = deserializer.deserialize(&serialized_struct).unwrap();
//
//     assert_eq!(original_struct, deserialized_struct);
//
//     // Test serialization and deserialization of TestEnum::VariantA
//     let original_enum_a = TestEnum::VariantA { x: 1, y: 2 };
//     let serialized_enum_a = serializer.serialize(&original_enum_a);
//     let deserialized_enum_a: TestEnum = deserializer.deserialize(&serialized_enum_a).unwrap();
//
//     assert_eq!(original_enum_a, deserialized_enum_a);
//
//     // Test serialization and deserialization of TestEnum::VariantB
//     let original_enum_b = TestEnum::VariantB("Example".to_string(), 99);
//     let serialized_enum_b = serializer.serialize(&original_enum_b);
//     let deserialized_enum_b: TestEnum = deserializer.deserialize(&serialized_enum_b).unwrap();
//
//     assert_eq!(original_enum_b, deserialized_enum_b);
//
//     // Test serialization and deserialization of TestEnum::VariantC
//     let original_enum_c = TestEnum::VariantC;
//     let serialized_enum_c = serializer.serialize(&original_enum_c);
//     let deserialized_enum_c: TestEnum = deserializer.deserialize(&serialized_enum_c).unwrap();
//
//     assert_eq!(original_enum_c, deserialized_enum_c);
// }
