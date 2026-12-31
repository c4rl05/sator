//! Operations take geometry and return new geometry. Their inputs never change.

use crate::{Attribute, Error, Field, Geometry, Level, Meaning, Values, math};

/// A box of points centered on the origin. X changes fastest, then Y, then Z.
pub fn grid(count: [u32; 3], spacing: [f32; 3]) -> Geometry {
    let place = |axis: usize, i: u32| {
        math::same_nan((i as f32 - (count[axis].max(1) - 1) as f32 * 0.5) * spacing[axis])
    };
    let mut positions = Vec::with_capacity(count.iter().map(|&n| n as usize).product());
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                positions.push([place(0, x), place(1, y), place(2, z)]);
            }
        }
    }
    Geometry::from_points(positions)
}

/// Deletes the points or primitives where the field is not 0.
///
/// Deleting a point removes it from its primitives. Deleting a primitive also deletes the
/// points that only it used.
pub fn delete(geometry: &Geometry, level: Level, selection: &Field) -> Result<Geometry, Error> {
    let selection = selection.evaluate(geometry, level)?;
    if selection.size != 1 {
        return Err(Error::SizeMismatch { left: selection.size, right: 1 });
    }
    let delete: Vec<bool> = selection.values.iter().map(|&x| x != 0.0).collect();
    if !delete.contains(&true) {
        return Ok(geometry.clone());
    }
    match level {
        Level::Point => Ok(geometry.without_points(&delete)),
        Level::Primitive => Ok(geometry.without_primitives(&delete)),
        _ => Err(Error::Invalid("only points and primitives can be deleted")),
    }
}

/// Sets an attribute from a field, creating it if needed.
///
/// An attribute that exists keeps its type, size, meaning and default. A new one holds floats, and
/// standard names such as `N` get their usual meaning. `id` holds whole numbers.
///
/// Fields are numbers, so an attribute that holds text or arrays cannot be set, and neither can
/// one with another size than the field. To replace one, remove it first.
pub fn set_attribute(geometry: &Geometry, level: Level, name: &str, value: &Field) -> Result<Geometry, Error> {
    let column = value.evaluate(geometry, level)?;
    let existing = geometry.attribute(level, name);
    if let Some(existing) = existing {
        let unsuitable = |reason| Err(Error::UnsuitableAttribute { name: name.into(), reason });
        if existing.is_array() {
            return unsuitable("it holds arrays");
        }
        if existing.strings().is_some() {
            return unsuitable("it holds text");
        }
        if existing.size() != column.size {
            // The position cannot be removed, so that is not the advice to give.
            if level == Level::Point && name == "P" {
                return unsuitable("a position is 3 floats");
            }
            return Err(Error::AttributeSize { name: name.into(), size: existing.size(), found: column.size });
        }
    }
    let whole = existing.map_or(name == "id", |attribute| attribute.ints().is_some());
    let values = if whole {
        Values::Int(column.values.iter().map(|&x| x.floor() as i32).collect())
    } else {
        Values::Float(column.values.iter().map(|&x| math::same_nan(x as f32)).collect())
    };
    let mut attribute = Attribute::new(column.size, values)?;
    match existing {
        Some(existing) => {
            attribute = attribute.with_meaning(existing.meaning()).with_default(existing.default().clone())?;
        }
        None => attribute = attribute.with_meaning(standard_meaning(name)),
    }
    let mut result = geometry.clone();
    result.set_attribute(level, name, attribute)?;
    Ok(result)
}

fn standard_meaning(name: &str) -> Meaning {
    match name {
        "P" => Meaning::Position,
        "N" => Meaning::Normal,
        "v" | "up" => Meaning::Vector,
        "Cd" => Meaning::Color,
        "orient" => Meaning::Quaternion,
        "uv" => Meaning::TextureCoordinate,
        _ => Meaning::None,
    }
}
