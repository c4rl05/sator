//! Reduces a varied piece of geometry to one number, to compare platforms bit for bit.

use sator::operations::{Transform, copy_to_points, delete, grid, merge, set_attribute, transform};
use sator::kit::{Along, Growth, Piece, Place, Rule, Socket, Solid, grow};
use sator::{Attribute, Field, Geometry, Level, Values};

#[allow(dead_code)]
#[path = "blocks.rs"]
pub mod blocks;

#[allow(dead_code)]
pub const EXPECTED: u32 = 2434473026;

/// Pipes one unit long, that go on or turn.
pub fn pipes() -> Vec<Piece> {
    let socket = |name: &str, at, out, up| Socket { name: name.into(), at, out, up, length: 0.0 };
    let piece = |name: &str, sockets| {
        let solid = vec![Solid { center: [0.5, 0.0, 0.0], size: [1.0, 1.0, 1.0] }];
        Piece { name: name.into(), solid, clearance: vec![], sockets }
    };
    let up = [0.0, 1.0, 0.0];
    let (start, end) = (socket("in", [0.0; 3], [-1.0, 0.0, 0.0], up), socket("end", [1.0, 0.0, 0.0], [1.0, 0.0, 0.0], up));
    let (side, other) = (socket("end", [0.5, 0.0, 0.5], [0.0, 0.0, 1.0], up), socket("end", [0.5, 0.0, -0.5], [0.0, 0.0, -1.0], up));
    vec![piece("cross", vec![side.clone(), other]), piece("straight", vec![start.clone(), end]), piece("elbow", vec![start, side])]
}

pub fn start() -> Geometry {
    let mut start = Geometry::from_points(vec![[-0.5, 0.0, 0.0]]);
    start.set_attribute(Level::Point, "name", Attribute::new(1, Values::String(vec!["cross".into()])).unwrap()).unwrap();
    start
}

pub fn growth() -> Growth {
    let place = |piece: &str, turns: &[f64], weight| Place { piece: piece.into(), socket: "in".into(), turns: turns.to_vec(), weight };
    let places = vec![place("straight", &[0.0], 1.0), place("elbow", &[0.0, 90.0, 180.0, 270.0], 1.0)];
    let rules = vec![Rule { from: "end".into(), along: Along::Middle, chance: 1.0.into(), places }];
    Growth { seed: 1, rules, most: 200, generations: 1000, retreat: 3, from: None, within: None, step: 0.5, inherit: vec![] }
}

#[unsafe(no_mangle)]
pub extern "C" fn checksum() -> u32 {
    let p = Field::position;
    let set = |g, name, field: Field| set_attribute(&g, Level::Point, name, &field).unwrap();
    let g = grid([20, 20, 30], [0.7, 0.9, 1.1]);
    let g = set(g, "id", Field::Number);
    let g = delete(&g, Level::Point, &Field::vector([p().component(0), p().component(1)]).length().less(3.0)).unwrap();
    let turn = Field::random(1, 9) * 6.0 + p().component(2) * 0.13;
    let g = set(g, "orient", Field::vector([0.0.into(), turn.clone().sin(), 0.0.into(), turn.cos()]));
    let g = set(g, "pscale", Field::noise(p() * 0.37, 3).abs().sqrt() + 0.1);
    let g = set(g, "P", p() + (Field::random(3, 5) - 0.5) * Field::attribute("pscale"));
    let g = delete(&g, Level::Point, &Field::attribute("pscale").modulo(0.3).greater(0.25)).unwrap();
    // Not a number where X is negative. Platforms differ in the bits of those.
    let g = set(g, "root", p().component(0).sqrt());
    let mut sum = 0x811C_9DC5u32;
    for name in ["P", "orient", "pscale", "root"] {
        for value in g.attribute(Level::Point, name).unwrap().floats().unwrap() {
            sum = (sum ^ value.to_bits()).wrapping_mul(0x0100_0193).rotate_left(5);
        }
    }
    // The same pipes, turned so that their numbers are not whole.
    let start = set(start(), "orient", Field::vector([0.1.into(), 0.2.into(), 0.3.into(), 0.9.into()]));
    let pipes = grow(&start, &pipes(), &growth()).unwrap();
    // A block far away, which uses fields for where pieces are, and ids.
    let block = blocks::block(1, [1_000_000, -7, 3]).unwrap();
    // The pipes on points that look along N, all moved, with normals that lean.
    let points = set(grid([3, 2, 1], [9.1, 8.3, 1.0]), "N", Field::noise(p() * 0.3 + 0.2, 4) + [0.1, 0.2, 0.3]);
    let points = set(points, "pscale", Field::random(1, 2) + 0.5);
    let change = Transform { translate: [1.0, 2.0, 3.0], rotate: [10.0, 20.0, 30.0], scale: [1.1, 0.7, 1.3] };
    let copies = transform(&merge([&copy_to_points(&pipes, &points).unwrap(), &block]).unwrap(), &change).unwrap();
    let cables = blocks::cables(1, [1_000_000, -7, 3], &block).unwrap();
    sum = cables.positions().iter().fold(sum, |sum, x| (sum ^ x.to_bits()).wrapping_mul(0x0100_0193).rotate_left(5));
    let values = [&pipes, &block, &copies].into_iter().flat_map(|g| ["P", "orient"].map(|name| g.attribute(Level::Point, name).unwrap().floats().unwrap()));
    for value in values.flatten() {
        sum = (sum ^ value.to_bits()).wrapping_mul(0x0100_0193).rotate_left(5);
    }
    sum
}
