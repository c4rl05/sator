//! Operations take geometry and return new geometry. Their inputs never change.

use crate::space::{Pose, V3, cross, length, multiply, names, orients, placing, positions, scale, towards, unit};
use crate::{Attribute, Error, Field, Geometry, Holds, Level, Meaning, Values, math};

/// A box of points centered on the origin. X changes fastest, then Y, then Z.
pub fn grid(count: [u32; 3], spacing: [f32; 3]) -> Result<Geometry, Error> {
    let place = |axis: usize, i: u32| {
        (i as f32 - (count[axis].max(1) - 1) as f32 * 0.5) * spacing[axis]
    };
    // The first position along an axis is the furthest from 0.
    if !(0..3).all(|axis| spacing[axis].is_finite() && place(axis, 0).is_finite()) {
        return Err(Error::InvalidSpacing { spacing });
    }
    // Points are numbered with 32 bits.
    let total = count.iter().map(|&n| u128::from(n)).product();
    let mut positions = Vec::new();
    if total > u128::from(u32::MAX) || positions.try_reserve_exact(total as usize).is_err() {
        return Err(Error::TooManyPoints { count: total });
    }
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                positions.push([place(0, x), place(1, y), place(2, z)]);
            }
        }
    }
    Ok(Geometry::from_points(positions))
}

/// Deletes the points or primitives where the field is not 0.
///
/// Deleting a point removes it from its primitives. Deleting a primitive also deletes the
/// points that only it used.
pub fn delete(geometry: &Geometry, level: Level, selection: &Field) -> Result<Geometry, Error> {
    if !matches!(level, Level::Point | Level::Primitive) {
        return Err(Error::CannotDelete { level });
    }
    let delete = selection.selection(geometry, level)?;
    if !delete.contains(&true) {
        return Ok(geometry.clone());
    }
    Ok(if level == Level::Point { geometry.without_points(&delete) } else { geometry.without_primitives(&delete) })
}

/// Sets an attribute from a field, creating it if needed.
///
/// An attribute that exists keeps its type, size, meaning and default. A new one holds floats, and
/// standard names such as `N` get their usual meaning. `id` holds integers. Numbers are rounded
/// down for attributes that hold integers, and have to fit in 32 bits.
///
/// Fields are numbers, so an attribute that holds text or arrays cannot be set, and neither can
/// one with another size than the field. To replace one, remove it first.
pub fn set_attribute(geometry: &Geometry, level: Level, name: &str, value: &Field) -> Result<Geometry, Error> {
    let column = value.evaluate(geometry, level)?;
    let existing = geometry.attribute(level, name);
    if let Some(existing) = existing {
        let holds = existing.holds();
        if matches!(holds, Holds::Text | Holds::Arrays) {
            return Err(Error::UnsettableAttribute { name: name.into(), level, holds });
        }
        if existing.size() != column.size {
            // The position cannot be removed, so that is not the advice to give.
            if level == Level::Point && name == "P" {
                return Err(Error::InvalidPosition { size: column.size, holds: Holds::Floats });
            }
            return Err(Error::AttributeSize { name: name.into(), level, size: existing.size(), found: column.size });
        }
    }
    let whole = existing.map_or(name == "id", |attribute| attribute.ints().is_some());
    let values = if whole {
        let integer = |(i, &value): (usize, &f64)| {
            let whole = value.floor();
            if whole >= i32::MIN as f64 && whole <= i32::MAX as f64 {
                Ok(whole as i32)
            } else {
                Err(Error::IntegerRange { name: name.into(), level, number: i / column.size, value })
            }
        };
        Values::Int(column.values.iter().enumerate().map(integer).collect::<Result<_, _>>()?)
    } else {
        Values::Float(column.values.iter().map(|&x| math::same_nan(x as f32)).collect())
    };
    let attribute = match existing {
        Some(existing) => existing.with_values(values),
        None => Attribute::new(column.size, values)?,
    };
    let mut result = geometry.clone();
    result.set_attribute(level, name, attribute)?;
    Ok(result)
}

/// Several geometries as one, in the order given. Nothing is joined or removed.
///
/// An attribute that only some of them have gets its default in the others. For the detail, and
/// for defaults, the first geometry that has the attribute wins.
pub fn merge<'a>(geometries: impl IntoIterator<Item = &'a Geometry>) -> Result<Geometry, Error> {
    Geometry::merged(&geometries.into_iter().collect::<Vec<_>>())
}

