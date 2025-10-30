/// Variable-length integer encoding (LEB128 format)
///
/// Used for encoding lengths and enum variant indices efficiently.
/// Smaller values use fewer bytes.
use std::io::{self, Write};

/// Encode a u64 value as a varint (LEB128 format)
///
/// Each byte stores 7 bits of data and 1 continuation bit (MSB).
/// Continuation bit = 1 means more bytes follow.
/// Continuation bit = 0 means this is the last byte.
///
/// # Examples
///
/// ```
/// use desert::varint::encode_varint;
///
/// assert_eq!(encode_varint(0), vec![0x00]);
/// assert_eq!(encode_varint(127), vec![0x7F]);
/// assert_eq!(encode_varint(128), vec![0x80, 0x01]);
/// assert_eq!(encode_varint(300), vec![0xAC, 0x02]);
/// ```
pub fn encode_varint(mut value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80; // Set continuation bit
        }
        bytes.push(byte);
        if value == 0 {
            break;
        }
    }
    bytes
}

/// Write a varint directly to a writer
///
/// More efficient than encode_varint when writing to a buffer.
pub fn write_varint<W: Write>(writer: &mut W, mut value: u64) -> io::Result<usize> {
    let mut bytes_written = 0;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80; // Set continuation bit
        }
        writer.write_all(&[byte])?;
        bytes_written += 1;
        if value == 0 {
            break;
        }
    }
    Ok(bytes_written)
}

/// Error type for varint decoding
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarintError {
    /// Varint exceeded 64 bits (more than 10 bytes)
    Overflow,
    /// Input ended before varint was complete
    UnexpectedEof,
}

impl std::fmt::Display for VarintError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            VarintError::Overflow => write!(f, "varint overflow: exceeded 64 bits"),
            VarintError::UnexpectedEof => write!(f, "unexpected end of input while reading varint"),
        }
    }
}

impl std::error::Error for VarintError {}

/// Decode a varint from a byte slice
///
/// Returns the decoded value and the number of bytes consumed.
///
/// # Errors
///
/// Returns `VarintError::Overflow` if the varint exceeds 64 bits.
/// Returns `VarintError::UnexpectedEof` if input ends before varint completes.
///
/// # Examples
///
/// ```
/// use desert::varint::decode_varint;
///
/// assert_eq!(decode_varint(&[0x00]).unwrap(), (0, 1));
/// assert_eq!(decode_varint(&[0x7F]).unwrap(), (127, 1));
/// assert_eq!(decode_varint(&[0x80, 0x01]).unwrap(), (128, 2));
/// assert_eq!(decode_varint(&[0xAC, 0x02]).unwrap(), (300, 2));
/// ```
pub fn decode_varint(bytes: &[u8]) -> Result<(u64, usize), VarintError> {
    let mut value = 0u64;
    let mut shift = 0;
    let mut consumed = 0;

    for &byte in bytes {
        consumed += 1;

        // Check for overflow before shifting
        if shift >= 64 {
            return Err(VarintError::Overflow);
        }

        // Extract 7 data bits
        value |= ((byte & 0x7F) as u64) << shift;

        // Check if this is the last byte
        if byte & 0x80 == 0 {
            return Ok((value, consumed));
        }

        shift += 7;
    }

    Err(VarintError::UnexpectedEof)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_varint() {
        assert_eq!(encode_varint(0), vec![0x00]);
        assert_eq!(encode_varint(1), vec![0x01]);
        assert_eq!(encode_varint(127), vec![0x7F]);
        assert_eq!(encode_varint(128), vec![0x80, 0x01]);
        assert_eq!(encode_varint(255), vec![0xFF, 0x01]);
        assert_eq!(encode_varint(256), vec![0x80, 0x02]);
        assert_eq!(encode_varint(300), vec![0xAC, 0x02]);
        assert_eq!(encode_varint(16384), vec![0x80, 0x80, 0x01]);
    }

    #[test]
    fn test_decode_varint() {
        assert_eq!(decode_varint(&[0x00]).unwrap(), (0, 1));
        assert_eq!(decode_varint(&[0x01]).unwrap(), (1, 1));
        assert_eq!(decode_varint(&[0x7F]).unwrap(), (127, 1));
        assert_eq!(decode_varint(&[0x80, 0x01]).unwrap(), (128, 2));
        assert_eq!(decode_varint(&[0xFF, 0x01]).unwrap(), (255, 2));
        assert_eq!(decode_varint(&[0x80, 0x02]).unwrap(), (256, 2));
        assert_eq!(decode_varint(&[0xAC, 0x02]).unwrap(), (300, 2));
        assert_eq!(decode_varint(&[0x80, 0x80, 0x01]).unwrap(), (16384, 3));
    }

    #[test]
    fn test_round_trip() {
        for value in [
            0,
            1,
            127,
            128,
            255,
            256,
            300,
            1000,
            10000,
            100000,
            1000000,
            u64::MAX,
        ] {
            let encoded = encode_varint(value);
            let (decoded, consumed) = decode_varint(&encoded).unwrap();
            assert_eq!(decoded, value);
            assert_eq!(consumed, encoded.len());
        }
    }

    #[test]
    fn test_decode_with_trailing_bytes() {
        // Should only consume the varint bytes, not the trailing ones
        let bytes = vec![0x7F, 0xFF, 0xFF]; // varint=127, followed by extra bytes
        let (value, consumed) = decode_varint(&bytes).unwrap();
        assert_eq!(value, 127);
        assert_eq!(consumed, 1);
    }

    #[test]
    fn test_decode_unexpected_eof() {
        // Incomplete varint (continuation bit set but no more bytes)
        assert_eq!(decode_varint(&[0x80]), Err(VarintError::UnexpectedEof));
        assert_eq!(
            decode_varint(&[0x80, 0x80]),
            Err(VarintError::UnexpectedEof)
        );
    }

    #[test]
    fn test_write_varint() {
        let mut buf = Vec::new();
        write_varint(&mut buf, 300).unwrap();
        assert_eq!(buf, vec![0xAC, 0x02]);

        let mut buf = Vec::new();
        write_varint(&mut buf, 0).unwrap();
        assert_eq!(buf, vec![0x00]);

        let mut buf = Vec::new();
        write_varint(&mut buf, 16384).unwrap();
        assert_eq!(buf, vec![0x80, 0x80, 0x01]);
    }
}
