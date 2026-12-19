//! Professional vector operations: segments, extrema, inflection,
//! diagnostics, transforms, alignment, tension, and booleans.
//! Rust owns geometry; TypeScript owns canvas interaction.

use crate::{Contour, Point, PointKind};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    Line,
    Quad,
    Cubic,
}

#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub start_index: usize,
    pub end_index: usize,
    pub off_indices: [Option<usize>; 2],
    pub kind: SegmentKind,
    pub p0: Point,
    pub p1: Point,
    pub p2: Point,
    pub p3: Point,
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        PointKind::OffCurve,
    )
}

/// Extract line/quad/cubic segments. Quad segments are elevated to cubic
/// control points for math; original indices are preserved.
pub fn segments(contour: &Contour) -> Vec<Segment> {
    let points = &contour.points;
    let mut result = Vec::new();
    if points.len() < 2 {
        return result;
    }
    let Some(start) = points.iter().position(|point| point.is_on_curve()) else {
        return result;
    };
    let order: Vec<usize> = (0..points.len())
        .map(|i| (start + i) % points.len())
        .collect();
    let mut cursor = 0usize;
    while cursor < order.len() {
        let start_index = order[cursor];
        let p0 = points[start_index];
        let mut offs: Vec<usize> = Vec::new();
        let mut next = cursor + 1;
        while next < order.len() && !points[order[next]].is_on_curve() {
            offs.push(order[next]);
            next += 1;
        }
        let end_index = if next < order.len() {
            order[next]
        } else if contour.closed {
            order[0]
        } else {
            break;
        };
        let p3 = points[end_index];
        let (kind, p1, p2, off_indices) = match offs.len() {
            0 => (
                SegmentKind::Line,
                lerp(p0, p3, 1.0 / 3.0),
                lerp(p0, p3, 2.0 / 3.0),
                [None, None],
            ),
            1 => {
                let q = points[offs[0]];
                (
                    SegmentKind::Quad,
                    Point::new(
                        p0.x + 2.0 / 3.0 * (q.x - p0.x),
                        p0.y + 2.0 / 3.0 * (q.y - p0.y),
                        PointKind::OffCurve,
                    ),
                    Point::new(
                        p3.x + 2.0 / 3.0 * (q.x - p3.x),
                        p3.y + 2.0 / 3.0 * (q.y - p3.y),
                        PointKind::OffCurve,
                    ),
                    [Some(offs[0]), None],
                )
            }
            _ => (
                SegmentKind::Cubic,
                points[offs[0]],
                points[offs[1]],
                [Some(offs[0]), Some(offs[1])],
            ),
        };
        result.push(Segment {
            start_index,
            end_index,
            off_indices,
            kind,
            p0,
            p1,
            p2,
            p3,
        });
        if next >= order.len() {
            break;
        }
        cursor = next;
    }
    result
}

pub fn cubic_at(segment: &Segment, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let x = u * u * u * segment.p0.x
        + 3.0 * u * u * t * segment.p1.x
        + 3.0 * u * t * t * segment.p2.x
        + t * t * t * segment.p3.x;
    let y = u * u * u * segment.p0.y
        + 3.0 * u * u * t * segment.p1.y
        + 3.0 * u * t * t * segment.p2.y
        + t * t * t * segment.p3.y;
    (x, y)
}

fn derivative(segment: &Segment, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let dx = 3.0 * u * u * (segment.p1.x - segment.p0.x)
        + 6.0 * u * t * (segment.p2.x - segment.p1.x)
        + 3.0 * t * t * (segment.p3.x - segment.p2.x);
    let dy = 3.0 * u * u * (segment.p1.y - segment.p0.y)
        + 6.0 * u * t * (segment.p2.y - segment.p1.y)
        + 3.0 * t * t * (segment.p3.y - segment.p2.y);
    (dx, dy)
}

