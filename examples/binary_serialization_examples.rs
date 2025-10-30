// Binary Serialization Examples for Desert
//
// This file demonstrates common usage patterns for Desert's binary serialization.
// These examples can be run as documentation tests or adapted for your use cases.

#![allow(dead_code, unused_variables, unused_imports)]

use desert::binary::{
    serialize_binary, deserialize_binary,
    BinarySerializer, BinaryDeserializer,
    BinarySerializable, BinaryDeserializable,
    SerializationError, DeserializationError,
};
use im::Vector as ImVector;
use std::collections::HashMap;

// ============================================================================
// Example 1: Basic Primitives
// ============================================================================

fn example_basic_primitives() -> Result<(), Box<dyn std::error::Error>> {
    // Serialize individual values
    let integer = 42u32;
    let text = "Hello, Desert!".to_string();
    let flag = true;

    let int_bytes = serialize_binary(&integer)?;
    let text_bytes = serialize_binary(&text)?;
    let flag_bytes = serialize_binary(&flag)?;

    // Deserialize them back
    let decoded_int: u32 = deserialize_binary(&int_bytes.iter().copied().collect::<Vec<_>>())?;
    let decoded_text: String = deserialize_binary(&text_bytes.iter().copied().collect::<Vec<_>>())?;
    let decoded_flag: bool = deserialize_binary(&flag_bytes.iter().copied().collect::<Vec<_>>())?;

    assert_eq!(integer, decoded_int);
    assert_eq!(text, decoded_text);
    assert_eq!(flag, decoded_flag);

    println!("✓ Basic primitives work!");
    Ok(())
}

// ============================================================================
// Example 2: Configuration File
// ============================================================================

#[derive(Debug, PartialEq)]
struct AppConfig {
    app_name: String,
    version: (u32, u32, u32),  // major, minor, patch
    debug_mode: bool,
    max_connections: u32,
    features: Vec<String>,
}

impl BinarySerializable for AppConfig {
    fn serialize_binary(&self, serializer: &mut BinarySerializer) -> Result<(), SerializationError> {
        self.app_name.serialize_binary(serializer)?;
        self.version.serialize_binary(serializer)?;
        self.debug_mode.serialize_binary(serializer)?;
        self.max_connections.serialize_binary(serializer)?;
        self.features.serialize_binary(serializer)?;
        Ok(())
    }
}

impl BinaryDeserializable for AppConfig {
    fn deserialize_binary(deserializer: &mut BinaryDeserializer) -> Result<Self, DeserializationError> {
        Ok(AppConfig {
            app_name: String::deserialize_binary(deserializer)?,
            version: <(u32, u32, u32)>::deserialize_binary(deserializer)?,
            debug_mode: bool::deserialize_binary(deserializer)?,
            max_connections: u32::deserialize_binary(deserializer)?,
            features: Vec::<String>::deserialize_binary(deserializer)?,
        })
    }
}

fn example_config_file() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig {
        app_name: "MyApp".to_string(),
        version: (1, 2, 3),
        debug_mode: true,
        max_connections: 100,
        features: vec![
            "logging".to_string(),
            "metrics".to_string(),
            "auth".to_string(),
        ],
    };

    // Serialize to binary
    let bytes = serialize_binary(&config)?;
    println!("Config serialized to {} bytes", bytes.len());

    // Deserialize back
    let loaded_config: AppConfig = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(config, loaded_config);

    println!("✓ Configuration serialization works!");
    Ok(())
}

// ============================================================================
// Example 3: User Database Record
// ============================================================================

#[derive(Debug, PartialEq)]
struct User {
    id: u64,
    username: String,
    email: Option<String>,
    age: u8,
    roles: Vec<String>,
    metadata: HashMap<String, String>,
}

impl BinarySerializable for User {
    fn serialize_binary(&self, serializer: &mut BinarySerializer) -> Result<(), SerializationError> {
        self.id.serialize_binary(serializer)?;
        self.username.serialize_binary(serializer)?;
        self.email.serialize_binary(serializer)?;
        self.age.serialize_binary(serializer)?;
        self.roles.serialize_binary(serializer)?;
        self.metadata.serialize_binary(serializer)?;
        Ok(())
    }
}

impl BinaryDeserializable for User {
    fn deserialize_binary(deserializer: &mut BinaryDeserializer) -> Result<Self, DeserializationError> {
        Ok(User {
            id: u64::deserialize_binary(deserializer)?,
            username: String::deserialize_binary(deserializer)?,
            email: Option::<String>::deserialize_binary(deserializer)?,
            age: u8::deserialize_binary(deserializer)?,
            roles: Vec::<String>::deserialize_binary(deserializer)?,
            metadata: HashMap::<String, String>::deserialize_binary(deserializer)?,
        })
    }
}

