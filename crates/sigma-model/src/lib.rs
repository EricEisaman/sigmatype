//! SigmaType sigma-model: Font, glyph, contour, anchor, kerning, tags, commands, and undo.

use serde::{Deserialize, Serialize};
pub use sigma_geom::delta::{DeltaKind, DeltaLayer, StemMeasurements};
use sigma_geom::delta::{apply_delta_stack, measure_stems};
use sigma_geom::{Contour, Point, PointKind};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GlyphId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MasterId(pub u32);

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Master {
    pub id: MasterId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeltaStack {
    pub master: MasterId,
    pub layers: Vec<DeltaLayer>,
    pub preview_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeltaHistoryAction {
    AddLayer { layer_id: u64 },
    UpdateLayer { layer_id: u64 },
    ToggleLayer { layer_id: u64, enabled: bool },
    RemoveLayer { layer_id: u64 },
    SetPreview { enabled: bool },
    CopyFrom { source: GlyphId },
    Revert,
    Apply,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeltaHistoryEntry {
    pub sequence: u64,
    pub master: MasterId,
    pub action: DeltaHistoryAction,
    pub layers: Vec<DeltaLayer>,
    pub stem_before: StemMeasurements,
    pub stem_after: StemMeasurements,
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
    pub delta_stacks: Vec<DeltaStack>,
    pub delta_history: Vec<DeltaHistoryEntry>,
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
    pub masters: Vec<Master>,
    pub active_master: MasterId,
    pub next_delta_layer_id: u64,
    pub next_delta_history_sequence: u64,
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
                delta_stacks: Vec::new(),
                delta_history: Vec::new(),
            }],
            cmap: BTreeMap::new(),
            kerning: Kerning::default(),
            features: Vec::new(),
            tags: Vec::new(),
            outline_kind: OutlineKind::Cubic,
            masters: vec![Master {
                id: MasterId(0),
                name: "Regular".to_string(),
            }],
            active_master: MasterId(0),
            next_delta_layer_id: 1,
            next_delta_history_sequence: 1,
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
            delta_stacks: Vec::new(),
            delta_history: Vec::new(),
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
                delta_stacks: source.delta_stacks,
                delta_history: source.delta_history,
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
                delta_stacks: Vec::new(),
                delta_history: Vec::new(),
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

    pub fn add_master(&mut self, name: impl Into<String>) -> Result<MasterId, String> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("master name is required".to_string());
        }
        if self
            .masters
            .iter()
            .any(|master| master.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(format!("master {} already exists", trimmed));
        }
        let next = self
            .masters
            .iter()
            .map(|master| master.id.0)
            .max()
            .map_or(0, |value| value + 1);
        let id = MasterId(next);
        self.masters.push(Master {
            id,
            name: trimmed.to_string(),
        });
        Ok(id)
    }

    pub fn set_active_master(&mut self, master: MasterId) -> Result<(), String> {
        self.ensure_master(master)?;
        self.active_master = master;
        Ok(())
    }

    fn ensure_master(&self, master: MasterId) -> Result<(), String> {
        if self.masters.iter().any(|candidate| candidate.id == master) {
            Ok(())
        } else {
            Err(format!("master {} does not exist", master.0))
        }
    }

    fn glyph_ref(&self, glyph: GlyphId) -> Result<&Glyph, String> {
        self.glyphs
            .get(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))
    }

    fn glyph_mut(&mut self, glyph: GlyphId) -> Result<&mut Glyph, String> {
        self.glyphs
            .get_mut(glyph.0 as usize)
            .ok_or_else(|| format!("glyph {} does not exist", glyph.0))
    }

    pub fn delta_stack(&self, glyph: GlyphId, master: MasterId) -> Option<&DeltaStack> {
        self.glyphs
            .get(glyph.0 as usize)?
            .delta_stacks
            .iter()
            .find(|stack| stack.master == master)
    }

    fn ensure_delta_stack(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
    ) -> Result<&mut DeltaStack, String> {
        self.ensure_master(master)?;
        let glyph = self.glyph_mut(glyph)?;
        if let Some(position) = glyph
            .delta_stacks
            .iter()
            .position(|stack| stack.master == master)
        {
            return Ok(&mut glyph.delta_stacks[position]);
        }
        glyph.delta_stacks.push(DeltaStack {
            master,
            layers: Vec::new(),
            preview_enabled: true,
        });
        Ok(glyph
            .delta_stacks
            .last_mut()
            .expect("delta stack was just inserted"))
    }

    fn record_delta_history(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        action: DeltaHistoryAction,
        layers: Vec<DeltaLayer>,
        stem_before: StemMeasurements,
        stem_after: StemMeasurements,
    ) -> Result<(), String> {
        let sequence = self.next_delta_history_sequence;
        self.next_delta_history_sequence += 1;
        self.glyph_mut(glyph)?
            .delta_history
            .push(DeltaHistoryEntry {
                sequence,
                master,
                action,
                layers,
                stem_before,
                stem_after,
            });
        Ok(())
    }

    fn resolved_contours(
        &self,
        index: usize,
        master: Option<MasterId>,
        depth: usize,
        visiting: &mut Vec<usize>,
    ) -> Result<Vec<Contour>, String> {
        if depth > 8 {
            return Err("component nesting exceeds depth 8".to_string());
        }
        if visiting.contains(&index) {
            return Err(format!("component cycle detected at glyph index {index}"));
        }
        let glyph = self
            .glyphs
            .get(index)
            .ok_or_else(|| format!("component glyph index {index} does not exist"))?;
        visiting.push(index);
        let mut result = glyph.contours.clone();
        for component in &glyph.components {
            if !component.dx.is_finite()
                || !component.dy.is_finite()
                || !component.scale_x.is_finite()
                || !component.scale_y.is_finite()
                || component.scale_x == 0.0
                || component.scale_y == 0.0
            {
                visiting.pop();
                return Err(format!(
                    "glyph {} has an invalid component transform",
                    glyph.name
                ));
            }
            let sub_contours =
                self.resolved_contours(component.glyph.0 as usize, master, depth + 1, visiting)?;
            for mut contour in sub_contours {
                for point in &mut contour.points {
                    point.x = point.x * component.scale_x + component.dx;
                    point.y = point.y * component.scale_y + component.dy;
                }
                result.push(contour);
            }
        }
        visiting.pop();
        if let Some(master) = master
            && let Some(stack) = glyph
                .delta_stacks
                .iter()
                .find(|stack| stack.master == master)
        {
            result = apply_delta_stack(&result, &stack.layers)?;
        }
        Ok(result)
    }

    pub fn source_contours(&self, glyph: GlyphId) -> Result<Vec<Contour>, String> {
        self.glyph_ref(glyph)?;
        self.resolved_contours(glyph.0 as usize, None, 0, &mut Vec::new())
    }

    pub fn transformed_contours(
        &self,
        glyph: GlyphId,
        master: MasterId,
    ) -> Result<Vec<Contour>, String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        self.resolved_contours(glyph.0 as usize, Some(master), 0, &mut Vec::new())
    }

    pub fn delta_stem_measurements(
        &self,
        glyph: GlyphId,
        master: MasterId,
    ) -> Result<(StemMeasurements, StemMeasurements), String> {
        Ok((
            measure_stems(&self.source_contours(glyph)?),
            measure_stems(&self.transformed_contours(glyph, master)?),
        ))
    }

    pub fn add_delta_layer(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        mut layer: DeltaLayer,
    ) -> Result<u64, String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        let stem_before = measure_stems(&self.source_contours(glyph)?);
        layer.id = self.next_delta_layer_id;
        layer.validate()?;
        {
            let stack = self.ensure_delta_stack(glyph, master)?;
            stack.preview_enabled = true;
            stack.layers.push(layer);
        }
        let transformed = match self.transformed_contours(glyph, master) {
            Ok(value) => value,
            Err(error) => {
                if let Ok(stack) = self.ensure_delta_stack(glyph, master) {
                    stack.layers.retain(|candidate| candidate.id != layer.id);
                }
                return Err(error);
            }
        };
        self.next_delta_layer_id += 1;
        let layers = self
            .delta_stack(glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        self.record_delta_history(
            glyph,
            master,
            DeltaHistoryAction::AddLayer { layer_id: layer.id },
            layers,
            stem_before,
            measure_stems(&transformed),
        )?;
        Ok(layer.id)
    }

    fn replace_delta_layer(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        layer: DeltaLayer,
        action: DeltaHistoryAction,
    ) -> Result<(), String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        layer.validate()?;
        let stem_before = measure_stems(&self.source_contours(glyph)?);
        let old = {
            let stack = self.ensure_delta_stack(glyph, master)?;
            let Some(existing) = stack
                .layers
                .iter_mut()
                .find(|candidate| candidate.id == layer.id)
            else {
                return Err(format!("delta layer {} does not exist", layer.id));
            };
            let old = *existing;
            *existing = layer;
            stack.preview_enabled = true;
            old
        };
        let transformed = match self.transformed_contours(glyph, master) {
            Ok(value) => value,
            Err(error) => {
                if let Ok(stack) = self.ensure_delta_stack(glyph, master)
                    && let Some(existing) = stack
                        .layers
                        .iter_mut()
                        .find(|candidate| candidate.id == layer.id)
                {
                    *existing = old;
                }
                return Err(error);
            }
        };
        let layers = self
            .delta_stack(glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        self.record_delta_history(
            glyph,
            master,
            action,
            layers,
            stem_before,
            measure_stems(&transformed),
        )
    }

    pub fn update_delta_layer(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        layer: DeltaLayer,
    ) -> Result<(), String> {
        self.replace_delta_layer(
            glyph,
            master,
            layer,
            DeltaHistoryAction::UpdateLayer { layer_id: layer.id },
        )
    }

    pub fn set_delta_layer_enabled(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        layer_id: u64,
        enabled: bool,
    ) -> Result<(), String> {
        let mut layer = self
            .delta_stack(glyph, master)
            .and_then(|stack| stack.layers.iter().find(|layer| layer.id == layer_id))
            .copied()
            .ok_or_else(|| format!("delta layer {} does not exist", layer_id))?;
        layer.enabled = enabled;
        self.replace_delta_layer(
            glyph,
            master,
            layer,
            DeltaHistoryAction::ToggleLayer { layer_id, enabled },
        )
    }

    pub fn remove_delta_layer(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        layer_id: u64,
    ) -> Result<DeltaLayer, String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        let stem_before = measure_stems(&self.source_contours(glyph)?);
        let removed = {
            let stack = self.ensure_delta_stack(glyph, master)?;
            let Some(position) = stack.layers.iter().position(|layer| layer.id == layer_id) else {
                return Err(format!("delta layer {} does not exist", layer_id));
            };
            stack.layers.remove(position)
        };
        let transformed = self.transformed_contours(glyph, master)?;
        let layers = self
            .delta_stack(glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        self.record_delta_history(
            glyph,
            master,
            DeltaHistoryAction::RemoveLayer { layer_id },
            layers,
            stem_before,
            measure_stems(&transformed),
        )?;
        Ok(removed)
    }

    pub fn set_delta_preview(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
        enabled: bool,
    ) -> Result<(), String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        let (stem_before, stem_after) = self.delta_stem_measurements(glyph, master)?;
        let layers = {
            let stack = self.ensure_delta_stack(glyph, master)?;
            stack.preview_enabled = enabled;
            stack.layers.clone()
        };
        self.record_delta_history(
            glyph,
            master,
            DeltaHistoryAction::SetPreview { enabled },
            layers,
            stem_before,
            stem_after,
        )
    }

    pub fn copy_delta_stack(
        &mut self,
        source_glyph: GlyphId,
        target_glyph: GlyphId,
        master: MasterId,
    ) -> Result<usize, String> {
        if source_glyph == target_glyph {
            return Err("choose a different glyph for Delta copy".to_string());
        }
        self.ensure_master(master)?;
        self.glyph_ref(source_glyph)?;
        self.glyph_ref(target_glyph)?;
        let stem_before = measure_stems(&self.source_contours(target_glyph)?);
        let mut prepared = self
            .delta_stack(source_glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        let start_id = self.next_delta_layer_id;
        for (offset, layer) in prepared.iter_mut().enumerate() {
            layer.id = start_id + u64::try_from(offset).expect("layer count exceeds u64");
            layer.validate()?;
        }
        let copied_count = prepared.len();
        let old_stack = self.delta_stack(target_glyph, master).cloned();
        {
            let stack = self.ensure_delta_stack(target_glyph, master)?;
            stack.layers = prepared;
            stack.preview_enabled = true;
        }
        let transformed = match self.transformed_contours(target_glyph, master) {
            Ok(value) => value,
            Err(error) => {
                let glyph = self.glyph_mut(target_glyph)?;
                if let Some(old_stack) = old_stack {
                    if let Some(stack) = glyph
                        .delta_stacks
                        .iter_mut()
                        .find(|stack| stack.master == master)
                    {
                        *stack = old_stack;
                    }
                } else {
                    glyph.delta_stacks.retain(|stack| stack.master != master);
                }
                return Err(error);
            }
        };
        self.next_delta_layer_id =
            start_id + u64::try_from(copied_count).expect("layer count exceeds u64");
        let layers = self
            .delta_stack(target_glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        self.record_delta_history(
            target_glyph,
            master,
            DeltaHistoryAction::CopyFrom {
                source: source_glyph,
            },
            layers,
            stem_before,
            measure_stems(&transformed),
        )?;
        Ok(copied_count)
    }

    pub fn revert_delta_stack(
        &mut self,
        glyph: GlyphId,
        master: MasterId,
    ) -> Result<usize, String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        let snapshot = self
            .delta_stack(glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        if snapshot.is_empty() {
            return Ok(0);
        }
        let stem_before = measure_stems(&self.transformed_contours(glyph, master)?);
        let stem_after = measure_stems(&self.source_contours(glyph)?);
        {
            let stack = self.ensure_delta_stack(glyph, master)?;
            stack.layers.clear();
            stack.preview_enabled = true;
        }
        self.record_delta_history(
            glyph,
            master,
            DeltaHistoryAction::Revert,
            snapshot.clone(),
            stem_before,
            stem_after,
        )?;
        Ok(snapshot.len())
    }

    pub fn bake_delta_stack(&mut self, glyph: GlyphId, master: MasterId) -> Result<usize, String> {
        self.ensure_master(master)?;
        self.glyph_ref(glyph)?;
        let snapshot = self
            .delta_stack(glyph, master)
            .map(|stack| stack.layers.clone())
            .unwrap_or_default();
        if snapshot.is_empty() {
            return Ok(0);
        }
        let stem_before = measure_stems(&self.source_contours(glyph)?);
        let transformed = self.transformed_contours(glyph, master)?;
        let stem_after = measure_stems(&transformed);
        {
            let glyph = self.glyph_mut(glyph)?;
            glyph.contours = transformed;
            glyph.components.clear();
        }
        {
            let stack = self.ensure_delta_stack(glyph, master)?;
            stack.layers.clear();
            stack.preview_enabled = true;
        }
        self.record_delta_history(
            glyph,
            master,
            DeltaHistoryAction::Apply,
            snapshot.clone(),
            stem_before,
            stem_after,
        )?;
        Ok(snapshot.len())
    }

    pub fn validate_delta_state(&self) -> Result<(), String> {
        if self.masters.is_empty() {
            return Err("font has no masters".to_string());
        }
        if self.next_delta_layer_id == 0 || self.next_delta_history_sequence == 0 {
            return Err("delta id counters must start at 1".to_string());
        }
        let mut master_ids = Vec::new();
        let mut master_names = Vec::new();
        for master in &self.masters {
            if master.name.trim().is_empty() {
                return Err(format!("master {} has no name", master.id.0));
            }
            if master_ids.contains(&master.id) {
                return Err(format!("duplicate master id {}", master.id.0));
            }
            let normalized = master.name.to_ascii_lowercase();
            if master_names.contains(&normalized) {
                return Err(format!("duplicate master name {}", master.name));
            }
            master_ids.push(master.id);
            master_names.push(normalized);
        }
        if !master_ids.contains(&self.active_master) {
            return Err(format!(
                "active master {} does not exist",
                self.active_master.0
            ));
        }
        for glyph in &self.glyphs {
            let mut stack_masters = Vec::new();
            for stack in &glyph.delta_stacks {
                if !master_ids.contains(&stack.master) {
                    return Err(format!(
                        "glyph {} has a delta stack for missing master {}",
                        glyph.name, stack.master.0
                    ));
                }
                if stack_masters.contains(&stack.master) {
                    return Err(format!(
                        "glyph {} has duplicate delta stacks for master {}",
                        glyph.name, stack.master.0
                    ));
                }
                stack_masters.push(stack.master);
                let mut layer_ids = Vec::new();
                for layer in &stack.layers {
                    layer.validate()?;
                    if layer.id == 0 || layer.id >= self.next_delta_layer_id {
                        return Err(format!(
                            "glyph {} has delta layer id {} outside the allocated range",
                            glyph.name, layer.id
                        ));
                    }
                    if layer_ids.contains(&layer.id) {
                        return Err(format!(
                            "glyph {} has duplicate delta layer id {}",
                            glyph.name, layer.id
                        ));
                    }
                    layer_ids.push(layer.id);
                }
            }
            let mut sequences = Vec::new();
            for entry in &glyph.delta_history {
                if !master_ids.contains(&entry.master) {
                    return Err(format!(
                        "glyph {} has delta history for missing master {}",
                        glyph.name, entry.master.0
                    ));
                }
                if entry.sequence == 0 || entry.sequence >= self.next_delta_history_sequence {
                    return Err(format!(
                        "glyph {} has delta history sequence {} outside the allocated range",
                        glyph.name, entry.sequence
                    ));
                }
                if sequences.contains(&entry.sequence) {
                    return Err(format!(
                        "glyph {} has duplicate delta history sequence {}",
                        glyph.name, entry.sequence
                    ));
                }
                sequences.push(entry.sequence);
                for layer in &entry.layers {
                    layer.validate()?;
                }
            }
        }
        Ok(())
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

    #[test]
    fn delta_stack_is_per_glyph_and_master_with_history() {
        fn bounds_width(contours: &[Contour]) -> f64 {
            let mut x_min = f64::INFINITY;
            let mut x_max = f64::NEG_INFINITY;
            for contour in contours {
                for point in &contour.points {
                    x_min = x_min.min(point.x);
                    x_max = x_max.max(point.x);
                }
            }
            x_max - x_min
        }

        let mut font = Font::new("Sigma Scholar");
        let sigma = font.add_glyph("Sigma", Vec::from([931]), 700);
        let bold = font.add_master("Bold").expect("add master");
        assert_eq!(bold, MasterId(1));
        assert!(font.add_master("bold").is_err());
        let source = font.source_contours(GlyphId(0)).expect("source contours");

        let mut condense = DeltaLayer::new(0, DeltaKind::Condense);
        condense.scale_x = 0.8;
        condense.stem_compensation = 0.0;
        let layer_id = font
            .add_delta_layer(GlyphId(0), MasterId(0), condense)
            .expect("add condense");
        assert_eq!(layer_id, 1);
        assert_eq!(font.source_contours(GlyphId(0)).expect("source"), source);
        assert!(
            (bounds_width(
                &font
                    .transformed_contours(GlyphId(0), MasterId(0))
                    .expect("regular transformed")
            ) - 320.0)
                .abs()
                < 1.0
        );

        let mut expand = DeltaLayer::new(0, DeltaKind::Expand);
        expand.scale_x = 1.25;
        expand.stem_compensation = 0.0;
        font.add_delta_layer(GlyphId(0), bold, expand)
            .expect("add expand");
        assert!(
            (bounds_width(
                &font
                    .transformed_contours(GlyphId(0), bold)
                    .expect("bold transformed")
            ) - 500.0)
                .abs()
                < 1.0
        );
        assert_eq!(font.glyphs[0].delta_history.len(), 2);

        assert_eq!(
            font.copy_delta_stack(GlyphId(0), sigma, MasterId(0))
                .expect("copy stack"),
            1
        );
        let copied_id = font
            .delta_stack(sigma, MasterId(0))
            .expect("copied stack")
            .layers[0]
            .id;
        assert_ne!(copied_id, layer_id);
        assert_eq!(font.glyphs[sigma.0 as usize].delta_history.len(), 1);

        assert_eq!(
            font.revert_delta_stack(GlyphId(0), MasterId(0))
                .expect("revert regular"),
            1
        );
        assert_eq!(
            font.transformed_contours(GlyphId(0), MasterId(0))
                .expect("reverted transformed"),
            source
        );

        assert_eq!(
            font.bake_delta_stack(GlyphId(0), bold).expect("bake bold"),
            1
        );
        assert!(
            (bounds_width(&font.source_contours(GlyphId(0)).expect("baked source")) - 500.0).abs()
                < 1.0
        );
        assert!(
            font.delta_stack(GlyphId(0), bold)
                .expect("bold stack")
                .layers
                .is_empty()
        );
        assert!(matches!(
            font.glyphs[0]
                .delta_history
                .last()
                .map(|entry| &entry.action),
            Some(DeltaHistoryAction::Apply)
        ));
        font.validate_delta_state().expect("valid delta state");
    }

    #[test]
    fn validate_delta_state_rejects_duplicate_master() {
        let mut font = Font::new("Sigma Scholar");
        font.masters.push(Master {
            id: MasterId(0),
            name: "Other".to_string(),
        });
        assert!(font.validate_delta_state().is_err());
    }
}
