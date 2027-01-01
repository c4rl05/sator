import bytes from './wasm-bytes.js'

const wasm = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports
const MAX_POINTS = Math.floor(256 * 1024 * 1024 / 12)

function triple(value, name, valid) {
  if (!Array.isArray(value) || value.length !== 3 || ![...value].every(valid)) {
    throw new RangeError(`${name} must be 3 ${name === 'count' ? 'whole numbers from 0' : 'finite numbers'}`)
  }
}

/** A box of points centered on the origin, as X Y Z for each point. X changes fastest, then Y, then Z. */
export function grid(count, spacing = [1, 1, 1]) {
  triple(count, 'count', n => Number.isInteger(n) && n >= 0)
  triple(spacing, 'spacing', n => typeof n === 'number' && Number.isFinite(Math.fround(n)))
  const points = count[0] * count[1] * count[2]
  if (points > MAX_POINTS) throw new RangeError(`the grid has ${points} points, and it can have up to ${MAX_POINTS}`)
  if (points === 0) return new Float32Array()
  const geometry = wasm.grid(...count, ...spacing)
  if (!geometry) throw new RangeError('the positions of the grid are too large for 32 bits, or there is no memory for them')
  // A copy, because the memory is released and can move.
  const positions = new Float32Array(wasm.memory.buffer, wasm.positions(geometry), points * 3).slice()
  wasm.free(geometry)
  return positions
}
