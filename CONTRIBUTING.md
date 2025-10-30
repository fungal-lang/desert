# Contributing to Desert

Thank you for your interest in contributing to Desert! This document provides guidelines and information for contributors.

## Getting Started

1. **Fork the Repository**: Create a fork of the `desert` repository on GitHub
2. **Clone your fork** locally:
   ```bash
   git clone https://github.com/YOUR_USERNAME/desert.git
   cd desert
   ```
3. **Create a Feature Branch**: Make a new branch for your feature or bug fix:
   ```bash
   git checkout -b feature/your-feature-name
   ```

## Development Workflow

### Prerequisites

- Rust 1.70 or later
- cargo, rustfmt, and clippy installed

### Building

```bash
cargo build --all
```

### Testing

Run all tests:
```bash
cargo test --all
```

Run tests for a specific crate:
```bash
cargo test --package core
```

Run doc tests:
```bash
cargo test --doc --all
```

### Code Quality

Before submitting a PR, ensure your code passes all quality checks:

```bash
# Format code
cargo fmt --all

# Check formatting
cargo fmt --all -- --check

# Run clippy (zero warnings required)
cargo clippy --all-targets --all-features -- -D warnings

# Run tests
cargo test --all

# Check documentation
cargo doc --all --no-deps
```

## Code Style

- Follow Rust naming conventions
- Use `rustfmt` for formatting (configuration in `rustfmt.toml`)
- Ensure all clippy warnings are addressed (zero warnings policy)
- Write clear, concise comments for complex logic
- Add doc comments for public APIs with examples

## Architecture Principles

Desert follows these key principles:

1. **Pure Core + Imperative Shell**: Use immutable data structures externally (`im::Vector<u8>`), efficient mutation internally (`Vec<u8>`)

2. **Portability to Fungal**: Avoid:
   - Proc macros in core implementation
   - Unsafe code
   - Complex lifetime parameters
   - External dependencies (except `im` crate)

3. **Simple but not Simplistic**: Elegant design with proper abstractions

## Commit Messages

Write clear, descriptive commit messages following conventional commits style.

## Pull Requests

1. **Ensure CI passes**: All tests, clippy, and formatting checks must pass
2. **Update documentation**: Add or update docs for new features
3. **Write Tests**: Ensure that new features and bug fixes are covered by tests
4. **Update CHANGELOG.md**: Add entry under "Unreleased" section
5. **Submit a Pull Request**: Open a pull request to merge your changes

Thank you for your contributions! 🎉
