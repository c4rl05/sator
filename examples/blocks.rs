//! A world of pipes without end, built one block at a time.
//!
//! A block depends only on the seed and its number, so blocks can be built in any order, and
//! again at any time. Run it with `cargo run --release --example blocks`.

use sator::kit::{Along, Growth, Piece, Place, Rule, Socket, Solid, grow};
use sator::operations::{delete, grid, set_attribute};
use sator::{Attribute, Error, Field, Geometry, Level, Values, math};

/// The length of a pipe.
pub const STEP: f64 = 2.7;
/// Pipes along each side of a block. It is even, so that every block has the same rows.
pub const CELLS: u32 = 8;
pub const SIDE: f64 = STEP * CELLS as f64;
/// A path to keep clear, around the Z axis of the world.
pub const CLEAR: f64 = 3.0;

pub fn kit() -> Vec<Piece> {
    let socket = |name: &str, at, out, up, length| Socket { name: name.into(), at, out, up, length };
    let (back, up) = ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let pipe = Piece {
        name: "pipe".into(),
        solid: vec![Solid { center: [0.0; 3], size: [2.7, 0.5, 0.5] }],
        sockets: vec![
            socket("side", [0.0, 0.25, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 2.4),
            socket("side", [0.0, -0.25, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], 2.4),
            socket("side", [0.0, 0.0, 0.25], [0.0, 0.0, 1.0], up, 2.4),
            socket("side", [0.0, 0.0, -0.25], [0.0, 0.0, -1.0], up, 2.4),
        ],
        ..Default::default()
    };
    let branch = Piece {
        name: "branch".into(),
        solid: vec![Solid { center: [0.9, 0.0, 0.0], size: [1.8, 0.2, 0.2] }],
        sockets: vec![
            socket("base", [0.0; 3], back, up, 0.0),
            socket("end", [1.8, 0.0, 0.0], [1.0, 0.0, 0.0], up, 0.0),
            socket("side", [0.9, 0.0, 0.1], [0.0, 0.0, 1.0], up, 1.6),
        ],
        ..Default::default()
    };
    let lamp = Piece {
        name: "lamp".into(),
        solid: vec![Solid { center: [0.15, 0.0, 0.0], size: [0.3; 3] }],
        clearance: vec![Solid { center: [0.3, 0.0, 0.0], size: [0.6, 0.5, 0.5] }],
        sockets: vec![socket("base", [0.0; 3], back, up, 0.0)],
    };
    vec![pipe, branch, lamp]
}

/// Where a block starts counting: the middle of it, in the world.
pub fn origin(block: [i32; 3]) -> [f64; 3] {
    block.map(|i| f64::from(i) * SIDE)
}

/// The pieces of one block. Positions count from the middle of the block, so they are as precise
/// far away as they are near.
pub fn block(seed: u32, block: [i32; 3]) -> Result<Geometry, Error> {
    // Fields calculate with 64 bits, so this is precise too.
    let world = || Field::position() + origin(block);

    // Each cell of a lattice can have a pipe in one direction. Directions have their own rows, so
    // pipes never meet.
    let cells = grid([CELLS; 3], [STEP as f32; 3]);
    let even = |axis| (Field::position().component(axis) / STEP + (CELLS - 1) as f64 * 0.5).round().modulo(2.0).equal(0.0);
    let odd = |axis| Field::from(1.0) - even(axis);
    let (x, y, z) = (|| even(1) * even(2), || even(0) * odd(2), || odd(0) * odd(1));
    let by_direction = |values: [Field; 3]| {
        let [along_x, along_y, along_z] = values;
        x().select(along_x, y().select(along_y, along_z))
    };
    let lengths = |along: f64, across: f64| {
        by_direction([[along, across, across].into(), [across, along, across].into(), [across, across, along].into()])
    };

    // Noise that changes slowly along a row has to be above a number of that row. Every block that
    // a row goes through gets the same answer, so runs go on from one to the next.
    let along = Field::noise(world() * lengths(1.0 / 400.0, 1.0 / 7.0) + 0.37, seed);
    let row = Field::noise(world() * lengths(0.0, 0.5 / STEP) + 0.37, seed ^ 1);
    let apart = (world().abs() - lengths(STEP * 0.5, 0.25)).max(0.0);
    let from_path = Field::vector([apart.clone().component(0), apart.component(1)]).length();
    let pipe = (x() + y() + z()) * along.greater(row + 0.25) * from_path.greater_or_equal(CLEAR);

    // The numbers of the cells, so that what grows from a pipe does not depend on the others.
    let pipes = set_attribute(&cells, Level::Point, "id", &Field::Number)?;
    let pipes = delete(&pipes, Level::Point, &pipe.equal(0.0))?;
    let half = 0.5f64.sqrt();
    let turns = by_direction([[0.0, 0.0, 0.0, 1.0].into(), [0.0, 0.0, half, half].into(), [0.0, -half, 0.0, half].into()]);
    let mut pipes = set_attribute(&pipes, Level::Point, "orient", &turns)?;
    let names = vec!["pipe".to_string(); pipes.count(Level::Point)];
    pipes.set_attribute(Level::Point, "name", Attribute::new(1, Values::String(names))?)?;

    // What grows from them stays in the block, so it never meets what grows in another.
    let p = |axis| Field::position().component(axis).abs();
    let inside = p(0).max(p(1)).max(p(2)).less_or_equal(SIDE * 0.5);
    let clear = Field::vector([world().component(0), world().component(1)]).length().greater_or_equal(CLEAR);
    let within = inside * clear;
    // Some areas are dense, and others empty.
    let density = Field::noise(world() / 15.0 + 0.37, seed ^ 2) * 0.8;
    let rule = |from: &str, along, chance, piece: &str| Rule {
        from: from.into(),
        along,
        chance,
        places: vec![Place { piece: piece.into(), socket: "base".into(), turns: vec![0.0, 90.0], weight: 1.0 }],
    };
    let growth = |pass: u32, generations, rules| Growth {
        seed: math::hash(&[seed, pass, block[0] as u32, block[1] as u32, block[2] as u32]),
        rules,
        most: 10_000,
        generations,
        retreat: 0,
        from: None,
        within: Some(within.clone()),
        step: 0.5,
    };
    let branches = vec![rule("side", Along::Random(1), density.clone(), "branch"), rule("end", Along::Middle, 0.5.into(), "branch")];
    let lamps = vec![rule("side", Along::Every(0.8), density, "lamp")];
    let all = grow(&pipes, &kit(), &growth(0, 3, branches))?;
    grow(&all, &kit(), &growth(1, 1, lamps))
}

fn main() -> Result<(), Error> {
    for number in [[0, 0, 0], [0, 0, 1], [1_000_000, -7, 3]] {
        let start = std::time::Instant::now();
        let block = block(1, number)?;
        let time = start.elapsed();
        let names = block.attribute(Level::Point, "name").and_then(Attribute::strings).unwrap_or_default();
        let count = |name: &str| names.iter().filter(|other| *other == name).count();
        println!("block {number:?}: {} pipes, {} branches, {} lamps in {time:?}", count("pipe"), count("branch"), count("lamp"));
    }
    Ok(())
}
