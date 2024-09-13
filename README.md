# Desert

**Desert** (DEserialize SERialize Traits) is a lightweight and extendable serialization and deserialization framework for Rust, inspired by `serde`. It aims to provide a modular and type-safe way to serialize and deserialize data structures without relying on runtime reflection, making it ideal for use in projects with strong type systems like Hypha.

## Why Not `serde`?

While `serde` is a mature and highly efficient serialization framework in Rust, there are a few reasons why we chose to create `desert` as a simpler, custom alternative:

1. **Alignment with Hypha's Future Goals**: `desert` is designed with Hypha's type system and language philosophy in mind. The goal is to eventually self-host Hypha's compiler, which means all supporting libraries and tools, including serialization, should be built natively in Hypha itself. By creating a stripped-down version now, we can more easily port `desert` to Hypha in the future.

2. **Minimalism and Extendability**: `desert` starts with a minimal core that focuses only on the functionality currently needed. Unlike `serde`, which supports a wide variety of formats and complex features, `desert` provides a lightweight and straightforward base that can be extended incrementally as the project evolves. This makes it easier to understand, maintain, and adapt to Hypha's unique requirements.

3. **Control and Customization**: By implementing our own serialization framework, we maintain full control over its design and behavior. This allows us to add domain-specific optimizations or features tailored to Hypha's needs without being constrained by the design decisions or complexity of a third-party library.

4. **Procedural Macros and Future Integration**: While `serde` uses procedural macros for deriving traits like `Serialize` and `Deserialize`, `desert` takes a similar but simplified approach. This allows us to experiment with different ways of implementing serialization in Rust and prepare for deeper integration into Hypha's compilation and macro system.

5. **No External Dependencies by Default**: `desert` is designed to have no external dependencies by default, ensuring that it remains lightweight. While we provide optional features (like `serde` integration), the core library remains focused and lean.

## Features

- **Trait-based Serialization and Deserialization**: Define `Serialize` and `Deserialize` traits that can be implemented for various types.
- **Procedural Macros for Auto-Derivation**: Automatically derive serialization and deserialization implementations using procedural macros.
- **Extensible Serialization Formats**: Start with JSON support, with the ability to add more formats as needed.
- **Manual and Customizable Implementations**: Provides default implementations while allowing users to define their own serialization logic.

## Getting Started

### Installation

Add `desert` to your `Cargo.toml`:

```toml
[dependencies]
desert = { git = "https://github.com/your-username/desert" }
desert_macros = { git = "https://github.com/your-username/desert", package = "desert_macros" }
```

Usage

To use desert for serializing and deserializing your custom types, simply derive Serialize:

```rust
use desert::{Serialize, JsonSerializer};
use std::sync::Arc;

#[derive(Serialize)]
struct MyStruct {
    name: String,
    age: i32,
}

fn main() {
    let my_struct = MyStruct {
        name: "Alice".to_string(),
        age: 30,
    };

    // Create a new instance of JsonSerializer
    let serializer = Arc::new(JsonSerializer::new());

    // Serialize the struct immutably
    let serialized = my_struct.serialize(&serializer);
    
    println!("Serialized JSON: {}", serialized);
}


```

Contributing

We welcome contributions! Please check out [How to Contribute](CONTRIBUTING.md) for more details on how to get started.
