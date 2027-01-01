import assert from 'node:assert/strict'
import test from 'node:test'
import { grid } from 'sator-wasm'

test('a grid is centered and X changes fastest', () => {
  assert.deepEqual(grid([2, 3, 1], [1, 2, 5]).slice(0, 9), Float32Array.of(-0.5, -2, 0, 0.5, -2, 0, -0.5, 0, 0))
  assert.deepEqual(grid([2, 1, 1]), Float32Array.of(-0.5, 0, 0, 0.5, 0, 0))
  assert.equal(grid([0, 3, 1]).length, 0)
})

test('results stay the same after later calls', () => {
  const first = grid([2, 1, 1])
  assert.equal(grid([128, 128, 128]).length, 3 * 128 ** 3)
  assert.deepEqual(first, Float32Array.of(-0.5, 0, 0, 0.5, 0, 0))
})

test('memory is released', () => {
  // Together these need 5 GB, more than WebAssembly can hold.
  for (let i = 0; i < 200; i++) grid([128, 128, 128])
})

test('mistakes are reported', () => {
  for (const count of [undefined, 3, [1, 1], [1, 1, 1.5], [1, 1, -1], [1, 1, '1'], [1, 1, NaN], [1, , 1], [4096, 4096, 4096]]) {
    assert.throws(() => grid(count), RangeError)
  }
  assert.throws(() => grid([5e9, 1, 1]), /has 5000000000 points, and it can have up to 22369621/)
  assert.throws(() => grid([1000, 1, 1], [3e38, 1, 1]), /too large for 32 bits/)
  for (const spacing of [null, 1, [1, 1], [1, 1, '1'], [1, 1, NaN], [1, 1, 1e39]]) {
    assert.throws(() => grid([1, 1, 1], spacing), RangeError)
  }
})
