//! Integer contact volumes: up to three capsules on a body's facing axis (ADR-0044).

use crate::movement::facing_axes;
use crate::{Facing, Position};

/// The most capsules one body may combine (a colossal's tail, trunk and neck).
pub const MAX_CAPSULES: usize = 3;
const UNIT: i64 = 1_000;

/// One capsule: the segment from `from_cm` to `to_cm` along the facing axis (negative is
/// behind the body's origin), swept by `radius_cm`. A circle has `from_cm == to_cm == 0`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Capsule {
    pub radius_cm: i32,
    pub from_cm: i32,
    pub to_cm: i32,
}

/// A body's horizontal contact volume, independent of its navigation footprint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyShape {
    capsules: [Capsule; MAX_CAPSULES],
    count: u8,
}

impl BodyShape {
    /// A circle around the origin.
    pub const fn circle(radius_cm: i32) -> Self {
        let capsule = Capsule {
            radius_cm,
            from_cm: 0,
            to_cm: 0,
        };
        Self {
            capsules: [capsule; MAX_CAPSULES],
            count: 1,
        }
    }

    /// One to `MAX_CAPSULES` capsules with positive radii and ordered ends.
    pub fn new(capsules: &[Capsule]) -> Option<Self> {
        if capsules.is_empty()
            || capsules.len() > MAX_CAPSULES
            || capsules
                .iter()
                .any(|capsule| capsule.radius_cm <= 0 || capsule.from_cm > capsule.to_cm)
        {
            return None;
        }
        let mut shape = Self::circle(capsules[0].radius_cm);
        shape.capsules[..capsules.len()].copy_from_slice(capsules);
        shape.count = capsules.len() as u8;
        Some(shape)
    }

    pub fn capsules(&self) -> &[Capsule] {
        &self.capsules[..usize::from(self.count)]
    }

    /// The farthest point of the volume from the origin.
    pub fn reach_cm(&self) -> i32 {
        self.capsules()
            .iter()
            .map(|c| c.from_cm.abs().max(c.to_cm.abs()) + c.radius_cm)
            .max()
            .unwrap_or(0)
    }

    /// The thinnest capsule; a step longer than two of these could skip over a body.
    pub fn min_radius_cm(&self) -> i32 {
        self.capsules()
            .iter()
            .map(|c| c.radius_cm)
            .min()
            .unwrap_or(1)
    }

    /// The volume at a pose in world centimetres.
    pub fn placed(&self, position: Position, facing: Facing) -> PlacedBody {
        let ((fx, fz), _) = facing_axes(facing);
        let (x, z) = (i64::from(position.x_cm), i64::from(position.z_cm));
        let at = |offset: i32| {
            let offset = i64::from(offset);
            (x + fx * offset / UNIT, z + fz * offset / UNIT)
        };
        let mut segments = [Segment::default(); MAX_CAPSULES];
        for (segment, capsule) in segments.iter_mut().zip(self.capsules()) {
            *segment = Segment {
                a: at(capsule.from_cm),
                b: at(capsule.to_cm),
                radius: i64::from(capsule.radius_cm),
            };
        }
        PlacedBody {
            segments,
            count: self.count,
        }
    }
}

/// A capsule placed in the world.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Segment {
    pub a: (i64, i64),
    pub b: (i64, i64),
    pub radius: i64,
}

impl Segment {
    /// Distance from `p` to this capsule's surface; negative inside it.
    pub fn surface_distance(&self, p: (i64, i64)) -> i64 {
        let closest = closest_on(self, p);
        squared(p.0 - closest.0, p.1 - closest.1).isqrt() - self.radius
    }
}

/// An axis-aligned box in world centimetres (inclusive).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    pub min_x: i64,
    pub min_z: i64,
    pub max_x: i64,
    pub max_z: i64,
}

impl Bounds {
    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_z: self.min_z.min(other.min_z),
            max_x: self.max_x.max(other.max_x),
            max_z: self.max_z.max(other.max_z),
        }
    }

    pub fn grown(self, by: i64) -> Self {
        Self {
            min_x: self.min_x - by,
            min_z: self.min_z - by,
            max_x: self.max_x + by,
            max_z: self.max_z + by,
        }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && other.min_x <= self.max_x
            && self.min_z <= other.max_z
            && other.min_z <= self.max_z
    }
}

