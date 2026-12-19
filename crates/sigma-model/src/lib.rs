//! SigmaType sigma-model: Font, glyph, contour, anchor, kerning, tags, commands, and undo.

use serde::{Deserialize, Serialize};
use sigma_geom::Contour;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GlyphId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutlineKind {
    Quadratic,
    #[default]
    Cubic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub family_name: String,
    pub style_name: String,
    pub designer: String,
    pub license: String,
    pub version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metrics {
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            units_per_em: 1000,
            ascender: 800,
            descender: -200,
            line_gap: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub name: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub glyph: GlyphId,
    pub dx: f64,
    pub dy: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph {
    pub name: String,
    pub unicodes: Vec<u32>,
    pub advance: i16,
    pub lsb: i16,
    pub contours: Vec<Contour>,
    pub components: Vec<Component>,
    pub anchors: Vec<Anchor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernPair {
    pub left: GlyphId,
    pub right: GlyphId,
    pub value: i16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kerning {
    pub pairs: Vec<KernPair>,
}

impl Kerning {
    pub fn set(&mut self, left: GlyphId, right: GlyphId, value: i16) {
        if let Some(pair) = self
            .pairs
            .iter_mut()
            .find(|pair| pair.left == left && pair.right == right)
        {
            pair.value = value;
        } else {
            self.pairs.push(KernPair { left, right, value });
        }
    }

    pub fn get(&self, left: GlyphId, right: GlyphId) -> i16 {
        self.pairs
            .iter()
            .find(|pair| pair.left == left && pair.right == right)
            .map_or(0, |pair| pair.value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feature {
    pub tag: String,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub meta: Meta,
    pub metrics: Metrics,
    pub glyphs: Vec<Glyph>,
    pub cmap: BTreeMap<u32, GlyphId>,
    pub kerning: Kerning,
    pub features: Vec<Feature>,
    pub tags: Vec<String>,
    pub outline_kind: OutlineKind,
}

impl Font {
    pub fn new(family_name: impl Into<String>) -> Self {
        Self {
            meta: Meta {
                family_name: family_name.into(),
                style_name: "Regular".to_string(),
                designer: String::new(),
                license: String::new(),
                version: "1.000".to_string(),
            },
            metrics: Metrics::default(),
            glyphs: vec![Glyph {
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
        }
    }

    pub fn add_glyph(
        &mut self,
        name: impl Into<String>,
        unicodes: Vec<u32>,
        advance: i16,
    ) -> GlyphId {
        let id = GlyphId(u32::try_from(self.glyphs.len()).expect("glyph count exceeds u32"));
        for codepoint in &unicodes {
            self.cmap.insert(*codepoint, id);
        }
        self.glyphs.push(Glyph {
            name: name.into(),
            unicodes,
            advance,
            lsb: 0,
            contours: Vec::new(),
            components: Vec::new(),
            anchors: Vec::new(),
        });
        id
    }

    pub fn glyph_for_codepoint(&self, codepoint: u32) -> Option<&Glyph> {
        let id = self.cmap.get(&codepoint)?;
        self.glyphs.get(id.0 as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_font_has_notdef_and_maps_sigma() {
        let mut font = Font::new("Sigma Scholar");
        assert_eq!(font.glyphs[0].name, ".notdef");
        let sigma = font.add_glyph("Sigma", vec![0x03A3], 700);
        assert_eq!(sigma, GlyphId(1));
        assert_eq!(font.glyph_for_codepoint(0x03A3).unwrap().name, "Sigma");
        assert!(font.glyph_for_codepoint(0x03C3).is_none());
    }
}
