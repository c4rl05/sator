//! Lines that hang between the pieces of a structure, such as cables and ropes.

use super::{Along, Block, Growth, MOST_CHECKS, Piece, Rule, Structure, TOUCH, V3, add, check_kit, dot, frames, scale, selection, sub};
use super::{check_step_size, places_geometry, start};
use crate::{Error, Field, Geometry, Level, math};

/// The most straight parts of a line.
const MOST_SEGMENTS: u32 = 1000;

/// What hangs, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Hanging {
    pub seed: u32,
    /// The name of the sockets where lines are attached.
    pub from: String,
    /// Where along those that are rails.
    pub along: Along,
    /// How many of the places can have a line, as in a rule. Each has at most one.
    pub chance: Field,
    /// The shortest and longest distance between the two places.
    pub distance: [f64; 2],
    /// The least and most length to add, as a part of the distance: 0 is straight, and 0.1 is a
    /// line 10 % longer. Each line has a random one in between.
    pub slack: [f64; 2],
    /// Half the thickness, which has to be above 0.
    pub radius: f64,
    /// The most lines at one piece.
    pub most: u32,
    /// The name of a point attribute. Pieces with the same value are not joined to each other.
    pub apart: Option<String>,
    /// Where lines can be, as a field that is not 0. It can read their position, `P`, and a random
    /// number is the same all over a line.
    pub within: Option<Field>,
    /// The most distance along a line between the points where `within` is checked.
    pub step: f64,
    /// How many straight parts a line has.
    pub segments: u32,
}

/// A place where a line can be attached.
struct End {
    piece: usize,
    seed: u32,
    at: V3,
    /// Where the line leaves, which is its radius away from the piece.
    leaves: V3,
}

/// Hangs lines between pieces, and returns only the lines, as open primitives.
///
/// Down is -Y. A line that would go through a solid is not made, its own two pieces included, and
/// neither is one through the clearance of any other piece. Lines can cross each other.
///
/// The pairs are random. They follow `id`, like what grows.
pub fn hang(geometry: &Geometry, kit: &[Piece], hanging: &Hanging) -> Result<Geometry, Error> {
    check_kit(kit)?;
    check(hanging)?;
    let apart = match &hanging.apart {
        Some(name) => Some(geometry.attribute(Level::Point, name).ok_or_else(|| geometry.missing(name, Level::Point))?),
        None => None,
    };
    let frames = kit.iter().map(frames).collect::<Result<Vec<_>, _>>()?;
    let rule = Rule { from: hanging.from.clone(), along: hanging.along, chance: hanging.chance.clone(), places: vec![] };
    let places = Growth {
        seed: hanging.seed,
        rules: vec![rule],
        most: 0,
        generations: 0,
        retreat: 0,
        from: None,
        within: None,
        step: hanging.step,
        inherit: vec![],
    };
    let structure = start(geometry, kit, &frames, &places)?;
    let all: Vec<usize> = (0..structure.standing.len()).collect();
    let ends: Vec<End> = structure.spots(&all)?.into_iter().map(|spot| {
        let (at, _, out) = structure.place(spot);
        End { piece: spot.end, seed: spot.seed, at, leaves: add(at, scale(out, hanging.radius)) }
    }).collect();

    let mut pairs = Vec::new();
    for (i, a) in ends.iter().enumerate() {
        for (j, b) in ends.iter().enumerate().skip(i + 1) {
            let distance = length(sub(b.at, a.at));
            let is_same = a.piece == b.piece || apart.is_some_and(|apart| apart.is_same(a.piece, b.piece));
            if !is_same && distance >= hanging.distance[0] && distance <= hanging.distance[1] {
                // The same for both directions, so it does not matter which one comes first.
                let seed = math::hash(&[a.seed.min(b.seed), a.seed.max(b.seed), 5]);
                pairs.push((seed, if a.seed <= b.seed { (i, j) } else { (j, i) }));
            }
        }
    }
    pairs.sort();

    let mut lines: Vec<Vec<V3>> = Vec::new();
    let (mut is_used, mut counts) = (vec![false; ends.len()], vec![0; structure.standing.len()]);
    for (seed, (i, j)) in pairs {
        let (a, b) = (&ends[i], &ends[j]);
        if is_used[i] || is_used[j] || counts[a.piece] >= hanging.most || counts[b.piece] >= hanging.most {
            continue;
        }
        let [least, most] = hanging.slack;
        let slack = least + (most - least) * math::unit(math::hash(&[seed, 6]));
        let line = curve(a.leaves, b.leaves, slack, hanging.segments);
        if goes_through(&line, hanging.radius, [a.piece, b.piece], &structure) {
            continue;
        }
        if let Some(within) = &hanging.within
            && !is_within(within, &line, hanging, seed as i32)?
        {
            continue;
        }
        (is_used[i], is_used[j]) = (true, true);
        counts[a.piece] += 1;
        counts[b.piece] += 1;
        lines.push([a.at].into_iter().chain(line).chain([b.at]).collect());
    }
    let mut result = Geometry::from_points(lines.iter().flatten().map(|p| p.map(|x| x as f32)).collect());
    let mut first = 0;
    for line in &lines {
        let next = first + line.len() as u32;
        result.add_primitive(&(first..next).collect::<Vec<_>>(), false)?;
        first = next;
    }
    Ok(result)
}

