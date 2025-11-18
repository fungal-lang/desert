/// Binary serialization and deserialization for Desert
///
/// This module provides efficient binary encoding/decoding following the
/// Desert Binary Format Specification (see docs/BINARY_FORMAT_SPEC.md).
///
/// Design Philosophy:
/// - Returns im::Vector<u8> (immutable, aligns with Fungal)
/// - Uses Vec<u8> internally for building (imperative shell)
/// - Simple enough to port to Fungal when self-hosting
use crate::varint::{decode_varint, write_varint, VarintError};
use im::Vector as ImVector;
use std::io::Write;

/// Magic bytes identifying a Desert binary file: "DSRT"
pub const MAGIC: [u8; 4] = [0x44, 0x53, 0x52, 0x54];

/// Current binary format version
pub const VERSION: u32 = 1;

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during binary serialization
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerializationError {
    /// Failed to serialize a value
    SerializeFailed { type_name: String, message: String },

    /// IO error during serialization
    Io(String),
}

impl std::fmt::Display for SerializationError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            SerializationError::SerializeFailed { type_name, message } => {
                write!(f, "Failed to serialize {}: {}", type_name, message)
            },
            SerializationError::Io(msg) => write!(f, "IO error: {}", msg),
        }
    }
}

impl std::error::Error for SerializationError {}

impl From<std::io::Error> for SerializationError {
    fn from(err: std::io::Error) -> Self {
        SerializationError::Io(err.to_string())
    }
}

/// Errors that can occur during binary deserialization
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeserializationError {
    /// Invalid magic bytes (not a Desert binary file)
    InvalidMagic { expected: [u8; 4], found: [u8; 4] },

    /// Format version mismatch
    VersionMismatch { expected: u32, found: u32 },

    /// Expected one type but found another
    UnexpectedType {
        expected: String,
        found: String,
        position: usize,
    },

    /// Required struct field is missing
    MissingField { field: String, type_name: String },

    /// Input format is invalid
    InvalidFormat { message: String, position: usize },

    /// Failed to parse primitive value
    ParseError { type_name: String, message: String },

    /// Unexpected end of input
    UnexpectedEof {
        expected_bytes: usize,
        position: usize,
    },

    /// Invalid boolean value (not 0x00 or 0x01)
    InvalidBoolean { value: u8, position: usize },

    /// Invalid UTF-8 in string
    InvalidUtf8 { position: usize, message: String },

    /// Varint encoding error
    VarintError(VarintError),

    /// Collection too large
    CollectionTooLarge { size: u64, max_size: u64 },

    /// String too long
    StringTooLong { length: usize, max_length: usize },

    /// Nesting too deep
    NestingTooDeep { depth: usize, max_depth: usize },

    /// Total bytes limit exceeded
    TotalBytesExceeded { bytes_read: u64, max_bytes: u64 },
}

impl std::fmt::Display for DeserializationError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            DeserializationError::InvalidMagic { expected, found } => {
                write!(
                    f,
                    "Invalid magic bytes: expected {:?}, found {:?}",
                    expected, found
                )
            },
            DeserializationError::VersionMismatch { expected, found } => {
                write!(
                    f,
                    "Version mismatch: expected {}, found {}",
                    expected, found
                )
            },
            DeserializationError::UnexpectedType {
                expected,
                found,
                position,
            } => {
                write!(
                    f,
                    "Type mismatch at position {}: expected {}, found {}",
                    position, expected, found
                )
            },
            DeserializationError::MissingField { field, type_name } => {
                write!(f, "Missing field '{}' in type {}", field, type_name)
            },
            DeserializationError::InvalidFormat { message, position } => {
                write!(f, "Invalid format at position {}: {}", position, message)
            },
            DeserializationError::ParseError { type_name, message } => {
                write!(f, "Failed to parse {}: {}", type_name, message)
            },
            DeserializationError::UnexpectedEof {
                expected_bytes,
                position,
            } => {
                write!(
                    f,
                    "Unexpected end of input at position {} (expected {} more bytes)",
                    position, expected_bytes
                )
            },
            DeserializationError::InvalidBoolean { value, position } => {
                write!(
                    f,
                    "Invalid boolean value {} at position {} (expected 0x00 or 0x01)",
                    value, position
                )
            },
            DeserializationError::InvalidUtf8 { position, message } => {
                write!(f, "Invalid UTF-8 at position {}: {}", position, message)
            },
            DeserializationError::VarintError(err) => {
                write!(f, "Varint error: {}", err)
            },
            DeserializationError::CollectionTooLarge { size, max_size } => {
                write!(f, "Collection size {} exceeds maximum {}", size, max_size)
            },
            DeserializationError::StringTooLong { length, max_length } => {
                write!(f, "String length {} exceeds maximum {}", length, max_length)
            },
            DeserializationError::NestingTooDeep { depth, max_depth } => {
                write!(f, "Nesting depth {} exceeds maximum {}", depth, max_depth)
            },
            DeserializationError::TotalBytesExceeded { bytes_read, max_bytes } => {
                write!(f, "Total bytes read {} exceeds maximum {}", bytes_read, max_bytes)
            },
        }
    }
}

impl std::error::Error for DeserializationError {}

impl From<VarintError> for DeserializationError {
    fn from(err: VarintError) -> Self {
        DeserializationError::VarintError(err)
    }
}

// ============================================================================
// Deserialization Limits
// ============================================================================

/// Configurable limits for deserialization to prevent resource exhaustion attacks
///
/// These limits protect against malicious or malformed input that could cause:
/// - Memory exhaustion (large collections, long strings)
/// - Stack overflow (deep nesting)
/// - DoS attacks (infinite loops, exponential expansion)
#[derive(Clone, Debug)]
pub struct DeserializationLimits {
    /// Maximum number of elements in a collection (Vec, HashMap, etc.)
    pub max_collection_size: u64,

    /// Maximum length of a string in bytes
    pub max_string_length: usize,

    /// Maximum nesting depth for recursive structures
    pub max_nesting_depth: usize,

    /// Maximum total bytes to read during deserialization
    pub max_total_bytes: u64,
}

impl Default for DeserializationLimits {
    /// Default limits suitable for most use cases
    fn default() -> Self {
        Self {
            max_collection_size: 1_000_000,      // 1M elements
            max_string_length: 10_000_000,       // 10MB
            max_nesting_depth: 1000,             // 1000 levels
            max_total_bytes: 100_000_000,        // 100MB
        }
    }
}

impl DeserializationLimits {
    /// Strict limits for untrusted input (e.g., network requests, user uploads)
    pub fn strict() -> Self {
        Self {
            max_collection_size: 10_000,         // 10K elements
            max_string_length: 100_000,          // 100KB
            max_nesting_depth: 100,              // 100 levels
            max_total_bytes: 10_000_000,         // 10MB
        }
    }