fn example_user_database() -> Result<(), Box<dyn std::error::Error>> {
    let mut metadata = HashMap::new();
    metadata.insert("country".to_string(), "USA".to_string());
    metadata.insert("timezone".to_string(), "PST".to_string());

    let user = User {
        id: 12345,
        username: "alice".to_string(),
        email: Some("alice@example.com".to_string()),
        age: 30,
        roles: vec!["admin".to_string(), "user".to_string()],
        metadata,
    };

    // Serialize
    let bytes = serialize_binary(&user)?;
    println!("User serialized to {} bytes", bytes.len());

    // Deserialize
    let loaded_user: User = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(user, loaded_user);

    println!("✓ User database record works!");
    Ok(())
}

// ============================================================================
// Example 4: Multiple Records in One File
// ============================================================================

fn example_multiple_records() -> Result<(), Box<dyn std::error::Error>> {
    let mut serializer = BinarySerializer::new();

    // Write multiple users
    let users = vec![
        User {
            id: 1,
            username: "alice".to_string(),
            email: Some("alice@example.com".to_string()),
            age: 30,
            roles: vec!["admin".to_string()],
            metadata: HashMap::new(),
        },
        User {
            id: 2,
            username: "bob".to_string(),
            email: None,
            age: 25,
            roles: vec!["user".to_string()],
            metadata: HashMap::new(),
        },
        User {
            id: 3,
            username: "charlie".to_string(),
            email: Some("charlie@example.com".to_string()),
            age: 35,
            roles: vec!["user".to_string(), "moderator".to_string()],
            metadata: HashMap::new(),
        },
    ];

    // Serialize all users
    for user in &users {
        user.serialize_binary(&mut serializer)?;
    }

    let bytes = serializer.finish();
    println!("Serialized {} users to {} bytes", users.len(), bytes.len());

    // Deserialize all users
    let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
    let mut deserializer = BinaryDeserializer::new(&bytes_vec)?;

    let mut loaded_users = Vec::new();
    while !deserializer.is_eof() {
        loaded_users.push(User::deserialize_binary(&mut deserializer)?);
    }

    assert_eq!(users, loaded_users);
    println!("✓ Multiple records work!");
    Ok(())
}

// ============================================================================
// Example 5: Error Handling
// ============================================================================

fn example_error_handling() {
    // Invalid magic bytes
    let bad_data = vec![0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
    let result = BinaryDeserializer::new(&bad_data);
    match result {
        Err(DeserializationError::InvalidMagic { expected, found }) => {
            println!("✓ Correctly detected invalid magic: expected {:?}, found {:?}", expected, found);
        }
        _ => panic!("Should have detected invalid magic"),
    }

    // Unexpected EOF
    let mut serializer = BinarySerializer::new();
    let bytes = serializer.finish();
    let bytes_vec: Vec<u8> = bytes.iter().copied().collect();

    let mut deserializer = BinaryDeserializer::new(&bytes_vec).unwrap();
    let result = deserializer.read_u64();
    match result {
        Err(DeserializationError::UnexpectedEof { expected_bytes, position }) => {
            println!("✓ Correctly detected EOF: needed {} bytes at position {}", expected_bytes, position);
        }
        _ => panic!("Should have detected unexpected EOF"),
    }

    // Invalid boolean
    let mut serializer = BinarySerializer::new();
    serializer.write_u8(0x02).unwrap(); // Invalid bool value
    let bytes = serializer.finish();
    let bytes_vec: Vec<u8> = bytes.iter().copied().collect();

    let mut deserializer = BinaryDeserializer::new(&bytes_vec).unwrap();
    let result = deserializer.read_bool();
    match result {
        Err(DeserializationError::InvalidBoolean { value, position }) => {
            println!("✓ Correctly detected invalid boolean: value {} at position {}", value, position);
        }
        _ => panic!("Should have detected invalid boolean"),
    }
}

// ============================================================================
// Example 6: Working with Immutable Collections
// ============================================================================

fn example_immutable_collections() -> Result<(), Box<dyn std::error::Error>> {
    use im::{Vector, HashMap as ImHashMap, HashSet as ImHashSet};

    // im::Vector
    let vec: Vector<u32> = Vector::from(vec![1, 2, 3, 4, 5]);
    let bytes = serialize_binary(&vec)?;
    let decoded: Vector<u32> = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(vec, decoded);
    println!("✓ im::Vector works!");

    // im::HashMap
    let mut map = ImHashMap::new();
    map.insert("one".to_string(), 1);
    map.insert("two".to_string(), 2);
    map.insert("three".to_string(), 3);

    let bytes = serialize_binary(&map)?;
    let decoded: ImHashMap<String, i32> = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(map, decoded);
    println!("✓ im::HashMap works!");

    // im::HashSet
    let mut set = ImHashSet::new();
    set.insert(1);
    set.insert(2);
    set.insert(3);

    let bytes = serialize_binary(&set)?;
    let decoded: ImHashSet<i32> = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(set, decoded);
    println!("✓ im::HashSet works!");

    Ok(())
}

// ============================================================================
// Example 7: Enum-like Types with Result
// ============================================================================

#[derive(Debug, PartialEq)]
enum Status {
    Success,
    Warning(String),
    Error(String),
}

// Encode as Result-like structure: (tag, optional_message)
impl BinarySerializable for Status {
    fn serialize_binary(&self, serializer: &mut BinarySerializer) -> Result<(), SerializationError> {
        match self {
            Status::Success => {
                serializer.write_u8(0)?;
                serializer.write_string("")?;
            }
            Status::Warning(msg) => {
                serializer.write_u8(1)?;
                serializer.write_string(msg)?;
            }
            Status::Error(msg) => {
                serializer.write_u8(2)?;
                serializer.write_string(msg)?;
            }
        }
        Ok(())
    }
}

impl BinaryDeserializable for Status {
    fn deserialize_binary(deserializer: &mut BinaryDeserializer) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        let msg = deserializer.read_string()?;

        match tag {
            0 => Ok(Status::Success),
            1 => Ok(Status::Warning(msg)),
            2 => Ok(Status::Error(msg)),
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid Status tag: {}", tag),
                position: deserializer.position(),
            }),
        }
    }
}

