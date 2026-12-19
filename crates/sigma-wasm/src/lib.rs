//! SigmaType sigma-wasm: JavaScript API and WASM memory handoff.

use serde::Serialize;
use sigma_export::ExportFormat;
use sigma_geom::vector::{
    AlignMode, BooleanOp, PointRef, add_extrema, add_inflections, align_points, apply_tension,
    boolean, diagnostics, distribute_points, flip_points, reverse_contour, rotate_start,
    selection_bounds, set_point_kind, transform_points,
};
use sigma_geom::{Contour, Point, PointKind};
use sigma_model::{
    DeltaHistoryEntry, DeltaKind, DeltaLayer, DeltaStack, Font, Glyph, GlyphId, MasterId,
    StemMeasurements,
};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static CURRENT_FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
    static CURRENT_SOURCE: RefCell<String> = const { RefCell::new(String::new()) };
    static CURRENT_WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, Serialize)]
struct Bounds {
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
}

#[derive(Serialize)]
struct MasterSummary {
    id: u32,
    name: String,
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
    active_master: u32,
    masters: Vec<MasterSummary>,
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
    source_contours: Vec<Contour>,
    transformed_contours: Vec<Contour>,
    own_contour_count: usize,
    component_count: usize,
    active_master: u32,
    delta_stack: DeltaStack,
    delta_history: Vec<DeltaHistoryEntry>,
    stem_before: StemMeasurements,
    stem_after: StemMeasurements,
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
        active_master: font.active_master.0,
        masters: font
            .masters
            .iter()
            .map(|master| MasterSummary {
                id: master.id.0,
                name: master.name.clone(),
            })
            .collect(),
    }
}

