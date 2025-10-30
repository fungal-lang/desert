# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

#### TOML Deserialization (Phase 2.0) - CRITICAL FIX
- Complete TOML parsing WITHOUT requiring serde on user types
- `parse_toml()` function returns `TomlValue` wrapper
- `TomlValue` provides methods to extract fields without serde derives
- `TomlDeserializationError` with detailed error reporting
- 9 comprehensive tests including Cap.toml-like manifest structures
- Compatible with `im::Vector` and `im::HashMap` (Fungal-aligned)
- Custom TOML parser with zero external serialization dependencies (745 lines, 10 tests)
  - Supports: strings, integers, floats, booleans, arrays, tables, inline tables, array-of-tables
  - No unsafe code, fully recursive parser
  - Ready for Fungal porting

### Dependencies
- **REMOVED** `toml` crate - replaced with custom parser
- **REMOVED** `serde` dependency - desert is now truly independent of all serialization libraries!

### Fixed
- **CRITICAL**: Removed serde dependency that was incorrectly added
- Users no longer need serde derives - use desert's `TomlValue` API instead
- Desert now properly replaces serde instead of depending on it

## [0.1.0] - 2025-10-30

### Added

#### Binary Serialization
- Comprehensive binary serialization format with magic bytes ("DSRT") and version header
- 35 type implementations: primitives, collections, tuples (2-12 elements), smart pointers
- Varint encoding (LEB128) for efficient length representation
- Cross-platform safe serialization (usize/isize as u64/i64)
- Security features: collection size limits (1M elements), UTF-8 validation
- Structured error types with detailed context and position tracking
- Returns `im::Vector<u8>` for immutability (Fungal-aligned)

#### TOML Support
- Human-readable configuration file format
- Table and array serialization
- Proper string escaping
- Integration ready for Cap package manager

#### Documentation
- Complete binary format specification (BINARY_FORMAT_SPEC.md)
- Comprehensive user guide (BINARY_SERIALIZATION_GUIDE.md)
- Phase 1 completion summary (DESERT_PHASE1_COMPLETE.md)
- 8 practical examples (examples/binary_serialization_examples.rs)

#### Testing
- 37 comprehensive tests with 100% pass rate
- UTF-8 edge cases, boundary values, nested structures
- Empty and large collections (10K+ elements)
- Real-world structure examples

#### CI/CD
- GitHub Actions workflow for testing on Linux, macOS, Windows
- Clippy linting with zero warnings
- Format checking with rustfmt
- Documentation generation
- Code coverage with tarpaulin
- Security audit with cargo-audit
- Automated release workflow

### Fixed
- Removed unused function in macros crate
- Updated deprecated rand API calls (thread_rng → rng, gen_range → random_range)
- Fixed unnecessary closure usage
- Resolved duplicate trait bound warnings
- Zero clippy warnings across all targets

### Architecture
- Pure Core + Imperative Shell pattern (Vec internally, im::Vector externally)
- Portable to Fungal (no proc macros, unsafe code, or complex lifetimes)
- Only external dependency: `im` crate (15.1.0)

[Unreleased]: https://github.com/fungal-lang/desert/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/fungal-lang/desert/releases/tag/v0.1.0
