# Desert Binary Serialization Guide

## Overview

Desert's binary serialization provides efficient, type-safe binary encoding/decoding following the Desert Binary Format Specification. The implementation is designed to be simple enough to port to Fungal when self-hosting, while being production-ready for current use.

## Design Philosophy

### Pure Core + Imperative Shell

The binary serialization follows Fungal's "Pure Core + Imperative Shell" architectural pattern:

- **Pure Core (Return Values)**: `BinarySerializer::finish()` returns `im::Vector<u8>` (immutable)
- **Imperative Shell (Internal Building)**: Uses `Vec<u8>` internally for efficient buffer building
- **Clean Interface**: Users interact with immutable values while implementation uses efficient mutation internally

### Alignment with Fungal

- **Immutable Results**: Returns `im::Vector<u8>` to align with Fungal's immutable-first philosophy
- **Portable Design**: Simple enough to reimplement in Fungal without Rust-specific tricks
- **No External Dependencies**: Only uses `im` crate for immutable collections (which Fungal will have)

## Quick Start

### Basic Serialization

```rust
use desert::binary::{serialize_binary, deserialize_binary};

// Serialize a primitive
let value = 42u32;
let bytes = serialize_binary(&value)?;

// Deserialize back
let decoded: u32 = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
assert_eq!(value, decoded);
```

### Using Serializer Directly

```rust
use desert::binary::BinarySerializer;

let mut serializer = BinarySerializer::new();
serializer.write_u32(42)?;
serializer.write_string("hello")?;
serializer.write_bool(true)?;

let bytes = serializer.finish(); // Returns im::Vector<u8>
```

### Using Deserializer Directly

```rust
use desert::binary::BinaryDeserializer;

let bytes: Vec<u8> = /* ... */;
let mut deserializer = BinaryDeserializer::new(&bytes)?;

let value = deserializer.read_u32()?;
let text = deserializer.read_string()?;
let flag = deserializer.read_bool()?;
```

## Supported Types

### Primitives

All primitive types are supported with fixed-width encoding:

```rust
// Boolean (1 byte: 0x00 or 0x01)
let b: bool = true;

// Unsigned integers (little-endian)
let u8_val: u8 = 255;
let u16_val: u16 = 65535;
let u32_val: u32 = 4294967295;
let u64_val: u64 = 18446744073709551615;

// Signed integers (little-endian)
let i8_val: i8 = -128;
let i16_val: i16 = -32768;
let i32_val: i32 = -2147483648;
let i64_val: i64 = -9223372036854775808;

// Floating point (IEEE 754, little-endian)
let f32_val: f32 = 3.14;
let f64_val: f64 = 2.718281828;

// String (varint length + UTF-8 bytes)
let s: String = "Hello, Desert!".to_string();

// Unit type (0 bytes)
let unit: () = ();
```

### Platform-Specific Types

usize/isize are serialized as u64/i64 for cross-platform compatibility:

```rust
let size: usize = 12345;
let signed_size: isize = -12345;

// Serialized as u64/i64, validated on deserialization
let bytes = serialize_binary(&size)?;
let decoded: usize = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
```

### Option and Result

```rust
// Option<T>
let some: Option<u32> = Some(42);
let none: Option<u32> = None;

// Result<T, E>
let ok: Result<u32, String> = Ok(42);
let err: Result<u32, String> = Err("error".to_string());

// Nested types work too
let nested: Option<Option<u32>> = Some(Some(42));
```

### Collections

#### Standard Collections

```rust
use std::collections::{HashMap, HashSet};

// Vec<T>
let vec: Vec<u32> = vec![1, 2, 3, 4, 5];

// HashMap<K, V>
let mut map = HashMap::new();
map.insert("key1".to_string(), 100);
map.insert("key2".to_string(), 200);

// HashSet<T>
let mut set = HashSet::new();
set.insert(1);
set.insert(2);
set.insert(3);
```

#### Immutable Collections

```rust
use im::{Vector, HashMap as ImHashMap, HashSet as ImHashSet};

// im::Vector<T>
let vec: Vector<u32> = Vector::from(vec![1, 2, 3, 4, 5]);

// im::HashMap<K, V>
let mut map = ImHashMap::new();
map.insert("key1".to_string(), 100);
map.insert("key2".to_string(), 200);

// im::HashSet<T>
let mut set = ImHashSet::new();
set.insert(1);
set.insert(2);
set.insert(3);
```

