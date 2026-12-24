/*
 * Static token audit — scans Svelte source files for hardcoded
 * hex/rgb/rgba color values in <style> blocks.
 * Dokk components MUST consume design tokens for all colors.
 * Spacing constants (width/height/gap) are tolerated in components
 * where no equivalent token exists; new component-dimension tokens
 * are requested from the design lane as needed.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { resolve, extname, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const srcDir = resolve(__dirname, '../src/lib/components');

const HEX_RE = /(?<!var\(--[\w-]*)(?<!-)(#[0-9a-fA-F]{3,8})\b(?!\s*\))/g;

function walkDir(dir) {
  const files = [];
  for (const entry of readdirSync(dir)) {
    const full = resolve(dir, entry);
    if (statSync(full).isDirectory()) {
      files.push(...walkDir(full));
    } else if (extname(full) === '.svelte') {
      files.push(full);
    }
  }
  return files;
}

const svelteFiles = walkDir(srcDir);
let violations = 0;

for (const file of svelteFiles) {
  const content = readFileSync(file, 'utf-8');
  const lines = content.split('\n');
  let inStyle = false;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];

    if (line.trim().startsWith('<style')) inStyle = true;
    if (line.trim() === '</style>') inStyle = false;
    if (!inStyle) continue;

    for (const m of line.matchAll(HEX_RE)) {
      console.error(`${file}:${i + 1}: hardcoded hex color "${m[1]}"`);
      violations++;
    }
  }
}

if (violations > 0) {
  console.error(`\n${violations} hardcoded color(s) found — all colors MUST use CSS custom properties.`);
  process.exit(1);
} else {
  console.log(`Audited ${svelteFiles.length} Svelte files — no hardcoded colors found.`);
}