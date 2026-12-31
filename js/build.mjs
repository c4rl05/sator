// Compiles the library and stores it as a module, so importing it needs no fetch or bundler setup.
import { execFileSync } from 'node:child_process'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const target = 'wasm32-unknown-unknown'
const root = new URL('../', import.meta.url)

// The crate and the package are released together, with the same version.
const crate = readFileSync(new URL('Cargo.toml', root), 'utf8').match(/^version = "(.+)"/m)[1]
const { version } = JSON.parse(readFileSync(new URL('package.json', import.meta.url), 'utf8'))
if (version !== crate) throw new Error(`package.json has version ${version} and Cargo.toml has ${crate}`)

execFileSync('cargo', ['build', '--quiet', '--locked', '--release', '--package', 'sator-wasm', '--target', target], {
  cwd: fileURLToPath(root),
  stdio: 'inherit'
})
const bytes = readFileSync(new URL(`target/${target}/release/sator_wasm.wasm`, root))
writeFileSync(new URL('wasm-bytes.js', import.meta.url), `export default new Uint8Array([${bytes.join(',')}])\n`)
copyFileSync(new URL('LICENSE', root), new URL('LICENSE', import.meta.url))
