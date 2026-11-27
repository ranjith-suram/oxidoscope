// Copies the shared preview bundle (ui/dist) into media/ui so it ships inside the VSIX.
import { cpSync, existsSync, rmSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const from = resolve(here, '../../../ui/dist');
const to = resolve(here, '../media/ui');

if (!existsSync(from)) {
  console.error(`missing ${from}: run \`pnpm --filter @oxidoscope/ui build\` first`);
  process.exit(1);
}
rmSync(to, { recursive: true, force: true });
cpSync(from, to, { recursive: true });
console.log(`copied ${from} -> ${to}`);
