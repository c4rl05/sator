//! Places and directions, for what joins, moves or copies things.

use crate::{Attribute, Error, Geometry, Holds, Level};

pub(crate) type V3 = [f64; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(crate) fn scale(a: V3, by: f64) -> V3 {
    a.map(|x| x * by)
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn length(v: V3) -> f64 {
    dot(v, v).sqrt()
}

/// Where something is and how it is turned, as the directions of its axes.
#[derive(Clone, Copy)]
pub(crate) struct Pose {
    pub at: V3,
    pub axes: [V3; 3],
}

impl Pose {
    pub fn from_quaternion(at: V3, q: [f64; 4]) -> Self {
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        let [x, y, z, w] = if length > 0.0 { q.map(|v| v / length) } else { [0.0, 0.0, 0.0, 1.0] };
        let axes = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
            [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
            [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
        ];
        Self { at, axes }
    }

    pub fn quaternion(&self) -> [f64; 4] {
        let [x, y, z] = self.axes;
        let trace = x[0] + y[1] + z[2];
        let q = if trace > 0.0 {
            [y[2] - z[1], z[0] - x[2], x[1] - y[0], 1.0 + trace]
        } else if x[0] >= y[1] && x[0] >= z[2] {
            [1.0 + x[0] - y[1] - z[2], x[1] + y[0], z[0] + x[2], y[2] - z[1]]
        } else if y[1] >= z[2] {
            [x[1] + y[0], 1.0 + y[1] - x[0] - z[2], y[2] + z[1], z[0] - x[2]]
        } else {
            [z[0] + x[2], y[2] + z[1], 1.0 + z[2] - x[0] - y[1], x[1] - y[0]]
        };
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        q.map(|v| v / length)
    }

    pub fn turn(&self, v: V3) -> V3 {
        add(add(scale(self.axes[0], v[0]), scale(self.axes[1], v[1])), scale(self.axes[2], v[2]))
    }

    pub fn apply(&self, v: V3) -> V3 {
        add(self.at, self.turn(v))
    }
}

/// The same direction with length 1, or nothing if it has no direction.
pub(crate) fn unit(v: V3) -> Option<V3> {
    let length = length(v);
    (length > 1e-6).then(|| scale(v, 1.0 / length))
}

/// Two turns as one: first `b`, then `a`.
pub(crate) fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// The shortest turn from Z to a direction.
pub(crate) fn towards(direction: V3) -> [V3; 3] {
    let [x, y, z] = direction;
    // Straight back there is no shortest one, so this turns about Y.
    let q = if z > -1.0 + 1e-9 { [-y, x, 0.0, 1.0 + z] } else { [0.0, 1.0, 0.0, 0.0] };
    Pose::from_quaternion([0.0; 3], q).axes
}

/// A point attribute that says how something is placed, as numbers of a given size.
pub(crate) fn placing<const N: usize>(geometry: &Geometry, name: &'static str) -> Result<Option<Vec<[f64; N]>>, Error> {
    let Some(attribute) = geometry.attribute(Level::Point, name) else { return Ok(None) };
    let (size, holds) = (attribute.size(), attribute.holds());
    let numbers = attribute.floats().filter(|_| size == N && holds == Holds::Floats);
    let numbers = numbers.ok_or(Error::InvalidPlacing { name, expected: N, size, holds })?;
    if let Some(i) = numbers.iter().position(|x| !x.is_finite()) {
        return Err(Error::NotFinite { name, number: i / N });
    }
    Ok(Some(numbers.chunks_exact(N).map(|v| std::array::from_fn(|i| f64::from(v[i]))).collect()))
}

pub(crate) fn positions(geometry: &Geometry) -> Result<Vec<V3>, Error> {
    Ok(placing(geometry, "P")?.expect("every point has a position"))
}

pub(crate) fn orients(geometry: &Geometry) -> Result<Option<Vec<[f64; 4]>>, Error> {
    placing(geometry, "orient")
}

/// What each point is called.
pub(crate) fn names(geometry: &Geometry) -> Result<&[String], Error> {
    let count = geometry.count(Level::Point);
    if count == 0 {
        return Ok(&[]);
    }
    let name = geometry.attribute(Level::Point, "name").filter(|name| name.size() == 1 && !name.is_array());
    name.and_then(Attribute::strings).ok_or(Error::UnnamedPoints)
}