fn second_derivative(segment: &Segment, t: f64) -> (f64, f64) {
    let dx = 6.0 * (1.0 - t) * (segment.p2.x - 2.0 * segment.p1.x + segment.p0.x)
        + 6.0 * t * (segment.p3.x - 2.0 * segment.p2.x + segment.p1.x);
    let dy = 6.0 * (1.0 - t) * (segment.p2.y - 2.0 * segment.p1.y + segment.p0.y)
        + 6.0 * t * (segment.p3.y - 2.0 * segment.p2.y + segment.p1.y);
    (dx, dy)
}

fn solve_quadratic(a: f64, b: f64, c: f64) -> Vec<f64> {
    let mut roots = Vec::new();
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            roots.push(-c / b);
        }
        return roots;
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return roots;
    }
    let root = discriminant.sqrt();
    roots.push((-b + root) / (2.0 * a));
    roots.push((-b - root) / (2.0 * a));
    roots
}

/// Parameter values in (0,1) where x or y reaches an extremum.
pub fn extrema_ts(segment: &Segment) -> Vec<f64> {
    if segment.kind == SegmentKind::Line {
        return Vec::new();
    }
    let mut ts = Vec::new();
    for (v0, v1, v2, v3) in [
        (segment.p0.x, segment.p1.x, segment.p2.x, segment.p3.x),
        (segment.p0.y, segment.p1.y, segment.p2.y, segment.p3.y),
    ] {
        let a = -v0 + 3.0 * v1 - 3.0 * v2 + v3;
        let b = 2.0 * ((v2 - v1) - (v1 - v0));
        let c = v1 - v0;
        for t in solve_quadratic(a, b, c) {
            if t > 0.001 && t < 0.999 && !ts.iter().any(|seen: &f64| (seen - t).abs() < 0.001) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ts
}

/// Parameter values where curvature changes sign.
pub fn inflection_ts(segment: &Segment) -> Vec<f64> {
    if segment.kind != SegmentKind::Cubic {
        return Vec::new();
    }
    let cross = |t: f64| {
        let (dx, dy) = derivative(segment, t);
        let (ddx, ddy) = second_derivative(segment, t);
        dx * ddy - dy * ddx
    };
    let mut ts = Vec::new();
    let steps = 64;
    let mut previous_t = 0.0;
    let mut previous = cross(0.0);
    for step in 1..=steps {
        let t = step as f64 / steps as f64;
        let value = cross(t);
        if previous != 0.0 && value != 0.0 && previous.signum() != value.signum() {
            let (mut lo, mut hi) = (previous_t, t);
            for _ in 0..40 {
                let mid = (lo + hi) / 2.0;
                if cross(mid).signum() == previous.signum() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let found = (lo + hi) / 2.0;
            if found > 0.001 && found < 0.999 {
                ts.push(found);
            }
        }
        previous_t = t;
        previous = value;
    }
    ts
}

pub fn split_cubic(segment: &Segment, t: f64) -> (Segment, Segment) {
    let q0 = lerp(segment.p0, segment.p1, t);
    let q1 = lerp(segment.p1, segment.p2, t);
    let q2 = lerp(segment.p2, segment.p3, t);
    let r0 = lerp(q0, q1, t);
    let r1 = lerp(q1, q2, t);
    let mut mid = lerp(r0, r1, t);
    mid.kind = PointKind::Smooth;
    let base = Segment {
        start_index: segment.start_index,
        end_index: segment.end_index,
        off_indices: [None, None],
        kind: SegmentKind::Cubic,
        p0: segment.p0,
        p1: q0,
        p2: r0,
        p3: mid,
    };
    let rest = Segment {
        start_index: segment.start_index,
        end_index: segment.end_index,
        off_indices: [None, None],
        kind: SegmentKind::Cubic,
        p0: mid,
        p1: r1,
        p2: q2,
        p3: segment.p3,
    };
    (base, rest)
}

/// Insert on-curve points at every curve extremum. Returns points added.
pub fn add_extrema(contour: &mut Contour) -> usize {
    add_curve_points(contour, extrema_ts)
}

/// Insert on-curve points at every curvature inflection. Returns points added.
pub fn add_inflections(contour: &mut Contour) -> usize {
    add_curve_points(contour, inflection_ts)
}

fn add_curve_points(contour: &mut Contour, ts_for_segment: fn(&Segment) -> Vec<f64>) -> usize {
    let segs = segments(contour);
    if segs.is_empty() {
        return 0;
    }
    let mut rebuilt: Vec<Point> = Vec::new();
    let mut added = 0usize;
    for segment in &segs {
        if rebuilt.is_empty() {
            rebuilt.push(segment.p0);
        }
        let wraps = segment.end_index == segs[0].start_index && contour.closed;
        if segment.kind == SegmentKind::Line {
            if !wraps {
                rebuilt.push(segment.p3);
            }
            continue;
        }
        let mut pieces: Vec<(Segment, f64, f64)> = vec![(*segment, 0.0, 1.0)];
        for t in ts_for_segment(segment) {
            if let Some(index) = pieces.iter().position(|(_, lo, hi)| t > *lo && t < *hi) {
                let (piece, lo, hi) = pieces[index];
                let local = (t - lo) / (hi - lo);
                if local > 0.001 && local < 0.999 {
                    let (left, right) = split_cubic(&piece, local);
                    pieces.splice(index..=index, [(left, lo, t), (right, t, hi)]);
                    added += 1;
                }
            }
        }
        let last = pieces.len() - 1;
        for (index, (piece, _, _)) in pieces.iter().enumerate() {
            rebuilt.push(piece.p1);
            rebuilt.push(piece.p2);
            if index < last || !wraps {
                rebuilt.push(piece.p3);
            }
        }
    }
    if added > 0 {
        contour.points = rebuilt;
    }
    added
}

#[derive(Clone, Debug, Serialize)]
pub struct TangentBreak {
    pub contour_index: usize,
    pub point_index: usize,
    pub angle_degrees: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct HandleRatio {
    pub contour_index: usize,
    pub point_index: usize,
    pub ratio: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CombSample {
    pub x: f64,
    pub y: f64,
    pub normal_x: f64,
    pub normal_y: f64,
    pub curvature: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct GlyphDiagnostics {
    pub extrema_count: usize,
    pub inflection_count: usize,
    pub tangent_breaks: Vec<TangentBreak>,
    pub handle_ratios: Vec<HandleRatio>,
    pub max_handle_ratio: f64,
    pub comb: Vec<CombSample>,
}

pub fn diagnostics(contours: &[Contour]) -> GlyphDiagnostics {
    let mut extrema_count = 0usize;
    let mut inflection_count = 0usize;
    let mut tangent_breaks = Vec::new();
    let mut handle_ratios = Vec::new();
    let mut comb = Vec::new();
    for (contour_index, contour) in contours.iter().enumerate() {
        for segment in segments(contour) {
            extrema_count += extrema_ts(&segment).len();
            inflection_count += inflection_ts(&segment).len();
            if segment.kind == SegmentKind::Line {
                continue;
            }
            for step in 0..=8 {
                let t = step as f64 / 8.0;
                let (x, y) = cubic_at(&segment, t);
                let (dx, dy) = derivative(&segment, t);
                let (ddx, ddy) = second_derivative(&segment, t);
                let speed2 = dx * dx + dy * dy;
                if speed2 < 1e-9 {
                    continue;
                }
                let curvature = (dx * ddy - dy * ddx) / speed2.powf(1.5);
                let speed = speed2.sqrt();
                comb.push(CombSample {
                    x,
                    y,
                    normal_x: -dy / speed,
                    normal_y: dx / speed,
                    curvature,
                });
            }
        }
        let points = &contour.points;
        let count = points.len();
        if count < 3 {
            continue;
        }
        for index in 0..count {
            let point = points[index];
            if !point.is_on_curve() {
                continue;
            }
            let prev = points[(index + count - 1) % count];
            let next = points[(index + 1) % count];
            let in_x = point.x - prev.x;
            let in_y = point.y - prev.y;
            let out_x = next.x - point.x;
            let out_y = next.y - point.y;
            let in_len = (in_x * in_x + in_y * in_y).sqrt();
            let out_len = (out_x * out_x + out_y * out_y).sqrt();
            if in_len < 1e-9 || out_len < 1e-9 {
                continue;
            }
            if !prev.is_on_curve() && !next.is_on_curve() {
                let ratio = if in_len > out_len {
                    in_len / out_len
                } else {
                    out_len / in_len
                };
                handle_ratios.push(HandleRatio {
                    contour_index,
                    point_index: index,
                    ratio,
                });
            }
            if point.kind == PointKind::Smooth || point.kind == PointKind::Tangent {
                let cos = ((in_x * out_x + in_y * out_y) / (in_len * out_len)).clamp(-1.0, 1.0);
                let angle = cos.acos().to_degrees();
                if angle > 5.0 {
                    tangent_breaks.push(TangentBreak {
                        contour_index,
                        point_index: index,
                        angle_degrees: angle,
                    });
                }
            }
        }
    }
    let max_handle_ratio = handle_ratios
        .iter()
        .map(|item| item.ratio)
        .fold(1.0f64, f64::max);
    GlyphDiagnostics {
        extrema_count,
        inflection_count,
        tangent_breaks,
        handle_ratios,
        max_handle_ratio,
        comb,
    }
}

pub type PointRef = (usize, usize);

fn selected_points(contours: &[Contour], refs: &[PointRef]) -> Vec<Point> {
    refs.iter()
        .filter_map(|(c, p)| {
            contours
                .get(*c)
                .and_then(|contour| contour.points.get(*p))
                .copied()
        })
        .collect()
}

pub fn selection_bounds(contours: &[Contour], refs: &[PointRef]) -> Option<(f64, f64, f64, f64)> {
    let points = selected_points(contours, refs);
    if points.is_empty() {
        return None;
    }
    let mut bounds = (points[0].x, points[0].y, points[0].x, points[0].y);
    for point in points {
        bounds.0 = bounds.0.min(point.x);
        bounds.1 = bounds.1.min(point.y);
        bounds.2 = bounds.2.max(point.x);
        bounds.3 = bounds.3.max(point.y);
    }
    Some(bounds)
}

/// Matrix [a, b, c, d, e, f]: x' = a*x + c*y + e, y' = b*x + d*y + f.
pub fn transform_points(contours: &mut [Contour], refs: &[PointRef], matrix: [f64; 6]) {
    for (c, p) in refs {
        if let Some(point) = contours
            .get_mut(*c)
            .and_then(|contour| contour.points.get_mut(*p))
        {
            let x = matrix[0] * point.x + matrix[2] * point.y + matrix[4];
            let y = matrix[1] * point.x + matrix[3] * point.y + matrix[5];
            point.x = x;
            point.y = y;
        }
    }
}

pub fn flip_points(contours: &mut [Contour], refs: &[PointRef], horizontal: bool) {
    if let Some((min_x, min_y, max_x, max_y)) = selection_bounds(contours, refs) {
        let matrix = if horizontal {
            [-1.0, 0.0, 0.0, 1.0, min_x + max_x, 0.0]
        } else {
            [1.0, 0.0, 0.0, -1.0, 0.0, min_y + max_y]
        };
        transform_points(contours, refs, matrix);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignMode {
    Left,
    CenterX,
    Right,
    Bottom,
    CenterY,
    Top,
}

pub fn align_points(contours: &mut [Contour], refs: &[PointRef], mode: AlignMode) {
    let Some((min_x, min_y, max_x, max_y)) = selection_bounds(contours, refs) else {
        return;
    };
    for (c, p) in refs {
        if let Some(point) = contours
            .get_mut(*c)
            .and_then(|contour| contour.points.get_mut(*p))
        {
            match mode {
                AlignMode::Left => point.x = min_x,
                AlignMode::CenterX => point.x = (min_x + max_x) / 2.0,
                AlignMode::Right => point.x = max_x,
                AlignMode::Bottom => point.y = min_y,
                AlignMode::CenterY => point.y = (min_y + max_y) / 2.0,
                AlignMode::Top => point.y = max_y,
            }
        }
    }
}

pub fn distribute_points(contours: &mut [Contour], refs: &[PointRef], horizontal: bool) {
    if refs.len() < 3 {
        return;
    }
    let mut sorted: Vec<PointRef> = refs.to_vec();
    sorted.sort_by(|a, b| {
        let pa = contours[a.0].points[a.1];
        let pb = contours[b.0].points[b.1];
        let (va, vb) = if horizontal {
            (pa.x, pb.x)
        } else {
            (pa.y, pb.y)
        };
        va.partial_cmp(&vb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let first = contours[sorted[0].0].points[sorted[0].1];
    let last_ref = sorted[sorted.len() - 1];
    let last = contours[last_ref.0].points[last_ref.1];
    let (start, end) = if horizontal {
        (first.x, last.x)
    } else {
        (first.y, last.y)
    };
    let step = (end - start) / (sorted.len() - 1) as f64;
    for (index, (c, p)) in sorted.iter().enumerate() {
        let value = start + step * index as f64;
        if horizontal {
            contours[*c].points[*p].x = value;
        } else {
            contours[*c].points[*p].y = value;
        }
    }
}

pub fn reverse_contour(contour: &mut Contour) {
    if contour.points.len() > 2 {
        contour.points[1..].reverse();
    }
}

pub fn rotate_start(contour: &mut Contour, point_index: usize) -> bool {
    if point_index >= contour.points.len() || !contour.points[point_index].is_on_curve() {
        return false;
    }
    contour.points.rotate_left(point_index);
    true
}

/// Convert an on-curve point. Smooth aligns both handles on one tangent
/// line preserving lengths. Tangent aligns only the outgoing handle to
/// the incoming direction, keeping its length.
pub fn set_point_kind(contour: &mut Contour, point_index: usize, kind: PointKind) -> bool {
    let count = contour.points.len();
    if point_index >= count || !contour.points[point_index].is_on_curve() {
        return false;
    }
    contour.points[point_index].kind = kind;
    if kind == PointKind::Corner || count < 3 {
        return true;
    }
    let point = contour.points[point_index];
    let prev_index = (point_index + count - 1) % count;
    let next_index = (point_index + 1) % count;
    let prev = contour.points[prev_index];
    let next = contour.points[next_index];
    if kind == PointKind::Tangent {
        let in_x = point.x - prev.x;
        let in_y = point.y - prev.y;
        let in_len = (in_x * in_x + in_y * in_y).sqrt();
        let out_len = ((next.x - point.x).powi(2) + (next.y - point.y).powi(2)).sqrt();
        if in_len > 1e-9 && !next.is_on_curve() {
            contour.points[next_index].x = point.x + in_x / in_len * out_len;
            contour.points[next_index].y = point.y + in_y / in_len * out_len;
        }
        return true;
    }
    let dir_x = next.x - prev.x;
    let dir_y = next.y - prev.y;
    let dir_len = (dir_x * dir_x + dir_y * dir_y).sqrt();
    if dir_len < 1e-9 {
        return true;
    }
    let (ux, uy) = (dir_x / dir_len, dir_y / dir_len);
    if !prev.is_on_curve() {
        let len = ((point.x - prev.x).powi(2) + (point.y - prev.y).powi(2)).sqrt();
        contour.points[prev_index].x = point.x - ux * len;
        contour.points[prev_index].y = point.y - uy * len;
    }
    if !next.is_on_curve() {
        let len = ((next.x - point.x).powi(2) + (next.y - point.y).powi(2)).sqrt();
        contour.points[next_index].x = point.x + ux * len;
        contour.points[next_index].y = point.y + uy * len;
    }
    true
}

/// Scale every handle length by factor. Factor above 1 loosens curves
/// (more tension toward handles), below 1 tightens toward the chord.
pub fn apply_tension(contours: &mut [Contour], factor: f64) {
    for contour in contours.iter_mut() {
        let segs = segments(contour);
        for segment in segs {
            if let Some(index) = segment.off_indices[0] {
                let handle = contour.points[index];
                contour.points[index].x = segment.p0.x + (handle.x - segment.p0.x) * factor;
                contour.points[index].y = segment.p0.y + (handle.y - segment.p0.y) * factor;
            }
            if segment.kind == SegmentKind::Cubic
                && let Some(index) = segment.off_indices[1]
            {
                let handle = contour.points[index];
                contour.points[index].x = segment.p3.x + (handle.x - segment.p3.x) * factor;
                contour.points[index].y = segment.p3.y + (handle.y - segment.p3.y) * factor;
            }
        }
    }
}

pub fn flatten(contour: &Contour, steps_per_segment: usize) -> Vec<[f64; 2]> {
    let mut polygon = Vec::new();
    for segment in segments(contour) {
        if segment.kind == SegmentKind::Line {
            polygon.push([segment.p0.x, segment.p0.y]);
        } else {
            for step in 0..steps_per_segment {
                let (x, y) = cubic_at(&segment, step as f64 / steps_per_segment as f64);
                polygon.push([x, y]);
            }
        }
    }
    polygon
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Subtract,
    Intersect,
    Divide,
}

/// Boolean on flattened contours (48 steps per curve segment). Result
/// contours are clean polygons with corner points. Divide returns the
/// subtracted remainder plus the intersection as separate contours.
pub fn boolean(subject: &[Contour], clip: &[Contour], op: BooleanOp) -> Vec<Contour> {
    let subj: Vec<Vec<[f64; 2]>> = subject.iter().map(|contour| flatten(contour, 48)).collect();
    let clip_shapes: Vec<Vec<[f64; 2]>> = clip.iter().map(|contour| flatten(contour, 48)).collect();
    let run = |rule: OverlayRule| -> Vec<Contour> {
        let shapes = subj.overlay(&clip_shapes, rule, FillRule::EvenOdd);
        let mut contours = Vec::new();
        for shape in shapes {
            for ring in shape {
                let mut points: Vec<Point> = ring
                    .iter()
                    .map(|xy| Point::new(xy[0], xy[1], PointKind::Corner))
                    .collect();
                if points.len() > 1 {
                    let first = points[0];
                    let last = points[points.len() - 1];
                    if (first.x - last.x).abs() < 1e-9 && (first.y - last.y).abs() < 1e-9 {
                        points.pop();
                    }
                }
                if points.len() >= 3 {
                    contours.push(Contour::new(points, true));
                }
            }
        }
        contours
    };
    match op {
        BooleanOp::Union => run(OverlayRule::Union),
        BooleanOp::Subtract => run(OverlayRule::Difference),
        BooleanOp::Intersect => run(OverlayRule::Intersect),
        BooleanOp::Divide => {
            let mut result = run(OverlayRule::Difference);
            result.extend(run(OverlayRule::Intersect));
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f64, y: f64, kind: PointKind) -> Point {
        Point::new(x, y, kind)
    }

    fn arch() -> Contour {
        Contour::new(
            vec![
                pt(0.0, 0.0, PointKind::Corner),
                pt(0.0, 300.0, PointKind::OffCurve),
                pt(300.0, 300.0, PointKind::OffCurve),
                pt(300.0, 0.0, PointKind::Corner),
                pt(300.0, -100.0, PointKind::Corner),
                pt(0.0, -100.0, PointKind::Corner),
            ],
            true,
        )
    }

    fn square(x: f64, y: f64, size: f64) -> Contour {
        Contour::new(
            vec![
                pt(x, y, PointKind::Corner),
                pt(x + size, y, PointKind::Corner),
                pt(x + size, y + size, PointKind::Corner),
                pt(x, y + size, PointKind::Corner),
            ],
            true,
        )
    }

    fn total_area(contours: &[Contour]) -> f64 {
        contours
            .iter()
            .map(|c| c.control_polygon_signed_area().abs())
            .sum()
    }

    #[test]
    fn extrema_found_and_inserted() {
        let contour = arch();
        let segs = segments(&contour);
        let ts = extrema_ts(&segs[0]);
        assert_eq!(ts.len(), 1);
        assert!((ts[0] - 0.5).abs() < 0.01);
        let mut edited = arch();
        let added = add_extrema(&mut edited);
        assert_eq!(added, 1);
        let top = edited
            .points
            .iter()
            .filter(|p| p.is_on_curve())
            .map(|p| p.y)
            .fold(0.0f64, f64::max);
        assert!((top - 225.0).abs() < 1.0);
    }

    #[test]
    fn inflection_found_on_s_curve() {
        let contour = Contour::new(
            vec![
                pt(0.0, 0.0, PointKind::Corner),
                pt(100.0, 200.0, PointKind::OffCurve),
                pt(200.0, -100.0, PointKind::OffCurve),
                pt(300.0, 300.0, PointKind::Corner),
                pt(300.0, -50.0, PointKind::Corner),
                pt(0.0, -50.0, PointKind::Corner),
            ],
            true,
        );
        let segs = segments(&contour);
        let ts = inflection_ts(&segs[0]);
        assert_eq!(ts.len(), 1);
        assert!(ts[0] > 0.2 && ts[0] < 0.8);
        let mut edited = contour;
        let added = add_inflections(&mut edited);
        assert_eq!(added, 1);
        assert_eq!(diagnostics(&[edited]).inflection_count, 0);
    }

    #[test]
    fn boolean_areas() {
        let a = vec![square(0.0, 0.0, 100.0)];
        let b = vec![square(50.0, 50.0, 100.0)];
        let union = boolean(&a, &b, BooleanOp::Union);
        assert!((total_area(&union) - 17500.0).abs() < 1.0);
        let subtract = boolean(&a, &b, BooleanOp::Subtract);
        assert!((total_area(&subtract) - 7500.0).abs() < 1.0);
        let intersect = boolean(&a, &b, BooleanOp::Intersect);
        assert!((total_area(&intersect) - 2500.0).abs() < 1.0);
        let divide = boolean(&a, &b, BooleanOp::Divide);
        assert!(divide.len() >= 2);
        assert!((total_area(&divide) - 10000.0).abs() < 1.0);
    }

    #[test]
    fn tension_scales_handles() {
        let mut contours = vec![arch()];
        apply_tension(&mut contours, 0.5);
        assert!((contours[0].points[1].y - 150.0).abs() < 0.001);
        assert!((contours[0].points[2].y - 150.0).abs() < 0.001);
        apply_tension(&mut contours, 2.0);
        assert!((contours[0].points[1].y - 300.0).abs() < 0.001);
    }

    #[test]
    fn align_distribute_reverse_start() {
        let mut contours = vec![square(0.0, 0.0, 100.0)];
        let refs = vec![(0, 0), (0, 1), (0, 2), (0, 3)];
        align_points(&mut contours, &refs, AlignMode::Top);
        assert!(contours[0].points.iter().all(|p| p.y == 100.0));
        let mut contours = vec![Contour::new(
            vec![
                pt(0.0, 0.0, PointKind::Corner),
                pt(30.0, 0.0, PointKind::Corner),
                pt(100.0, 0.0, PointKind::Corner),
            ],
            false,
        )];
        distribute_points(&mut contours, &refs[0..3], true);
        assert_eq!(contours[0].points[1].x, 50.0);
        let mut contour = square(0.0, 0.0, 100.0);
        let area = contour.control_polygon_signed_area();
        reverse_contour(&mut contour);
        assert_eq!(contour.control_polygon_signed_area(), -area);
        assert!(rotate_start(&mut contour, 2));
        assert_eq!(contour.points[0].x, 100.0);
    }

    #[test]
    fn smooth_conversion_and_diagnostics() {
        let mut contour = Contour::new(
            vec![
                pt(0.0, 0.0, PointKind::Corner),
                pt(50.0, 100.0, PointKind::OffCurve),
                pt(100.0, 100.0, PointKind::Corner),
                pt(150.0, 40.0, PointKind::OffCurve),
                pt(200.0, 0.0, PointKind::Corner),
                pt(200.0, -50.0, PointKind::Corner),
                pt(0.0, -50.0, PointKind::Corner),
            ],
            true,
        );
        assert!(set_point_kind(&mut contour, 2, PointKind::Smooth));
        let diag = diagnostics(&[contour]);
        assert_eq!(diag.tangent_breaks.len(), 0);
        assert!(diag.comb.len() > 8);
        assert!(diag.max_handle_ratio >= 1.0);
    }
}
