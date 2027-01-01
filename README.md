# Sator

Deterministic procedural content generation in Rust, for native and WebAssembly.

Sator takes a description of how to build something and returns geometry with attributes, as plain arrays. The same description and seed give the same result, bit for bit, on every platform. It does not draw, read files or know what the geometry is for.

It is at an early stage, and the API can change freely until 1.0.

## Example

A grid of points with a tunnel through it, and a random size for each point:

```rust
use sator::operations::{delete, grid, set_attribute};
use sator::{Error, Field, Level};

fn main() -> Result<(), Error> {
    let p = Field::position;
    let distance = Field::vector([p().component(0), p().component(1)]).length();

    let points = grid([20, 20, 30], [1.0, 1.0, 1.0])?;
    let points = delete(&points, Level::Point, &distance.less(3.0))?;
    let points = set_attribute(&points, Level::Point, "pscale", &(Field::random(1, 7) * 0.5))?;

    println!("{} points", points.count(Level::Point));
    Ok(())
}
```

`distance` and `Field::random` are fields: descriptions of a value, computed for each element when an operation needs it.

## What it has

- **Geometry** with Houdini's data model: points, vertices, primitives and detail, with attributes and groups
- **Fields**: attributes, math, noise and randomness
- **Operations**: `grid`, `delete`, `set_attribute`, `merge`, `transform`, `copy_to_points` and `copy_named_to_points`
- **Kits**: `grow` joins pieces at their sockets, such as pipes or scaffolds, without overlaps, and `hang` adds cables between them. Both report why places stayed empty. The documentation of `kit` has a small example, and [`blocks.rs`](examples/blocks.rs) is an endless world

See [the architecture](docs/ARCHITECTURE.md) for the design and what comes next.

## Tests

```sh
cargo test
```

To check that WebAssembly gives the same bits as native, with Node.js and the `wasm32-unknown-unknown` target installed:

```sh
node scripts/determinism.mjs
```

## License

[MIT](LICENSE)
