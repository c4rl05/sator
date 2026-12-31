# sator-wasm

Deterministic procedural content generation for JavaScript and TypeScript. It is [Sator](https://github.com/c4rl05/sator), a Rust library, compiled to WebAssembly.

It is at an early stage: only `grid` is available from JavaScript so far, and the API can change freely until 1.0.

```sh
npm install sator-wasm
```

```js
import { grid } from 'sator-wasm'

// 20 × 20 × 30 points, 1 apart, centered on the origin.
const positions = grid([20, 20, 30], [1, 1, 1])
```

The result is a `Float32Array` with X, Y and Z for each point, ready to upload to a GPU.

It is an ES module without dependencies, for browsers and Node.js. The WebAssembly is included in it, so there is no file to load.

## License

MIT