### Tuples

Tuples of 2-12 elements are supported:

```rust
// Tuple of 2
let tuple2: (u32, String) = (42, "hello".to_string());

// Tuple of 3
let tuple3: (u32, String, bool) = (42, "hello".to_string(), true);

// Up to 12 elements
let tuple12: (u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, bool, String) =
    (1, 2, 3, 4, -1, -2, -3, -4, 3.14, 2.71, true, "test".to_string());
```

### Smart Pointers

```rust
use std::rc::Rc;
use std::sync::Arc;

// Box<T>
let boxed: Box<u32> = Box::new(42);

// Rc<T>
let rc: Rc<String> = Rc::new("hello".to_string());

// Arc<T>
let arc: Arc<Vec<u32>> = Arc::new(vec![1, 2, 3]);
```

## Binary Format Details

### Header

Every Desert binary file starts with an 8-byte header:

```
[0-3]   Magic bytes: "DSRT" (0x44 0x53 0x52 0x54)
[4-7]   Version: u32 (current: 1, little-endian)
```

### Encoding Rules

- **Byte Order**: Little-endian for all multi-byte values
- **Boolean**: Single byte (0x00 = false, 0x01 = true)
- **Fixed-Width Integers**: u8=1 byte, u16=2 bytes, u32=4 bytes, u64=8 bytes (same for signed)
- **Floating Point**: IEEE 754 binary format (f32=4 bytes, f64=8 bytes)
- **Varint**: LEB128 encoding for lengths (1-10 bytes depending on value)
- **String**: [varint length][UTF-8 bytes]
- **Option**: [tag byte 0x00=None, 0x01=Some][value if Some]
- **Result**: [tag byte 0x00=Ok, 0x01=Err][value]
- **Collection**: [varint length][elements...]
- **Tuple**: [element1][element2]...[elementN] (no length prefix)

### Safety Features

- **Magic Validation**: Ensures file is Desert format
- **Version Checking**: Detects format version mismatches
- **UTF-8 Validation**: Strings must be valid UTF-8
- **Boolean Validation**: Only 0x00 or 0x01 accepted
- **Collection Size Limits**: Maximum 1,000,000 elements to prevent memory exhaustion
- **EOF Detection**: Reports position and expected bytes

## Error Handling

### SerializationError

```rust
pub enum SerializationError {
    SerializeFailed { type_name: String, message: String },
    Io(String),
}
```

### DeserializationError

```rust
pub enum DeserializationError {
    InvalidMagic { expected: [u8; 4], found: [u8; 4] },
    VersionMismatch { expected: u32, found: u32 },
    UnexpectedType { expected: String, found: String, position: usize },
    MissingField { field: String, type_name: String },
    InvalidFormat { message: String, position: usize },
    ParseError { type_name: String, message: String },
    UnexpectedEof { expected_bytes: usize, position: usize },
    InvalidBoolean { value: u8, position: usize },
    InvalidUtf8 { position: usize, message: String },
    VarintError(VarintError),
    CollectionTooLarge { size: u64, max_size: u64 },
}
```

All errors include context (position, expected values) for debugging.

## Advanced Usage

### Custom Type Serialization

For structs, manually serialize each field:

```rust
use desert::binary::{BinarySerializer, BinaryDeserializer};
use desert::binary::{BinarySerializable, BinaryDeserializable};
use desert::binary::{SerializationError, DeserializationError};

#[derive(Debug, PartialEq)]
struct User {
    id: u64,
    name: String,
    email: Option<String>,
    age: u8,
}

impl BinarySerializable for User {
    fn serialize_binary(&self, serializer: &mut BinarySerializer)
        -> Result<(), SerializationError>
    {
        self.id.serialize_binary(serializer)?;
        self.name.serialize_binary(serializer)?;
        self.email.serialize_binary(serializer)?;
        self.age.serialize_binary(serializer)?;
        Ok(())
    }
}

impl BinaryDeserializable for User {
    fn deserialize_binary(deserializer: &mut BinaryDeserializer)
        -> Result<Self, DeserializationError>
    {
        Ok(User {
            id: u64::deserialize_binary(deserializer)?,
            name: String::deserialize_binary(deserializer)?,
            email: Option::<String>::deserialize_binary(deserializer)?,
            age: u8::deserialize_binary(deserializer)?,
        })
    }
}

// Usage
let user = User {
    id: 12345,
    name: "Alice".to_string(),
    email: Some("alice@example.com".to_string()),
    age: 30,
};

let bytes = serialize_binary(&user)?;
let decoded: User = deserialize_binary(&bytes.iter().copied().collect::<Vec<_>>())?;
assert_eq!(user, decoded);
```

