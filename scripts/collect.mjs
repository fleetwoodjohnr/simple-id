// Copies the packages into <out> under predictable names without spaces:
//   Simple-ID_<version>_<build>.<ext>
//   node scripts/collect.mjs <target release dir> <out> <build>
// Fails if a package is missing.
import { copyFileSync, mkdirSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'

const [release, out, build] = process.argv.slice(2)
const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
const kinds = { appimage: '.AppImage', deb: '.deb', rpm: '.rpm' }

mkdirSync(out, { recursive: true })
for (const [bundle, suffix] of Object.entries(kinds)) {
  const dir = path.join(release, 'bundle', bundle)
  const found = readdirSync(dir).filter((f) => f.endsWith(suffix))
  if (found.length !== 1) throw new Error(`expected one ${bundle} package in ${dir}, found ${found.length}`)
  copyFileSync(path.join(dir, found[0]), path.join(out, `Simple-ID_${version}_${build}${suffix}`))
}
