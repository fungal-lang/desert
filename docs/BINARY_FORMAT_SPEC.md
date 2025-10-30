# Desert Binary Format Specification

**Version**: 1.0
**Date**: October 30, 2025
**Status**: Draft

---

## Overview

The Desert binary format is a compact, efficient serialization format designed for:
- Fast serialization/deserialization
- Small output size (target: 3-5x smaller than JSON)
- Type safety and correctness
- Forward/backward compatibility via versioning

### Design Principles

1. **Little-endian byte order** - Matches most modern architectures (x86, ARM)
2. **Fixed-width for primitives** - Predictable sizes, fast access
3. **Variable-length for collections** - Efficient for varying sizes
4. **Type tags for enums** - Discriminate variants at runtime
5. **Version headers** - Support format evolution

---

## File Structure

Every Desert binary file has this structure:

```
[Header: 8 bytes]
[Data: variable length]
```

### Header Format

```
Offset | Size | Type   | Description
-------|------|--------|-------------
0      | 4    | [u8;4] | Magic bytes: "DSRT" (0x44 0x53 0x52 0x54)
4      | 4    | u32    | Format version (little-endian)
```

**Current Version**: `1` (0x01 0x00 0x00 0x00)

**Version Semantics**:
- Increment on any breaking format change
- Deserializer must check version and error on mismatch
- Future: Support migration between versions

---

## Primitive Types

### Integers

All integers are encoded in **little-endian** format with fixed width:

| Rust Type | Size | Format | Example (value 42) |
|-----------|------|--------|-------------------|
| `u8`      | 1    | Unsigned byte | `0x2A` |
| `i8`      | 1    | Two's complement | `0x2A` |
| `u16`     | 2    | LE unsigned | `0x2A 0x00` |
| `i16`     | 2    | LE two's complement | `0x2A 0x00` |
| `u32`     | 4    | LE unsigned | `0x2A 0x00 0x00 0x00` |
| `i32`     | 4    | LE two's complement | `0x2A 0x00 0x00 0x00` |
| `u64`     | 8    | LE unsigned | `0x2A 0x00 0x00 0x00 0x00 0x00 0x00 0x00` |
| `i64`     | 8    | LE two's complement | `0x2A 0x00 0x00 0x00 0x00 0x00 0x00 0x00` |

**Special cases**:
- `usize`: Serialized as `u64`, deserialized with range check (must fit in target usize)
- `isize`: Serialized as `i64`, deserialized with range check

**Example: i32 value -42**:
```
0xD6 0xFF 0xFF 0xFF  (two's complement little-endian)
```

### Floating Point

IEEE 754 standard, little-endian byte order:

| Rust Type | Size | Format | Example (3.14) |
|-----------|------|--------|----------------|
| `f32`     | 4    | IEEE 754 single | `0xC3 0xF5 0x48 0x40` |
| `f64`     | 8    | IEEE 754 double | `0x1F 0x85 0xEB 0x51 0xB8 0x1E 0x09 0x40` |

**Special values**:
- NaN: As per IEEE 754 (many representations possible)
- Infinity: `0x7F 0x80 0x00 0x00` (f32), `0x7F 0xF0...` (f64)
- Negative Infinity: `0xFF 0x80 0x00 0x00` (f32)
- Zero: All bits zero
- Negative zero: Sign bit set, rest zero

### Boolean

| Rust Type | Size | Format | Values |
|-----------|------|--------|--------|
| `bool`    | 1    | Single byte | `0x00` = false, `0x01` = true |

**Note**: Deserializer must reject values other than 0x00 and 0x01.

### Unit Type

| Rust Type | Size | Format |
|-----------|------|--------|
| `()`      | 0    | Empty (no bytes) |

---

## Variable-Length Encoding (Varint)

Used for:
- String lengths
- Collection sizes
- Enum variant indices (for large enums)

### Varint Format

**LEB128 (Little Endian Base 128)** encoding:
- Each byte: 7 bits of data + 1 continuation bit
- Continuation bit (MSB): 1 = more bytes follow, 0 = last byte
- Data bits are assembled in little-endian order

