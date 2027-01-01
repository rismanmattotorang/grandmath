//! Points, transforms and outlines in milli-units, before anything reaches GPUI.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
}

impl Vector {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    pub fn towards(self, other: Self, share: f32) -> Self {
        Self::new(
            self.x + (other.x - self.x) * share,
            self.y + (other.y - self.y) * share,
        )
    }
}

/// Maps `(x, y)` to `(a x + c y + e, b x + d y + f)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        e: 0.,
        f: 0.,
    };

    /// Scales, then turns clockwise on the screen, then moves.
    pub fn place(at: Vector, degrees: f32, scale: f32) -> Self {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        Self {
            a: cosine * scale,
            b: sine * scale,
            c: -sine * scale,
            d: cosine * scale,
            e: at.x,
            f: at.y,
        }
    }

    pub fn apply(&self, point: Vector) -> Vector {
        Vector::new(
            self.a * point.x + self.c * point.y + self.e,
            self.b * point.x + self.d * point.y + self.f,
        )
    }

    /// The transform that applies `inner` first and then `self`.
    pub fn after(&self, inner: &Self) -> Self {
        let origin = self.apply(Vector::new(inner.e, inner.f));
        Self {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: origin.x,
            f: origin.y,
        }
    }

    /// How much lengths grow. Every transform in a scene scales both axes alike.
    pub fn scale(&self) -> f32 {
        self.a.hypot(self.b)
    }

    pub fn is_turned(&self) -> bool {
        self.b.abs() > 1e-4 * self.scale()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move(Vector),
    Line(Vector),
    Quadratic(Vector, Vector),
    Cubic(Vector, Vector, Vector),
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline(pub Vec<Segment>);

const CIRCLE_SIDES: usize = 128;

impl Outline {
    pub fn polyline(points: &[Vector], closed: bool) -> Self {
        let mut segments: Vec<Segment> = points
            .iter()
            .enumerate()
            .map(|(index, point)| match index {
                0 => Segment::Move(*point),
                _ => Segment::Line(*point),
            })
            .collect();
        if closed && !segments.is_empty() {
            segments.push(Segment::Close);
        }
        Self(segments)
    }

    /// Starts at the top left corner and runs clockwise.
    pub fn rectangle(width: f32, height: f32) -> Self {
        Self::polyline(
            &[
                Vector::new(0., 0.),
                Vector::new(width, 0.),
                Vector::new(width, height),
                Vector::new(0., height),
            ],
            true,
        )
    }

    /// Starts on the right and runs clockwise.
    pub fn circle(radius: f32) -> Self {
        // The usual four cubic arcs; the error is under 0.03 % of the radius.
        let handle = radius * 0.552_284_8;
        let at = Vector::new;
        Self(vec![
            Segment::Move(at(radius, 0.)),
            Segment::Cubic(at(radius, handle), at(handle, radius), at(0., radius)),
            Segment::Cubic(at(-handle, radius), at(-radius, handle), at(-radius, 0.)),
            Segment::Cubic(at(-radius, -handle), at(-handle, -radius), at(0., -radius)),
            Segment::Cubic(at(handle, -radius), at(radius, -handle), at(radius, 0.)),
            Segment::Close,
        ])
    }

    pub fn transformed(&self, by: &Affine) -> Self {
        Self(
            self.0
                .iter()
                .map(|segment| match *segment {
                    Segment::Move(to) => Segment::Move(by.apply(to)),
                    Segment::Line(to) => Segment::Line(by.apply(to)),
                    Segment::Quadratic(control, to) => {
                        Segment::Quadratic(by.apply(control), by.apply(to))
                    }
                    Segment::Cubic(first, second, to) => {
                        Segment::Cubic(by.apply(first), by.apply(second), by.apply(to))
                    }
                    Segment::Close => Segment::Close,
                })
                .collect(),
        )
    }

    /// The corners of the first contour, with curves cut into short lines.
    pub fn corners(&self) -> Vec<Vector> {
        let mut corners: Vec<Vector> = Vec::new();
        let steps = CIRCLE_SIDES / 4;
        for segment in &self.0 {
            let from = corners.last().copied().unwrap_or_default();
            match *segment {
                Segment::Move(to) => {
                    if !corners.is_empty() {
                        break;
                    }
                    corners.push(to);
                }
                Segment::Line(to) => corners.push(to),
                Segment::Quadratic(control, to) => corners.extend((1..=steps).map(|step| {
                    let t = step as f32 / steps as f32;
                    from.towards(control, t).towards(control.towards(to, t), t)
                })),
                Segment::Cubic(first, second, to) => corners.extend((1..=steps).map(|step| {
                    let t = step as f32 / steps as f32;
                    let middle = first.towards(second, t);
                    from.towards(first, t)
                        .towards(middle, t)
                        .towards(middle.towards(second.towards(to, t), t), t)
                })),
                Segment::Close => {
                    if let Some(first) = corners.first().copied() {
                        corners.push(first);
                    }
                    break;
                }
            }
        }
        corners
    }

    /// The first `share` of the outline, by length.
    pub fn first(&self, share: f32) -> Self {
        if share >= 1. {
            return self.clone();
        }
        if share <= 0. {
            return Self::default();
        }
        let corners = self.corners();
        let length: f32 = corners
            .windows(2)
            .map(|side| side[0].distance(side[1]))
            .sum();
        let mut left = length * share;
        let mut kept: Vec<Vector> = corners.first().copied().into_iter().collect();
        for side in corners.windows(2) {
            let side_length = side[0].distance(side[1]);
            if side_length >= left {
                if side_length > 0. {
                    kept.push(side[0].towards(side[1], left / side_length));
                }
                break;
            }
            left -= side_length;
            kept.push(side[1]);
        }
        Self::polyline(&kept, false)
    }
}

/// Where the line from `from` to `to` leaves the closed polygon around `from`. Without a
/// crossing the line starts at `from`.
pub fn leave(polygon: &[Vector], from: Vector, to: Vector) -> Vector {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let farthest = polygon
        .windows(2)
        .filter_map(|side| {
            let (sx, sy) = (side[1].x - side[0].x, side[1].y - side[0].y);
            let cross = dx * sy - dy * sx;
            if cross.abs() < f32::EPSILON {
                return None;
            }
            let (ox, oy) = (side[0].x - from.x, side[0].y - from.y);
            let along = (ox * sy - oy * sx) / cross;
            let across = (ox * dy - oy * dx) / cross;
            ((0. ..=1.).contains(&along) && (0. ..=1.).contains(&across)).then_some(along)
        })
        .fold(0., f32::max);
    from.towards(to, farthest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: Vector, expected: Vector) {
        assert!(
            found.distance(expected) < 0.01,
            "{found:?} is not {expected:?}"
        );
    }

    #[test]
    fn a_child_is_placed_inside_its_parent() {
        let parent = Affine::place(Vector::new(100., 50.), 90., 2.);
        let child = Affine::place(Vector::new(10., 0.), 0., 1.);
        // Ten to the right, turned to point down and doubled.
        close(
            parent.after(&child).apply(Vector::default()),
            Vector::new(100., 70.),
        );
        assert!((parent.after(&child).scale() - 2.).abs() < 1e-5);
    }

    #[test]
    fn half_a_rectangle_ends_at_the_opposite_corner() {
        let half = Outline::rectangle(30., 10.).first(0.5);
        close(*half.corners().last().unwrap(), Vector::new(30., 10.));
        assert_eq!(Outline::rectangle(30., 10.).first(0.), Outline::default());
    }

    #[test]
    fn a_quarter_of_a_circle_ends_below_the_centre() {
        let quarter = Outline::circle(100.).first(0.25);
        close(*quarter.corners().last().unwrap(), Vector::new(0., 100.));
    }

    #[test]
    fn an_arrow_starts_at_the_edge_of_its_shape() {
        let square = Outline::rectangle(10., 10.).corners();
        let centre = Vector::new(5., 5.);
        close(
            leave(&square, centre, Vector::new(50., 5.)),
            Vector::new(10., 5.),
        );
        close(leave(&[], centre, Vector::new(50., 5.)), centre);
    }
}
