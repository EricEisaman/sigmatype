//! SigmaType sigma-codec: Project serialization, versioning, and migration.

use serde::{Deserialize, Serialize};
use sigma_model::{
    Anchor, Component, Feature, Font, Glyph, GlyphId, Kerning, Master, MasterId, Meta, Metrics,
    OutlineKind,
};
use std::collections::BTreeMap;
use std::fmt;

pub mod import;
pub use import::{ImportError, ImportReport, import_font};

pub const MAGIC: [u8; 4] = *b"SIGT";
pub const SCHEMA_VERSION: u16 = 2;
const LEGACY_SCHEMA_VERSION: u16 = 1;
const HEADER_LEN: usize = 4 + 2 + 4 + 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LegacyGlyph {
    name: String,
    unicodes: Vec<u32>,
    advance: i16,
    lsb: i16,
    contours: Vec<sigma_geom::Contour>,
    components: Vec<Component>,
    anchors: Vec<Anchor>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LegacyFont {
    meta: Meta,
    metrics: Metrics,
    glyphs: Vec<LegacyGlyph>,
    cmap: BTreeMap<u32, GlyphId>,
    kerning: Kerning,
    features: Vec<Feature>,
    tags: Vec<String>,
    outline_kind: OutlineKind,
}

impl From<LegacyFont> for Font {
    fn from(legacy: LegacyFont) -> Self {
        Self {
            meta: legacy.meta,
            metrics: legacy.metrics,
            glyphs: legacy
                .glyphs
                .into_iter()
                .map(|glyph| Glyph {
                    name: glyph.name,
                    unicodes: glyph.unicodes,
                    advance: glyph.advance,
                    lsb: glyph.lsb,
                    contours: glyph.contours,
                    components: glyph.components,
                    anchors: glyph.anchors,
                    delta_stacks: Vec::new(),
                    delta_history: Vec::new(),
                })
                .collect(),
            cmap: legacy.cmap,
            kerning: legacy.kerning,
            features: legacy.features,
            tags: legacy.tags,
            outline_kind: legacy.outline_kind,
            masters: vec![Master {
                id: MasterId(0),
                name: "Regular".to_string(),
            }],
            active_master: MasterId(0),
            next_delta_layer_id: 1,
            next_delta_history_sequence: 1,
        }
    }
}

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
    encode_envelope_with_schema(payload, SCHEMA_VERSION)
}

fn encode_envelope_with_schema(payload: &[u8], schema: u16) -> Vec<u8> {
    let payload_len = u32::try_from(payload.len()).expect("payload exceeds u32");
    let mut output = Vec::with_capacity(HEADER_LEN + payload.len());
    output.extend_from_slice(&MAGIC);
    output.extend_from_slice(&schema.to_le_bytes());
    output.extend_from_slice(&payload_len.to_le_bytes());
    output.extend_from_slice(&crc32(payload).to_le_bytes());
    output.extend_from_slice(payload);
    output
}

pub fn decode_envelope(bytes: &[u8]) -> Result<&[u8], CodecError> {
    decode_envelope_with_schema(bytes).map(|(_, payload)| payload)
}

fn decode_envelope_with_schema(bytes: &[u8]) -> Result<(u16, &[u8]), CodecError> {
    if bytes.len() < HEADER_LEN {
        return Err(CodecError::TooShort);
    }
    if bytes.get(0..4) != Some(&MAGIC[..]) {
        return Err(CodecError::BadMagic);
    }
    let schema = u16::from_le_bytes(bytes[4..6].try_into().expect("schema bytes"));
    if schema != SCHEMA_VERSION && schema != LEGACY_SCHEMA_VERSION {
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
    Ok((schema, payload))
}

pub fn encode_font(font: &Font) -> Result<Vec<u8>, CodecError> {
    font.validate_delta_state()
        .map_err(CodecError::Serialization)?;
    let payload = postcard::to_allocvec(font)
        .map_err(|error| CodecError::Serialization(error.to_string()))?;
    Ok(encode_envelope(&payload))
}

pub fn decode_font(bytes: &[u8]) -> Result<Font, CodecError> {
    let (schema, payload) = decode_envelope_with_schema(bytes)?;
    let font = match schema {
        LEGACY_SCHEMA_VERSION => {
            let legacy: LegacyFont = postcard::from_bytes(payload)
                .map_err(|error| CodecError::Deserialization(error.to_string()))?;
            Font::from(legacy)
        }
        SCHEMA_VERSION => postcard::from_bytes(payload)
            .map_err(|error| CodecError::Deserialization(error.to_string()))?,
        other => return Err(CodecError::UnsupportedSchema(other)),
    };
    font.validate_delta_state()
        .map_err(CodecError::Deserialization)?;
    Ok(font)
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

    #[test]
    fn delta_state_round_trips_in_schema_two() {
        let mut font = Font::new("Sigma Scholar");
        let bold = font.add_master("Bold").expect("add master");
        let mut layer = sigma_model::DeltaLayer::new(0, sigma_model::DeltaKind::OpticalOblique);
        layer.degrees = 12.0;
        layer.horizontal_correction = 0.7;
        font.add_delta_layer(GlyphId(0), bold, layer)
            .expect("add delta layer");
        let encoded = encode_font(&font).expect("encode font");
        assert_eq!(
            u16::from_le_bytes(
                encoded
                    .get(4..6)
                    .expect("schema bytes")
                    .try_into()
                    .expect("schema bytes")
            ),
            2
        );
        assert_eq!(decode_font(&encoded).expect("decode font"), font);
    }

    #[test]
    fn schema_one_project_migrates_to_regular_master() {
        let legacy = LegacyFont {
            meta: Meta {
                family_name: "Legacy".to_string(),
                style_name: "Regular".to_string(),
                designer: String::new(),
                license: String::new(),
                version: "1.000".to_string(),
            },
            metrics: Metrics::default(),
            glyphs: vec![LegacyGlyph {
                name: ".notdef".to_string(),
                unicodes: Vec::new(),
                advance: 500,
                lsb: 0,
                contours: Vec::new(),
                components: Vec::new(),
                anchors: Vec::new(),
            }],
            cmap: BTreeMap::new(),
            kerning: Kerning::default(),
            features: Vec::new(),
            tags: Vec::new(),
            outline_kind: OutlineKind::Cubic,
        };
        let payload = postcard::to_allocvec(&legacy).expect("encode legacy");
        let encoded = encode_envelope_with_schema(&payload, LEGACY_SCHEMA_VERSION);
        let decoded = decode_font(&encoded).expect("decode legacy");
        assert_eq!(decoded.meta.family_name, "Legacy");
        assert_eq!(decoded.masters.len(), 1);
        assert_eq!(decoded.masters.first().expect("master").name, "Regular");
        assert_eq!(decoded.active_master, MasterId(0));
        let glyph = decoded.glyphs.first().expect("glyph");
        assert!(glyph.delta_stacks.is_empty());
        assert!(glyph.delta_history.is_empty());
        decoded.validate_delta_state().expect("migrated state");
    }
}