**Examples**:

| Value | Encoding | Explanation |
|-------|----------|-------------|
| 0 | `0x00` | Single byte: `0b0000_0000` |
| 127 | `0x7F` | Single byte: `0b0111_1111` |
| 128 | `0x80 0x01` | Two bytes: `0b1000_0000 0b0000_0001` |
| 300 | `0xAC 0x02` | Two bytes: `0b1010_1100 0b0000_0010` |
| 16384 | `0x80 0x80 0x01` | Three bytes |

**Encoding Algorithm**:
```rust
fn encode_varint(mut value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;  // Set continuation bit
        }
        bytes.push(byte);
        if value == 0 {
            break;
        }
    }
    bytes
}
```

**Decoding Algorithm**:
```rust
fn decode_varint(bytes: &[u8]) -> Result<(u64, usize), Error> {
    let mut value = 0u64;
    let mut shift = 0;
    let mut consumed = 0;

    for &byte in bytes {
        consumed += 1;
        value |= ((byte & 0x7F) as u64) << shift;

        if byte & 0x80 == 0 {
            return Ok((value, consumed));
        }

        shift += 7;
        if shift >= 64 {
            return Err(Error::VarintOverflow);
        }
    }

    Err(Error::UnexpectedEof)
}
```

---

## Strings

UTF-8 encoded strings with length prefix:

```
[varint length][UTF-8 bytes]
```

**Format**:
1. Length: varint encoding of byte count (not character count)
2. Data: UTF-8 encoded bytes (no null terminator)

**Example: "hello"**:
```
0x05          // Length = 5
0x68 0x65 0x6C 0x6C 0x6F  // UTF-8: "hello"
```

**Example: "Fungal 🍄" (8 chars, 11 bytes)**:
```
0x0B          // Length = 11 bytes
0x46 0x75 0x6E 0x67 0x61 0x6C 0x20 0xF0 0x9F 0x8D 0x84
```

**Empty String**:
```
0x00          // Length = 0
              // No data bytes
```

**Validation**:
- Deserializer MUST validate UTF-8 encoding
- Invalid UTF-8 is an error

---

## Collections

### Vec<T>

Variable-length homogeneous array:

```
[varint length][element_0][element_1]...[element_n-1]
```

**Format**:
1. Length: varint encoding of element count
2. Elements: Each element serialized in sequence

**Example: Vec<u32> = [10, 20, 30]**:
```
0x03                              // Length = 3
0x0A 0x00 0x00 0x00              // Element 0: 10
0x14 0x00 0x00 0x00              // Element 1: 20
0x1E 0x00 0x00 0x00              // Element 2: 30
```

**Empty Vec**:
```
0x00          // Length = 0
              // No elements
```

### HashMap<K, V>

Key-value pairs with length prefix:

```
[varint length][key_0][value_0][key_1][value_1]...[key_n-1][value_n-1]
```

**Format**:
1. Length: varint encoding of pair count
2. Pairs: Alternating keys and values

**Example: HashMap<String, i32> = {"a": 1, "b": 2}**:
```
0x02                    // Length = 2 pairs
0x01 0x61              // Key 0: "a" (length=1, data=0x61)
0x01 0x00 0x00 0x00    // Value 0: 1
0x01 0x62              // Key 1: "b"
0x02 0x00 0x00 0x00    // Value 1: 2
```

**Order**:
- No guaranteed order (HashMap is unordered)
- Deserialize into HashMap in iteration order

### HashSet<T>

Unique elements with length prefix:

```
[varint length][element_0][element_1]...[element_n-1]
```

**Format**: Same as Vec<T>, but semantic guarantee of uniqueness

**Example: HashSet<i32> = {1, 2, 3}**:
```
0x03                              // Length = 3
0x01 0x00 0x00 0x00              // Element 0: 1
0x02 0x00 0x00 0x00              // Element 1: 2
0x03 0x00 0x00 0x00              // Element 2: 3
```

