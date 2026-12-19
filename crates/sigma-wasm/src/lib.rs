//! SigmaType sigma-wasm: JavaScript API and WASM memory handoff.

use serde::Serialize;
use sigma_export::ExportFormat;
use sigma_geom::{Contour, Point, PointKind};
use sigma_model::{Font, Glyph, GlyphId};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static CURRENT_FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
    static CURRENT_SOURCE: RefCell<String> = const { RefCell::new(String::new()) };
    static CURRENT_WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Serialize)]
struct Bounds {
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
}

#[derive(Serialize)]
struct FontSummary {
    family: String,
    style: String,
    designer: String,
    license: String,
    version: String,
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    glyph_count: usize,
    mapped_codepoints: usize,
    outline_kind: String,
    source_format: String,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct GlyphSummary {
    id: u32,
    name: String,
    unicodes: Vec<u32>,
    codepoint_label: String,
    advance: i16,
    lsb: i16,
    contour_count: usize,
    point_count: usize,
    bounds: Option<Bounds>,
}

#[derive(Serialize)]
struct GlyphDetail {
    #[serde(flatten)]
    summary: GlyphSummary,
    contours: Vec<Contour>,
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|error| format!("{{\"error\":\"serialization failed: {error}\"}}"))
}

fn with_font<R>(callback: impl FnOnce(&Font) -> R) -> R {
    CURRENT_FONT.with(|cell| {
        let borrowed = cell.borrow();
        if let Some(font) = borrowed.as_ref() {
            callback(font)
        } else {
            callback(&default_font())
        }
    })
}

fn current_source() -> String {
    CURRENT_SOURCE.with(|cell| {
        let source = cell.borrow();
        if source.is_empty() {
            "Built-in sample".to_string()
        } else {
            source.clone()
        }
    })
}

fn current_warnings() -> Vec<String> {
    CURRENT_WARNINGS.with(|cell| cell.borrow().clone())
}

fn font_summary(font: &Font, source_format: String, warnings: Vec<String>) -> FontSummary {
    FontSummary {
        family: font.meta.family_name.clone(),
        style: font.meta.style_name.clone(),
        designer: font.meta.designer.clone(),
        license: font.meta.license.clone(),
        version: font.meta.version.clone(),
        units_per_em: font.metrics.units_per_em,
        ascender: font.metrics.ascender,
        descender: font.metrics.descender,
        line_gap: font.metrics.line_gap,
        glyph_count: font.glyphs.len(),
        mapped_codepoints: font.cmap.len(),
        outline_kind: format!("{:?}", font.outline_kind),
        source_format,
        warnings,
    }
}

fn glyph_bounds(glyph: &Glyph) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for contour in &glyph.contours {
        for point in &contour.points {
            bounds = Some(match bounds {
                None => Bounds {
                    x_min: point.x,
                    y_min: point.y,
                    x_max: point.x,
                    y_max: point.y,
                },
                Some(current) => Bounds {
                    x_min: current.x_min.min(point.x),
                    y_min: current.y_min.min(point.y),
                    x_max: current.x_max.max(point.x),
                    y_max: current.y_max.max(point.y),
                },
            });
        }
    }
    bounds
}

fn glyph_summary(id: u32, glyph: &Glyph) -> GlyphSummary {
    GlyphSummary {
        id,
        name: glyph.name.clone(),
        unicodes: glyph.unicodes.clone(),
        codepoint_label: glyph
            .unicodes
            .first()
            .map(|codepoint| format!("U+{codepoint:04X}"))
            .unwrap_or_default(),
        advance: glyph.advance,
        lsb: glyph.lsb,
        contour_count: glyph.contours.len(),
        point_count: glyph
            .contours
            .iter()
            .map(|contour| contour.points.len())
            .sum(),
        bounds: glyph_bounds(glyph),
    }
}