/// How to move something: first the scale, then the turns about X, Y and Z, then the translation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translate: [f64; 3],
    /// Degrees about each axis, counterclockwise when it points at you.
    pub rotate: [f64; 3],
    /// In each direction, and above 0.
    pub scale: [f64; 3],
}

impl Default for Transform {
    /// Changes nothing.
    fn default() -> Self {
        Self { translate: [0.0; 3], rotate: [0.0; 3], scale: [1.0; 3] }
    }
}

/// Moves, turns and scales everything.
///
/// Attributes on any level follow, as their meaning says: a vector turns and scales, a normal
/// stays square to its surface and keeps its length, and a quaternion turns. Those without such a
/// meaning stay the same, `pscale` included.
pub fn transform(geometry: &Geometry, transform: &Transform) -> Result<Geometry, Error> {
    let Transform { translate, rotate, scale: size } = *transform;
    if !translate.iter().chain(&rotate).all(|x| x.is_finite()) {
        return Err(Error::InvalidTransform);
    }
    if let Some(&value) = size.iter().find(|&&size| !math::is_positive(size)) {
        return Err(Error::InvalidScale { value, point: None });
    }
    let about = |axis: usize| {
        let half = rotate[axis].to_radians() * 0.5;
        let mut q = [0.0, 0.0, 0.0, math::cos(half)];
        q[axis] = math::sin(half);
        q
    };
    let turn = multiply(about(2), multiply(about(1), about(0)));
    let pose = Pose::from_quaternion(translate, turn);
    geometry.clone().map_attributes(|level, name, attribute| {
        let Some(floats) = moving(level, name, attribute)? else { return Ok(None) };
        let mut floats = floats.to_vec();
        place(attribute.meaning(), &mut floats, &pose, size);
        Ok(Some(attribute.with_values(Values::Float(floats))))
    })
}

/// The numbers of an attribute that moves with its geometry, or nothing if it stays the same.
fn moving<'a>(level: Level, name: &str, attribute: &'a Attribute) -> Result<Option<&'a [f32]>, Error> {
    let meaning = attribute.meaning();
    let Some(expected) = meaning.placed_size() else { return Ok(None) };
    let (size, holds) = (attribute.size(), attribute.holds());
    match attribute.floats() {
        Some(floats) if size == expected && holds == Holds::Floats => Ok(Some(floats)),
        _ => Err(Error::InvalidMeaning { name: name.into(), level, meaning, size, holds }),
    }
}

/// Scales the values of an attribute that moves, and then puts them at a pose.
fn place(meaning: Meaning, values: &mut [f32], pose: &Pose, size: V3) {
    let narrow = |x: f64| math::same_nan(x as f32);
    if meaning == Meaning::Quaternion {
        let turn = pose.quaternion();
        for q in values.as_chunks_mut::<4>().0 {
            *q = multiply(turn, q.map(f64::from)).map(narrow);
        }
        return;
    }
    for v in values.as_chunks_mut::<3>().0 {
        let wide = v.map(f64::from);
        let scaled = || std::array::from_fn(|i| wide[i] * size[i]);
        let moved = match meaning {
            Meaning::Position => pose.apply(scaled()),
            Meaning::Normal => {
                let leaning = pose.turn(std::array::from_fn(|i| wide[i] / size[i]));
                unit(leaning).map_or([0.0; 3], |unit| scale(unit, length(wide)))
            }
            _ => pose.turn(scaled()),
        };
        *v = moved.map(narrow);
    }
}

/// The point attributes that say how a copy is placed, and so are not passed on to it.
const PLACING: [&str; 7] = ["P", "orient", "N", "up", "v", "pscale", "scale"];

/// A copy of a shape at every point.
///
/// As in Houdini, a copy is turned by `orient`. Without it, its Z axis looks along `N`, or along
/// `v` without `N`, and its Y axis is as close to `up` as it can be. Its size is `pscale` times
/// `scale`. The other attributes of the point, such as `name`, `id` and `Cd`, are set on the
/// points of its copy, and its groups are not.
pub fn copy_to_points(shape: &Geometry, points: &Geometry) -> Result<Geometry, Error> {
    copies(&[shape], points, &vec![0; points.count(Level::Point)])
}