    /// Relaxed limits for trusted input (e.g., compiler artifacts, caches)
    pub fn relaxed() -> Self {
        Self {
            max_collection_size: 10_000_000,     // 10M elements
            max_string_length: 100_000_000,      // 100MB
            max_nesting_depth: 10000,            // 10K levels
            max_total_bytes: 1_000_000_000,      // 1GB
        }
    }

    /// No limits (use with caution, only for fully trusted input)
    pub fn unlimited() -> Self {
        Self {
            max_collection_size: u64::MAX,
            max_string_length: usize::MAX,
            max_nesting_depth: usize::MAX,
            max_total_bytes: u64::MAX,
        }
    }
}

// ============================================================================
// Traits
// ============================================================================

/// Trait for types that can be serialized to binary format
pub trait BinarySerializable {
    /// Serialize this value to binary format
    ///
    /// Returns an immutable vector of bytes (aligned with Fungal philosophy).
    /// Implementations may use `Vec<u8>` internally for building.
    fn serialize_binary(&self, serializer: &mut BinarySerializer)
        -> Result<(), SerializationError>;
}

/// Trait for types that can be deserialized from binary format
pub trait BinaryDeserializable: Sized {
    /// Deserialize a value from binary format
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError>;
}

// ============================================================================
// BinarySerializer
// ============================================================================

/// Binary serializer that writes to an internal buffer
///
/// Uses `Vec<u8>` internally (imperative shell) but returns `im::Vector<u8>`
/// (immutable, aligned with Fungal).
pub struct BinarySerializer {
    buffer: Vec<u8>,
}

impl BinarySerializer {
    /// Create a new binary serializer with header
    pub fn new() -> Self {
        let mut buffer = Vec::new();
        // Write header
        buffer.extend_from_slice(&MAGIC);
        buffer.extend_from_slice(&VERSION.to_le_bytes());
        Self { buffer }
    }

    /// Finalize serialization and return immutable byte vector
    pub fn finish(self) -> ImVector<u8> {
        ImVector::from(self.buffer)
    }

    /// Write raw bytes to the buffer
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), SerializationError> {
        self.buffer.write_all(bytes)?;
        Ok(())
    }

    /// Write a varint-encoded unsigned integer
    pub fn write_varint(&mut self, value: u64) -> Result<(), SerializationError> {
        write_varint(&mut self.buffer, value)?;
        Ok(())
    }

    /// Write a boolean (single byte: 0x00 or 0x01)
    pub fn write_bool(&mut self, value: bool) -> Result<(), SerializationError> {
        self.buffer.write_all(&[if value { 0x01 } else { 0x00 }])?;
        Ok(())
    }

    /// Write a u8
    pub fn write_u8(&mut self, value: u8) -> Result<(), SerializationError> {
        self.buffer.write_all(&[value])?;
        Ok(())
    }

    /// Write a u16 (little-endian)
    pub fn write_u16(&mut self, value: u16) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write a u32 (little-endian)
    pub fn write_u32(&mut self, value: u32) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write a u64 (little-endian)
    pub fn write_u64(&mut self, value: u64) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an i8
    pub fn write_i8(&mut self, value: i8) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an i16 (little-endian)
    pub fn write_i16(&mut self, value: i16) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an i32 (little-endian)
    pub fn write_i32(&mut self, value: i32) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an i64 (little-endian)
    pub fn write_i64(&mut self, value: i64) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an f32 (IEEE 754, little-endian)
    pub fn write_f32(&mut self, value: f32) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write an f64 (IEEE 754, little-endian)
    pub fn write_f64(&mut self, value: f64) -> Result<(), SerializationError> {
        self.buffer.write_all(&value.to_le_bytes())?;
        Ok(())
    }

    /// Write a string (varint length + UTF-8 bytes)
    pub fn write_string(&mut self, value: &str) -> Result<(), SerializationError> {
        let bytes = value.as_bytes();
        self.write_varint(bytes.len() as u64)?;
        self.buffer.write_all(bytes)?;
        Ok(())
    }

    /// Write unit type (no bytes)
    pub fn write_unit(&mut self) -> Result<(), SerializationError> {
        // Unit type serializes to nothing
        Ok(())
    }
}

impl Default for BinarySerializer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// BinaryDeserializer
// ============================================================================

