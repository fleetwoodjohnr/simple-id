// Copies the installers into <out> under predictable names without spaces:
//   Simple-ID_<version>_<build>.<ext>
//   node scripts/collect.mjs <target release dir> <out> <build> <bundles>
// Fails if an installer asked for in <bundles> is missing. The macOS `app` folder is archived by
// the workflow, not copied here.
import { copyFileSync, mkdirSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'

const [release, out, build, bundles] = process.argv.slice(2)
const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
const kinds = { appimage: '.AppImage', deb: '.deb', rpm: '.rpm', nsis: '-setup.exe', msi: '.msi', dmg: '.dmg' }

mkdirSync(out, { recursive: true })
for (const bundle of bundles.split(',').filter((b) => b !== 'app')) {
  const suffix = kinds[bundle]
  const dir = path.join(release, 'bundle', bundle)
  const found = readdirSync(dir).filter((f) => suffix && f.endsWith(suffix))
  if (found.length !== 1) throw new Error(`expected one ${bundle} installer in ${dir}, found ${found.length}`)
  copyFileSync(path.join(dir, found[0]), path.join(out, `Simple-ID_${version}_${build}${suffix}`))
}