### Streaming Multiple Values

```rust
let mut serializer = BinarySerializer::new();

// Write multiple values
for value in &values {
    value.serialize_binary(&mut serializer)?;
}

let bytes = serializer.finish();

// Read them back
let mut deserializer = BinaryDeserializer::new(&bytes.iter().copied().collect::<Vec<_>>())?;

let mut decoded_values = Vec::new();
while !deserializer.is_eof() {
    decoded_values.push(T::deserialize_binary(&mut deserializer)?);
}
```

## Performance Considerations

### Efficient Patterns

✅ **Good**: Use serializer directly for multiple values
```rust
let mut serializer = BinarySerializer::new();
for item in large_collection {
    item.serialize_binary(&mut serializer)?;
}
let bytes = serializer.finish();
```

❌ **Avoid**: Creating new serializer for each value
```rust
// Less efficient
for item in large_collection {
    let bytes = serialize_binary(&item)?; // Creates new serializer each time
}
```

### Memory Usage

- Serializer uses `Vec<u8>` internally with automatic growth
- Deserializer operates on borrowed slice (no copies)
- Collections pre-allocate based on encoded length
- Safety limit: 1 million elements per collection

## Integration with Fungal

When porting to Fungal:

1. **Immutable Collections**: Already using `im::Vector<u8>` for output
2. **Simple Implementation**: No unsafe code, no complex dependencies
3. **Pure Functions**: Deserialization is a pure transformation
4. **Clear Separation**: Serializer mutates internally but returns immutable result

The design explicitly avoids Rust-specific features that Fungal won't have:

- ❌ No proc macros (derive)
- ❌ No unsafe code
- ❌ No complex lifetime parameters
- ❌ No trait objects
- ✅ Simple pattern matching
- ✅ Basic generics
- ✅ Error handling with Result

## Testing

Comprehensive test suite covers:

- ✅ All primitive types
- ✅ Option and Result
- ✅ Standard and immutable collections
- ✅ Tuples (2-12 elements)
- ✅ Smart pointers
- ✅ Empty collections
- ✅ Large collections (10,000+ elements)
- ✅ UTF-8 edge cases (emoji, mixed scripts)
- ✅ Boundary values (min/max, infinity, NaN)
- ✅ Deeply nested structures
- ✅ Real-world structures
- ✅ Error cases (invalid magic, version, EOF, etc.)

Run tests with:
```bash
cargo test --lib binary
```

## See Also

- [Binary Format Specification](BINARY_FORMAT_SPEC.md) - Complete format details
- [Varint Encoding](../core/src/varint.rs) - LEB128 implementation
- [Binary Module Source](../core/src/binary.rs) - Implementation

## FAQ

**Q: Why im::Vector<u8> instead of Vec<u8>?**
A: Aligns with Fungal's immutable-first philosophy. Fungal's standard vector will be immutable, so this makes porting easier.

**Q: Can I use this for network protocols?**
A: Yes! The format is well-defined, versioned, and platform-independent (little-endian, cross-platform safe).

**Q: What about versioning?**
A: The 4-byte version header allows format evolution. Deserializer checks version and can reject incompatible formats.

**Q: How do I handle enum types?**
A: Manually implement traits using tag bytes. See the Result<T,E> implementation in binary.rs as an example.

**Q: Is it self-describing?**
A: No. You must know the type schema to deserialize. This keeps format compact and efficient.

**Q: What about backwards compatibility?**
A: Version header enables detection. Future versions could support multiple formats based on version number.