/// Binary deserializer that reads from a byte slice
pub struct BinaryDeserializer<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> BinaryDeserializer<'a> {
    /// Create a new binary deserializer and validate header
    pub fn new(data: &'a [u8]) -> Result<Self, DeserializationError> {
        let mut deserializer = Self { data, position: 0 };

        // Validate magic bytes
        let magic = deserializer.read_bytes(4)?;
        if magic != MAGIC {
            let mut found = [0u8; 4];
            found.copy_from_slice(magic);
            return Err(DeserializationError::InvalidMagic {
                expected: MAGIC,
                found,
            });
        }

        // Validate version
        let version = deserializer.read_u32()?;
        if version != VERSION {
            return Err(DeserializationError::VersionMismatch {
                expected: VERSION,
                found: version,
            });
        }

        Ok(deserializer)
    }

    /// Get current position in the input
    pub fn position(&self) -> usize {
        self.position
    }

    /// Check if we've reached the end of input
    pub fn is_eof(&self) -> bool {
        self.position >= self.data.len()
    }

    /// Read raw bytes from the input
    pub fn read_bytes(&mut self, count: usize) -> Result<&'a [u8], DeserializationError> {
        if self.position + count > self.data.len() {
            return Err(DeserializationError::UnexpectedEof {
                expected_bytes: count,
                position: self.position,
            });
        }
        let bytes = &self.data[self.position..self.position + count];
        self.position += count;
        Ok(bytes)
    }

    /// Read a varint-encoded unsigned integer
    pub fn read_varint(&mut self) -> Result<u64, DeserializationError> {
        let (value, consumed) = decode_varint(&self.data[self.position..])?;
        self.position += consumed;
        Ok(value)
    }

    /// Read a boolean (single byte: 0x00 or 0x01)
    pub fn read_bool(&mut self) -> Result<bool, DeserializationError> {
        let byte = self.read_u8()?;
        match byte {
            0x00 => Ok(false),
            0x01 => Ok(true),
            _ => Err(DeserializationError::InvalidBoolean {
                value: byte,
                position: self.position - 1,
            }),
        }
    }

    /// Read a u8
    pub fn read_u8(&mut self) -> Result<u8, DeserializationError> {
        let bytes = self.read_bytes(1)?;
        Ok(bytes[0])
    }

    /// Read a u16 (little-endian)
    pub fn read_u16(&mut self) -> Result<u16, DeserializationError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Read a u32 (little-endian)
    pub fn read_u32(&mut self) -> Result<u32, DeserializationError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Read a u64 (little-endian)
    pub fn read_u64(&mut self) -> Result<u64, DeserializationError> {
        let bytes = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Read an i8
    pub fn read_i8(&mut self) -> Result<i8, DeserializationError> {
        let bytes = self.read_bytes(1)?;
        Ok(i8::from_le_bytes([bytes[0]]))
    }

    /// Read an i16 (little-endian)
    pub fn read_i16(&mut self) -> Result<i16, DeserializationError> {
        let bytes = self.read_bytes(2)?;
        Ok(i16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Read an i32 (little-endian)
    pub fn read_i32(&mut self) -> Result<i32, DeserializationError> {
        let bytes = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Read an i64 (little-endian)
    pub fn read_i64(&mut self) -> Result<i64, DeserializationError> {
        let bytes = self.read_bytes(8)?;
        Ok(i64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Read an f32 (IEEE 754, little-endian)
    pub fn read_f32(&mut self) -> Result<f32, DeserializationError> {
        let bytes = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Read an f64 (IEEE 754, little-endian)
    pub fn read_f64(&mut self) -> Result<f64, DeserializationError> {
        let bytes = self.read_bytes(8)?;
        Ok(f64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Read a string (varint length + UTF-8 bytes)
    pub fn read_string(&mut self) -> Result<String, DeserializationError> {
        let len = self.read_varint()? as usize;
        let bytes = self.read_bytes(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|e| DeserializationError::InvalidUtf8 {
            position: self.position - len,
            message: e.to_string(),
        })
    }

    /// Read unit type (no bytes consumed)
    pub fn read_unit(&mut self) -> Result<(), DeserializationError> {
        // Unit type deserializes from nothing
        Ok(())
    }
}

// ============================================================================
// StreamingDeserializer - Reads from io::Read sources
// ============================================================================

/// Binary deserializer that reads from an io::Read source (e.g., File, TcpStream, Stdin)
///
/// This enables streaming deserialization for LSP, network protocols, and large files.
/// Uses an internal buffer to read data incrementally.
pub struct StreamingDeserializer<R: std::io::Read> {
    reader: R,
    position: usize,
}

impl<R: std::io::Read> StreamingDeserializer<R> {
    /// Create a new streaming deserializer and validate header
    pub fn new(reader: R) -> Result<Self, DeserializationError> {
        let mut deserializer = Self {
            reader,
            position: 0,
        };

        // Validate magic bytes
        let mut magic = [0u8; 4];
        deserializer.read_exact(&mut magic)?;
        if magic != MAGIC {
            return Err(DeserializationError::InvalidMagic {
                expected: MAGIC,
                found: magic,
            });
        }

        // Validate version
        let version = deserializer.read_u32()?;
        if version != VERSION {
            return Err(DeserializationError::VersionMismatch {
                expected: VERSION,
                found: version,
            });
        }

        Ok(deserializer)
    }

    /// Get current position in the input
    pub fn position(&self) -> usize {
        self.position
    }

    /// Read exact number of bytes into the provided buffer
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), DeserializationError> {
        self.reader
            .read_exact(buf)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::UnexpectedEof {
                    DeserializationError::UnexpectedEof {
                        expected_bytes: buf.len(),
                        position: self.position,
                    }
                } else {
                    DeserializationError::InvalidFormat {
                        message: format!("IO error: {}", e),
                        position: self.position,
                    }
                }
            })?;
        self.position += buf.len();
        Ok(())
    }

    /// Read raw bytes from the input
    pub fn read_bytes(&mut self, count: usize) -> Result<Vec<u8>, DeserializationError> {
        let mut buf = vec![0u8; count];
        self.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Read a varint-encoded unsigned integer
    pub fn read_varint(&mut self) -> Result<u64, DeserializationError> {
        let mut result = 0u64;
        let mut shift = 0;

        loop {
            if shift >= 64 {
                return Err(DeserializationError::VarintError(VarintError::Overflow));
            }

            let mut byte = [0u8];
            self.read_exact(&mut byte)?;

            result |= ((byte[0] & 0x7F) as u64) << shift;

            if byte[0] & 0x80 == 0 {
                return Ok(result);
            }

            shift += 7;
        }
    }

    /// Read a boolean (single byte: 0x00 or 0x01)
    pub fn read_bool(&mut self) -> Result<bool, DeserializationError> {
        let byte = self.read_u8()?;
        match byte {
            0x00 => Ok(false),
            0x01 => Ok(true),
            _ => Err(DeserializationError::InvalidBoolean {
                value: byte,
                position: self.position - 1,
            }),
        }
    }

    /// Read a u8
    pub fn read_u8(&mut self) -> Result<u8, DeserializationError> {
        let mut buf = [0u8; 1];
        self.read_exact(&mut buf)?;
        Ok(buf[0])
    }

    /// Read a u16 (little-endian)
    pub fn read_u16(&mut self) -> Result<u16, DeserializationError> {
        let mut buf = [0u8; 2];
        self.read_exact(&mut buf)?;
        Ok(u16::from_le_bytes(buf))
    }

    /// Read a u32 (little-endian)
    pub fn read_u32(&mut self) -> Result<u32, DeserializationError> {
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    /// Read a u64 (little-endian)
    pub fn read_u64(&mut self) -> Result<u64, DeserializationError> {
        let mut buf = [0u8; 8];
        self.read_exact(&mut buf)?;
        Ok(u64::from_le_bytes(buf))
    }

    /// Read an i8
    pub fn read_i8(&mut self) -> Result<i8, DeserializationError> {
        let mut buf = [0u8; 1];
        self.read_exact(&mut buf)?;
        Ok(i8::from_le_bytes(buf))
    }

    /// Read an i16 (little-endian)
    pub fn read_i16(&mut self) -> Result<i16, DeserializationError> {
        let mut buf = [0u8; 2];
        self.read_exact(&mut buf)?;
        Ok(i16::from_le_bytes(buf))
    }

    /// Read an i32 (little-endian)
    pub fn read_i32(&mut self) -> Result<i32, DeserializationError> {
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(i32::from_le_bytes(buf))
    }

    /// Read an i64 (little-endian)
    pub fn read_i64(&mut self) -> Result<i64, DeserializationError> {
        let mut buf = [0u8; 8];
        self.read_exact(&mut buf)?;
        Ok(i64::from_le_bytes(buf))
    }

    /// Read an f32 (IEEE 754, little-endian)
    pub fn read_f32(&mut self) -> Result<f32, DeserializationError> {
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(f32::from_le_bytes(buf))
    }

    /// Read an f64 (IEEE 754, little-endian)
    pub fn read_f64(&mut self) -> Result<f64, DeserializationError> {
        let mut buf = [0u8; 8];
        self.read_exact(&mut buf)?;
        Ok(f64::from_le_bytes(buf))
    }

    /// Read a string (varint length + UTF-8 bytes)
    pub fn read_string(&mut self) -> Result<String, DeserializationError> {
        let len = self.read_varint()? as usize;
        let bytes = self.read_bytes(len)?;
        String::from_utf8(bytes).map_err(|e| DeserializationError::InvalidUtf8 {
            position: self.position - len,
            message: e.to_string(),
        })
    }

    /// Read unit type (no bytes consumed)
    pub fn read_unit(&mut self) -> Result<(), DeserializationError> {
        // Unit type deserializes from nothing
        Ok(())
    }
}

// ============================================================================
// Primitive Type Implementations
// ============================================================================

impl BinarySerializable for bool {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_bool(*self)
    }
}

impl BinaryDeserializable for bool {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_bool()
    }
}

impl BinarySerializable for u8 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_u8(*self)
    }
}

impl BinaryDeserializable for u8 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u8()
    }
}

impl BinarySerializable for u16 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_u16(*self)
    }
}

