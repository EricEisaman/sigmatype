//! SigmaType sigma-geom: Paths, Bezier curves, booleans, fitting, and offsets.

use serde::{Deserialize, Serialize};

pub mod delta;
pub mod vector;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointKind {
    Corner,
    Smooth,
    Tangent,
    OffCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub kind: PointKind,
}

impl Point {
    pub fn new(x: f64, y: f64, kind: PointKind) -> Self {
        Self { x, y, kind }
    }

    pub fn is_on_curve(&self) -> bool {
        self.kind != PointKind::OffCurve
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winding {
    Clockwise,
    CounterClockwise,
    Degenerate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contour {
    pub points: Vec<Point>,
    pub closed: bool,
}

impl Contour {
    pub fn new(points: Vec<Point>, closed: bool) -> Self {
        Self { points, closed }
    }

    pub fn control_polygon_signed_area(&self) -> f64 {
        if self.points.len() < 3 {
            return 0.0;
        }
        let mut twice_area = 0.0;
        for index in 0..self.points.len() {
            let point = self.points[index];
            let next = self.points[(index + 1) % self.points.len()];
            twice_area += point.x * next.y - next.x * point.y;
        }
        twice_area / 2.0
    }

    pub fn control_polygon_winding(&self) -> Winding {
        let area = self.control_polygon_signed_area();
        if area > 0.0 {
            Winding::CounterClockwise
        } else if area < 0.0 {
            Winding::Clockwise
        } else {
            Winding::Degenerate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(reverse: bool) -> Contour {
        let mut points = vec![
            Point::new(0.0, 0.0, PointKind::Corner),
            Point::new(10.0, 0.0, PointKind::Corner),
            Point::new(10.0, 10.0, PointKind::Corner),
            Point::new(0.0, 10.0, PointKind::Corner),
        ];
        if reverse {
            points.reverse();
        }
        Contour::new(points, true)
    }

    #[test]
    fn winding_follows_point_order() {
        assert_eq!(square(false).control_polygon_signed_area(), 100.0);
        assert_eq!(
            square(false).control_polygon_winding(),
            Winding::CounterClockwise
        );
        assert_eq!(square(true).control_polygon_winding(), Winding::Clockwise);
    }
}