### BTreeMap<K, V> and BTreeSet<T>

**Same format as HashMap and HashSet**, but:
- Elements serialized in sorted order
- Deserializer reconstructs sorted order

---

## Tuples

Fixed-size heterogeneous collections:

```
[element_0][element_1]...[element_n-1]
```

**No length prefix** (length is part of the type)

**Example: (u32, String, bool) = (42, "hi", true)**:
```
0x2A 0x00 0x00 0x00              // u32: 42
0x02 0x68 0x69                   // String: "hi"
0x01                             // bool: true
```

---

## Option<T>

Optional value with tag byte:

```
[tag: 1 byte][value if Some]
```

**Tags**:
- `0x00`: None (no value follows)
- `0x01`: Some (value follows)

**Example: Option<u32> = Some(42)**:
```
0x01                    // Tag: Some
0x2A 0x00 0x00 0x00    // Value: 42
```

**Example: Option<u32> = None**:
```
0x00                    // Tag: None
```

**Nested Options: Option<Option<u32>> = Some(None)**:
```
0x01                    // Outer: Some
0x00                    // Inner: None
```

---

## Result<T, E>

Success or error value with tag byte:

```
[tag: 1 byte][value]
```

**Tags**:
- `0x00`: Ok (T value follows)
- `0x01`: Err (E value follows)

**Example: Result<u32, String> = Ok(42)**:
```
0x00                    // Tag: Ok
0x2A 0x00 0x00 0x00    // Value: 42
```

**Example: Result<u32, String> = Err("failed")**:
```
0x01                    // Tag: Err
0x06 0x66 0x61 0x69 0x6C 0x65 0x64  // Value: "failed"
```

---

## Enums

Algebraic data types with variant discrimination:

```
[variant_index: varint][variant_payload]
```

### Unit Variants

No payload:

```rust
enum Color {
    Red,    // index 0
    Green,  // index 1
    Blue,   // index 2
}
```

**Example: Color::Green**:
```
0x01            // Variant index: 1
                // No payload
```

### Tuple Variants

Unnamed fields:

```rust
enum Message {
    Move { x: i32, y: i32 },  // index 0
    Write(String),             // index 1
    Quit,                      // index 2
}
```

**Example: Message::Write("hello")**:
```
0x01            // Variant index: 1
0x05 0x68 0x65 0x6C 0x6C 0x6F  // Payload: "hello"
```

### Struct Variants

Named fields (serialized as tuple of fields in declaration order):

```rust
enum Event {
    Click { x: i32, y: i32, button: u8 },  // index 0
}
```

**Example: Event::Click { x: 10, y: 20, button: 1 }**:
```
0x00                    // Variant index: 0
0x0A 0x00 0x00 0x00    // x: 10
0x14 0x00 0x00 0x00    // y: 20
0x01                   // button: 1
```

**Field Order**:
- Fields serialized in **declaration order**
- Deserializer must match declaration order

---

## Structs

Structs are serialized as tuples of their fields in declaration order:

```rust
struct Point {
    x: i32,
    y: i32,
}
```

**Format**:
```
[field_0][field_1]...[field_n-1]
```

**Example: Point { x: 10, y: 20 }**:
```
0x0A 0x00 0x00 0x00    // x: 10
0x14 0x00 0x00 0x00    // y: 20
```

**No field names in output** - relying on declaration order

---

## Smart Pointers

### Box<T>

Transparent (serializes inner value only):

```
[inner_value]
```

**Example: Box<u32> = Box::new(42)**:
```
0x2A 0x00 0x00 0x00    // Just the u32 value
```

### Rc<T> and Arc<T>

Serialize the inner value (reference counting is runtime detail):

```
[inner_value]
```

**Note**: Cannot preserve sharing relationships. Each Rc/Arc is serialized independently.

**Example: Rc<String> = Rc::new("hello".to_string())**:
```
0x05 0x68 0x65 0x6C 0x6C 0x6F  // String: "hello"
```

