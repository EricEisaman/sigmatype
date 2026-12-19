//! Non-destructive Delta transforms with stem-width compensation.

use crate::{Contour, Point};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeltaKind {
    Scale,
    Rotate,
    Skew,
    Condense,
    Expand,
    OpticalOblique,
}

impl DeltaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scale => "scale",
            Self::Rotate => "rotate",
            Self::Skew => "skew",
            Self::Condense => "condense",
            Self::Expand => "expand",
            Self::OpticalOblique => "optical_oblique",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "scale" => Some(Self::Scale),
            "rotate" => Some(Self::Rotate),
            "skew" => Some(Self::Skew),
            "condense" => Some(Self::Condense),
            "expand" => Some(Self::Expand),
            "optical_oblique" | "optical-oblique" | "oblique" => Some(Self::OpticalOblique),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeltaLayer {
    pub id: u64,
    pub kind: DeltaKind,
    pub scale_x: f64,
    pub scale_y: f64,
    pub degrees: f64,
    pub skew_x_degrees: f64,
    pub skew_y_degrees: f64,
    pub stem_compensation: f64,
    pub horizontal_correction: f64,
    pub enabled: bool,
}

impl DeltaLayer {
    pub fn new(id: u64, kind: DeltaKind) -> Self {
        Self {
            id,
            kind,
            scale_x: 1.0,
            scale_y: 1.0,
            degrees: 0.0,
            skew_x_degrees: 0.0,
            skew_y_degrees: 0.0,
            stem_compensation: 1.0,
            horizontal_correction: 1.0,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let values = [
            self.scale_x,
            self.scale_y,
            self.degrees,
            self.skew_x_degrees,
            self.skew_y_degrees,
            self.stem_compensation,
            self.horizontal_correction,
        ];
        if !values.iter().all(|value| value.is_finite()) {
            return Err("Delta parameters must be finite".to_string());
        }
        if !(0.05..=10.0).contains(&self.scale_x) || !(0.05..=10.0).contains(&self.scale_y) {
            return Err("Delta scale must be between 0.05 and 10".to_string());
        }
        if !(-180.0..=180.0).contains(&self.degrees) {
            return Err("Delta rotation must be between -180 and 180 degrees".to_string());
        }
        if !(-60.0..=60.0).contains(&self.skew_x_degrees)
            || !(-60.0..=60.0).contains(&self.skew_y_degrees)
        {
            return Err("Delta skew must be between -60 and 60 degrees".to_string());
        }
        if !(0.0..=1.0).contains(&self.stem_compensation) {
            return Err("stem compensation must be between 0 and 1".to_string());
        }
        if !(0.0..=1.0).contains(&self.horizontal_correction) {
            return Err("horizontal stem correction must be between 0 and 1".to_string());
        }
        match self.kind {
            DeltaKind::Condense if self.scale_x > 1.0 => {
                Err("condense scale_x must be at most 1".to_string())
            }
            DeltaKind::Expand if self.scale_x < 1.0 => {
                Err("expand scale_x must be at least 1".to_string())
            }
            DeltaKind::OpticalOblique if !(-45.0..=45.0).contains(&self.degrees) => {
                Err("optical oblique angle must be between -45 and 45 degrees".to_string())
            }
            _ => Ok(()),
        }
    }

    fn matrix(&self) -> [f64; 4] {
        match self.kind {
            DeltaKind::Scale | DeltaKind::Condense | DeltaKind::Expand => {
                [self.scale_x, 0.0, 0.0, self.scale_y]
            }
            DeltaKind::Rotate => {
                let radians = self.degrees.to_radians();
                [radians.cos(), radians.sin(), -radians.sin(), radians.cos()]
            }
            DeltaKind::Skew => [
                1.0,
                self.skew_y_degrees.to_radians().tan(),
                self.skew_x_degrees.to_radians().tan(),
                1.0,
            ],
            DeltaKind::OpticalOblique => [1.0, 0.0, self.degrees.to_radians().tan(), 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StemMeasurements {
    pub vertical: Option<f64>,
    pub horizontal: Option<f64>,
    pub vertical_samples: usize,
    pub horizontal_samples: usize,
}

type FPoint = (f64, f64);

fn cubic(p0: FPoint, p1: FPoint, p2: FPoint, p3: FPoint, t: f64) -> FPoint {
    let u = 1.0 - t;
    (
        u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
        u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
    )
}

fn quadratic(p0: FPoint, p1: FPoint, p2: FPoint, t: f64) -> FPoint {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
        u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
    )
}

fn flatten_contour(contour: &Contour) -> Vec<FPoint> {
    if contour.points.is_empty() {
        return Vec::new();
    }
    let Some(first_on) = contour.points.iter().position(|point| point.is_on_curve()) else {
        return contour
            .points
            .iter()
            .map(|point| (point.x, point.y))
            .collect();
    };
    let mut rotated = contour.points.clone();
    rotated.rotate_left(first_on);
    let start = rotated[0];
    let mut sequence: Vec<Point> = rotated.iter().skip(1).copied().collect();
    if contour.closed {
        sequence.push(start);
    }
    let mut output = vec![(start.x, start.y)];
    let mut current = start;
    let mut pending: Vec<Point> = Vec::new();
    for point in sequence {
        if !point.is_on_curve() {
            pending.push(point);
            continue;
        }
        match pending.len() {
            0 => output.push((point.x, point.y)),
            1 => {
                let control = pending[0];
                for step in 1..=12 {
                    output.push(quadratic(
                        (current.x, current.y),
                        (control.x, control.y),
                        (point.x, point.y),
                        f64::from(step) / 12.0,
                    ));
                }
            }
            2 => {
                let control1 = pending[0];
                let control2 = pending[1];
                for step in 1..=16 {
                    output.push(cubic(
                        (current.x, current.y),
                        (control1.x, control1.y),
                        (control2.x, control2.y),
                        (point.x, point.y),
                        f64::from(step) / 16.0,
                    ));
                }
            }
            _ => {
                for control in &pending {
                    output.push((control.x, control.y));
                }
                output.push((point.x, point.y));
            }
        }
        current = point;
        pending.clear();
    }
    output.dedup_by(|a, b| (a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001);
    if output.len() > 1 {
        let first = output[0];
        let last = output[output.len() - 1];
        if (first.0 - last.0).abs() < 0.001 && (first.1 - last.1).abs() < 0.001 {
            output.pop();
        }
    }
    output
}

fn closed_polygons(contours: &[Contour]) -> Vec<Vec<FPoint>> {
    contours
        .iter()
        .filter(|contour| contour.closed && contour.points.len() >= 3)
        .map(flatten_contour)
        .filter(|polygon| polygon.len() >= 3)
        .collect()
}

fn polygon_bounds(polygons: &[Vec<FPoint>]) -> Option<(f64, f64, f64, f64)> {
    let mut bounds: Option<(f64, f64, f64, f64)> = None;
    for polygon in polygons {
        for point in polygon {
            bounds = Some(match bounds {
                None => (point.0, point.1, point.0, point.1),
                Some(current) => (
                    current.0.min(point.0),
                    current.1.min(point.1),
                    current.2.max(point.0),
                    current.3.max(point.1),
                ),
            });
        }
    }
    bounds
}

fn intervals_at_y(polygons: &[Vec<FPoint>], y: f64) -> Vec<f64> {
    let mut crossings = Vec::new();
    for polygon in polygons {
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                let t = (y - a.1) / (b.1 - a.1);
                crossings.push(a.0 + t * (b.0 - a.0));
            }
        }
    }
    crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    crossings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| pair[1] - pair[0])
        .filter(|width| *width > 0.0)
        .collect()
}

fn intervals_at_x(polygons: &[Vec<FPoint>], x: f64) -> Vec<f64> {
    let mut crossings = Vec::new();
    for polygon in polygons {
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            if (a.0 <= x && b.0 > x) || (b.0 <= x && a.0 > x) {
                let t = (x - a.0) / (b.0 - a.0);
                crossings.push(a.1 + t * (b.1 - a.1));
            }
        }
    }
    crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    crossings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| pair[1] - pair[0])
        .filter(|height| *height > 0.0)
        .collect()
}

