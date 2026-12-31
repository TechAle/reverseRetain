#!/usr/bin/env node
// Scarica i dati risolti delle carte (personaggi + azioni) da Nanoka CC
// (versione 7.3.50) per completare i valori numerici mancanti ("?") nei dati
// di genshin-builds / dvaJi/genshin-data.
//
// Uso: node scripts/fetch-nanoka.mjs
// Output: data/nanoka-7.3.50-en.json

import { readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const VERSION = "7.3.50";
const BASE = `https://static.nanoka.cc/gi/${VERSION}/en/gcg`;
const HERE = dirname(fileURLToPath(import.meta.url));
const OUT = join(HERE, "..", "data", `nanoka-${VERSION}-en.json`);

const cards = JSON.parse(await readFile(join(HERE, "..", "data", "cards.json"), "utf8"));
const ids = [
  ...cards.en.characterCards.map((c) => c._id),
  ...cards.en.actionCards.map((c) => c._id),
];

async function fetchJson(url, attempts = 3) {
  let lastError;
  for (let i = 0; i < attempts; i++) {
    try {
      const res = await fetch(url);
      if (res.status === 404) return null;
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return await res.json();
    } catch (err) {
      lastError = err;
      if (i < attempts - 1) await new Promise((r) => setTimeout(r, 800 * (i + 1)));
    }
  }
  throw lastError;
}

const keywords = await fetchJson(`${BASE}/keyword.json`);
const rawCardIndex = await fetchJson(`${BASE}/card.json`) || {};
const cardIndex = Object.fromEntries(
  Object.entries(rawCardIndex).map(([id, v]) => [id, v?.name ?? ""]),
);
const result = {
  version: VERSION,
  fetchedAt: new Date().toISOString(),
  keywords,
  cardIndex,
  cards: {},
};

let ok = 0;
let missing = [];
const queue = [...ids];
const concurrency = 10;

async function worker() {
  while (queue.length) {
    const id = queue.shift();
    const data = await fetchJson(`${BASE}/${id}.json`);
    if (data) {
      result.cards[id] = data;
      ok++;
    } else {
      missing.push(id);
    }
    if ((ok + missing.length) % 100 === 0) {
      console.log(`Progress: ${ok + missing.length}/${ids.length} (missing ${missing.length})`);
    }
  }
}

await Promise.all(Array.from({ length: concurrency }, worker));

await writeFile(OUT, JSON.stringify(result));
console.log(`Saved ${OUT}: ${ok} cards, ${missing.length} missing (${missing.join(", ") || "none"})`);
