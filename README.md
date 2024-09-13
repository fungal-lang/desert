# Desert

**Desert** (DEserialize SErialize TRaits) is a lightweight and extendable serialization and deserialization framework for Rust, inspired by `serde`. It aims to provide a modular and type-safe way to serialize and deserialize data structures without relying on runtime reflection, making it ideal for use in projects with strong type systems like Hypha.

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