fn clustered_median(mut candidates: Vec<f64>, cap: f64) -> (Option<f64>, usize) {
    candidates.retain(|value| value.is_finite() && *value >= 4.0 && *value <= cap);
    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if candidates.is_empty() {
        return (None, 0);
    }
    let mut best_start = 0;
    let mut best_end = 1;
    for start in 0..candidates.len() {
        let limit = candidates[start] + (candidates[start] * 0.14).max(14.0);
        let mut end = start + 1;
        while end < candidates.len() && candidates[end] <= limit {
            end += 1;
        }
        if end - start > best_end - best_start {
            best_start = start;
            best_end = end;
        }
    }
    let cluster = &candidates[best_start..best_end];
    let middle = cluster.len() / 2;
    let median = if cluster.len().is_multiple_of(2) {
        (cluster[middle - 1] + cluster[middle]) / 2.0
    } else {
        cluster[middle]
    };
    (Some(median), cluster.len())
}

pub fn measure_stems(contours: &[Contour]) -> StemMeasurements {
    let polygons = closed_polygons(contours);
    let Some(bounds) = polygon_bounds(&polygons) else {
        return StemMeasurements::default();
    };
    let width = (bounds.2 - bounds.0).max(1.0);
    let height = (bounds.3 - bounds.1).max(1.0);
    let mut vertical_candidates = Vec::new();
    let mut horizontal_candidates = Vec::new();
    for step in 3..=17 {
        let fraction = f64::from(step) / 20.0;
        vertical_candidates.extend(intervals_at_y(&polygons, bounds.1 + height * fraction));
        horizontal_candidates.extend(intervals_at_x(&polygons, bounds.0 + width * fraction));
    }
    let (vertical, vertical_samples) =
        clustered_median(vertical_candidates, (width * 0.45).max(80.0));
    let (horizontal, horizontal_samples) =
        clustered_median(horizontal_candidates, (height * 0.45).max(80.0));
    StemMeasurements {
        vertical,
        horizontal,
        vertical_samples,
        horizontal_samples,
    }
}