fn check(hanging: &Hanging) -> Result<(), Error> {
    for (name, [low, high]) in [("distance", hanging.distance), ("slack", hanging.slack)] {
        if !(low.is_finite() && high.is_finite() && 0.0 <= low && low <= high) {
            return Err(Error::InvalidRange { name, low, high });
        }
    }
    if !(hanging.radius.is_finite() && hanging.radius > 0.0) {
        return Err(Error::InvalidRadius { value: hanging.radius });
    }
    if !(2..=MOST_SEGMENTS).contains(&hanging.segments) {
        return Err(Error::InvalidSegments { value: hanging.segments, most: MOST_SEGMENTS });
    }
    if hanging.within.is_some() {
        check_step_size(hanging.step)?;
        let checks = hanging.distance[1] * (1.0 + hanging.slack[1]) / hanging.step;
        if checks > f64::from(MOST_CHECKS) {
            return Err(Error::TooManyLineChecks { checks: checks.ceil(), most: MOST_CHECKS });
        }
    }
    Ok(())
}

fn length(v: V3) -> f64 {
    dot(v, v).sqrt()
}

/// The points of a line between two places, longer than straight by a part of its length.
fn curve(a: V3, b: V3, slack: f64, segments: u32) -> Vec<V3> {
    let point = |sag: f64, i: u32| {
        let t = f64::from(i) / f64::from(segments);
        let straight = add(scale(a, 1.0 - t), scale(b, t));
        [straight[0], straight[1] - 4.0 * sag * t * (1.0 - t), straight[2]]
    };
    let straight = length(sub(b, a));
    let wanted = straight * (1.0 + slack);
    // It only gets longer as it hangs lower, so halving the range finds how low. This is as
    // precise as positions of 32 bits.
    let (mut low, mut high) = (0.0, 4.0 * wanted);
    if slack > 0.0 {
        for _ in 0..30 {
            let middle = (low + high) * 0.5;
            let found: f64 = (0..segments).map(|i| length(sub(point(middle, i + 1), point(middle, i)))).sum();
            if found < wanted { low = middle } else { high = middle }
        }
    }
    (0..=segments).map(|i| point(low, i)).collect()
}

fn goes_through(line: &[V3], radius: f64, own: [usize; 2], structure: &Structure) -> bool {
    // The box around some points, as its lowest and highest corner.
    let around = |points: &[V3]| {
        points.iter().fold((points[0], points[0]), |(low, high), p| {
            let pick = |from: V3, is_past: fn(&f64, &f64) -> bool| std::array::from_fn(|i| if is_past(&p[i], &from[i]) { p[i] } else { from[i] });
            (pick(low, f64::lt), pick(high, f64::gt))
        })
    };
    let near = |(low, high): &(V3, V3), block: &Block| {
        (0..3).all(|i| {
            let reach = block.around[i] + radius;
            high[i] > block.center[i] - reach && low[i] < block.center[i] + reach
        })
    };
    let all = around(line);
    let each: Vec<(V3, V3)> = line.windows(2).map(around).collect();
    // Lines can touch a piece, as they do where they are attached.
    let least = radius - TOUCH.min(radius * 0.5);
    let hits = |block: &Block| {
        let hit = |(two, around): (&[V3], &(V3, V3))| near(around, block) && distance(block, two[0], two[1]) < least;
        near(&all, block) && line.windows(2).zip(&each).any(hit)
    };
    let others = structure.filled.iter().filter(|(number, _)| !own.contains(number));
    others.map(|(_, block)| block).any(hits)
        || own.iter().any(|&number| {
            let standing = &structure.standing[number];
            // A place can be inside the clearance of its own piece.
            structure.kit[standing.piece].solid.iter().any(|solid| hits(&Block::new(solid, &standing.pose)))
        })
}

/// From a box to a straight line between two points, or 0 if they meet.
fn distance(block: &Block, a: V3, b: V3) -> f64 {
    let inside = |p: V3| block.axes.map(|axis| dot(sub(p, block.center), axis));
    let (from, to) = (inside(a), inside(b));
    let along = sub(to, from);
    // What is beyond the sides of the box, in each direction.
    let beyond = |t: f64| -> V3 {
        std::array::from_fn(|i| {
            let x = from[i] + along[i] * t;
            if x > block.half[i] { x - block.half[i] } else if x < -block.half[i] { x + block.half[i] } else { 0.0 }
        })
    };
    // The distance goes down and then up along the line, so halving finds the lowest place.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = (low + high) * 0.5;
        if dot(beyond(middle), along) < 0.0 { low = middle } else { high = middle }
    }
    [0.0, low, high, 1.0].map(|t| length(beyond(t))).into_iter().fold(f64::MAX, |least, x| if x < least { x } else { least })
}

/// Checks the middle of the line and the sides of it, as far as its radius in each direction.
fn is_within(field: &Field, line: &[V3], hanging: &Hanging, id: i32) -> Result<bool, Error> {
    let radius = hanging.radius - TOUCH.min(hanging.radius * 0.5);
    let mut points = Vec::new();
    for two in line.windows(2) {
        let parts = (length(sub(two[1], two[0])) / hanging.step).ceil().max(1.0) as u32;
        for i in 0..=parts {
            let t = f64::from(i) / f64::from(parts);
            let at = add(scale(two[0], 1.0 - t), scale(two[1], t));
            points.push((at, [0.0; 3]));
            for axis in 0..3 {
                for side in [-radius, radius] {
                    let mut beside = at;
                    beside[axis] += side;
                    points.push((beside, [0.0; 3]));
                }
            }
        }
    }
    let mut geometry = places_geometry(&points, vec![id; points.len()])?;
    // Lines have no direction of their own to read.
    geometry.remove_attribute(Level::Point, "N");
    Ok(selection(field, &geometry)?.iter().all(|&yes| yes))
}