/// A copy at every point of the shape that its `name` says. It is otherwise like
/// `copy_to_points`, and turns what grows from a kit into shapes.
pub fn copy_named_to_points(shapes: &[(&str, &Geometry)], points: &Geometry) -> Result<Geometry, Error> {
    for (i, (name, _)) in shapes.iter().enumerate() {
        if shapes[..i].iter().any(|(other, _)| other == name) {
            return Err(Error::DuplicateName { kind: "shape", name: name.to_string() });
        }
    }
    let number = |(point, name): (usize, &String)| {
        shapes.iter().position(|(other, _)| other == name).ok_or_else(|| Error::MissingShape {
            name: name.clone(),
            point,
            available: shapes.iter().map(|(name, _)| name.to_string()).collect(),
        })
    };
    let chosen = names(points)?.iter().enumerate().map(number).collect::<Result<Vec<_>, _>>()?;
    copies(&shapes.iter().map(|(_, shape)| *shape).collect::<Vec<_>>(), points, &chosen)
}

fn copies(shapes: &[&Geometry], points: &Geometry, chosen: &[usize]) -> Result<Geometry, Error> {
    let (poses, sizes) = (copy_poses(points)?, copy_sizes(points)?);
    // The empty shapes give the result the same attributes wherever the points are, and if none.
    let empty: Vec<Geometry> = shapes.iter().map(|shape| shape.emptied()).collect();
    let parts: Vec<&Geometry> = empty.iter().chain(chosen.iter().map(|&shape| shapes[shape])).collect();
    // All the copies are made first, and then each one is moved where it is.
    let mut result = Geometry::merged(&parts)?;
    for level in [Level::Point, Level::Vertex, Level::Primitive] {
        let names: Vec<String> = result.attributes(level).map(|(name, _)| name.into()).collect();
        for name in names {
            let mut first = 0;
            for ((&shape, pose), &size) in chosen.iter().zip(&poses).zip(&sizes) {
                let shape = shapes[shape];
                if let Some(attribute) = shape.attribute(level, &name)
                    && let Some(floats) = moving(level, &name, attribute)?
                {
                    let all = result.floats_mut(level, &name).expect("merged attributes have one type");
                    place(attribute.meaning(), &mut all[first * attribute.size()..][..floats.len()], pose, size);
                }
                first += shape.count(level);
            }
        }
    }
    let of_points = chosen.iter().enumerate();
    let from: Vec<u32> = of_points.flat_map(|(i, &shape)| std::iter::repeat_n(i as u32, shapes[shape].count(Level::Point))).collect();
    for (name, attribute) in points.attributes(Level::Point).filter(|(name, _)| !PLACING.contains(name)) {
        result.set_attribute(Level::Point, name, attribute.keep(&from))?;
    }
    Ok(result)
}

fn copy_poses(points: &Geometry) -> Result<Vec<Pose>, Error> {
    let places = positions(points)?;
    if let Some(orients) = orients(points)? {
        return Ok(places.into_iter().zip(orients).map(|(at, q)| Pose::from_quaternion(at, q)).collect());
    }
    let straight = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let directions = match placing(points, "N")? {
        Some(normals) => Some(normals),
        None => placing(points, "v")?,
    };
    let Some(directions) = directions else {
        return Ok(places.into_iter().map(|at| Pose { at, axes: straight }).collect());
    };
    let ups = placing(points, "up")?.unwrap_or_else(|| vec![[0.0; 3]; places.len()]);
    let axes = |direction: V3, up: V3| {
        let Some(z) = unit(direction) else { return straight };
        // Without an up that helps, it is the shortest turn.
        unit(up).and_then(|up| unit(cross(up, z))).map_or_else(|| towards(z), |x| [x, cross(z, x), z])
    };
    let poses = places.into_iter().zip(directions.into_iter().zip(ups));
    Ok(poses.map(|(at, (direction, up))| Pose { at, axes: axes(direction, up) }).collect())
}

fn copy_sizes(points: &Geometry) -> Result<Vec<V3>, Error> {
    let mut sizes = vec![[1.0; 3]; points.count(Level::Point)];
    let all = placing::<1>(points, "pscale")?.map(|all| all.into_iter().map(|[size]| [size; 3]).collect());
    for factors in [all, placing(points, "scale")?].into_iter().flatten() {
        for (point, (size, factor)) in sizes.iter_mut().zip::<Vec<V3>>(factors).enumerate() {
            if let Some(&value) = factor.iter().find(|&&factor| !math::is_positive(factor)) {
                return Err(Error::InvalidScale { value, point: Some(point) });
            }
            *size = std::array::from_fn(|i| size[i] * factor[i]);
        }
    }
    Ok(sizes)
}
