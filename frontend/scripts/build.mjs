import * as esbuild from 'esbuild-wasm';
import fs from 'node:fs';
import path from 'node:path';

const distDir = path.resolve('dist');
fs.rmSync(distDir, { recursive: true, force: true });
fs.mkdirSync(path.join(distDir, 'assets'), { recursive: true });

// Copy public assets
const publicDir = path.resolve('public');
if (fs.existsSync(publicDir)) {
  for (const file of fs.readdirSync(publicDir)) {
    fs.copyFileSync(path.join(publicDir, file), path.join(distDir, file));
  }
}

await esbuild.build({
  entryPoints: ['src/main.tsx'],
  bundle: true,
  minify: true,
  sourcemap: false,
  format: 'esm',
  jsx: 'automatic',
  // Code-split so heavy optional features (the ElevenLabs voice SDK) load on demand.
  splitting: true,
  outdir: 'dist/assets',
  entryNames: 'index',
  chunkNames: 'chunk-[hash]',
  external: ['/cotton.svg', '/felt.svg'],
  define: {
    'import.meta.env.VITE_API_URL': JSON.stringify(process.env.VITE_API_URL ?? ''),
  },
  loader: {
    '.svg': 'file',
  },
});

const html = fs
  .readFileSync('index.html', 'utf8')
  .replace(
    '<script type="module" src="/src/main.tsx"></script>',
    '<link rel="stylesheet" href="/assets/index.css" />\n    <script type="module" src="/assets/index.js"></script>'
  );

fs.writeFileSync(path.join(distDir, 'index.html'), html);
console.log('Built dist/index.html and dist/assets/*');
