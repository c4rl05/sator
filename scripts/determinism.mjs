// Checks that WebAssembly gives the same bits as the native tests expect.
// Run from the repository: node scripts/determinism.mjs
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const target = 'wasm32-unknown-unknown'
execFileSync('cargo', ['build', '--quiet', '--release', '--example', 'checksum', '--target', target], { stdio: 'inherit' })
const { instance } = await WebAssembly.instantiate(readFileSync(`target/${target}/release/examples/checksum.wasm`))
const found = instance.exports.checksum() >>> 0
const expected = Number(readFileSync('examples/checksum.rs', 'utf8').match(/EXPECTED: u32 = (\d+)/)[1])
console.log(`WebAssembly ${found}, expected ${expected}`)
if (found !== expected) process.exit(1)