/// A body's capsules at one pose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlacedBody {
    segments: [Segment; MAX_CAPSULES],
    count: u8,
}

impl PlacedBody {
    pub fn segments(&self) -> &[Segment] {
        &self.segments[..usize::from(self.count)]
    }

    pub fn translated(mut self, dx: i64, dz: i64) -> Self {
        for segment in &mut self.segments[..usize::from(self.count)] {
            segment.a = (segment.a.0 + dx, segment.a.1 + dz);
            segment.b = (segment.b.0 + dx, segment.b.1 + dz);
        }
        self
    }

    pub fn bounds(&self) -> Bounds {
        let mut bounds = None::<Bounds>;
        for segment in self.segments() {
            let piece = Bounds {
                min_x: segment.a.0.min(segment.b.0) - segment.radius,
                min_z: segment.a.1.min(segment.b.1) - segment.radius,
                max_x: segment.a.0.max(segment.b.0) + segment.radius,
                max_z: segment.a.1.max(segment.b.1) + segment.radius,
            };
            bounds = Some(bounds.map_or(piece, |known| known.union(piece)));
        }
        bounds.unwrap_or(Bounds {
            min_x: 0,
            min_z: 0,
            max_x: 0,
            max_z: 0,
        })
    }
}

/// The surface gap between two bodies, negative when they overlap, and the unit direction
/// (scaled to 1000) that moves `a` away from `b`; `None` when the centrelines touch exactly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Separation {
    pub gap_cm: i64,
    pub normal: Option<(i64, i64)>,
}

/// The deepest pair of capsules decides the bodies' separation.
pub fn separation(a: &PlacedBody, b: &PlacedBody) -> Separation {
    let mut deepest: Option<Separation> = None;
    for s in a.segments() {
        for t in b.segments() {
            let gap = segment_separation(s, t);
            if deepest.is_none_or(|known| gap.gap_cm < known.gap_cm) {
                deepest = Some(gap);
            }
        }
    }
    deepest.unwrap_or(Separation {
        gap_cm: i64::MAX,
        normal: None,
    })
}

fn segment_separation(s: &Segment, t: &Segment) -> Separation {
    let radii = s.radius + t.radius;
    if crosses(s, t) {
        let (overlap, normal) = crossing_translation(s, t);
        return Separation {
            gap_cm: -(overlap + radii),
            normal: Some(normal),
        };
    }
    let candidates = [
        (s.a, closest_on(t, s.a)),
        (s.b, closest_on(t, s.b)),
        (closest_on(s, t.a), t.a),
        (closest_on(s, t.b), t.b),
    ];
    let (p, q) = candidates
        .into_iter()
        .min_by_key(|(p, q)| squared(p.0 - q.0, p.1 - q.1))
        .unwrap_or((s.a, t.a));
    let (dx, dz) = (p.0 - q.0, p.1 - q.1);
    let distance = squared(dx, dz).isqrt();
    Separation {
        gap_cm: distance - radii,
        normal: unit(dx, dz),
    }
}

/// The closest point of a segment to `p`.
fn closest_on(segment: &Segment, p: (i64, i64)) -> (i64, i64) {
    let (dx, dz) = (segment.b.0 - segment.a.0, segment.b.1 - segment.a.1);
    let length = squared(dx, dz);
    if length == 0 {
        return segment.a;
    }
    let along = (p.0 - segment.a.0) * dx + (p.1 - segment.a.1) * dz;
    if along <= 0 {
        segment.a
    } else if along >= length {
        segment.b
    } else {
        (
            segment.a.0 + dx * along / length,
            segment.a.1 + dz * along / length,
        )
    }
}

fn orientation(a: (i64, i64), b: (i64, i64), c: (i64, i64)) -> i64 {
    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).signum()
}

/// True when both centrelines cross each other strictly (an X, not a touch).
fn crosses(s: &Segment, t: &Segment) -> bool {
    orientation(s.a, s.b, t.a) * orientation(s.a, s.b, t.b) < 0
        && orientation(t.a, t.b, s.a) * orientation(t.a, t.b, s.b) < 0
}