impl BinaryDeserializable for u16 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u16()
    }
}

impl BinarySerializable for u32 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_u32(*self)
    }
}

impl BinaryDeserializable for u32 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u32()
    }
}

impl BinarySerializable for u64 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_u64(*self)
    }
}

impl BinaryDeserializable for u64 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u64()
    }
}

impl BinarySerializable for i8 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_i8(*self)
    }
}

impl BinaryDeserializable for i8 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i8()
    }
}

impl BinarySerializable for i16 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_i16(*self)
    }
}

impl BinaryDeserializable for i16 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i16()
    }
}

impl BinarySerializable for i32 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_i32(*self)
    }
}

impl BinaryDeserializable for i32 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i32()
    }
}

impl BinarySerializable for i64 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_i64(*self)
    }
}

impl BinaryDeserializable for i64 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i64()
    }
}

impl BinarySerializable for f32 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_f32(*self)
    }
}

impl BinaryDeserializable for f32 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_f32()
    }
}

impl BinarySerializable for f64 {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_f64(*self)
    }
}

impl BinaryDeserializable for f64 {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_f64()
    }
}

impl BinarySerializable for String {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_string(self)
    }
}

impl BinaryDeserializable for String {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_string()
    }
}

impl BinarySerializable for () {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_unit()
    }
}

impl BinaryDeserializable for () {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_unit()
    }
}

// ============================================================================
// Option<T> Implementation
// ============================================================================

impl<T: BinarySerializable> BinarySerializable for Option<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            None => serializer.write_u8(0x00)?,
            Some(value) => {
                serializer.write_u8(0x01)?;
                value.serialize_binary(serializer)?;
            },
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
            0x00 => Ok(None),
            0x01 => {
                let value = T::deserialize_binary(deserializer)?;
                Ok(Some(value))
            },
            _ => Err(DeserializationError::InvalidFormat {
                message: format!(
                    "Invalid Option tag: expected 0x00 or 0x01, found 0x{:02X}",
                    tag
                ),
                position: deserializer.position() - 1,
            }),
        }
    }
}

// ============================================================================
// Result<T, E> Implementation
// ============================================================================

impl<T: BinarySerializable, E: BinarySerializable> BinarySerializable for Result<T, E> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        match self {
            Ok(value) => {
                serializer.write_u8(0x00)?;
                value.serialize_binary(serializer)?;
            },
            Err(err) => {
                serializer.write_u8(0x01)?;
                err.serialize_binary(serializer)?;
            },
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
            0x00 => {
                let value = T::deserialize_binary(deserializer)?;
                Ok(Ok(value))
            },
            0x01 => {
                let err = E::deserialize_binary(deserializer)?;
                Ok(Err(err))
            },
            _ => Err(DeserializationError::InvalidFormat {
                message: format!(
                    "Invalid Result tag: expected 0x00 or 0x01, found 0x{:02X}",
                    tag
                ),
                position: deserializer.position() - 1,
            }),
        }
    }
}

// ============================================================================
// Vec<T> Implementation
// ============================================================================

impl<T: BinarySerializable> BinarySerializable for Vec<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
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
        let len = deserializer.read_varint()?;

        // Safety check: prevent allocating huge vectors
        const MAX_COLLECTION_SIZE: u64 = 1_000_000; // 1 million elements
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut vec = Vec::with_capacity(len as usize);
        for _ in 0..len {
            vec.push(T::deserialize_binary(deserializer)?);
        }
        Ok(vec)
    }
}

// ============================================================================
// HashMap<K, V> Implementation
// ============================================================================

use std::collections::HashMap;
use std::hash::Hash;

impl<K, V> BinarySerializable for HashMap<K, V>
where
    K: BinarySerializable,
    V: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
        for (key, value) in self {
            key.serialize_binary(serializer)?;
            value.serialize_binary(serializer)?;
        }
        Ok(())
    }
}

impl<K, V> BinaryDeserializable for HashMap<K, V>
where
    K: BinaryDeserializable + Eq + Hash,
    V: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()?;

        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut map = HashMap::with_capacity(len as usize);
        for _ in 0..len {
            let key = K::deserialize_binary(deserializer)?;
            let value = V::deserialize_binary(deserializer)?;
            map.insert(key, value);
        }
        Ok(map)
    }
}

// ============================================================================
// HashSet<T> Implementation
// ============================================================================

use std::collections::HashSet;

impl<T> BinarySerializable for HashSet<T>
where
    T: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
        for item in self {
            item.serialize_binary(serializer)?;
        }
        Ok(())
    }
}

impl<T> BinaryDeserializable for HashSet<T>
where
    T: BinaryDeserializable + Eq + Hash,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()?;

        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut set = HashSet::with_capacity(len as usize);
        for _ in 0..len {
            set.insert(T::deserialize_binary(deserializer)?);
        }
        Ok(set)
    }
}

// ============================================================================
// im::Vector<T> Implementation
// ============================================================================

impl<T: BinarySerializable + Clone> BinarySerializable for ImVector<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
        for item in self.iter() {
            item.serialize_binary(serializer)?;
        }
        Ok(())
    }
}

impl<T: BinaryDeserializable + Clone> BinaryDeserializable for ImVector<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()?;

        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut vec = Vec::with_capacity(len as usize);
        for _ in 0..len {
            vec.push(T::deserialize_binary(deserializer)?);
        }
        Ok(ImVector::from(vec))
    }
}

// ============================================================================
// im::HashMap<K, V> Implementation
// ============================================================================

use im::HashMap as ImHashMap;

impl<K, V> BinarySerializable for ImHashMap<K, V>
where
    K: BinarySerializable,
    V: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
        for (key, value) in self.iter() {
            key.serialize_binary(serializer)?;
            value.serialize_binary(serializer)?;
        }
        Ok(())
    }
}

