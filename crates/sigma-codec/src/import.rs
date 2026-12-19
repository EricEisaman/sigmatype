//! Import standard existing fonts into the editable SigmaType model.

use sigma_geom::{Contour, Point, PointKind};
use sigma_model::{Font, Glyph, GlyphId, Master, MasterId, Meta, Metrics, OutlineKind};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct ImportReport {
    pub font: Font,
    pub source_format: String,
    pub face_index: u32,
    pub face_count: u32,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    TooShort,
    UnsupportedFormat(String),
    FaceIndexOutOfRange { index: u32, count: u32 },
    Parse(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(formatter, "font file is too short"),
            Self::UnsupportedFormat(message) => write!(formatter, "{message}"),
            Self::FaceIndexOutOfRange { index, count } => {
                write!(
                    formatter,
                    "font face {index} is out of range for {count} faces"
                )
            }
            Self::Parse(message) => write!(formatter, "could not parse font: {message}"),
        }
    }
}

impl std::error::Error for ImportError {}

#[derive(Default)]
struct OutlineCollector {
    contours: Vec<Contour>,
    current: Vec<Point>,
}

impl OutlineCollector {
    fn finish_current(&mut self) {
        if !self.current.is_empty() {
            let points = std::mem::take(&mut self.current);
            self.contours.push(Contour::new(points, true));
        }
    }
}

impl ttf_parser::OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish_current();
        self.current
            .push(Point::new(f64::from(x), f64::from(y), PointKind::Corner));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.current
            .push(Point::new(f64::from(x), f64::from(y), PointKind::Corner));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.current.push(Point::new(
            f64::from(x1),
            f64::from(y1),
            PointKind::OffCurve,
        ));
        self.current
            .push(Point::new(f64::from(x), f64::from(y), PointKind::Corner));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.current.push(Point::new(
            f64::from(x1),
            f64::from(y1),
            PointKind::OffCurve,
        ));
        self.current.push(Point::new(
            f64::from(x2),
            f64::from(y2),
            PointKind::OffCurve,
        ));
        self.current
            .push(Point::new(f64::from(x), f64::from(y), PointKind::Corner));
    }

    fn close(&mut self) {
        self.finish_current();
    }
}

