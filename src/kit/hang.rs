//! Lines that hang between the pieces of a structure, such as cables and ropes.

use super::{Along, Block, HangingReport, Joints, MOST_CHECKS, Piece, Structure, TOUCH, Within, check_kit, check_step_size, frames, holds_at, start};
use crate::space::{V3, add, dot, length, scale, sub};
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
    /// Where lines can be, or anywhere if there is none. A random number is the same all over a
    /// line.
    pub within: Option<Within>,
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
///
/// The report says why there are not more lines, because that is not an error.
pub fn hang(geometry: &Geometry, kit: &[Piece], hanging: &Hanging) -> Result<(Geometry, HangingReport), Error> {
    check_kit(kit)?;
    check(hanging)?;
    let apart = match &hanging.apart {
        Some(name) => Some(geometry.attribute(Level::Point, name).ok_or_else(|| geometry.missing(name, Level::Point))?),
        None => None,
    };
    let frames = kit.iter().map(frames).collect::<Result<Vec<_>, _>>()?;
    let joints = Joints { from: &hanging.from, along: hanging.along, chance: &hanging.chance };
    joints.check(kit)?;
    let structure = start(geometry, kit, frames)?;
    let all: Vec<usize> = (0..structure.standing.len()).collect();
    let (spots, counts) = structure.spots(hanging.seed, &[joints], &all)?;
    let places = counts.iter().sum();
    let mut report = HangingReport { places, skipped: places - spots.len(), ..Default::default() };
    let ends: Vec<End> = spots.into_iter().map(|spot| {
        let (at, _, out) = structure.place(spot);
        End { piece: spot.end, seed: spot.seed, at, leaves: add(at, scale(out, hanging.radius)) }
    }).collect();

    let mut pairs = Vec::new();
    for (i, a) in ends.iter().enumerate() {
        for (j, b) in ends.iter().enumerate().skip(i + 1) {
            let distance = length(sub(b.at, a.at));
            let is_same = a.piece == b.piece || apart.is_some_and(|apart| apart.is_same(a.piece, b.piece));
            if is_same {
                report.apart += 1;
            } else if distance < hanging.distance[0] || distance > hanging.distance[1] {
                report.distance += 1;
            } else {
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
            report.taken += 1;
            continue;
        }
        let [least, most] = hanging.slack;
        let slack = least + (most - least) * math::unit(math::hash(&[seed, 6]));
        let line = curve(a.leaves, b.leaves, slack, hanging.segments);
        let own = [a.piece, b.piece];
        let misses = &mut report.misses;
        // Most lines that are not made go through their own pieces, so those come first.
        let missed = if goes_through_own(&line, hanging.radius, own, &structure) {
            Some(&mut misses.own)
        } else if goes_through_others(&line, hanging.radius, own, &structure) {
            Some(&mut misses.others)
        } else if !is_within(hanging, &line, seed as i32)? {
            Some(&mut misses.outside)
        } else {
            None
        };
        if let Some(count) = missed {
            *count += 1;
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
    report.lines = lines.len();
    Ok((result, report))
}

fn check(hanging: &Hanging) -> Result<(), Error> {
    for (name, [low, high]) in [("distance", hanging.distance), ("slack", hanging.slack)] {
        if !(low.is_finite() && high.is_finite() && 0.0 <= low && low <= high) {
            return Err(Error::InvalidRange { name, low, high });
        }
    }
    if !math::is_positive(hanging.radius) {
        return Err(Error::NotPositive { name: "radius", value: hanging.radius });
    }
    if !(2..=MOST_SEGMENTS).contains(&hanging.segments) {
        return Err(Error::InvalidSegments { value: hanging.segments, most: MOST_SEGMENTS });
    }
    if let Some(within) = &hanging.within {
        check_step_size(within.step)?;
        let checks = hanging.distance[1] * (1.0 + hanging.slack[1]) / within.step;
        if checks > f64::from(MOST_CHECKS) {
            return Err(Error::TooManyChecks { piece: None, checks: checks.ceil(), most: MOST_CHECKS });
        }
    }
    Ok(())
}

/// A place on the straight line from `a`, at 0, to `b`, at 1.
fn between(a: V3, b: V3, t: f64) -> V3 {
    add(scale(a, 1.0 - t), scale(b, t))
}

/// The points of a line between two places, longer than straight by a part of its length.
fn curve(a: V3, b: V3, slack: f64, segments: u32) -> Vec<V3> {
    let point = |sag: f64, i: u32| {
        let t = f64::from(i) / f64::from(segments);
        let straight = between(a, b, t);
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

fn goes_through_own(line: &[V3], radius: f64, own: [usize; 2], structure: &Structure) -> bool {
    let hits = hits(line, radius);
    own.into_iter().any(|number| {
        let standing = &structure.standing[number];
        // A place can be inside the clearance of its own piece.
        structure.kit[standing.piece].solid.iter().any(|solid| hits(&Block::new(solid, &standing.pose)))
    })
}

fn goes_through_others(line: &[V3], radius: f64, own: [usize; 2], structure: &Structure) -> bool {
    let hits = hits(line, radius);
    structure.filled.iter().any(|(number, block)| !own.contains(number) && hits(block))
}

/// Whether a line goes through a block.
fn hits(line: &[V3], radius: f64) -> impl Fn(&Block) -> bool {
    // The box around some points, as its lowest and highest corner.
    let around = |points: &[V3]| {
        points.iter().fold((points[0], points[0]), |(low, high), p| {
            (std::array::from_fn(|i| low[i].min(p[i])), std::array::from_fn(|i| high[i].max(p[i])))
        })
    };
    let near = move |(low, high): &(V3, V3), block: &Block| {
        (0..3).all(|i| {
            let reach = block.around[i] + radius;
            high[i] > block.center[i] - reach && low[i] < block.center[i] + reach
        })
    };
    let all = around(line);
    let each: Vec<(V3, V3)> = line.windows(2).map(around).collect();
    // Lines can touch a piece, as they do where they are attached.
    let least = radius - TOUCH.min(radius * 0.5);
    move |block: &Block| {
        let hit = |(two, around): (&[V3], &(V3, V3))| near(around, block) && distance(block, two[0], two[1]) < least;
        near(&all, block) && line.windows(2).zip(&each).any(hit)
    }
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
            x - x.clamp(-block.half[i], block.half[i])
        })
    };
    // The distance goes down and then up along the line, so halving finds the lowest place.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = (low + high) * 0.5;
        if dot(beyond(middle), along) < 0.0 { low = middle } else { high = middle }
    }
    [0.0, low, high, 1.0].map(|t| length(beyond(t))).into_iter().fold(f64::MAX, f64::min)
}

/// Checks the middle of the line and the sides of it, as far as its radius in each direction.
fn is_within(hanging: &Hanging, line: &[V3], id: i32) -> Result<bool, Error> {
    let Some(within) = &hanging.within else { return Ok(true) };
    let radius = hanging.radius - TOUCH.min(hanging.radius * 0.5);
    let mut points = Vec::new();
    for (number, two) in line.windows(2).enumerate() {
        let parts = (length(sub(two[1], two[0])) / within.step).ceil().max(1.0) as u32;
        // Each part starts where the one before it ends.
        for i in u32::from(number > 0)..=parts {
            let at = between(two[0], two[1], f64::from(i) / f64::from(parts));
            points.push(at);
            for axis in 0..3 {
                for side in [-radius, radius] {
                    let mut beside = at;
                    beside[axis] += side;
                    points.push(beside);
                }
            }
        }
    }
    // Lines have no direction of their own to read.
    holds_at(&within.field, &points, None, id)
}