fn example_enum_types() -> Result<(), Box<dyn std::error::Error>> {
    let statuses = vec![
        Status::Success,
        Status::Warning("Low memory".to_string()),
        Status::Error("Connection failed".to_string()),
    ];

    for status in &statuses {
        let bytes = serialize_binary(status)?;
        let decoded: Status = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
        assert_eq!(status, &decoded);
    }

    println!("✓ Enum-like types work!");
    Ok(())
}

// ============================================================================
// Example 8: Cache with Timestamps
// ============================================================================

#[derive(Debug, PartialEq)]
struct CacheEntry<T> {
    key: String,
    value: T,
    timestamp: u64,
    hits: u32,
}

impl<T: BinarySerializable> BinarySerializable for CacheEntry<T> {
    fn serialize_binary(&self, serializer: &mut BinarySerializer) -> Result<(), SerializationError> {
        self.key.serialize_binary(serializer)?;
        self.value.serialize_binary(serializer)?;
        self.timestamp.serialize_binary(serializer)?;
        self.hits.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for CacheEntry<T> {
    fn deserialize_binary(deserializer: &mut BinaryDeserializer) -> Result<Self, DeserializationError> {
        Ok(CacheEntry {
            key: String::deserialize_binary(deserializer)?,
            value: T::deserialize_binary(deserializer)?,
            timestamp: u64::deserialize_binary(deserializer)?,
            hits: u32::deserialize_binary(deserializer)?,
        })
    }
}

fn example_generic_cache() -> Result<(), Box<dyn std::error::Error>> {
    let entry = CacheEntry {
        key: "user:12345".to_string(),
        value: "Alice".to_string(),
        timestamp: 1635724800,
        hits: 42,
    };

    let bytes = serialize_binary(&entry)?;
    let decoded: CacheEntry<String> = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
    assert_eq!(entry, decoded);

    println!("✓ Generic cache entry works!");
    Ok(())
}

// ============================================================================
// Main: Run All Examples
// ============================================================================

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Running Desert Binary Serialization Examples\n");
    println!("=".repeat(60));

    println!("\n1. Basic Primitives");
    println!("-".repeat(60));
    example_basic_primitives()?;

    println!("\n2. Configuration File");
    println!("-".repeat(60));
    example_config_file()?;

    println!("\n3. User Database Record");
    println!("-".repeat(60));
    example_user_database()?;

    println!("\n4. Multiple Records");
    println!("-".repeat(60));
    example_multiple_records()?;

    println!("\n5. Error Handling");
    println!("-".repeat(60));
    example_error_handling();

    println!("\n6. Immutable Collections");
    println!("-".repeat(60));
    example_immutable_collections()?;

    println!("\n7. Enum-like Types");
    println!("-".repeat(60));
    example_enum_types()?;

    println!("\n8. Generic Cache Entry");
    println!("-".repeat(60));
    example_generic_cache()?;

    println!("\n{}", "=".repeat(60));
    println!("All examples completed successfully! ✓");

    Ok(())
}
