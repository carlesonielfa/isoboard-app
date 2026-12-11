// Draws the Windows app icon: the white logo on the dark squircle tile from
// src-tauri/icons/windows/tile.json.
import { spawnSync } from 'node:child_process';
import { copyFile, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const icons = resolve(root, 'src-tauri/icons');
const tile = JSON.parse(await readFile(resolve(icons, 'windows/tile.json'), 'utf8'));
const logo = await readFile(resolve(root, 'static/logo.svg'), 'utf8');

// Inkscape keeps the unfilleted outline in `inkscape:original-d`; only the
// plain `d` attributes are the drawn logo.
const paths = [...logo.matchAll(/\sd="([^"]+)"/g)].map(([, d]) => d);
if (paths.length !== 3) throw new Error(`Expected 3 logo paths, found ${paths.length}.`);

const SIZE = 1024;
const LOGO_VIEWBOX = 264.58333;

// A superellipse |x|^n + |y|^n = 1.
const steps = 720;
const outline = Array.from({ length: steps }, (_, step) => {
  const angle = (step / steps) * 2 * Math.PI;
  const along = (value) => Math.sign(value) * Math.abs(value) ** (2 / tile.exponent);
  const x = ((along(Math.cos(angle)) + 1) * SIZE) / 2;
  const y = ((along(Math.sin(angle)) + 1) * SIZE) / 2;
  return `${x.toFixed(2)},${y.toFixed(2)}`;
}).join(' ');

const side = SIZE * tile.artworkScale;
const offset = (SIZE - side) / 2;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">
  <defs>
    <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="${tile.top}"/>
      <stop offset="1" stop-color="${tile.bottom}"/>
    </linearGradient>
  </defs>
  <polygon points="${outline}" fill="url(#tile)"/>
  <g transform="translate(${offset} ${offset}) scale(${side / LOGO_VIEWBOX})" fill="#ffffff">
${paths.map((d) => `    <path d="${d}"/>`).join('\n')}
  </g>
</svg>
`;

const work = await mkdtemp(join(tmpdir(), 'isoboard-windows-icon-'));
try {
  const source = join(work, 'icon.svg');
  await writeFile(source, svg);
  const result = spawnSync('bun', ['tauri', 'icon', source, '-o', work], {
    cwd: root,
    stdio: 'inherit',
    shell: process.platform === 'win32',
  });
  if (result.status !== 0) throw new Error('tauri icon failed.');
  await copyFile(join(work, 'icon.ico'), resolve(icons, 'icon.ico'));
} finally {
  await rm(work, { recursive: true, force: true });
}