/// The shortest move of `s` that uncrosses two centrelines, by separating axes.
fn crossing_translation(s: &Segment, t: &Segment) -> (i64, (i64, i64)) {
    let directions = [
        (s.b.0 - s.a.0, s.b.1 - s.a.1),
        (t.b.0 - t.a.0, t.b.1 - t.a.1),
    ];
    let axes = directions
        .into_iter()
        .flat_map(|(x, z)| [unit(-z, x), unit(x, z)])
        .flatten();
    let project = |segment: &Segment, (nx, nz): (i64, i64)| {
        let a = (segment.a.0 * nx + segment.a.1 * nz) / UNIT;
        let b = (segment.b.0 * nx + segment.b.1 * nz) / UNIT;
        (a.min(b), a.max(b))
    };
    let mut best = (i64::MAX, (UNIT, 0));
    for (nx, nz) in axes {
        let (s_min, s_max) = project(s, (nx, nz));
        let (t_min, t_max) = project(t, (nx, nz));
        for (overlap, normal) in [(t_max - s_min, (nx, nz)), (s_max - t_min, (-nx, -nz))] {
            if overlap < best.0 {
                best = (overlap.max(0), normal);
            }
        }
    }
    best
}

fn squared(x: i64, z: i64) -> i64 {
    x * x + z * z
}

/// A direction scaled to 1000, or `None` for the zero vector.
pub(crate) fn unit(x: i64, z: i64) -> Option<(i64, i64)> {
    let length = squared(x, z).isqrt();
    (length > 0).then(|| (x * UNIT / length, z * UNIT / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raptor() -> BodyShape {
        BodyShape::new(&[
            Capsule {
                radius_cm: 26,
                from_cm: -54,
                to_cm: 44,
            },
            Capsule {
                radius_cm: 12,
                from_cm: 44,
                to_cm: 128,
            },
        ])
        .unwrap()
    }

    fn gap(a: &BodyShape, at: Position, facing: Facing, b: &BodyShape, bt: Position) -> i64 {
        let human = b.placed(bt, Facing::North);
        separation(&a.placed(at, facing), &human).gap_cm
    }

    #[test]
    fn a_long_body_is_short_across_and_long_along_its_facing() {
        let human = BodyShape::circle(20);
        let origin = Position::new(0, 0);
        // Frontal: the head reaches 140 cm ahead; lateral: the flank only 26 cm aside.
        assert_eq!(
            gap(
                &raptor(),
                origin,
                Facing::North,
                &human,
                Position::new(0, 165)
            ),
            5
        );
        assert_eq!(
            gap(
                &raptor(),
                origin,
                Facing::North,
                &human,
                Position::new(51, 0)
            ),
            5
        );
        // Rear: no tail capsule, the haunch ends 80 cm behind.
        assert_eq!(
            gap(
                &raptor(),
                origin,
                Facing::North,
                &human,
                Position::new(0, -105)
            ),
            5
        );
        // Diagonal: the trunk axis follows the facing at 45 degrees.
        let diagonal = gap(
            &raptor(),
            origin,
            Facing::NorthEast,
            &human,
            Position::new(113, 113),
        );
        assert!((-1..=1).contains(&diagonal), "{diagonal}");
        assert!(
            gap(
                &raptor(),
                origin,
                Facing::NorthEast,
                &human,
                Position::new(60, -60)
            ) > 0
        );
    }

    #[test]
    fn crossing_trunks_report_the_shortest_way_out() {
        let trunk = BodyShape::new(&[Capsule {
            radius_cm: 10,
            from_cm: -100,
            to_cm: 100,
        }])
        .unwrap();
        let a = trunk.placed(Position::new(0, 0), Facing::North);
        let b = trunk.placed(Position::new(0, 80), Facing::East);
        let split = separation(&a, &b);
        // a's front end must drop 20 cm below b's centreline, plus both radii.
        assert_eq!(split.gap_cm, -40);
        assert_eq!(split.normal, Some((0, -1_000)));
    }

    #[test]
    fn coincident_centres_have_no_direction() {
        let circle = BodyShape::circle(20);
        let a = circle.placed(Position::new(5, 5), Facing::North);
        let split = separation(&a, &a);
        assert_eq!(split.gap_cm, -40);
        assert_eq!(split.normal, None);
    }
}
