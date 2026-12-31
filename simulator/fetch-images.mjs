#!/usr/bin/env node
// Download card images (genshin-builds CDN) into ./images/<slug>.png
// Default: all playable characters + all cards used in preset decks. Pass --all for all 643.
import { readFile, writeFile, access, mkdir } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const all = !process.argv.includes('--presets-only'); // default: every card image (GUI requires all cards)
const { cards } = JSON.parse(await readFile(join(HERE, 'data', 'cards.json'), 'utf8'));
const decks = JSON.parse(await readFile(join(HERE, 'data', 'decks.json'), 'utf8'));
const wanted = new Set();
if (all) Object.values(cards).forEach((c) => wanted.add(String(c.id)));
else {
  for (const c of Object.values(cards)) if (c.kind === 'character') wanted.add(String(c.id));
  for (const d of decks) for (const id of [...d.characters, ...d.cards]) wanted.add(String(id));
}
await mkdir(join(HERE, 'images'), { recursive: true });
const queue = [...wanted];
let done = 0, failed = [];
async function worker() {
  while (queue.length) {
    const id = queue.shift();
    const c = cards[id];
    if (!c) continue;
    const out = join(HERE, 'images', `${c.slug}.png`);
    try { await access(out); done++; continue; } catch {}
    const url = `https://images.genshin-builds.com/genshin/tcg/${c.slug}.png`;
    try {
      const res = await fetch(url, { headers: { 'User-Agent': 'Mozilla/5.0' } });
      if (!res.ok) throw new Error('HTTP ' + res.status);
      const buf = Buffer.from(await res.arrayBuffer());
      if (buf.length < 1000) throw new Error('small file');
      await writeFile(out, buf);
      done++;
      if (done % 25 === 0) console.log(`downloaded ${done}/${wanted.size}`);
    } catch (e) {
      failed.push([id, c.name, c.slug, String(e)]);
      console.warn('FAIL', id, c.slug, e);
    }
  }
}
await Promise.all(Array.from({ length: 10 }, worker));
console.log(`done ${done}/${wanted.size}; failed ${failed.length}`);
if (failed.length) console.log(JSON.stringify(failed.slice(0, 20)));
