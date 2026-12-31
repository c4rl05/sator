//! Reduces a varied piece of geometry to one number, to compare platforms bit for bit.

use sator::operations::{delete, grid, set_attribute};
use sator::{Field, Level};

#[allow(dead_code)]
pub const EXPECTED: u32 = 2898769704;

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
    sum
}