fn glyph_detail_value(font: &Font, id: u32) -> Result<GlyphDetail, String> {
    let glyph = font
        .glyphs
        .get(id as usize)
        .ok_or_else(|| format!("glyph {id} does not exist"))?;
    Ok(GlyphDetail {
        summary: glyph_summary(id, glyph),
        contours: glyph.contours.clone(),
    })
}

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
    font.meta.designer = "SirFizX".to_string();
    font.meta.license = "MIT License. Copyright (c) 2026 SirFizX.".to_string();
    let sigma = font.add_glyph("Sigma", Vec::from([0x03A3]), 700);
    font.glyphs[sigma.0 as usize].contours.push(Contour::new(
        vec![
            Point::new(100.0, 0.0, PointKind::Corner),
            Point::new(560.0, 0.0, PointKind::Corner),
            Point::new(560.0, 140.0, PointKind::Corner),
            Point::new(300.0, 140.0, PointKind::Corner),
            Point::new(430.0, 350.0, PointKind::Corner),
            Point::new(300.0, 560.0, PointKind::Corner),
            Point::new(560.0, 560.0, PointKind::Corner),
            Point::new(560.0, 700.0, PointKind::Corner),
            Point::new(100.0, 700.0, PointKind::Corner),
            Point::new(100.0, 560.0, PointKind::Corner),
            Point::new(260.0, 350.0, PointKind::Corner),
            Point::new(100.0, 140.0, PointKind::Corner),
        ],
        true,
    ));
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
    let count = with_font(|font| sigma_export::validate_font(font).len());
    u32::try_from(count).expect("issue count exceeds u32")
}

#[wasm_bindgen]
pub fn validation_issues() -> String {
    with_font(|font| to_json(&sigma_export::validate_font(font)))
}

#[wasm_bindgen]
pub fn encode_default_font() -> Vec<u8> {
    sigma_codec::encode_font(&default_font()).expect("encode default font")
}

#[wasm_bindgen]
pub fn current_font_summary() -> String {
    with_font(|font| to_json(&font_summary(font, current_source(), current_warnings())))
}

#[wasm_bindgen]
pub fn search_glyphs(query: &str, limit: u32) -> String {
    let limit = limit.clamp(1, 1000) as usize;
    let trimmed = query.trim();
    let lowered = trimmed.to_ascii_lowercase();
    let codepoint_query = if let Some(hex) = lowered.strip_prefix("u+") {
        u32::from_str_radix(hex, 16).ok()
    } else if let Some(hex) = lowered.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        let mut chars = trimmed.chars();
        match (chars.next(), chars.next()) {
            (Some(character), None) => Some(character as u32),
            _ => None,
        }
    };
    let results = with_font(|font| {
        font.glyphs
            .iter()
            .enumerate()
            .filter(|(index, glyph)| {
                if trimmed.is_empty() {
                    return true;
                }
                if codepoint_query.is_some_and(|codepoint| glyph.unicodes.contains(&codepoint)) {
                    return true;
                }
                glyph.name.to_ascii_lowercase().contains(&lowered) || index.to_string() == trimmed
            })
            .take(limit)
            .map(|(index, glyph)| {
                glyph_summary(
                    u32::try_from(index).expect("glyph index exceeds u32"),
                    glyph,
                )
            })
            .collect::<Vec<_>>()
    });
    to_json(&results)
}

#[wasm_bindgen]
pub fn glyph_detail(id: u32) -> Result<String, JsValue> {
    with_font(|font| glyph_detail_value(font, id))
        .map(|detail| to_json(&detail))
        .map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn import_font(bytes: &[u8], face_index: u32) -> Result<String, JsValue> {
    let report = sigma_codec::import_font(bytes, face_index)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let summary = font_summary(
        &report.font,
        report.source_format.clone(),
        report.warnings.clone(),
    );
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(report.font));
    CURRENT_SOURCE.with(|cell| *cell.borrow_mut() = report.source_format);
    CURRENT_WARNINGS.with(|cell| *cell.borrow_mut() = report.warnings);
    Ok(to_json(&summary))
}