**Deserialization**: Creates new Rc/Arc with value

---

## Immutable Collections (im crate)

### im::Vector<T>

Serialized as Vec<T>:

```
[varint length][element_0][element_1]...[element_n-1]
```

**Reconstruction**: Deserialize as Vec, then convert to im::Vector

### im::HashMap<K, V>

Serialized as HashMap<K, V>:

```
[varint length][key_0][value_0]...[key_n-1][value_n-1]
```

### im::HashSet<T>

Serialized as HashSet<T>:

```
[varint length][element_0][element_1]...[element_n-1]
```

---

## Ranges

### Range<T>

Half-open range [start, end):

```
[start: T][end: T]
```

**Example: Range<u32> = 0..10**:
```
0x00 0x00 0x00 0x00    // start: 0
0x0A 0x00 0x00 0x00    // end: 10
```

### RangeInclusive<T>

Closed range [start, end]:

```
[start: T][end: T]
```

**Example: RangeInclusive<u32> = 0..=10**:
```
0x00 0x00 0x00 0x00    // start: 0
0x0A 0x00 0x00 0x00    // end: 10
```

**Note**: Type determines inclusivity, not encoding

---

## Format Evolution

### Versioning Strategy

**Format version** in header supports evolution:

```
Version 1: Initial format (this document)
Version 2: Future additions (TBD)
```

### Adding New Types

**Backward compatible** (minor version):
- New primitive types can be added
- Existing types unchanged

**Breaking changes** (major version bump):
- Changing encoding of existing types
- Changing varint format
- Changing header structure

### Handling Unknown Versions

Deserializer behavior:
```rust
let version = read_u32()?;
if version != SUPPORTED_VERSION {
    return Err(DeserializationError::VersionMismatch {
        expected: SUPPORTED_VERSION,
        found: version,
    });
}
```

### Migration Path

Future versions may provide migration:
```rust
match version {
    1 => deserialize_v1(data),
    2 => deserialize_v2(data),
    _ => Err(UnsupportedVersion),
}
```

---

## Error Handling

### Required Validations

Deserializer MUST validate:
1. **Header magic bytes**: Must be "DSRT"
2. **Version**: Must match supported version
3. **UTF-8 strings**: Must be valid UTF-8
4. **Boolean values**: Must be 0x00 or 0x01
5. **Collection lengths**: Must not exceed reasonable limits
6. **Varint encoding**: Must terminate within 10 bytes (u64 max)
7. **Buffer bounds**: Must not read past end of input

### Error Conditions

| Error | Condition | Recovery |
|-------|-----------|----------|
| `InvalidMagic` | Header magic != "DSRT" | None (not a desert file) |
| `VersionMismatch` | Unsupported version | Reject (or migrate) |
| `UnexpectedEof` | Input too short | None |
| `InvalidUtf8` | String has invalid UTF-8 | None |
| `InvalidBoolean` | bool value not 0x00 or 0x01 | None |
| `VarintOverflow` | Varint > 64 bits | None |
| `CollectionTooLarge` | Length > reasonable limit | None |

---

## Performance Considerations

### Size Estimates

Compared to JSON:

| Type | JSON | Binary | Ratio |
|------|------|--------|-------|
| `u32 = 42` | `2 bytes` ("42") | `4 bytes` | 0.5x |
| `u32 = 1000000` | `7 bytes` | `4 bytes` | 1.75x |
| `String = "hello"` | `7 bytes` ("hello") | `6 bytes` | 1.16x |
| `Vec<u32>[100]` | ~290 bytes | ~404 bytes | 1.4x (with varint) |
| Struct with 10 fields | ~150 bytes (with names) | ~40 bytes | 3.75x |

**Overall**: Expect 3-5x smaller for typical structured data

### Speed Estimates

- **Serialization**: 5-10x faster than JSON (no string formatting)
- **Deserialization**: 10-20x faster than JSON (no parsing)
- **Memory**: No intermediate string allocations

---

## Examples

### Complete Example: User Struct

