//! Operations take geometry and return new geometry. Their inputs never change.

use crate::{Attribute, Error, Field, Geometry, Holds, Level, Meaning, Values, math};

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
    if !matches!(level, Level::Point | Level::Primitive) {
        return Err(Error::CannotDelete { level });
    }
    let selection = selection.evaluate(geometry, level)?;
    if selection.size != 1 {
        return Err(Error::SelectionSize { size: selection.size });
    }
    let delete: Vec<bool> = selection.values.iter().map(|&x| x != 0.0).collect();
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