impl<K, V> BinaryDeserializable for ImHashMap<K, V>
where
    K: BinaryDeserializable + Eq + Hash + Clone,
    V: BinaryDeserializable + Clone,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()?;

        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut map = ImHashMap::new();
        for _ in 0..len {
            let key = K::deserialize_binary(deserializer)?;
            let value = V::deserialize_binary(deserializer)?;
            map.insert(key, value);
        }
        Ok(map)
    }
}

// ============================================================================
// im::HashSet<T> Implementation
// ============================================================================

use im::HashSet as ImHashSet;

impl<T> BinarySerializable for ImHashSet<T>
where
    T: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        serializer.write_varint(self.len() as u64)?;
        for item in self.iter() {
            item.serialize_binary(serializer)?;
        }
        Ok(())
    }
}

impl<T> BinaryDeserializable for ImHashSet<T>
where
    T: BinaryDeserializable + Eq + Hash + Clone,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()?;

        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut set = ImHashSet::new();
        for _ in 0..len {
            set.insert(T::deserialize_binary(deserializer)?);
        }
        Ok(set)
    }
}

// ============================================================================
// Tuple Implementations (2-12 elements)
// ============================================================================

// Tuple of 2 elements
impl<T1, T2> BinarySerializable for (T1, T2)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2> BinaryDeserializable for (T1, T2)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 3 elements
impl<T1, T2, T3> BinarySerializable for (T1, T2, T3)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3> BinaryDeserializable for (T1, T2, T3)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 4 elements
impl<T1, T2, T3, T4> BinarySerializable for (T1, T2, T3, T4)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4> BinaryDeserializable for (T1, T2, T3, T4)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 5 elements
impl<T1, T2, T3, T4, T5> BinarySerializable for (T1, T2, T3, T4, T5)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5> BinaryDeserializable for (T1, T2, T3, T4, T5)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 6 elements
impl<T1, T2, T3, T4, T5, T6> BinarySerializable for (T1, T2, T3, T4, T5, T6)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6> BinaryDeserializable for (T1, T2, T3, T4, T5, T6)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuples of 7-12 elements (completing the set)

// Tuple of 7 elements
impl<T1, T2, T3, T4, T5, T6, T7> BinarySerializable for (T1, T2, T3, T4, T5, T6, T7)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7> BinaryDeserializable for (T1, T2, T3, T4, T5, T6, T7)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 8 elements
impl<T1, T2, T3, T4, T5, T6, T7, T8> BinarySerializable for (T1, T2, T3, T4, T5, T6, T7, T8)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
    T8: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        self.7.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7, T8> BinaryDeserializable for (T1, T2, T3, T4, T5, T6, T7, T8)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
    T8: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
            T8::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 9 elements
impl<T1, T2, T3, T4, T5, T6, T7, T8, T9> BinarySerializable for (T1, T2, T3, T4, T5, T6, T7, T8, T9)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
    T8: BinarySerializable,
    T9: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        self.7.serialize_binary(serializer)?;
        self.8.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7, T8, T9> BinaryDeserializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
    T8: BinaryDeserializable,
    T9: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
            T8::deserialize_binary(deserializer)?,
            T9::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 10 elements
impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10> BinarySerializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
    T8: BinarySerializable,
    T9: BinarySerializable,
    T10: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        self.7.serialize_binary(serializer)?;
        self.8.serialize_binary(serializer)?;
        self.9.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10> BinaryDeserializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
    T8: BinaryDeserializable,
    T9: BinaryDeserializable,
    T10: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
            T8::deserialize_binary(deserializer)?,
            T9::deserialize_binary(deserializer)?,
            T10::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 11 elements
impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11> BinarySerializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
    T8: BinarySerializable,
    T9: BinarySerializable,
    T10: BinarySerializable,
    T11: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        self.7.serialize_binary(serializer)?;
        self.8.serialize_binary(serializer)?;
        self.9.serialize_binary(serializer)?;
        self.10.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11> BinaryDeserializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
    T8: BinaryDeserializable,
    T9: BinaryDeserializable,
    T10: BinaryDeserializable,
    T11: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
            T8::deserialize_binary(deserializer)?,
            T9::deserialize_binary(deserializer)?,
            T10::deserialize_binary(deserializer)?,
            T11::deserialize_binary(deserializer)?,
        ))
    }
}

// Tuple of 12 elements
impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12> BinarySerializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12)
where
    T1: BinarySerializable,
    T2: BinarySerializable,
    T3: BinarySerializable,
    T4: BinarySerializable,
    T5: BinarySerializable,
    T6: BinarySerializable,
    T7: BinarySerializable,
    T8: BinarySerializable,
    T9: BinarySerializable,
    T10: BinarySerializable,
    T11: BinarySerializable,
    T12: BinarySerializable,
{
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        self.0.serialize_binary(serializer)?;
        self.1.serialize_binary(serializer)?;
        self.2.serialize_binary(serializer)?;
        self.3.serialize_binary(serializer)?;
        self.4.serialize_binary(serializer)?;
        self.5.serialize_binary(serializer)?;
        self.6.serialize_binary(serializer)?;
        self.7.serialize_binary(serializer)?;
        self.8.serialize_binary(serializer)?;
        self.9.serialize_binary(serializer)?;
        self.10.serialize_binary(serializer)?;
        self.11.serialize_binary(serializer)?;
        Ok(())
    }
}

impl<T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12> BinaryDeserializable
    for (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12)
where
    T1: BinaryDeserializable,
    T2: BinaryDeserializable,
    T3: BinaryDeserializable,
    T4: BinaryDeserializable,
    T5: BinaryDeserializable,
    T6: BinaryDeserializable,
    T7: BinaryDeserializable,
    T8: BinaryDeserializable,
    T9: BinaryDeserializable,
    T10: BinaryDeserializable,
    T11: BinaryDeserializable,
    T12: BinaryDeserializable,
{
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok((
            T1::deserialize_binary(deserializer)?,
            T2::deserialize_binary(deserializer)?,
            T3::deserialize_binary(deserializer)?,
            T4::deserialize_binary(deserializer)?,
            T5::deserialize_binary(deserializer)?,
            T6::deserialize_binary(deserializer)?,
            T7::deserialize_binary(deserializer)?,
            T8::deserialize_binary(deserializer)?,
            T9::deserialize_binary(deserializer)?,
            T10::deserialize_binary(deserializer)?,
            T11::deserialize_binary(deserializer)?,
            T12::deserialize_binary(deserializer)?,
        ))
    }
}

// ============================================================================
// Smart Pointer Implementations (Box, Rc, Arc)
// ============================================================================

impl<T: BinarySerializable> BinarySerializable for Box<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        (**self).serialize_binary(serializer)
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for Box<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok(Box::new(T::deserialize_binary(deserializer)?))
    }
}

use std::rc::Rc;

