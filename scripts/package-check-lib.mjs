// Checks a finished Electron build against the source tree it was made from, and lists its downloads.
// The command is package-check.mjs.
import { createReadStream, existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { basename, join } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { extractFile, listPackage, statFile } from '@electron/asar'

const LOCALES = { win: ['en-US.pak'], mac: ['en.lproj'] }
const DOWNLOADS = {
  win: (version, arch) => [`CamFrame-Setup-${version}-Windows-${arch}.exe`, `CamFrame-Portable-${version}-Windows-${arch}.exe`],
  mac: (version, arch) => [`CamFrame-${version}-macOS-${arch}.dmg`, `CamFrame-${version}-macOS-${arch}.zip`]
}
const PE_MACHINES = { 0x8664: 'x64', 0xaa64: 'arm64' }
const MACH_O_CPUS = { 0x01000007: 'x64', 0x0100000c: 'arm64' }

/** The unpacked apps electron-builder leaves in dist, for example `win-unpacked` or `mac-arm64/CamFrame.app`. */
export function findApps(dist) {
  const apps = []
  for (const entry of readdirSync(dist, { withFileTypes: true }).filter((item) => item.isDirectory())) {
    const folder = join(dist, entry.name)
    if (existsSync(join(folder, 'resources', 'app.asar'))) {
      const exe = readdirSync(folder).find((name) => name.endsWith('.exe'))
      apps.push({ platform: 'win', asar: join(folder, 'resources', 'app.asar'), executable: exe && join(folder, exe), locales: [join(folder, 'locales')] })
    }
    for (const name of readdirSync(folder).filter((item) => item.endsWith('.app'))) {
      const contents = join(folder, name, 'Contents')
      apps.push({
        platform: 'mac',
        asar: join(contents, 'Resources', 'app.asar'),
        executable: join(contents, 'MacOS', basename(name, '.app')),
        locales: [join(contents, 'Frameworks', 'Electron Framework.framework', 'Versions', 'A', 'Resources')]
      })
    }
  }
  return apps
}

/** The processor a Windows or Mac program is built for, read from its own header. */
export function executableArch(bytes) {
  if (bytes.length >= 0x40 && bytes.toString('latin1', 0, 2) === 'MZ') {
    const header = bytes.readUInt32LE(0x3c)
    if (bytes.length < header + 6 || bytes.toString('latin1', header, header + 4) !== 'PE\0\0') return 'unknown'
    return PE_MACHINES[bytes.readUInt16LE(header + 4)] ?? 'unknown'
  }
  if (bytes.length >= 8 && bytes.readUInt32LE(0) === 0xfeedfacf) return MACH_O_CPUS[bytes.readUInt32LE(4)] ?? 'unknown'
  return 'unknown'
}

function sourceFiles(root) {
  return readdirSync(join(root, 'src'), { recursive: true, withFileTypes: true })
    .filter((item) => item.isFile())
    .map((item) => join(item.parentPath, item.name).slice(root.length + 1).replaceAll('\\', '/'))
}

/** Every way the packaged app differs from the source tree at `root`. Empty when it is exactly that tree. */
export function packageProblems({ root, app, arch }) {
  const problems = []
  const packed = listPackage(app.asar)
    .map((name) => name.replaceAll('\\', '/').replace(/^\//, ''))
    .filter((name) => !statFile(app.asar, join(name)).files)
  const expected = ['package.json', ...sourceFiles(root)]
  for (const name of expected.filter((file) => !packed.includes(file))) problems.push(`${name} is missing from the package`)
  for (const name of packed.filter((file) => !expected.includes(file))) problems.push(`${name} is in the package but not in the source`)
  for (const name of packed.filter((file) => file.startsWith('src/') && expected.includes(file))) {
    if (!extractFile(app.asar, join(name)).equals(readFileSync(join(root, name)))) problems.push(`${name} differs from the source`)
  }
  if (packed.includes('package.json')) {
    const ours = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
    const theirs = JSON.parse(extractFile(app.asar, 'package.json').toString('utf8'))
    for (const key of ['name', 'version', 'type', 'main']) {
      if (ours[key] !== theirs[key]) problems.push(`package.json ${key} is ${theirs[key]}, the source says ${ours[key]}`)
    }
  }
  const built = app.executable ? executableArch(readFileSync(app.executable)) : 'missing'
  if (built !== arch) problems.push(`the program is built for ${built}, not ${arch}`)
  const languages = app.locales.flatMap((folder) => readdirSync(folder)).filter((name) => /\.(pak|lproj)$/.test(name) && !/^(resources|chrome_)/.test(name))
  if (languages.join() !== LOCALES[app.platform].join()) problems.push(`languages are ${languages.join(', ') || 'none'}, expected ${LOCALES[app.platform].join(', ')}`)
  return problems
}

/** Name, size and SHA-256 of every download in dist. */
export async function listDownloads(dist) {
  const names = readdirSync(dist).filter((name) => /\.(exe|dmg|zip)$/.test(name)).sort()
  return Promise.all(names.map(async (name) => {
    const hash = createHash('sha256')
    await pipeline(createReadStream(join(dist, name)), hash)
    return { name, bytes: statSync(join(dist, name)).size, sha256: hash.digest('hex') }
  }))
}

/** Downloads this platform, version and processor should have but do not, and any that should not be there. */
export function downloadProblems(downloads, { platform, version, arch }) {
  const names = downloads.map(({ name }) => name)
  const expected = DOWNLOADS[platform](version, arch)
  return [
    ...expected.filter((name) => !names.includes(name)).map((name) => `the download ${name} is missing`),
    ...names.filter((name) => !expected.includes(name)).map((name) => `${name} is not a download of ${version} for ${arch}`)
  ]
}

export async function checkBuild({ root, arch }) {
  const dist = join(root, 'dist')
  const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
  const apps = findApps(dist)
  const downloads = await listDownloads(dist)
  const [app] = apps
  const problems = apps.length === 1
    ? [...packageProblems({ root, app, arch }), ...downloadProblems(downloads, { platform: app.platform, version, arch })]
    : [`dist has ${apps.length} unpacked apps, expected 1`]
  return { version, arch, downloads, problems }
}

export function report({ version, arch, downloads, problems }) {
  return [
    `### CamFrame ${version} ${arch}`,
    '',
    problems.length ? 'The package does not match the source:' : 'The package holds exactly the source it was built from.',
    ...(problems.length ? ['', ...problems.map((problem) => `- ${problem}`)] : []),
    '',
    '| Download | Bytes | SHA-256 |',
    '| --- | --- | --- |',
    ...downloads.map(({ name, bytes, sha256 }) => `| ${name} | ${bytes} | \`${sha256}\` |`),
    ''
  ].join('\n')
}
