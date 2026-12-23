// Puts a .br and a .gz copy next to every text file and the engine, so that the server has nothing to compress.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { brotliCompress, constants, gzip } from 'node:zlib'

const [folder] = process.argv.slice(2)
const files = readdirSync(folder, { recursive: true, withFileTypes: true })
  .filter((f) => f.isFile() && /\.(html|js|css|txt|wasm|svg)$/.test(f.name))
  .map((f) => join(f.parentPath, f.name))

const br = promisify(brotliCompress)
const gz = promisify(gzip)
const next = async () => {
  for (let path = files.pop(); path; path = files.pop()) {
    const text = readFileSync(path)
    const size = { [constants.BROTLI_PARAM_SIZE_HINT]: text.length }
    writeFileSync(`${path}.br`, await br(text, { params: size }))
    writeFileSync(`${path}.gz`, await gz(text, { level: 9 }))
  }
}
await Promise.all([next(), next(), next(), next()])
