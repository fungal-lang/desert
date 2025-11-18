# Manual Implementation Guide for Binary Serialization

**For Fungal Language Compatibility**

This guide shows how to manually implement `BinarySerializable` and `BinaryDeserializable` traits without using proc macros. This is essential for porting Desert to Fungal, where procedural macros are not available.

## Table of Contents

1. [Why Manual Implementation?](#why-manual-implementation)
2. [Pattern 1: Simple Structs](#pattern-1-simple-structs)
3. [Pattern 2: Structs with Multiple Fields](#pattern-2-structs-with-multiple-fields)
4. [Pattern 3: Enums/ADTs](#pattern-3-enumsadts)
5. [Pattern 4: Recursive Types](#pattern-4-recursive-types)
6. [Pattern 5: Generic Types](#pattern-5-generic-types)
7. [Pattern 6: Collections](#pattern-6-collections)
8. [Complete Example: AST Node](#complete-example-ast-node)
9. [Testing Your Implementation](#testing-your-implementation)
10. [Common Pitfalls](#common-pitfalls)

---

## Why Manual Implementation?

When Desert is ported to Fungal for the self-hosting compiler, procedural macros won't be available. Manual implementation ensures:

1. **Portability**: Code can be translated directly to Fungal
2. **Transparency**: Clear understanding of serialization format
3. **Control**: Fine-tune serialization for specific needs
4. **Simplicity**: No macro magic, just straightforward code

---

## Pattern 1: Simple Structs

### Rust Example

```rust
struct Point {
    x: i32,
    y: i32,
}

impl BinarySerializable for Point {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.x.serialize_binary(serializer)?;
        self.y.serialize_binary(serializer)?;
        Ok(())
    }
}

impl BinaryDeserializable for Point {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let x = i32::deserialize_binary(deserializer)?;
        let y = i32::deserialize_binary(deserializer)?;
        Ok(Point { x, y })
    }
}
```

### Fungal Equivalent (Future)

```fungal
struct Point {
  x: Int
  y: Int
}

impl BinarySerializable[Point] {
  fun serialize_binary(p: Point, s: BinarySerializer): Result[Unit, Error] {
    effect {
      val _ <- serialize_binary(p.x, s)
      val _ <- serialize_binary(p.y, s)
      pure(())
    }
  }

  fun deserialize_binary(d: BinaryDeserializer): Result[Point, Error] {
    effect {
      val x <- deserialize_binary[Int](d)
      val y <- deserialize_binary[Int](d)
      pure(Point { x: x, y: y })
    }
  }
}
```

**Binary Format**: `[x: 4 bytes][y: 4 bytes]`

---

## Pattern 2: Structs with Multiple Fields

### Example: User Record

```rust
struct User {
    id: u64,
    name: String,
    email: Option<String>,
    age: u8,
    active: bool,
}

impl BinarySerializable for User {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        // Serialize each field in order
        self.id.serialize_binary(serializer)?;
        self.name.serialize_binary(serializer)?;
        self.email.serialize_binary(serializer)?;
        self.age.serialize_binary(serializer)?;
        self.active.serialize_binary(serializer)?;
        Ok(())
    }
}

impl BinaryDeserializable for User {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        // Deserialize each field in the same order
        let id = u64::deserialize_binary(deserializer)?;
        let name = String::deserialize_binary(deserializer)?;
        let email = Option::<String>::deserialize_binary(deserializer)?;
        let age = u8::deserialize_binary(deserializer)?;
        let active = bool::deserialize_binary(deserializer)?;

        Ok(User { id, name, email, age, active })
    }
}
```

**Key Points**:
- Fields must be serialized/deserialized in the **same order**
- Each field uses its own `BinarySerializable`/`BinaryDeserializable` implementation
- No field count prefix needed (format is deterministic)

**Binary Format**:
```
[id: 8 bytes]
[name_len: varint][name_bytes: ...]
[email: 1 byte tag + optional string]
[age: 1 byte]
[active: 1 byte]
```

---

## Pattern 3: Enums/ADTs

### Simple Enum (No Data)

```rust
enum Status {
    Pending,
    Active,
    Completed,
    Failed,
}

impl BinarySerializable for Status {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        let tag = match self {
            Status::Pending => 0u8,
            Status::Active => 1u8,
            Status::Completed => 2u8,
            Status::Failed => 3u8,
        };
        serializer.write_u8(tag)
    }
}

impl BinaryDeserializable for Status {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => Ok(Status::Pending),
            1 => Ok(Status::Active),
            2 => Ok(Status::Completed),
            3 => Ok(Status::Failed),
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid Status tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}
```

**Binary Format**: `[tag: 1 byte]`

### Enum with Data (ADT)

```rust
enum Option<T> {
    None,
    Some(T),
}

impl<T: BinarySerializable> BinarySerializable for Option<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            Option::None => {
                serializer.write_u8(0)?;  // Tag for None
            }
            Option::Some(value) => {
                serializer.write_u8(1)?;  // Tag for Some
                value.serialize_binary(serializer)?;
            }
        }
        Ok(())
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for Option<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => Ok(Option::None),
            1 => {
                let value = T::deserialize_binary(deserializer)?;
                Ok(Option::Some(value))
            }
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid Option tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}
```

**Binary Format**:
- `None`: `[0x00]`
- `Some(value)`: `[0x01][value_bytes...]`

### Complex Enum with Multiple Variants

```rust
enum Result<T, E> {
    Ok(T),
    Err(E),
}

impl<T: BinarySerializable, E: BinarySerializable> BinarySerializable for Result<T, E> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            Result::Ok(value) => {
                serializer.write_u8(0)?;  // Tag for Ok
                value.serialize_binary(serializer)?;
            }
            Result::Err(error) => {
                serializer.write_u8(1)?;  // Tag for Err
                error.serialize_binary(serializer)?;
            }
        }
        Ok(())
    }
}

impl<T: BinaryDeserializable, E: BinaryDeserializable> BinaryDeserializable for Result<T, E> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => {
                let value = T::deserialize_binary(deserializer)?;
                Ok(Result::Ok(value))
            }
            1 => {
                let error = E::deserialize_binary(deserializer)?;
                Ok(Result::Err(error))
            }
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid Result tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}
```

**Binary Format**:
- `Ok(value)`: `[0x00][value_bytes...]`
- `Err(error)`: `[0x01][error_bytes...]`

---

## Pattern 4: Recursive Types

### Example: Linked List

```rust
enum List<T> {
    Nil,
    Cons(T, Box<List<T>>),
}

impl<T: BinarySerializable> BinarySerializable for List<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            List::Nil => {
                serializer.write_u8(0)?;  // Tag for Nil
            }
            List::Cons(head, tail) => {
                serializer.write_u8(1)?;  // Tag for Cons
                head.serialize_binary(serializer)?;
                // Recursive call - tail is already BinarySerializable via Box<T>
                tail.serialize_binary(serializer)?;
            }
        }
        Ok(())
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for List<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => Ok(List::Nil),
            1 => {
                let head = T::deserialize_binary(deserializer)?;
                let tail = Box::<List<T>>::deserialize_binary(deserializer)?;
                Ok(List::Cons(head, tail))
            }
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid List tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}
```

**Binary Format**:
- `Nil`: `[0x00]`
- `Cons(1, Cons(2, Nil))`: `[0x01][1][0x01][2][0x00]`

**Key Points**:
- Recursive structures naturally serialize recursively
- Use `Box<T>` (or similar) to avoid infinite size
- Stack depth limits may apply for very deep structures

---

## Pattern 5: Generic Types

### Example: Pair

```rust
struct Pair<A, B> {
    first: A,
    second: B,
}

impl<A: BinarySerializable, B: BinarySerializable> BinarySerializable for Pair<A, B> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.first.serialize_binary(serializer)?;
        self.second.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<A: BinaryDeserializable, B: BinaryDeserializable> BinaryDeserializable for Pair<A, B> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let first = A::deserialize_binary(deserializer)?;
        let second = B::deserialize_binary(deserializer)?;
        Ok(Pair { first, second })
    }
}
```

**Binary Format**: `[first_bytes...][second_bytes...]`

---

## Pattern 6: Collections

### Example: Vec

```rust
impl<T: BinarySerializable> BinarySerializable for Vec<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        // Write length as varint
        serializer.write_varint(self.len() as u64)?;

        // Write each element
        for item in self {
            item.serialize_binary(serializer)?;
        }

        Ok(())
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for Vec<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        // Read length
        let len = deserializer.read_varint()? as usize;

        // Security: Check collection size limit
        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len as u64 > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len as u64,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        // Pre-allocate with reasonable capacity
        let mut vec = Vec::with_capacity(len.min(1000));

        // Read each element
        for _ in 0..len {
            vec.push(T::deserialize_binary(deserializer)?);
        }

        Ok(vec)
    }
}
```

**Binary Format**: `[len: varint][elem1...][elem2...][elem3...]`

**Security Note**: Always validate collection sizes to prevent DoS attacks.

---

## Complete Example: AST Node

Here's a realistic example for a compiler AST node:

```rust
/// AST Expression node for a simple language
enum Expr {
    /// Integer literal: 42
    IntLit(i64),

    /// String literal: "hello"
    StrLit(String),

    /// Variable reference: x
    Var(String),

    /// Binary operation: x + y
    BinOp {
        op: BinOpKind,
        left: Box<Expr>,
        right: Box<Expr>,
    },

    /// Function call: f(x, y)
    Call {
        func: Box<Expr>,
        args: Vec<Expr>,
    },

    /// If expression: if cond { then_branch } else { else_branch }
    If {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
}

enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Lt,
}

impl BinarySerializable for BinOpKind {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        let tag = match self {
            BinOpKind::Add => 0,
            BinOpKind::Sub => 1,
            BinOpKind::Mul => 2,
            BinOpKind::Div => 3,
            BinOpKind::Eq => 4,
            BinOpKind::Lt => 5,
        };
        serializer.write_u8(tag)
    }
}

impl BinaryDeserializable for BinOpKind {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => Ok(BinOpKind::Add),
            1 => Ok(BinOpKind::Sub),
            2 => Ok(BinOpKind::Mul),
            3 => Ok(BinOpKind::Div),
            4 => Ok(BinOpKind::Eq),
            5 => Ok(BinOpKind::Lt),
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid BinOpKind tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}

impl BinarySerializable for Expr {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            Expr::IntLit(n) => {
                serializer.write_u8(0)?;
                n.serialize_binary(serializer)?;
            }
            Expr::StrLit(s) => {
                serializer.write_u8(1)?;
                s.serialize_binary(serializer)?;
            }
            Expr::Var(name) => {
                serializer.write_u8(2)?;
                name.serialize_binary(serializer)?;
            }
            Expr::BinOp { op, left, right } => {
                serializer.write_u8(3)?;
                op.serialize_binary(serializer)?;
                left.serialize_binary(serializer)?;
                right.serialize_binary(serializer)?;
            }
            Expr::Call { func, args } => {
                serializer.write_u8(4)?;
                func.serialize_binary(serializer)?;
                args.serialize_binary(serializer)?;
            }
            Expr::If { cond, then_branch, else_branch } => {
                serializer.write_u8(5)?;
                cond.serialize_binary(serializer)?;
                then_branch.serialize_binary(serializer)?;
                else_branch.serialize_binary(serializer)?;
            }
        }
        Ok(())
    }
}

impl BinaryDeserializable for Expr {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let tag = deserializer.read_u8()?;
        match tag {
            0 => {
                let n = i64::deserialize_binary(deserializer)?;
                Ok(Expr::IntLit(n))
            }
            1 => {
                let s = String::deserialize_binary(deserializer)?;
                Ok(Expr::StrLit(s))
            }
            2 => {
                let name = String::deserialize_binary(deserializer)?;
                Ok(Expr::Var(name))
            }
            3 => {
                let op = BinOpKind::deserialize_binary(deserializer)?;
                let left = Box::<Expr>::deserialize_binary(deserializer)?;
                let right = Box::<Expr>::deserialize_binary(deserializer)?;
                Ok(Expr::BinOp { op, left, right })
            }
            4 => {
                let func = Box::<Expr>::deserialize_binary(deserializer)?;
                let args = Vec::<Expr>::deserialize_binary(deserializer)?;
                Ok(Expr::Call { func, args })
            }
            5 => {
                let cond = Box::<Expr>::deserialize_binary(deserializer)?;
                let then_branch = Box::<Expr>::deserialize_binary(deserializer)?;
                let else_branch = Box::<Expr>::deserialize_binary(deserializer)?;
                Ok(Expr::If { cond, then_branch, else_branch })
            }
            _ => Err(DeserializationError::InvalidFormat {
                message: format!("Invalid Expr tag: {}", tag),
                position: deserializer.position() - 1,
            }),
        }
    }
}
```

---

## Testing Your Implementation

Always test round-trip serialization:

```rust
#[test]
fn test_expr_round_trip() {
    use desert::binary::{serialize_binary, deserialize_binary};

    // Create test expression: 1 + 2
    let expr = Expr::BinOp {
        op: BinOpKind::Add,
        left: Box::new(Expr::IntLit(1)),
        right: Box::new(Expr::IntLit(2)),
    };

    // Serialize
    let bytes = serialize_binary(&expr).unwrap();

    // Deserialize
    let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
    let decoded: Expr = deserialize_binary(&bytes_vec).unwrap();

    // Verify
    match decoded {
        Expr::BinOp { op, left, right } => {
            assert!(matches!(op, BinOpKind::Add));
            assert!(matches!(*left, Expr::IntLit(1)));
            assert!(matches!(*right, Expr::IntLit(2)));
        }
        _ => panic!("Expected BinOp, got {:?}", decoded),
    }
}
```

---

## Common Pitfalls

### 1. **Inconsistent Field Order**

❌ **Wrong**:
```rust
// Serialization
self.x.serialize_binary(s)?;
self.y.serialize_binary(s)?;

// Deserialization (WRONG ORDER!)
let y = deserialize_binary(d)?;
let x = deserialize_binary(d)?;
```

✅ **Correct**: Always use the **same order** for serialization and deserialization.

### 2. **Missing Error Propagation**

❌ **Wrong**:
```rust
value.serialize_binary(serializer);  // Missing ?
```

✅ **Correct**:
```rust
value.serialize_binary(serializer)?;  // Propagate errors
```

### 3. **Unbounded Collection Size**

❌ **Wrong**:
```rust
let len = deserializer.read_varint()? as usize;
let mut vec = Vec::with_capacity(len);  // DANGEROUS! No limit check
```

✅ **Correct**:
```rust
let len = deserializer.read_varint()? as usize;
if len > MAX_COLLECTION_SIZE {
    return Err(DeserializationError::CollectionTooLarge { ... });
}
let mut vec = Vec::with_capacity(len.min(1000));
```

### 4. **Tag Collision**

❌ **Wrong**:
```rust
match self {
    Variant::A => serializer.write_u8(0)?,
    Variant::B => serializer.write_u8(0)?,  // Same tag as A!
}
```

✅ **Correct**: Use **unique tags** for each variant.

### 5. **Forgetting to Serialize All Fields**

❌ **Wrong**:
```rust
struct Point { x: i32, y: i32, z: i32 }

impl BinarySerializable for Point {
    fn serialize_binary(&self, s: &mut BinarySerializer) -> Result<(), Error> {
        self.x.serialize_binary(s)?;
        self.y.serialize_binary(s)?;
        // Missing z!
        Ok(())
    }
}
```

✅ **Correct**: Serialize **all fields**, even if they're Option::None or empty collections.

---

## Next Steps

1. **Start Small**: Implement serialization for simple types first
2. **Test Thoroughly**: Write round-trip tests for every type
3. **Incrementally Complex**: Gradually add more complex types
4. **Document Format**: Keep notes on the binary format for each type
5. **Consider Versioning**: Plan for schema evolution from the start

---

## Additional Resources

- **Binary Format Specification**: See `docs/BINARY_FORMAT_SPEC.md`
- **Binary Serialization Guide**: See `docs/BINARY_SERIALIZATION_GUIDE.md`
- **Examples**: See `examples/binary_serialization_examples.rs`
- **Type Implementations**: See `core/src/binary.rs` for reference implementations

---

**Questions?** File an issue at https://github.com/fungal-lang/desert/issues
