// The size check (design-m2-m3 section 5): the gzip sizes of the built JavaScript, CSS, HTML and wasm,
// fonts excluded, must stay within 400,000 bytes.
import { readFileSync, readdirSync } from 'node:fs';
import { extname, join } from 'node:path';
import { gzipSync } from 'node:zlib';

const LIMIT = 400_000;
const COUNTED = new Set(['.js', '.css', '.html', '.wasm']);

/** Every file under `dir`, recursively. */
const files = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(join(dir, entry.name)) : [join(dir, entry.name)],
  );

const counted = files('dist').filter((file) => COUNTED.has(extname(file)));
let total = 0;
for (const file of counted) {
  const size = gzipSync(readFileSync(file), { level: 9 }).length;
  total += size;
  console.log(`${String(size).padStart(8)}  ${file}`);
}
console.log(`${String(total).padStart(8)}  in all, of ${LIMIT} allowed`);
if (counted.length === 0 || total > LIMIT) process.exit(1);
