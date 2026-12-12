// Writes and merges latest.json, the manifest installed apps read to find an
// update. Each platform's release script writes a manifest with its own entry;
// the release workflow merges them into the one it publishes.
//
//   bun scripts/update-manifest.mjs write <out> <platform> <asset> <signature file>
//   bun scripts/update-manifest.mjs merge <out> <manifest>...
import { readFileSync, writeFileSync } from 'node:fs';

const [command, out, ...rest] = process.argv.slice(2);

function fail(message) {
  console.error(`update-manifest: ${message}`);
  process.exit(1);
}

function save(manifest) {
  writeFileSync(out, JSON.stringify(manifest, null, 2) + '\n');
}

if (command === 'write' && rest.length === 3) {
  const [platform, asset, signatureFile] = rest;
  const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
  // Installed apps read the manifest URL from services.jsonc; the asset is
  // published next to it in the same repository's release.
  const services = readFileSync('config/services.jsonc', 'utf8');
  const manifestUrl = services.match(/^ *"manifestUrl": "(.*)",$/m)?.[1] ?? '';
  const suffix = '/releases/latest/download/latest.json';
  if (!manifestUrl.endsWith(suffix)) fail(`services.jsonc manifestUrl must end in ${suffix}`);
  const repository = manifestUrl.slice(0, -suffix.length);
  // The full changelog lets installed apps show every newer version's notes
  // before they download the update. build.rs has already validated its format.
  const changelog = readFileSync('CHANGELOG.md', 'utf8').replace(/\n+$/, '');
  const lines = changelog.split('\n');
  const heading = lines.findIndex(
    (line) => line === `## ${version}` || line.startsWith(`## ${version} `),
  );
  if (heading < 0) fail(`CHANGELOG.md has no section for ${version}`);
  const next = lines.findIndex((line, index) => index > heading && line.startsWith('## '));
  const notes = lines.slice(heading + 1, next < 0 ? undefined : next).join('\n');
  save({
    version,
    notes: notes.trim(),
    changelog: changelog + '\n',
    pub_date: new Date().toISOString(),
    platforms: {
      [platform]: {
        signature: readFileSync(signatureFile, 'utf8').trim(),
        url: `${repository}/releases/download/v${version}/${asset}`,
      },
    },
  });
} else if (command === 'merge' && rest.length > 0) {
  const manifests = rest.map((path) => JSON.parse(readFileSync(path, 'utf8')));
  const [first] = manifests;
  const platforms = {};
  for (const manifest of manifests) {
    for (const field of ['version', 'notes', 'changelog']) {
      if (manifest[field] !== first[field]) fail(`the manifests disagree on ${field}`);
    }
    for (const [platform, entry] of Object.entries(manifest.platforms)) {
      if (platforms[platform]) fail(`${platform} appears in more than one manifest`);
      platforms[platform] = entry;
    }
  }
  save({ ...first, pub_date: new Date().toISOString(), platforms });
} else {
  fail('usage: write <out> <platform> <asset> <signature file> | merge <out> <manifest>...');
}
