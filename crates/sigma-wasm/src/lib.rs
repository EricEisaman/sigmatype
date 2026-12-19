//! SigmaType sigma-wasm: JavaScript API and WASM memory handoff.

use sigma_export::ExportFormat;
use sigma_model::Font;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn project_schema_version() -> u16 {
    sigma_codec::SCHEMA_VERSION
}

#[wasm_bindgen]
pub fn normalize_tag(tag: &str) -> String {
    sigma_search::normalize_tag(tag)
}

#[wasm_bindgen]
pub fn export_extension(format_name: &str) -> Option<String> {
    match format_name.to_ascii_lowercase().as_str() {
        "ttf" => Some(ExportFormat::Ttf.extension().to_string()),
        "otf" => Some(ExportFormat::Otf.extension().to_string()),
        "woff2" => Some(ExportFormat::Woff2.extension().to_string()),
        _ => None,
    }
}

pub fn default_font() -> Font {
    let mut font = Font::new("Sigma Scholar");
    font.add_glyph("Sigma", Vec::from([0x03A3]), 700);
    font.tags.push("greek".to_string());
    font
}

#[wasm_bindgen]
pub fn default_font_family() -> String {
    default_font().meta.family_name
}

#[wasm_bindgen]
pub fn default_font_style() -> String {
    default_font().meta.style_name
}

#[wasm_bindgen]
pub fn default_units_per_em() -> u16 {
    default_font().metrics.units_per_em
}

#[wasm_bindgen]
pub fn default_glyph_count() -> u32 {
    u32::try_from(default_font().glyphs.len()).expect("glyph count exceeds u32")
}

#[wasm_bindgen]
pub fn validation_issue_count() -> u32 {
    let count = sigma_export::validate_font(&default_font()).len();
    u32::try_from(count).expect("issue count exceeds u32")
}

#[wasm_bindgen]
pub fn encode_default_font() -> Vec<u8> {
    sigma_codec::encode_font(&default_font()).expect("encode default font")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_surface_reports_real_values() {
        assert_eq!(version(), "0.1.0");
        assert_eq!(project_schema_version(), 1);
        assert_eq!(normalize_tag("#Greek"), "greek");
        assert_eq!(export_extension("WOFF2"), Some("woff2".to_string()));
        assert_eq!(default_font().glyphs[0].name, ".notdef");
        assert_eq!(default_font().glyphs[1].name, "Sigma");
        assert_eq!(default_glyph_count(), 2);
        assert_eq!(validation_issue_count(), 0);
        assert!(encode_default_font().starts_with(b"SIGT"));
    }
}