fn glyph_bounds(contours: &[Contour]) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for contour in contours {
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

fn union_bounds(left: Option<Bounds>, right: Option<Bounds>) -> Option<Bounds> {
    match (left, right) {
        (Some(a), Some(b)) => Some(Bounds {
            x_min: a.x_min.min(b.x_min),
            y_min: a.y_min.min(b.y_min),
            x_max: a.x_max.max(b.x_max),
            y_max: a.y_max.max(b.y_max),
        }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn glyph_summary(font: &Font, id: u32, glyph: &Glyph) -> GlyphSummary {
    let contours = font
        .transformed_contours(GlyphId(id), font.active_master)
        .unwrap_or_else(|_| glyph.contours.clone());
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
        contour_count: contours.len(),
        point_count: contours.iter().map(|contour| contour.points.len()).sum(),
        bounds: glyph_bounds(&contours),
    }
}

fn glyph_detail_value(font: &Font, id: u32) -> Result<GlyphDetail, String> {
    let glyph = font
        .glyphs
        .get(id as usize)
        .ok_or_else(|| format!("glyph {id} does not exist"))?;
    let source_contours = font.source_contours(GlyphId(id))?;
    let transformed_contours = font.transformed_contours(GlyphId(id), font.active_master)?;
    let delta_stack = font
        .delta_stack(GlyphId(id), font.active_master)
        .cloned()
        .unwrap_or(DeltaStack {
            master: font.active_master,
            layers: Vec::new(),
            preview_enabled: true,
        });
    let contours = if delta_stack.preview_enabled {
        transformed_contours.clone()
    } else {
        source_contours.clone()
    };
    let (stem_before, stem_after) =
        font.delta_stem_measurements(GlyphId(id), font.active_master)?;
    let mut summary = glyph_summary(font, id, glyph);
    summary.bounds = union_bounds(
        glyph_bounds(&source_contours),
        glyph_bounds(&transformed_contours),
    );
    Ok(GlyphDetail {
        summary,
        contours,
        source_contours,
        transformed_contours,
        own_contour_count: glyph.contours.len(),
        component_count: glyph.components.len(),
        active_master: font.active_master.0,
        delta_stack,
        delta_history: glyph
            .delta_history
            .iter()
            .filter(|entry| entry.master == font.active_master)
            .cloned()
            .collect(),
        stem_before,
        stem_after,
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
                    font,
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
        assert_eq!(project_schema_version(), 2);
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

    #[test]
    fn glyph_detail_exposes_delta_stack_and_transformed_contours() {
        let mut font = default_font();
        let before = glyph_detail_value(&font, 1).expect("detail before delta");
        let mut layer = DeltaLayer::new(0, DeltaKind::Condense);
        layer.scale_x = 0.5;
        layer.stem_compensation = 0.0;
        font.add_delta_layer(GlyphId(1), font.active_master, layer)
            .expect("add delta layer");
        let after = glyph_detail_value(&font, 1).expect("detail after delta");
        assert_eq!(after.source_contours, before.source_contours);
        assert_eq!(after.contours, after.transformed_contours);
        assert_ne!(after.transformed_contours, before.transformed_contours);
        font.set_delta_preview(GlyphId(1), font.active_master, false)
            .expect("disable delta preview");
        let preview_off = glyph_detail_value(&font, 1).expect("detail preview off");
        assert_eq!(preview_off.contours, preview_off.source_contours);
        assert_ne!(
            preview_off.transformed_contours,
            preview_off.source_contours
        );
        font.set_delta_preview(GlyphId(1), font.active_master, true)
            .expect("enable delta preview");
        assert_eq!(after.delta_stack.layers.len(), 1);
        assert!(after.delta_stack.preview_enabled);
        assert_eq!(after.delta_history.len(), 1);
        let summary = font_summary(&font, "test".to_string(), Vec::new());
        assert_eq!(summary.active_master, 0);
        assert_eq!(summary.masters.len(), 1);
        assert_eq!(summary.masters[0].name, "Regular");
        let params: serde_json::Value = serde_json::from_str(
            r#"{"kind":"optical_oblique","degrees":12,"horizontal_correction":0.9,"stem_compensation":0.8}"#,
        )
        .expect("delta params");
        let parsed = delta_layer_from_params(&params).expect("parse delta layer");
        assert_eq!(parsed.kind, DeltaKind::OpticalOblique);
        assert_eq!(parsed.degrees, 12.0);
        assert_eq!(parsed.horizontal_correction, 0.9);
        assert_eq!(parsed.stem_compensation, 0.8);
    }
}

#[wasm_bindgen]
pub fn glyph_diagnostics(id: u32) -> Result<String, JsValue> {
    let font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    let preview_enabled = font
        .delta_stack(GlyphId(id), font.active_master)
        .map(|stack| stack.preview_enabled)
        .unwrap_or(true);
    let contours = if preview_enabled {
        font.transformed_contours(GlyphId(id), font.active_master)
    } else {
        font.source_contours(GlyphId(id))
    }
    .map_err(|error| JsValue::from_str(&error))?;
    Ok(to_json(&diagnostics(&contours)))
}

fn parse_refs(params: &serde_json::Value, glyph: &Glyph) -> Vec<PointRef> {
    let mut refs = Vec::new();
    if let Some(items) = params.get("points").and_then(|v| v.as_array()) {
        for item in items {
            if let Some(pair) = item.as_array() {
                let c = pair.first().and_then(|v| v.as_u64());
                let p = pair.get(1).and_then(|v| v.as_u64());
                if let (Some(c), Some(p)) = (c, p) {
                    refs.push((c as usize, p as usize));
                }
            }
        }
    }
    if refs.is_empty() {
        for (c, contour) in glyph.contours.iter().enumerate() {
            for p in 0..contour.points.len() {
                refs.push((c, p));
            }
        }
    }
    refs
}

fn param_f64(params: &serde_json::Value, key: &str, fallback: f64) -> f64 {
    params
        .get(key)
        .and_then(|value| value.as_f64())
        .unwrap_or(fallback)
}

fn param_usize(params: &serde_json::Value, key: &str, fallback: usize) -> usize {
    params
        .get(key)
        .and_then(|value| value.as_u64())
        .map(|value| value as usize)
        .unwrap_or(fallback)
}

fn param_str(params: &serde_json::Value, key: &str) -> String {
    params
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
}

#[wasm_bindgen]
pub fn vector_op(id: u32, op: &str, params_json: &str) -> Result<String, JsValue> {
    let params: serde_json::Value =
        serde_json::from_str(params_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    let glyph = font
        .glyphs
        .get_mut(id as usize)
        .ok_or_else(|| JsValue::from_str("glyph id out of range"))?;
    let refs = parse_refs(&params, glyph);
    if refs
        .iter()
        .any(|(contour_index, _)| *contour_index >= glyph.contours.len())
    {
        return Err(JsValue::from_str(
            "component contours are read-only in Vector; edit the component glyph",
        ));
    }
    let contour_index = param_usize(&params, "contour", 0);
    if matches!(op, "reverse" | "set_start" | "set_kind")
        && contour_index >= glyph.contours.len()
        && !glyph.components.is_empty()
    {
        return Err(JsValue::from_str(
            "component contours are read-only in Vector; edit the component glyph",
        ));
    }
    match op {
        "reverse" => {
            let contour = glyph
                .contours
                .get_mut(contour_index)
                .ok_or_else(|| JsValue::from_str("contour out of range"))?;
            reverse_contour(contour);
        }
        "set_start" => {
            let point_index = param_usize(&params, "point", 0);
            let contour = glyph
                .contours
                .get_mut(contour_index)
                .ok_or_else(|| JsValue::from_str("contour out of range"))?;
            if !rotate_start(contour, point_index) {
                return Err(JsValue::from_str("start point must be on-curve"));
            }
        }
        "add_extrema" => {
            for contour in glyph.contours.iter_mut() {
                add_extrema(contour);
            }
        }
        "add_inflections" => {
            for contour in glyph.contours.iter_mut() {
                add_inflections(contour);
            }
        }
        "flip_horizontal" => flip_points(&mut glyph.contours, &refs, true),
        "flip_vertical" => flip_points(&mut glyph.contours, &refs, false),
        "align" => {
            let mode = match param_str(&params, "mode").as_str() {
                "left" => AlignMode::Left,
                "center_x" => AlignMode::CenterX,
                "right" => AlignMode::Right,
                "bottom" => AlignMode::Bottom,
                "center_y" => AlignMode::CenterY,
                "top" => AlignMode::Top,
                _ => return Err(JsValue::from_str("unknown align mode")),
            };
            align_points(&mut glyph.contours, &refs, mode);
        }
        "distribute" => {
            let horizontal = param_str(&params, "axis") != "vertical";
            distribute_points(&mut glyph.contours, &refs, horizontal);
        }
        "move" => {
            let dx = param_f64(&params, "dx", 0.0);
            let dy = param_f64(&params, "dy", 0.0);
            transform_points(&mut glyph.contours, &refs, [1.0, 0.0, 0.0, 1.0, dx, dy]);
        }
        "scale" => {
            let sx = param_f64(&params, "sx", 1.0);
            let sy = param_f64(&params, "sy", 1.0);
            let bounds = selection_bounds(&glyph.contours, &refs)
                .ok_or_else(|| JsValue::from_str("empty selection"))?;
            let cx = param_f64(&params, "cx", (bounds.0 + bounds.2) / 2.0);
            let cy = param_f64(&params, "cy", (bounds.1 + bounds.3) / 2.0);
            transform_points(
                &mut glyph.contours,
                &refs,
                [sx, 0.0, 0.0, sy, cx * (1.0 - sx), cy * (1.0 - sy)],
            );
        }
        "rotate" => {
            let degrees = param_f64(&params, "degrees", 0.0);
            let radians = degrees.to_radians();
            let bounds = selection_bounds(&glyph.contours, &refs)
                .ok_or_else(|| JsValue::from_str("empty selection"))?;
            let cx = param_f64(&params, "cx", (bounds.0 + bounds.2) / 2.0);
            let cy = param_f64(&params, "cy", (bounds.1 + bounds.3) / 2.0);
            let cos = radians.cos();
            let sin = radians.sin();
            transform_points(
                &mut glyph.contours,
                &refs,
                [
                    cos,
                    sin,
                    -sin,
                    cos,
                    cx - cos * cx + sin * cy,
                    cy - sin * cx - cos * cy,
                ],
            );
        }
        "skew" => {
            let x_tan = param_f64(&params, "x_degrees", 0.0).to_radians().tan();
            let y_tan = param_f64(&params, "y_degrees", 0.0).to_radians().tan();
            let bounds = selection_bounds(&glyph.contours, &refs)
                .ok_or_else(|| JsValue::from_str("empty selection"))?;
            let cx = param_f64(&params, "cx", (bounds.0 + bounds.2) / 2.0);
            let cy = param_f64(&params, "cy", (bounds.1 + bounds.3) / 2.0);
            transform_points(
                &mut glyph.contours,
                &refs,
                [1.0, y_tan, x_tan, 1.0, -x_tan * cy, -y_tan * cx],
            );
        }
        "set_kind" => {
            let point_index = param_usize(&params, "point", 0);
            let kind = match param_str(&params, "kind").as_str() {
                "corner" => PointKind::Corner,
                "smooth" => PointKind::Smooth,
                "tangent" => PointKind::Tangent,
                _ => return Err(JsValue::from_str("unknown point kind")),
            };
            let contour = glyph
                .contours
                .get_mut(contour_index)
                .ok_or_else(|| JsValue::from_str("contour out of range"))?;
            if !set_point_kind(contour, point_index, kind) {
                return Err(JsValue::from_str("point must be on-curve"));
            }
        }
        "tension" => {
            let factor = param_f64(&params, "factor", 1.0);
            if factor <= 0.0 {
                return Err(JsValue::from_str("tension factor must be positive"));
            }
            apply_tension(&mut glyph.contours, factor);
        }
        "boolean" => {
            let a_index = param_usize(&params, "contour_a", 0);
            let b_index = param_usize(&params, "contour_b", 1);
            if a_index == b_index {
                return Err(JsValue::from_str("boolean needs two contours"));
            }
            let boolean_op = match param_str(&params, "boolean_op").as_str() {
                "union" => BooleanOp::Union,
                "subtract" => BooleanOp::Subtract,
                "intersect" => BooleanOp::Intersect,
                "divide" => BooleanOp::Divide,
                _ => return Err(JsValue::from_str("unknown boolean op")),
            };
            let subject_contour = glyph
                .contours
                .get(a_index)
                .ok_or_else(|| JsValue::from_str("contour_a out of range"))?
                .clone();
            let clip_contour = glyph
                .contours
                .get(b_index)
                .ok_or_else(|| JsValue::from_str("contour_b out of range"))?
                .clone();
            let subject = vec![subject_contour];
            let clip = vec![clip_contour];
            let result = boolean(&subject, &clip, boolean_op);
            if result.is_empty() {
                return Err(JsValue::from_str("boolean produced no contours"));
            }
            let insert_at = a_index.min(b_index);
            let remove_first = a_index.max(b_index);
            glyph.contours.remove(remove_first);
            glyph.contours.remove(insert_at);
            for (offset, contour) in result.into_iter().enumerate() {
                glyph.contours.insert(insert_at + offset, contour);
            }
        }
        _ => return Err(JsValue::from_str("unknown vector op")),
    }
    let detail = glyph_detail_value(&font, id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}

fn param_u64(params: &serde_json::Value, key: &str, fallback: u64) -> u64 {
    params
        .get(key)
        .and_then(|value| value.as_u64())
        .unwrap_or(fallback)
}

fn param_bool(params: &serde_json::Value, key: &str, fallback: bool) -> bool {
    params
        .get(key)
        .and_then(|value| value.as_bool())
        .unwrap_or(fallback)
}

fn delta_layer_from_params(params: &serde_json::Value) -> Result<DeltaLayer, String> {
    let kind_name = param_str(params, "kind");
    let kind = if kind_name.is_empty() {
        DeltaKind::Scale
    } else {
        DeltaKind::from_name(&kind_name)
            .ok_or_else(|| format!("unknown delta kind: {kind_name}"))?
    };
    let mut layer = DeltaLayer::new(param_u64(params, "id", 0), kind);
    layer.scale_x = param_f64(params, "scale_x", layer.scale_x);
    layer.scale_y = param_f64(params, "scale_y", layer.scale_y);
    layer.degrees = param_f64(params, "degrees", layer.degrees);
    layer.skew_x_degrees = param_f64(params, "skew_x_degrees", layer.skew_x_degrees);
    layer.skew_y_degrees = param_f64(params, "skew_y_degrees", layer.skew_y_degrees);
    layer.stem_compensation = param_f64(params, "stem_compensation", layer.stem_compensation);
    layer.horizontal_correction =
        param_f64(params, "horizontal_correction", layer.horizontal_correction);
    layer.enabled = param_bool(params, "enabled", layer.enabled);
    layer.validate()?;
    Ok(layer)
}

#[wasm_bindgen]
pub fn add_master(name: &str) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.add_master(name)
        .map_err(|error| JsValue::from_str(&error))?;
    let summary = to_json(&font_summary(&font, current_source(), current_warnings()));
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(summary)
}

#[wasm_bindgen]
pub fn set_active_master(master: u32) -> Result<String, JsValue> {
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    font.set_active_master(MasterId(master))
        .map_err(|error| JsValue::from_str(&error))?;
    let summary = to_json(&font_summary(&font, current_source(), current_warnings()));
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(summary)
}

#[wasm_bindgen]
pub fn delta_op(id: u32, op: &str, params_json: &str) -> Result<String, JsValue> {
    let params: serde_json::Value =
        serde_json::from_str(params_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let mut font = CURRENT_FONT
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(default_font);
    let master = MasterId(
        u32::try_from(param_usize(
            &params,
            "master",
            font.active_master.0 as usize,
        ))
        .map_err(|_| JsValue::from_str("master id exceeds u32"))?,
    );
    let mut return_id = id;
    match op {
        "add_layer" => {
            let layer =
                delta_layer_from_params(&params).map_err(|error| JsValue::from_str(&error))?;
            font.add_delta_layer(GlyphId(id), master, layer)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "update_layer" => {
            let layer =
                delta_layer_from_params(&params).map_err(|error| JsValue::from_str(&error))?;
            if layer.id == 0 {
                return Err(JsValue::from_str("delta layer id is required"));
            }
            font.update_delta_layer(GlyphId(id), master, layer)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "toggle_layer" => {
            font.set_delta_layer_enabled(
                GlyphId(id),
                master,
                param_u64(&params, "layer_id", 0),
                param_bool(&params, "enabled", true),
            )
            .map_err(|error| JsValue::from_str(&error))?;
        }
        "remove_layer" => {
            font.remove_delta_layer(GlyphId(id), master, param_u64(&params, "layer_id", 0))
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "set_preview" => {
            font.set_delta_preview(GlyphId(id), master, param_bool(&params, "enabled", true))
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "copy_to" => {
            let target = u32::try_from(param_usize(&params, "target", usize::MAX))
                .map_err(|_| JsValue::from_str("target glyph is required"))?;
            font.copy_delta_stack(GlyphId(id), GlyphId(target), master)
                .map_err(|error| JsValue::from_str(&error))?;
            return_id = target;
        }
        "copy_from" => {
            let source = u32::try_from(param_usize(&params, "source", usize::MAX))
                .map_err(|_| JsValue::from_str("source glyph is required"))?;
            font.copy_delta_stack(GlyphId(source), GlyphId(id), master)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "revert" => {
            font.revert_delta_stack(GlyphId(id), master)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        "apply" | "bake" => {
            font.bake_delta_stack(GlyphId(id), master)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        _ => return Err(JsValue::from_str("unknown delta op")),
    }
    if master != font.active_master {
        font.set_active_master(master)
            .map_err(|error| JsValue::from_str(&error))?;
    }
    let detail = glyph_detail_value(&font, return_id).map_err(|error| JsValue::from_str(&error))?;
    CURRENT_FONT.with(|cell| *cell.borrow_mut() = Some(font));
    Ok(to_json(&detail))
}
