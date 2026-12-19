//! SigmaType sigma-model: Font, glyph, contour, anchor, kerning, tags, commands, and undo.

use serde::{Deserialize, Serialize};
use sigma_geom::{Contour, Point, PointKind};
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
                contours: vec![Contour::new(
                    vec![
                        Point::new(50.0, 0.0, PointKind::Corner),
                        Point::new(450.0, 0.0, PointKind::Corner),
                        Point::new(450.0, 700.0, PointKind::Corner),
                        Point::new(50.0, 700.0, PointKind::Corner),
                    ],
                    true,
                )],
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

    pub fn extend_glyph(
        &mut self,
        name: impl Into<String>,
        codepoint: u32,
        clone_from: Option<GlyphId>,
    ) -> Result<GlyphId, String> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("glyph name is required".to_string());
        }
        if codepoint > 0x10FFFF || (0xD800..=0xDFFF).contains(&codepoint) {
            return Err(format!("invalid Unicode codepoint U+{codepoint:04X}"));
        }
        if self.cmap.contains_key(&codepoint) {
            return Err(format!("U+{codepoint:04X} is already mapped"));
        }
        let source = match clone_from {
            Some(id) => Some(
                self.glyphs
                    .get(id.0 as usize)
                    .ok_or_else(|| format!("clone source glyph {} does not exist", id.0))?
                    .clone(),
            ),
            None => None,
        };
        let id = GlyphId(u32::try_from(self.glyphs.len()).expect("glyph count exceeds u32"));
        let glyph = if let Some(source) = source {
            Glyph {
                name: trimmed.to_string(),
                unicodes: vec![codepoint],
                advance: source.advance,
                lsb: source.lsb,
                contours: source.contours,
                components: source.components,
                anchors: source.anchors,
            }
        } else {
            Glyph {
                name: trimmed.to_string(),
                unicodes: vec![codepoint],
                advance: i16::try_from(self.metrics.units_per_em / 2).unwrap_or(500),
                lsb: 0,
                contours: Vec::new(),
                components: Vec::new(),
                anchors: Vec::new(),
            }
        };
        self.cmap.insert(codepoint, id);
        self.glyphs.push(glyph);
        Ok(id)
    }

    pub fn move_point(
        &mut self,
        glyph: GlyphId,
        contour_index: usize,
        point_index: usize,
        x: f64,
        y: f64,
    ) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("point coordinates must be finite".to_string());
        }
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;
        let contour = glyph
            .contours
            .get_mut(contour_index)
            .ok_or_else(|| format!("contour {} does not exist", contour_index))?;
        let point = contour
            .points
            .get_mut(point_index)
            .ok_or_else(|| format!("point {} does not exist", point_index))?;
        point.x = x;
        point.y = y;
        Ok(())
    }

    pub fn add_contour(&mut self, glyph: GlyphId, contour: Contour) -> Result<usize, String> {
        let minimum = if contour.closed { 3 } else { 2 };
        if contour.points.len() < minimum {
            return Err(format!("contour needs at least {} points", minimum));
        }
        if contour
            .points
            .iter()
            .any(|point| !point.x.is_finite() || !point.y.is_finite())
        {
            return Err("contour coordinates must be finite".to_string());
        }
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;
        glyph.contours.push(contour);
        Ok(glyph.contours.len() - 1)
    }

    pub fn add_ellipse(
        &mut self,
        glyph: GlyphId,
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
    ) -> Result<usize, String> {
        if ![x_min, y_min, x_max, y_max]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err("ellipse coordinates must be finite".to_string());
        }
        let radius_x = (x_max - x_min).abs() / 2.0;
        let radius_y = (y_max - y_min).abs() / 2.0;
        if radius_x < 1.0 || radius_y < 1.0 {
            return Err("ellipse is too small".to_string());
        }
        let center_x = (x_min + x_max) / 2.0;
        let center_y = (y_min + y_max) / 2.0;
        let k = 0.552_284_749_830_793_6;
        let points = vec![
            Point::new(center_x + radius_x, center_y, PointKind::Smooth),
            Point::new(
                center_x + radius_x,
                center_y + k * radius_y,
                PointKind::OffCurve,
            ),
            Point::new(
                center_x + k * radius_x,
                center_y + radius_y,
                PointKind::OffCurve,
            ),
            Point::new(center_x, center_y + radius_y, PointKind::Smooth),
            Point::new(
                center_x - k * radius_x,
                center_y + radius_y,
                PointKind::OffCurve,
            ),
            Point::new(
                center_x - radius_x,
                center_y + k * radius_y,
                PointKind::OffCurve,
            ),
            Point::new(center_x - radius_x, center_y, PointKind::Smooth),
            Point::new(
                center_x - radius_x,
                center_y - k * radius_y,
                PointKind::OffCurve,
            ),
            Point::new(
                center_x - k * radius_x,
                center_y - radius_y,
                PointKind::OffCurve,
            ),
            Point::new(center_x, center_y - radius_y, PointKind::Smooth),
            Point::new(
                center_x + k * radius_x,
                center_y - radius_y,
                PointKind::OffCurve,
            ),
            Point::new(
                center_x + radius_x,
                center_y - k * radius_y,
                PointKind::OffCurve,
            ),
        ];
        self.add_contour(glyph, Contour::new(points, true))
    }

    pub fn insert_point(
        &mut self,
        glyph: GlyphId,
        contour_index: usize,
        after_index: usize,
        x: f64,
        y: f64,
    ) -> Result<usize, String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("point coordinates must be finite".to_string());
        }
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;
        let contour = glyph
            .contours
            .get_mut(contour_index)
            .ok_or_else(|| format!("contour {} does not exist", contour_index))?;
        if after_index >= contour.points.len() {
            return Err(format!("point {} does not exist", after_index));
        }
        let inserted = after_index + 1;
        contour
            .points
            .insert(inserted, Point::new(x, y, PointKind::Corner));
        Ok(inserted)
    }

    pub fn delete_point(
        &mut self,
        glyph: GlyphId,
        contour_index: usize,
        point_index: usize,
    ) -> Result<(), String> {
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;
        let contour = glyph
            .contours
            .get_mut(contour_index)
            .ok_or_else(|| format!("contour {} does not exist", contour_index))?;
        if point_index >= contour.points.len() {
            return Err(format!("point {} does not exist", point_index));
        }
        contour.points.remove(point_index);
        if contour.points.len() < 2 {
            glyph.contours.remove(contour_index);
        }
        Ok(())
    }

    pub fn cut_contour(
        &mut self,
        glyph: GlyphId,
        contour_index: usize,
        point_index: usize,
    ) -> Result<(), String> {
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;
        let tail = {
            let contour = glyph
                .contours
                .get_mut(contour_index)
                .ok_or_else(|| format!("contour {} does not exist", contour_index))?;
            if point_index >= contour.points.len() {
                return Err(format!("point {} does not exist", point_index));
            }
            if contour.closed {
                contour.points.rotate_left(point_index);
                contour.closed = false;
                None
            } else if point_index > 0 && point_index + 1 < contour.points.len() {
                Some(contour.points.split_off(point_index))
            } else {
                return Err("choose an interior point to split an open contour".to_string());
            }
        };
        if let Some(points) = tail {
            glyph.contours.push(Contour::new(points, false));
        }
        Ok(())
    }

    fn segment_intersection(
        a: Point,
        b: Point,
        c: (f64, f64),
        d: (f64, f64),
    ) -> Option<(f64, f64)> {
        let r = (b.x - a.x, b.y - a.y);
        let s = (d.0 - c.0, d.1 - c.1);
        let denominator = r.0 * s.1 - r.1 * s.0;
        if denominator.abs() < 1e-9 {
            return None;
        }
        let qp = (c.0 - a.x, c.1 - a.y);
        let t = (qp.0 * s.1 - qp.1 * s.0) / denominator;
        let u = (qp.0 * r.1 - qp.1 * r.0) / denominator;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            Some((t, u))
        } else {
            None
        }
    }

    pub fn slice_line(
        &mut self,
        glyph: GlyphId,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        mode: &str,
    ) -> Result<usize, String> {
        if ![x1, y1, x2, y2].iter().all(|value| value.is_finite()) {
            return Err("knife coordinates must be finite".to_string());
        }
        if !matches!(mode, "add" | "break" | "slice") {
            return Err(format!("unknown knife mode {}", mode));
        }
        if (x2 - x1).hypot(y2 - y1) < 1.0 {
            return Err("knife line is too short".to_string());
        }
        let glyph = self
            .glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))?;

        #[derive(Clone)]
        struct Hit {
            contour: usize,
            segment: usize,
            t: f64,
            point: Point,
            existing: Option<usize>,
        }

        let mut hits: Vec<Hit> = Vec::new();
        for (contour_index, contour) in glyph.contours.iter().enumerate() {
            if contour.points.len() < 2 {
                continue;
            }
            let segment_count = if contour.closed {
                contour.points.len()
            } else {
                contour.points.len() - 1
            };
            for segment in 0..segment_count {
                let a = contour.points[segment];
                let b = contour.points[(segment + 1) % contour.points.len()];
                if let Some((t, _u)) = Self::segment_intersection(a, b, (x1, y1), (x2, y2)) {
                    let kind = if a.kind == PointKind::OffCurve || b.kind == PointKind::OffCurve {
                        PointKind::Smooth
                    } else {
                        PointKind::Corner
                    };
                    let point = Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y), kind);
                    let existing = if (point.x - a.x).hypot(point.y - a.y) < 2.0 {
                        Some(segment)
                    } else if (point.x - b.x).hypot(point.y - b.y) < 2.0 {
                        Some((segment + 1) % contour.points.len())
                    } else {
                        None
                    };
                    if hits.iter().any(|hit: &Hit| {
                        hit.contour == contour_index
                            && (hit.point.x - point.x).hypot(hit.point.y - point.y) < 2.0
                    }) {
                        continue;
                    }
                    hits.push(Hit {
                        contour: contour_index,
                        segment,
                        t,
                        point,
                        existing,
                    });
                }
            }
        }
        if hits.is_empty() {
            return Err("knife line does not cross an outline".to_string());
        }

        if mode == "add" {
            hits.sort_by(|a, b| {
                b.contour
                    .cmp(&a.contour)
                    .then(b.segment.cmp(&a.segment))
                    .then(b.t.partial_cmp(&a.t).unwrap_or(std::cmp::Ordering::Equal))
            });
            let mut inserted = 0;
            let mut first_contour = hits[0].contour;
            for hit in hits {
                if hit.existing.is_none() {
                    glyph.contours[hit.contour]
                        .points
                        .insert(hit.segment + 1, hit.point);
                    inserted += 1;
                    first_contour = hit.contour;
                }
            }
            if inserted == 0 {
                return Err("knife line only hits existing nodes; no duplicates added".to_string());
            }
            return Ok(first_contour);
        }

        let mut contour_indices: Vec<usize> = hits.iter().map(|hit| hit.contour).collect();
        contour_indices.sort_unstable();
        contour_indices.dedup();
        contour_indices.reverse();
        let mut selected = contour_indices[0];
        let mut selected_size = usize::MAX;

        for contour_index in contour_indices {
            let mut contour_hits: Vec<Hit> = hits
                .iter()
                .filter(|hit| hit.contour == contour_index)
                .cloned()
                .collect();
            contour_hits.sort_by(|a, b| {
                a.segment
                    .cmp(&b.segment)
                    .then(a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal))
            });
            let contour = glyph.contours[contour_index].clone();
            if mode == "slice" && (!contour.closed || contour_hits.len() != 2) {
                return Err("slice mode needs a closed contour crossed exactly twice".to_string());
            }
            if mode == "break" && !(1..=2).contains(&contour_hits.len()) {
                return Err("break mode needs one or two crossings per contour".to_string());
            }
            let segment_count = if contour.closed {
                contour.points.len()
            } else {
                contour.points.len() - 1
            };
            let mut augmented: Vec<Point> = Vec::new();
            let mut hit_positions: Vec<usize> = Vec::new();
            for (index, point) in contour.points.iter().enumerate() {
                augmented.push(*point);
                for hit in contour_hits
                    .iter()
                    .filter(|hit| hit.existing == Some(index))
                {
                    let _ = hit;
                    hit_positions.push(augmented.len() - 1);
                }
                if index < segment_count {
                    for hit in contour_hits
                        .iter()
                        .filter(|hit| hit.segment == index && hit.existing.is_none())
                    {
                        augmented.push(hit.point);
                        hit_positions.push(augmented.len() - 1);
                    }
                }
            }
            hit_positions.sort_unstable();
            hit_positions.dedup();
            let mut results: Vec<Contour> = Vec::new();
            if mode == "break" && hit_positions.len() == 1 {
                let mut points = augmented.clone();
                points.rotate_left(hit_positions[0]);
                results.push(Contour::new(points, false));
            } else {
                let first = hit_positions[0];
                let second = hit_positions[1];
                let first_points: Vec<Point> = augmented[first..=second].to_vec();
                let mut second_points: Vec<Point> = augmented[second..].to_vec();
                second_points.extend_from_slice(&augmented[..=first]);
                if mode == "slice" && (first_points.len() < 3 || second_points.len() < 3) {
                    return Err("slice would create a degenerate contour".to_string());
                }
                results.push(Contour::new(first_points, mode == "slice"));
                results.push(Contour::new(second_points, mode == "slice"));
            }
            if mode == "slice" {
                for (offset, result) in results.iter().enumerate() {
                    if result.points.len() < selected_size {
                        selected_size = result.points.len();
                        selected = contour_index + offset;
                    }
                }
            } else {
                selected = contour_index;
            }
            glyph
                .contours
                .splice(contour_index..contour_index + 1, results);
        }
        Ok(selected)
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

    #[test]
    fn extend_glyph_clones_and_rejects_duplicate_codepoint() {
        let mut font = Font::new("Sigma Scholar");
        let sigma = font.add_glyph("Sigma", vec![0x03A3], 700);
        let small_sigma = font
            .extend_glyph("sigma", 0x03C3, Some(sigma))
            .expect("extend glyph");
        assert_eq!(font.glyphs[small_sigma.0 as usize].advance, 700);
        assert_eq!(font.glyph_for_codepoint(0x03C3).unwrap().name, "sigma");
        assert!(font.extend_glyph("again", 0x03C3, None).is_err());
    }
}