fn name_value(face: &ttf_parser::Face<'_>, ids: &[u16]) -> Option<String> {
    for id in ids {
        for name in face.names() {
            if name.name_id == *id
                && let Some(value) = name.to_string()
            {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn source_format(bytes: &[u8]) -> Result<&'static str, ImportError> {
    if bytes.len() < 4 {
        return Err(ImportError::TooShort);
    }
    let magic = &bytes[0..4];
    if magic == [0, 1, 0, 0] || magic == b"true" || magic == b"typ1" {
        Ok("TrueType")
    } else if magic == b"OTTO" {
        Ok("OpenType CFF")
    } else if magic == b"ttcf" {
        Ok("TrueType Collection")
    } else if magic == b"wOFF" || magic == b"wOF2" {
        Err(ImportError::UnsupportedFormat(
            "WOFF and WOFF2 import is not supported yet. Open the TTF or OTF source font for now."
                .to_string(),
        ))
    } else {
        Err(ImportError::UnsupportedFormat(
            "unsupported font file. Open a .ttf, .otf, or .ttc font.".to_string(),
        ))
    }
}

pub fn import_font(bytes: &[u8], face_index: u32) -> Result<ImportReport, ImportError> {
    let format = source_format(bytes)?;
    let face_count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    if face_index >= face_count {
        return Err(ImportError::FaceIndexOutOfRange {
            index: face_index,
            count: face_count,
        });
    }
    let face = ttf_parser::Face::parse(bytes, face_index)
        .map_err(|error| ImportError::Parse(format!("{error:?}")))?;

    let family = name_value(
        &face,
        &[
            ttf_parser::name_id::TYPOGRAPHIC_FAMILY,
            ttf_parser::name_id::FAMILY,
            ttf_parser::name_id::FULL_NAME,
        ],
    )
    .unwrap_or_else(|| "Imported Font".to_string());
    let style = name_value(
        &face,
        &[
            ttf_parser::name_id::TYPOGRAPHIC_SUBFAMILY,
            ttf_parser::name_id::SUBFAMILY,
        ],
    )
    .unwrap_or_else(|| match face.style() {
        ttf_parser::Style::Normal => "Regular".to_string(),
        ttf_parser::Style::Italic => "Italic".to_string(),
        ttf_parser::Style::Oblique => "Oblique".to_string(),
    });
    let version = name_value(&face, &[ttf_parser::name_id::VERSION])
        .map(|value| {
            value
                .strip_prefix("Version ")
                .unwrap_or(&value)
                .trim()
                .to_string()
        })
        .unwrap_or_else(|| "1.000".to_string());

    let mut cmap: BTreeMap<u32, GlyphId> = BTreeMap::new();
    if let Some(cmap_table) = face.tables().cmap {
        for subtable in cmap_table.subtables {
            if !subtable.is_unicode() {
                continue;
            }
            subtable.codepoints(|codepoint| {
                if let Some(glyph_id) = subtable.glyph_index(codepoint)
                    && glyph_id.0 != 0
                {
                    cmap.entry(codepoint)
                        .or_insert(GlyphId(u32::from(glyph_id.0)));
                }
            });
        }
    }

    let mut glyphs = Vec::with_capacity(usize::from(face.number_of_glyphs()));
    for index in 0..face.number_of_glyphs() {
        let glyph_id = ttf_parser::GlyphId(index);
        let mut collector = OutlineCollector::default();
        let _ = face.outline_glyph(glyph_id, &mut collector);
        collector.finish_current();
        let advance = face
            .glyph_hor_advance(glyph_id)
            .map(|value| i16::try_from(value).unwrap_or(i16::MAX))
            .unwrap_or_else(|| i16::try_from(face.units_per_em() / 2).unwrap_or(500));
        let name = face
            .glyph_name(glyph_id)
            .map(|value| value.to_string())
            .unwrap_or_else(|| {
                if index == 0 {
                    ".notdef".to_string()
                } else {
                    format!("glyph{index}")
                }
            });
        glyphs.push(Glyph {
            name,
            unicodes: Vec::new(),
            advance,
            lsb: face.glyph_hor_side_bearing(glyph_id).unwrap_or(0),
            contours: collector.contours,
            components: Vec::new(),
            anchors: Vec::new(),
            delta_stacks: Vec::new(),
            delta_history: Vec::new(),
        });
    }

    for (codepoint, glyph_id) in &cmap {
        if let Some(glyph) = glyphs.get_mut(glyph_id.0 as usize) {
            glyph.unicodes.push(*codepoint);
        }
    }
    for glyph in &mut glyphs {
        if glyph.name.starts_with("glyph")
            && let Some(codepoint) = glyph.unicodes.first()
        {
            glyph.name = format!("uni{codepoint:04X}");
        }
    }

    let tables = face.tables();
    let mut warnings = Vec::new();
    if face_count > 1 {
        warnings.push(format!(
            "Imported face {} of {} from the collection.",
            face_index + 1,
            face_count
        ));
    }
    if face.is_variable() {
        warnings.push(
            "Variable font axes are not preserved yet. The default instance was imported."
                .to_string(),
        );
    }
    if tables.gsub.is_some() || tables.gpos.is_some() || tables.kern.is_some() {
        warnings.push(
            "OpenType layout and kerning tables are not preserved in this slice.".to_string(),
        );
    }
    if tables.colr.is_some()
        || tables.cbdt.is_some()
        || tables.sbix.is_some()
        || tables.svg.is_some()
    {
        warnings.push("Color glyph tables are not preserved in this slice.".to_string());
    }
    if tables.glyf.is_some() {
        warnings
            .push("Composite glyphs are flattened to editable contours in this slice.".to_string());
    }
    if tables.cff2.is_some() {
        warnings.push("CFF2 outlines were imported as editable contours.".to_string());
    }

    let outline_kind = if tables.cff.is_some() || tables.cff2.is_some() {
        OutlineKind::Cubic
    } else {
        OutlineKind::Quadratic
    };

    let master_name = style.clone();
    let font = Font {
        meta: Meta {
            family_name: family,
            style_name: style,
            designer: name_value(&face, &[ttf_parser::name_id::DESIGNER]).unwrap_or_default(),
            license: name_value(
                &face,
                &[
                    ttf_parser::name_id::LICENSE,
                    ttf_parser::name_id::LICENSE_URL,
                ],
            )
            .unwrap_or_default(),
            version,
        },
        metrics: Metrics {
            units_per_em: face.units_per_em(),
            ascender: face.ascender(),
            descender: face.descender(),
            line_gap: face.line_gap(),
        },
        glyphs,
        cmap,
        kerning: Default::default(),
        features: Vec::new(),
        tags: vec!["imported".to_string(), format.to_ascii_lowercase()],
        outline_kind,
        masters: vec![Master {
            id: MasterId(0),
            name: master_name,
        }],
        active_master: MasterId(0),
        next_delta_layer_id: 1,
        next_delta_history_sequence: 1,
    };

    Ok(ImportReport {
        font,
        source_format: format.to_string(),
        face_index,
        face_count,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_cff_opentype_fixture() {
        let bytes = include_bytes!("../tests/fixtures/cff-test.otf");
        let report = import_font(bytes, 0).expect("import CFF fixture");
        assert_eq!(report.source_format, "OpenType CFF");
        assert_eq!(report.font.meta.family_name, "Sigma CFF Test");
        assert_eq!(report.font.outline_kind, OutlineKind::Cubic);
        assert_eq!(report.font.glyphs.len(), 3);
        let sigma_id = report.font.cmap[&0x03A3];
        let sigma = &report.font.glyphs[sigma_id.0 as usize];
        assert_eq!(sigma.name, "Sigma");
        assert_eq!(sigma.advance, 600);
        assert!(!sigma.contours.is_empty());
        assert!(sigma.contours[0].points.len() >= 10);
    }

    #[test]
    fn import_rejects_invalid_and_woff2() {
        assert!(matches!(
            import_font(b"nope", 0),
            Err(ImportError::UnsupportedFormat(_))
        ));
        assert!(matches!(
            import_font(b"wOF2rest", 0),
            Err(ImportError::UnsupportedFormat(_))
        ));
    }
}