impl<T: BinarySerializable> BinarySerializable for Rc<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        (**self).serialize_binary(serializer)
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for Rc<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok(Rc::new(T::deserialize_binary(deserializer)?))
    }
}

use std::sync::Arc;

impl<T: BinarySerializable> BinarySerializable for Arc<T> {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        (**self).serialize_binary(serializer)
    }
}

impl<T: BinaryDeserializable> BinaryDeserializable for Arc<T> {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        Ok(Arc::new(T::deserialize_binary(deserializer)?))
    }
}

// ============================================================================
// usize/isize Implementations
// ============================================================================

impl BinarySerializable for usize {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        // Serialize as u64 for cross-platform compatibility
        serializer.write_u64(*self as u64)
    }
}

impl BinaryDeserializable for usize {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let value = deserializer.read_u64()?;
        // Check if value fits in usize on this platform
        if value > usize::MAX as u64 {
            return Err(DeserializationError::ParseError {
                type_name: "usize".to_string(),
                message: format!("Value {} exceeds usize::MAX on this platform", value),
            });
        }
        Ok(value as usize)
    }
}

impl BinarySerializable for isize {
    fn serialize_binary(
        &self,
        serializer: &mut BinarySerializer,
    ) -> Result<(), SerializationError> {
        // Serialize as i64 for cross-platform compatibility
        serializer.write_i64(*self as i64)
    }
}

impl BinaryDeserializable for isize {
    fn deserialize_binary(
        deserializer: &mut BinaryDeserializer,
    ) -> Result<Self, DeserializationError> {
        let value = deserializer.read_i64()?;
        // Check if value fits in isize on this platform
        if value > isize::MAX as i64 || value < isize::MIN as i64 {
            return Err(DeserializationError::ParseError {
                type_name: "isize".to_string(),
                message: format!("Value {} exceeds isize range on this platform", value),
            });
        }
        Ok(value as isize)
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Serialize a value to binary format
///
/// Convenience function that creates a serializer, serializes the value,
/// and returns the result as an immutable vector.
pub fn serialize_binary<T: BinarySerializable>(
    value: &T,
) -> Result<ImVector<u8>, SerializationError> {
    let mut serializer = BinarySerializer::new();
    value.serialize_binary(&mut serializer)?;
    Ok(serializer.finish())
}

/// Deserialize a value from binary format
///
/// Convenience function that creates a deserializer and deserializes the value.
pub fn deserialize_binary<T: BinaryDeserializable>(data: &[u8]) -> Result<T, DeserializationError> {
    let mut deserializer = BinaryDeserializer::new(data)?;
    T::deserialize_binary(&mut deserializer)
}

/// Deserialize a value from an io::Read source (streaming deserialization)
///
/// This is useful for reading from files, network sockets, stdin, etc.
///
/// # Examples
///
/// ```no_run
/// use std::fs::File;
/// use desert::binary::deserialize_from_reader;
///
/// let file = File::open("data.bin").unwrap();
/// let value: i32 = deserialize_from_reader(file).unwrap();
/// ```
///
/// For LSP stdin reading:
/// ```no_run
/// use std::io::stdin;
/// use desert::binary::deserialize_from_reader;
///
/// let stdin = stdin();
/// let message: String = deserialize_from_reader(stdin.lock()).unwrap();
/// ```
pub fn deserialize_from_reader<R: std::io::Read, T>(
    reader: R,
) -> Result<T, DeserializationError>
where
    T: DeserializableFromStream,
{
    let mut deserializer = StreamingDeserializer::new(reader)?;
    T::deserialize_from_stream(&mut deserializer)
}

/// Trait for types that can be deserialized from a streaming source
///
/// This is separate from BinaryDeserializable to support streaming deserialization
/// without breaking the existing API.
pub trait DeserializableFromStream: Sized {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError>;
}

// Implement DeserializableFromStream for primitive types
impl DeserializableFromStream for bool {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_bool()
    }
}

impl DeserializableFromStream for u8 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u8()
    }
}

impl DeserializableFromStream for u16 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u16()
    }
}

impl DeserializableFromStream for u32 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u32()
    }
}

impl DeserializableFromStream for u64 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_u64()
    }
}

impl DeserializableFromStream for i8 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i8()
    }
}

impl DeserializableFromStream for i16 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i16()
    }
}

impl DeserializableFromStream for i32 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i32()
    }
}

impl DeserializableFromStream for i64 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_i64()
    }
}

impl DeserializableFromStream for f32 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_f32()
    }
}

impl DeserializableFromStream for f64 {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_f64()
    }
}

impl DeserializableFromStream for String {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_string()
    }
}

impl DeserializableFromStream for () {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        deserializer.read_unit()
    }
}

