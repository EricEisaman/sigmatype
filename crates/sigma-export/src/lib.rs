//! SigmaType sigma-export: TTF, OTF, and WOFF2 compilation and font import.

use sigma_geom::Winding;
use sigma_model::Font;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Ttf,
    Otf,
    Woff2,
}

impl ExportFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Ttf => "ttf",
            Self::Otf => "otf",
            Self::Woff2 => "woff2",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Ttf => "font/ttf",
            Self::Otf => "font/otf",
            Self::Woff2 => "font/woff2",
        }
    }
}

pub fn validate_font(font: &Font) -> Vec<String> {
    let mut issues = Vec::new();
    if font.glyphs.first().map(|glyph| glyph.name.as_str()) != Some(".notdef") {
        issues.push("first glyph must be .notdef".to_string());
    }
    let mut names = BTreeSet::new();
    for glyph in &font.glyphs {
        if !names.insert(glyph.name.as_str()) {
            issues.push(format!("duplicate glyph name: {}", glyph.name));
        }
        if glyph.advance < 0 {
            issues.push(format!("glyph {} has negative advance", glyph.name));
        }
        for codepoint in &glyph.unicodes {
            if *codepoint > 0x10FFFF || (0xD800..=0xDFFF).contains(codepoint) {
                issues.push(format!(
                    "glyph {} has invalid codepoint U+{:04X}",
                    glyph.name, codepoint
                ));
            }
        }
        for contour in &glyph.contours {
            if contour.closed
                && contour.points.len() >= 3
                && contour.control_polygon_winding() == Winding::Degenerate
            {
                issues.push(format!("glyph {} has a degenerate contour", glyph.name));
            }
        }
    }
    for (codepoint, id) in &font.cmap {
        if id.0 as usize >= font.glyphs.len() {
            issues.push(format!("cmap U+{codepoint:04X} points past glyph list"));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_font_is_valid_and_duplicate_names_are_flagged() {
        let mut font = Font::new("Sigma Scholar");
        assert!(validate_font(&font).is_empty());
        font.add_glyph(".notdef", Vec::new(), 500);
        let issues = validate_font(&font);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("duplicate glyph name"))
        );
    }
}