#[wasm_bindgen]
pub fn add_glyph(name: &str, codepoint: u32, clone_from: Option<u32>) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    let id = font
        .extend_glyph(name, codepoint, clone_from.map(GlyphId))
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id.0).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn move_point(
    id: u32,
    contour_index: u32,
    point_index: u32,
    x: f64,
    y: f64,
) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.move_point(
        GlyphId(id),
        contour_index as usize,
        point_index as usize,
        x,
        y,
    )
    .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn add_contour(id: u32, points_json: &str, closed: bool) -> Result<String, JsValue> {
    let points: Vec<Point> =
        serde_json::from_str(points_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.add_contour(GlyphId(id), Contour::new(points, closed))
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn add_ellipse(
    id: u32,
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.add_ellipse(GlyphId(id), x_min, y_min, x_max, y_max)
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn insert_point(
    id: u32,
    contour_index: u32,
    after_index: u32,
    x: f64,
    y: f64,
) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.insert_point(
        GlyphId(id),
        contour_index as usize,
        after_index as usize,
        x,
        y,
    )
    .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn delete_point(id: u32, contour_index: u32, point_index: u32) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.delete_point(GlyphId(id), contour_index as usize, point_index as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn cut_contour(id: u32, contour_index: u32, point_index: u32) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.cut_contour(GlyphId(id), contour_index as usize, point_index as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

#[wasm_bindgen]
pub fn slice_line(
    id: u32,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    let selected = font
        .slice_line(GlyphId(id), x1, y1, x2, y2, mode)
        .map_err(|error| JsValue::from_str(&error))?;
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(serde_json::json!({
        "detail": detail,
        "selected_contour": selected,
    })
    .to_string())
}

#[wasm_bindgen]
pub fn reset_font() -> String {
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = None);
    CURRENT_SOURCE.with(|cell| cell.borrow_mut().clear());
    CURRENT_WARNINGS.with(|cell| cell.borrow_mut().clear());
    current_font_summary()
}

#[wasm_bindgen]
pub fn encode_current_font() -> Vec<u8> {
    with_font(|font| sigma_codec::encode_font(font).expect("encode current font"))
}

fn export_current_font_bytes(format_name: &str) -> Result<Vec<u8>, String> {
    let format = match format_name.to_ascii_lowercase().as_str() {
        "ttf" => ExportFormat::Ttf,
        "otf" => ExportFormat::Otf,
        "woff2" => ExportFormat::Woff2,
        _ => return Err(format!("unsupported export format: {format_name}")),
    };
    with_font(|font| sigma_export::export_font(font, format))
}

#[wasm_bindgen]
pub fn export_current_font(format_name: &str) -> Result<Vec<u8>, JsValue> {
    export_current_font_bytes(format_name).map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn load_project(bytes: &[u8]) -> Result<String, JsValue> {
    let font =
        sigma_codec::decode_font(bytes).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let summary = to_json(&font_summary(
        &font,
        "IndexedDB project".to_string(),
        Vec::new(),
    ));
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    CURRENT_SOURCE.with(|cell| *cell.borrow_mut() = "IndexedDB project".to_string());
    CURRENT_WARNINGS.with(|cell| cell.borrow_mut().clear());
    Ok(summary)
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
        assert_eq!(default_font().glyphs[1].contours.len(), 1);
        assert_eq!(default_glyph_count(), 2);
        assert_eq!(validation_issue_count(), 0);
        assert!(encode_default_font().starts_with(b"SIGT"));
        let exported = export_current_font_bytes("ttf").expect("export current ttf");
        assert!(exported.starts_with(&[0, 1, 0, 0]));
        for tag in [
            "OS/2", "cmap", "glyf", "head", "hhea", "hmtx", "loca", "maxp", "name", "post",
        ] {
            assert!(
                exported.windows(4).any(|window| window == tag.as_bytes()),
                "missing exported table {tag}"
            );
        }
        assert_eq!(
            export_current_font_bytes("woff2").expect_err("woff2 unsupported"),
            "WOFF2 export is not implemented yet"
        );
        assert_eq!(
            export_current_font_bytes("svg").expect_err("svg unsupported"),
            "unsupported export format: svg"
        );
        let mut edited = default_font();
        edited
            .glyphs
            .get_mut(1)
            .expect("sigma glyph")
            .contours
            .first_mut()
            .expect("sigma contour")
            .closed = false;
        CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(edited));
        assert_eq!(validation_issue_count(), 1);
        assert!(validation_issues().contains("open contour"));
        CURRENT_FONT.with(|cell| *cell.borrow_mut() = None);
        assert_eq!(validation_issue_count(), 0);
    }
}
