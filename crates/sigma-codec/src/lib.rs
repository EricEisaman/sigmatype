//! SigmaType sigma-codec: Project serialization, versioning, and migration.

use sigma_model::Font;
use std::fmt;

pub mod import;
pub use import::{ImportError, ImportReport, import_font};

pub const MAGIC: [u8; 4] = *b"SIGT";
pub const SCHEMA_VERSION: u16 = 1;
const HEADER_LEN: usize = 4 + 2 + 4 + 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    TooShort,
    BadMagic,
    UnsupportedSchema(u16),
    LengthMismatch,
    CrcMismatch,
    Serialization(String),
    Deserialization(String),
}

impl fmt::Display for CodecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(formatter, "project data is too short"),
            Self::BadMagic => write!(formatter, "project data has bad magic bytes"),
            Self::UnsupportedSchema(schema) => {
                write!(formatter, "unsupported project schema {schema}")
            }
            Self::LengthMismatch => write!(formatter, "project data length mismatch"),
            Self::CrcMismatch => write!(formatter, "project data CRC mismatch"),
            Self::Serialization(message) => write!(formatter, "serialization failed: {message}"),
            Self::Deserialization(message) => {
                write!(formatter, "deserialization failed: {message}")
            }
        }
    }
}

impl std::error::Error for CodecError {}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn encode_envelope(payload: &[u8]) -> Vec<u8> {
    let payload_len = u32::try_from(payload.len()).expect("payload exceeds u32");
    let mut output = Vec::with_capacity(HEADER_LEN + payload.len());
    output.extend_from_slice(&MAGIC);
    output.extend_from_slice(&SCHEMA_VERSION.to_le_bytes());
    output.extend_from_slice(&payload_len.to_le_bytes());
    output.extend_from_slice(&crc32(payload).to_le_bytes());
    output.extend_from_slice(payload);
    output
}

pub fn decode_envelope(bytes: &[u8]) -> Result<&[u8], CodecError> {
    if bytes.len() < HEADER_LEN {
        return Err(CodecError::TooShort);
    }
    if bytes.get(0..4) != Some(&MAGIC[..]) {
        return Err(CodecError::BadMagic);
    }
    let schema = u16::from_le_bytes(bytes[4..6].try_into().expect("schema bytes"));
    if schema != SCHEMA_VERSION {
        return Err(CodecError::UnsupportedSchema(schema));
    }
    let payload_len = u32::from_le_bytes(bytes[6..10].try_into().expect("length bytes"));
    let payload_len = usize::try_from(payload_len).map_err(|_| CodecError::LengthMismatch)?;
    if bytes.len() != HEADER_LEN + payload_len {
        return Err(CodecError::LengthMismatch);
    }
    let stored_crc = u32::from_le_bytes(bytes[10..14].try_into().expect("crc bytes"));
    let payload = &bytes[HEADER_LEN..];
    if crc32(payload) != stored_crc {
        return Err(CodecError::CrcMismatch);
    }
    Ok(payload)
}

pub fn encode_font(font: &Font) -> Result<Vec<u8>, CodecError> {
    let payload = postcard::to_allocvec(font)
        .map_err(|error| CodecError::Serialization(error.to_string()))?;
    Ok(encode_envelope(&payload))
}

pub fn decode_font(bytes: &[u8]) -> Result<Font, CodecError> {
    let payload = decode_envelope(bytes)?;
    postcard::from_bytes(payload).map_err(|error| CodecError::Deserialization(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn font_round_trips_and_corruption_is_detected() {
        let mut font = Font::new("Sigma Scholar");
        font.add_glyph("Sigma", Vec::from([0x03A3]), 700);
        font.tags.push("greek".to_string());
        let mut encoded = encode_font(&font).expect("encode font");
        assert_eq!(decode_font(&encoded).expect("decode font"), font);
        let last = encoded.len() - 1;
        encoded[last] ^= 0xFF;
        assert_eq!(decode_font(&encoded), Err(CodecError::CrcMismatch));
    }
}