```rust
#[derive(Serialize, Deserialize)]
struct User {
    id: u32,
    name: String,
    email: Option<String>,
    age: u8,
    active: bool,
}
```

**Value**:
```rust
User {
    id: 42,
    name: "Alice".to_string(),
    email: Some("alice@example.com".to_string()),
    age: 30,
    active: true,
}
```

**Binary encoding**:
```
Header (8 bytes):
  0x44 0x53 0x52 0x54              // Magic: "DSRT"
  0x01 0x00 0x00 0x00              // Version: 1

Data:
  0x2A 0x00 0x00 0x00              // id: 42 (u32)

  0x05                             // name length: 5
  0x41 0x6C 0x69 0x63 0x65        // name: "Alice"

  0x01                             // email: Some
  0x13                             // email length: 19
  0x61 0x6C 0x69 0x63 0x65 ...    // email: "alice@example.com"

  0x1E                             // age: 30 (u8)

  0x01                             // active: true (bool)

Total: 8 (header) + 4 + 6 + 1 + 20 + 1 + 1 = 41 bytes
```

**Compared to JSON** (without whitespace):
```json
{"id":42,"name":"Alice","email":"alice@example.com","age":30,"active":true}
```
**JSON size**: 73 bytes

**Ratio**: 41 / 73 = **0.56x** (44% size reduction)

---

## Reference Implementation

See:
- `/home/hakim/personal/fungal-lang/desert/core/src/binary_serializer.rs`
- `/home/hakim/personal/fungal-lang/desert/core/src/binary_deserializer.rs`

---

## Appendix A: Complete Format Grammar

```
file            := header data

header          := magic version
magic           := 0x44 0x53 0x52 0x54  // "DSRT"
version         := u32_le

data            := value

value           := primitive | string | collection | option | result | enum | struct | tuple

primitive       := bool | int | float | unit
bool            := 0x00 | 0x01
int             := u8 | i8 | u16_le | i16_le | u32_le | i32_le | u64_le | i64_le
float           := f32_le | f64_le
unit            := ε  // empty (no bytes)

string          := varint utf8_bytes*
varint          := leb128
utf8_bytes      := // valid UTF-8 bytes

collection      := vec | hashmap | hashset | btreemap | btreeset
vec             := varint value*
hashmap         := varint (key value)*
hashset         := varint value*
btreemap        := varint (key value)*  // sorted
btreeset        := varint value*        // sorted

option          := 0x00 | (0x01 value)
result          := (0x00 value) | (0x01 value)

enum            := varint variant_payload
variant_payload := ε | value | value+  // depends on variant

struct          := value+  // fields in declaration order
tuple           := value+  // elements in order

key             := value  // any serializable type
```

---

## Appendix B: Test Vectors

### Test Vector 1: Empty File
**Input**: Empty struct `struct Empty {}`
**Output**:
```
0x44 0x53 0x52 0x54              // Magic
0x01 0x00 0x00 0x00              // Version
                                 // No data (empty struct)
```

### Test Vector 2: All Primitives
**Input**: Various primitives
```rust
(true, 42u32, 3.14f64, "hello")
```
**Output**:
```
0x44 0x53 0x52 0x54              // Header
0x01 0x00 0x00 0x00
0x01                             // bool: true
0x2A 0x00 0x00 0x00              // u32: 42
0x1F 0x85 0xEB 0x51 0xB8 0x1E 0x09 0x40  // f64: 3.14
0x05 0x68 0x65 0x6C 0x6C 0x6F    // String: "hello"
```

### Test Vector 3: Nested Collections
**Input**: `Vec<Option<u32>>` = `[Some(1), None, Some(3)]`
**Output**:
```
0x44 0x53 0x52 0x54              // Header
0x01 0x00 0x00 0x00
0x03                             // Vec length: 3
0x01 0x01 0x00 0x00 0x00        // Some(1)
0x00                             // None
0x01 0x03 0x00 0x00 0x00        // Some(3)
```

---

**End of Specification**