fn point_in_filled(point: FPoint, polygons: &[Vec<FPoint>]) -> bool {
    let mut inside = false;
    for polygon in polygons {
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            if (a.1 > point.1) != (b.1 > point.1) {
                let crossing_x = a.0 + (point.1 - a.1) * (b.0 - a.0) / (b.1 - a.1);
                if point.0 < crossing_x {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

fn outward_normal(contour: &Contour, index: usize, polygons: &[Vec<FPoint>]) -> FPoint {
    let count = contour.points.len();
    if count < 2 {
        return (0.0, 0.0);
    }
    let point = contour.points[index];
    let previous = if contour.closed {
        contour.points[(index + count - 1) % count]
    } else if index == 0 {
        point
    } else {
        contour.points[index - 1]
    };
    let next = if contour.closed {
        contour.points[(index + 1) % count]
    } else if index + 1 >= count {
        point
    } else {
        contour.points[index + 1]
    };
    let tangent = (next.x - previous.x, next.y - previous.y);
    let length = tangent.0.hypot(tangent.1);
    if length < 0.001 {
        return (0.0, 0.0);
    }
    let candidate = (tangent.1 / length, -tangent.0 / length);
    let epsilon = 1.5;
    let candidate_inside = point_in_filled(
        (
            point.x + candidate.0 * epsilon,
            point.y + candidate.1 * epsilon,
        ),
        polygons,
    );
    let opposite_inside = point_in_filled(
        (
            point.x - candidate.0 * epsilon,
            point.y - candidate.1 * epsilon,
        ),
        polygons,
    );
    if candidate_inside && !opposite_inside {
        (-candidate.0, -candidate.1)
    } else if (opposite_inside && !candidate_inside) || contour.control_polygon_signed_area() >= 0.0
    {
        candidate
    } else {
        (-candidate.0, -candidate.1)
    }
}

fn contour_bounds(contours: &[Contour]) -> Option<(f64, f64, f64, f64)> {
    let mut bounds: Option<(f64, f64, f64, f64)> = None;
    for contour in contours {
        for point in &contour.points {
            bounds = Some(match bounds {
                None => (point.x, point.y, point.x, point.y),
                Some(current) => (
                    current.0.min(point.x),
                    current.1.min(point.y),
                    current.2.max(point.x),
                    current.3.max(point.y),
                ),
            });
        }
    }
    bounds
}

fn unit(vector: FPoint) -> FPoint {
    let length = vector.0.hypot(vector.1);
    if length < 0.001 {
        (0.0, 0.0)
    } else {
        (vector.0 / length, vector.1 / length)
    }
}

fn sharpened(dot: f64) -> f64 {
    dot.signum() * dot.abs().min(1.0).powf(0.65)
}

pub fn apply_delta_layer(contours: &[Contour], layer: &DeltaLayer) -> Result<Vec<Contour>, String> {
    layer.validate()?;
    if !layer.enabled || contours.is_empty() {
        return Ok(contours.to_vec());
    }
    let Some(bounds) = contour_bounds(contours) else {
        return Ok(contours.to_vec());
    };
    let center = ((bounds.0 + bounds.2) / 2.0, (bounds.1 + bounds.3) / 2.0);
    let [a, b, c, d] = layer.matrix();
    let determinant = a * d - b * c;
    if determinant.abs() < 0.001 {
        return Err("Delta transform collapses the outline".to_string());
    }
    let stems = measure_stems(contours);
    let vertical_factor = determinant.abs() / c.hypot(d).max(0.001);
    let horizontal_factor = determinant.abs() / a.hypot(b).max(0.001);
    let compensation = layer.stem_compensation;
    let desired_vertical = 1.0 + (vertical_factor - 1.0) * (1.0 - compensation);
    let mut desired_horizontal = 1.0 + (horizontal_factor - 1.0) * (1.0 - compensation);
    if layer.kind == DeltaKind::OpticalOblique {
        let correction_factor =
            1.0 - layer.horizontal_correction * (1.0 - layer.degrees.to_radians().cos());
        desired_horizontal *= correction_factor;
    }
    let vertical_deficit = stems
        .vertical
        .map(|stem| stem * (desired_vertical - vertical_factor))
        .unwrap_or(0.0);
    let horizontal_deficit = stems
        .horizontal
        .map(|stem| stem * (desired_horizontal - horizontal_factor))
        .unwrap_or(0.0);

    let mut vertical_axis = unit((d, -c));
    if vertical_axis.0 < 0.0 {
        vertical_axis = (-vertical_axis.0, -vertical_axis.1);
    }
    let mut horizontal_axis = unit((-b, a));
    if horizontal_axis.1 < 0.0 {
        horizontal_axis = (-horizontal_axis.0, -horizontal_axis.1);
    }
    let polygons = closed_polygons(contours);

    let mut output = contours.to_vec();
    for (contour_index, contour) in contours.iter().enumerate() {
        for (point_index, point) in contour.points.iter().enumerate() {
            let local = (point.x - center.0, point.y - center.1);
            let mut transformed = (
                center.0 + a * local.0 + c * local.1,
                center.1 + b * local.0 + d * local.1,
            );
            if vertical_deficit.abs() > 0.001 || horizontal_deficit.abs() > 0.001 {
                let normal = outward_normal(contour, point_index, &polygons);
                let transformed_normal =
                    unit((d * normal.0 - b * normal.1, -c * normal.0 + a * normal.1));
                let vertical_dot =
                    transformed_normal.0 * vertical_axis.0 + transformed_normal.1 * vertical_axis.1;
                let horizontal_dot = transformed_normal.0 * horizontal_axis.0
                    + transformed_normal.1 * horizontal_axis.1;
                transformed.0 += vertical_axis.0 * vertical_deficit / 2.0 * sharpened(vertical_dot)
                    + horizontal_axis.0 * horizontal_deficit / 2.0 * sharpened(horizontal_dot);
                transformed.1 += vertical_axis.1 * vertical_deficit / 2.0 * sharpened(vertical_dot)
                    + horizontal_axis.1 * horizontal_deficit / 2.0 * sharpened(horizontal_dot);
            }
            if !transformed.0.is_finite() || !transformed.1.is_finite() {
                return Err("Delta transform produced a non-finite point".to_string());
            }
            output[contour_index].points[point_index].x = transformed.0;
            output[contour_index].points[point_index].y = transformed.1;
        }
    }
    Ok(output)
}

pub fn apply_delta_stack(
    contours: &[Contour],
    layers: &[DeltaLayer],
) -> Result<Vec<Contour>, String> {
    let mut current = contours.to_vec();
    for layer in layers {
        current = apply_delta_layer(&current, layer)?;
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PointKind;

    fn rectangle(x_min: f64, y_min: f64, x_max: f64, y_max: f64) -> Contour {
        Contour::new(
            vec![
                Point::new(x_min, y_min, PointKind::Corner),
                Point::new(x_max, y_min, PointKind::Corner),
                Point::new(x_max, y_max, PointKind::Corner),
                Point::new(x_min, y_max, PointKind::Corner),
            ],
            true,
        )
    }

    fn h_glyph() -> Vec<Contour> {
        vec![Contour::new(
            vec![
                Point::new(0.0, 0.0, PointKind::Corner),
                Point::new(100.0, 0.0, PointKind::Corner),
                Point::new(100.0, 300.0, PointKind::Corner),
                Point::new(400.0, 300.0, PointKind::Corner),
                Point::new(400.0, 0.0, PointKind::Corner),
                Point::new(500.0, 0.0, PointKind::Corner),
                Point::new(500.0, 700.0, PointKind::Corner),
                Point::new(400.0, 700.0, PointKind::Corner),
                Point::new(400.0, 400.0, PointKind::Corner),
                Point::new(100.0, 400.0, PointKind::Corner),
                Point::new(100.0, 700.0, PointKind::Corner),
                Point::new(0.0, 700.0, PointKind::Corner),
            ],
            true,
        )]
    }

    fn bounds_width(contours: &[Contour]) -> f64 {
        let bounds = contour_bounds(contours).expect("bounds");
        bounds.2 - bounds.0
    }

    #[test]
    fn measures_h_stems() {
        let stems = measure_stems(&h_glyph());
        assert!((stems.vertical.expect("vertical") - 100.0).abs() < 1.0);
        assert!((stems.horizontal.expect("horizontal") - 100.0).abs() < 1.0);
        assert!(stems.vertical_samples > 0);
        assert!(stems.horizontal_samples > 0);
    }

    #[test]
    fn condense_compensation_preserves_stem() {
        let source = h_glyph();
        let mut plain = DeltaLayer::new(1, DeltaKind::Condense);
        plain.scale_x = 0.8;
        plain.stem_compensation = 0.0;
        let plain_result = apply_delta_layer(&source, &plain).expect("plain condense");
        assert!((measure_stems(&plain_result).vertical.expect("stem") - 80.0).abs() < 2.0);
        assert!((bounds_width(&plain_result) - 400.0).abs() < 1.0);

        let mut compensated = plain;
        compensated.stem_compensation = 1.0;
        let result = apply_delta_layer(&source, &compensated).expect("compensated condense");
        assert!((measure_stems(&result).vertical.expect("stem") - 100.0).abs() < 3.0);
        assert!((bounds_width(&result) - 420.0).abs() < 3.0);
        assert_eq!(source, h_glyph());
    }

    #[test]
    fn expand_compensation_preserves_stem() {
        let mut layer = DeltaLayer::new(1, DeltaKind::Expand);
        layer.scale_x = 1.25;
        let result = apply_delta_layer(&h_glyph(), &layer).expect("expand");
        assert!((measure_stems(&result).vertical.expect("stem") - 100.0).abs() < 3.0);
        assert!(bounds_width(&result) > 580.0);
    }

    #[test]
    fn optical_oblique_corrects_horizontal_stem() {
        let mut layer = DeltaLayer::new(1, DeltaKind::OpticalOblique);
        layer.degrees = 12.0;
        layer.stem_compensation = 1.0;
        layer.horizontal_correction = 1.0;
        let result = apply_delta_layer(&h_glyph(), &layer).expect("oblique");
        let stems = measure_stems(&result);
        assert!(stems.horizontal.expect("horizontal") < 99.0);
        assert!(stems.vertical.expect("vertical") > 100.0);
    }

    #[test]
    fn stack_is_deterministic_and_disabled_layer_is_identity() {
        let source = vec![rectangle(100.0, 0.0, 200.0, 700.0)];
        let mut rotate = DeltaLayer::new(1, DeltaKind::Rotate);
        rotate.degrees = 15.0;
        rotate.enabled = false;
        assert_eq!(
            apply_delta_stack(&source, &[rotate]).expect("disabled"),
            source
        );
        rotate.enabled = true;
        let first = apply_delta_stack(&source, &[rotate]).expect("first");
        let second = apply_delta_stack(&source, &[rotate]).expect("second");
        assert_eq!(first, second);
    }

    #[test]
    fn rejects_invalid_layers() {
        let mut layer = DeltaLayer::new(1, DeltaKind::Condense);
        layer.scale_x = 1.2;
        assert!(layer.validate().is_err());
        layer.scale_x = 0.8;
        layer.stem_compensation = 2.0;
        assert!(layer.validate().is_err());
    }
}