// Implement for Vec<T>
impl<T: DeserializableFromStream> DeserializableFromStream for Vec<T> {
    fn deserialize_from_stream<R: std::io::Read>(
        deserializer: &mut StreamingDeserializer<R>,
    ) -> Result<Self, DeserializationError> {
        let len = deserializer.read_varint()? as usize;

        // Sanity check collection size
        const MAX_COLLECTION_SIZE: u64 = 1_000_000;
        if len as u64 > MAX_COLLECTION_SIZE {
            return Err(DeserializationError::CollectionTooLarge {
                size: len as u64,
                max_size: MAX_COLLECTION_SIZE,
            });
        }

        let mut vec = Vec::with_capacity(len.min(1000));
        for _ in 0..len {
            vec.push(T::deserialize_from_stream(deserializer)?);
        }
        Ok(vec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_primitives() {
        let mut ser = BinarySerializer::new();
        ser.write_bool(true).unwrap();
        ser.write_u32(42).unwrap();
        ser.write_string("hello").unwrap();

        let bytes = ser.finish();
        assert!(bytes.len() > 8); // At least header + some data
    }

    #[test]
    fn test_round_trip_bool() {
        let value = true;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_slice: Vec<u8> = bytes.iter().copied().collect();
        let decoded: bool = deserialize_binary(&bytes_slice).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_integers() {
        // u8
        let v: u8 = 42;
        let bytes = serialize_binary(&v).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: u8 = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(v, decoded);

        // i32
        let v: i32 = -42;
        let bytes = serialize_binary(&v).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: i32 = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(v, decoded);

        // u64
        let v: u64 = 1_000_000;
        let bytes = serialize_binary(&v).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: u64 = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(v, decoded);
    }

    #[test]
    fn test_round_trip_floats() {
        let v: f64 = 42.75;
        let bytes = serialize_binary(&v).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: f64 = deserialize_binary(&bytes_vec).unwrap();
        assert!((v - decoded).abs() < 1e-10);
    }

    #[test]
    fn test_round_trip_string() {
        let value = "Hello, Desert!".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_invalid_magic() {
        let bad_data = vec![0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
        let result = BinaryDeserializer::new(&bad_data);
        assert!(matches!(
            result,
            Err(DeserializationError::InvalidMagic { .. })
        ));
    }

    #[test]
    fn test_invalid_version() {
        let mut data = Vec::new();
        data.extend_from_slice(&MAGIC);
        data.extend_from_slice(&999u32.to_le_bytes()); // Wrong version
        let result = BinaryDeserializer::new(&data);
        assert!(matches!(
            result,
            Err(DeserializationError::VersionMismatch { .. })
        ));
    }

    #[test]
    fn test_unexpected_eof() {
        let ser = BinarySerializer::new();
        let bytes = ser.finish();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let mut deser = BinaryDeserializer::new(&bytes_vec).unwrap();
        // Try to read more data than available
        let result = deser.read_u64();
        assert!(matches!(
            result,
            Err(DeserializationError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn test_invalid_boolean() {
        let mut ser = BinarySerializer::new();
        ser.write_u8(0x02).unwrap(); // Invalid bool value
        let bytes = ser.finish();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let mut deser = BinaryDeserializer::new(&bytes_vec).unwrap();
        let result = deser.read_bool();
        assert!(matches!(
            result,
            Err(DeserializationError::InvalidBoolean { .. })
        ));
    }

    #[test]
    fn test_round_trip_option() {
        // Some variant
        let value: Option<u32> = Some(42);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Option<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // None variant
        let value: Option<u32> = None;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Option<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Nested Option
        let value: Option<Option<u32>> = Some(Some(42));
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Option<Option<u32>> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Option<String>
        let value: Option<String> = Some("hello".to_string());
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Option<String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_result() {
        // Ok variant
        let value: Result<u32, String> = Ok(42);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Result<u32, String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Err variant
        let value: Result<u32, String> = Err("error".to_string());
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Result<u32, String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Nested Result
        let value: Result<Result<u32, String>, String> = Ok(Ok(42));
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Result<Result<u32, String>, String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_vec() {
        // Empty vec
        let value: Vec<u32> = vec![];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Vec with elements
        let value: Vec<u32> = vec![1, 2, 3, 4, 5];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Vec<String>
        let value: Vec<String> = vec!["hello".to_string(), "world".to_string()];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Nested Vec
        let value: Vec<Vec<u32>> = vec![vec![1, 2], vec![3, 4, 5]];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<Vec<u32>> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_hashmap() {
        use std::collections::HashMap;

        // Empty map
        let value: HashMap<String, u32> = HashMap::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: HashMap<String, u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Map with entries
        let mut value = HashMap::new();
        value.insert("one".to_string(), 1);
        value.insert("two".to_string(), 2);
        value.insert("three".to_string(), 3);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: HashMap<String, u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_hashset() {
        use std::collections::HashSet;

        // Empty set
        let value: HashSet<u32> = HashSet::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: HashSet<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Set with elements
        let mut value = HashSet::new();
        value.insert(1);
        value.insert(2);
        value.insert(3);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: HashSet<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_im_vector() {
        // Empty vector
        let value: ImVector<u32> = ImVector::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImVector<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Vector with elements
        let value: ImVector<u32> = ImVector::from(vec![1, 2, 3, 4, 5]);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImVector<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Vector<String>
        let value: ImVector<String> =
            ImVector::from(vec!["hello".to_string(), "world".to_string()]);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImVector<String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_im_hashmap() {
        use im::HashMap as ImHashMap;

        // Empty map
        let value: ImHashMap<String, u32> = ImHashMap::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImHashMap<String, u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Map with entries
        let mut value = ImHashMap::new();
        value.insert("one".to_string(), 1);
        value.insert("two".to_string(), 2);
        value.insert("three".to_string(), 3);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImHashMap<String, u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_im_hashset() {
        use im::HashSet as ImHashSet;

        // Empty set
        let value: ImHashSet<u32> = ImHashSet::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImHashSet<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Set with elements
        let mut value = ImHashSet::new();
        value.insert(1);
        value.insert(2);
        value.insert(3);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImHashSet<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_tuples() {
        // Tuple of 2
        let value: (u32, String) = (42, "hello".to_string());
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: (u32, String) = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Tuple of 3
        let value: (u32, String, bool) = (42, "hello".to_string(), true);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: (u32, String, bool) = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Tuple of 4
        let value: (u32, String, bool, f64) = (42, "world".to_string(), false, 123.456);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: (u32, String, bool, f64) = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Nested tuple
        let value: ((u32, u32), (String, String)) = ((1, 2), ("a".to_string(), "b".to_string()));
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ((u32, u32), (String, String)) = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_round_trip_smart_pointers() {
        // Box
        let value: Box<u32> = Box::new(42);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Box<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(*value, *decoded);

        // Rc
        let value: Rc<String> = Rc::new("hello".to_string());
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Rc<String> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(*value, *decoded);

        // Arc
        let value: Arc<Vec<u32>> = Arc::new(vec![1, 2, 3]);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Arc<Vec<u32>> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(*value, *decoded);

        // Nested smart pointers
        let value: Box<Option<Rc<u32>>> = Box::new(Some(Rc::new(42)));
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Box<Option<Rc<u32>>> = deserialize_binary(&bytes_vec).unwrap();
        // Compare the inner values
        match (value.as_ref(), decoded.as_ref()) {
            (Some(v), Some(d)) => assert_eq!(**v, **d),
            _ => panic!("Expected Some values"),
        }
    }

    #[test]
    fn test_round_trip_usize_isize() {
        // usize
        let value: usize = 12345;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: usize = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // isize
        let value: isize = -12345;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: isize = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // usize::MAX
        let value: usize = usize::MAX;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: usize = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // isize::MIN and MAX
        let value: isize = isize::MIN;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: isize = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        let value: isize = isize::MAX;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: isize = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_utf8_strings() {
        // ASCII
        let value = "Hello, World!".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Unicode characters
        let value = "Hello 世界 🌍".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Emoji
        let value = "🎉🚀💪🍄".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Mixed scripts
        let value = "Hello مرحبا Привет こんにちは".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Empty string
        let value = "".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_empty_collections() {
        // Empty Vec
        let value: Vec<u32> = vec![];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Empty HashMap
        let value: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: std::collections::HashMap<String, u32> =
            deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Empty HashSet
        let value: std::collections::HashSet<u32> = std::collections::HashSet::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: std::collections::HashSet<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Empty im::Vector
        let value: ImVector<u32> = ImVector::new();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: ImVector<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_large_collections() {
        // Large Vec (10,000 elements)
        let value: Vec<u32> = (0..10_000).collect();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<u32> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Large string (10KB)
        let value: String = "a".repeat(10_000);
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: String = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_deeply_nested_structures() {
        // Nested Options
        let value: Option<Option<Option<u32>>> = Some(Some(Some(42)));
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Option<Option<Option<u32>>> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);

        // Nested Vec
        let value: Vec<Vec<Vec<u32>>> = vec![vec![vec![1, 2], vec![3, 4]], vec![vec![5, 6]]];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: Vec<Vec<Vec<u32>>> = deserialize_binary(&bytes_vec).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_boundary_values() {
        // u8 boundaries
        let values = vec![0u8, 1u8, 127u8, 128u8, 255u8];
        for value in values {
            let bytes = serialize_binary(&value).unwrap();
            let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
            let decoded: u8 = deserialize_binary(&bytes_vec).unwrap();
            assert_eq!(value, decoded);
        }

        // i32 boundaries
        let values = vec![i32::MIN, -1, 0, 1, i32::MAX];
        for value in values {
            let bytes = serialize_binary(&value).unwrap();
            let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
            let decoded: i32 = deserialize_binary(&bytes_vec).unwrap();
            assert_eq!(value, decoded);
        }

        // f64 special values
        let values = vec![0.0f64, -0.0f64, 1.0f64, -1.0f64, f64::MIN, f64::MAX];
        for value in values {
            let bytes = serialize_binary(&value).unwrap();
            let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
            let decoded: f64 = deserialize_binary(&bytes_vec).unwrap();
            assert_eq!(value, decoded);
        }

        // f64 infinity
        let value = f64::INFINITY;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: f64 = deserialize_binary(&bytes_vec).unwrap();
        assert!(decoded.is_infinite() && decoded.is_sign_positive());

        let value = f64::NEG_INFINITY;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: f64 = deserialize_binary(&bytes_vec).unwrap();
        assert!(decoded.is_infinite() && decoded.is_sign_negative());

        // f64 NaN
        let value = f64::NAN;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let decoded: f64 = deserialize_binary(&bytes_vec).unwrap();
        assert!(decoded.is_nan());
    }

    #[test]
    fn test_complex_real_world_structure() {
        // Simulate a realistic data structure
        #[derive(Debug, PartialEq)]
        struct User {
            id: u64,
            name: String,
            email: Option<String>,
            age: u8,
            scores: Vec<i32>,
        }

        // Manual serialization (would use derive in practice)
        let user = User {
            id: 12345,
            name: "Alice".to_string(),
            email: Some("alice@example.com".to_string()),
            age: 30,
            scores: vec![85, 92, 78, 95],
        };

        let mut serializer = BinarySerializer::new();
        user.id.serialize_binary(&mut serializer).unwrap();
        user.name.serialize_binary(&mut serializer).unwrap();
        user.email.serialize_binary(&mut serializer).unwrap();
        user.age.serialize_binary(&mut serializer).unwrap();
        user.scores.serialize_binary(&mut serializer).unwrap();
        let bytes = serializer.finish();

        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let mut deserializer = BinaryDeserializer::new(&bytes_vec).unwrap();
        let decoded_user = User {
            id: u64::deserialize_binary(&mut deserializer).unwrap(),
            name: String::deserialize_binary(&mut deserializer).unwrap(),
            email: Option::<String>::deserialize_binary(&mut deserializer).unwrap(),
            age: u8::deserialize_binary(&mut deserializer).unwrap(),
            scores: Vec::<i32>::deserialize_binary(&mut deserializer).unwrap(),
        };

        assert_eq!(user, decoded_user);
    }

    #[test]
    fn test_streaming_deserialization_primitives() {
        use std::io::Cursor;

        // Test i32
        let value: i32 = 42;
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let cursor = Cursor::new(bytes_vec);
        let decoded: i32 = deserialize_from_reader(cursor).unwrap();
        assert_eq!(value, decoded);

        // Test String
        let value = "Hello, streaming!".to_string();
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let cursor = Cursor::new(bytes_vec);
        let decoded: String = deserialize_from_reader(cursor).unwrap();
        assert_eq!(value, decoded);

        // Test Vec<i32>
        let value = vec![1, 2, 3, 4, 5];
        let bytes = serialize_binary(&value).unwrap();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let cursor = Cursor::new(bytes_vec);
        let decoded: Vec<i32> = deserialize_from_reader(cursor).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn test_streaming_deserialization_from_file() {
        use std::io::Write;
        use tempfile::NamedTempFile;

        // Create a temporary file
        let mut temp_file = NamedTempFile::new().unwrap();

        // Serialize and write to file
        let value: Vec<String> = vec![
            "First".to_string(),
            "Second".to_string(),
            "Third".to_string(),
        ];
        let bytes = serialize_binary(&value).unwrap();
        temp_file.write_all(&bytes.iter().copied().collect::<Vec<u8>>()).unwrap();
        temp_file.flush().unwrap();

        // Read from file using streaming deserializer
        let file = std::fs::File::open(temp_file.path()).unwrap();
        let decoded: Vec<String> = deserialize_from_reader(file).unwrap();

        assert_eq!(value, decoded);
    }

    #[test]
    fn test_collection_size_limit() {
        use std::io::Cursor;

        // Create a serialized Vec with a large size
        let mut serializer = BinarySerializer::new();
        // Write a varint for a very large collection size
        serializer.write_varint(2_000_000).unwrap();  // Exceeds MAX_COLLECTION_SIZE of 1M

        let bytes = serializer.finish();
        let bytes_vec: Vec<u8> = bytes.iter().copied().collect();
        let cursor = Cursor::new(bytes_vec);

        // This should fail with CollectionTooLarge error
        let result: Result<Vec<i32>, _> = deserialize_from_reader(cursor);
        assert!(result.is_err());

        if let Err(DeserializationError::CollectionTooLarge { size, max_size }) = result {
            assert_eq!(size, 2_000_000);
            assert_eq!(max_size, 1_000_000);
        } else {
            panic!("Expected CollectionTooLarge error, got {:?}", result);
        }
    }

    #[test]
    fn test_deserialization_limits_presets() {
        // Test that limit presets are reasonable
        let default_limits = DeserializationLimits::default();
        assert_eq!(default_limits.max_collection_size, 1_000_000);
        assert_eq!(default_limits.max_string_length, 10_000_000);
        assert_eq!(default_limits.max_nesting_depth, 1000);
        assert_eq!(default_limits.max_total_bytes, 100_000_000);

        let strict_limits = DeserializationLimits::strict();
        assert_eq!(strict_limits.max_collection_size, 10_000);
        assert!(strict_limits.max_collection_size < default_limits.max_collection_size);

        let relaxed_limits = DeserializationLimits::relaxed();
        assert_eq!(relaxed_limits.max_collection_size, 10_000_000);
        assert!(relaxed_limits.max_collection_size > default_limits.max_collection_size);

        let unlimited = DeserializationLimits::unlimited();
        assert_eq!(unlimited.max_collection_size, u64::MAX);
    }
}
