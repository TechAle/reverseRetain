#!/usr/bin/env node
// Scarica tutte le carte di Genius Invokation TCG (Genshin Impact) dai dati
// di genshin-builds.com (repo dvaJi/genshin-data) e genera cards.json ordinato.
//
// Uso: node scripts/fetch-cards.mjs
// Richiede Node 18+ e git. Nessuna dipendenza npm.

import { execFileSync } from "node:child_process";
import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Sito di riferimento: https://genshin-builds.com/en/tcg
// Dati sorgente: https://github.com/dvaJi/genshin-data
const DATA_REPO = "https://github.com/dvaJi/genshin-data.git";
const SITE = "https://genshin-builds.com/en/tcg";

// Lingue salvate nel file. Le chiavi brevi sono usate come chiavi JSON.
const LANGUAGES = {
  en: "english",
  it: "italian",
  zh: "chinese-simplified",
};

// Cartelle del repo -> sezioni di cards.json
const FOLDERS = [
  ["characterCards", "tcg_characters"],
  ["actionCards", "tcg_action"],
];

// Ordine dei tipi di carta azione: equipaggiamento, supporto, evento.
const ACTION_TYPE_RANK = {
  "Equipment Card": 0,
  "Support Card": 1,
  "Event Card": 2,
};

const OUT_FILE = join(dirname(fileURLToPath(import.meta.url)), "..", "data", "cards.json");

function git(args, cwd) {
  return execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
}

async function sparseClone() {
  const dir = await mkdtemp(join(tmpdir(), "genshin-tcg-data-"));
  git(["clone", "--depth", "1", "--filter=blob:none", "--sparse", DATA_REPO, dir]);
  const paths = [];
  for (const repoLang of Object.values(LANGUAGES)) {
    for (const [, folder] of FOLDERS) paths.push(`src/data/${repoLang}/${folder}`);
  }
  git(["sparse-checkout", "set", ...paths], dir);
  return dir;
}

async function readFolder(root, repoLang, folder) {
  const dir = join(root, "src", "data", repoLang, folder);
  const files = (await readdir(dir)).filter((f) => f.endsWith(".json")).sort();
  const cards = [];
  for (const file of files) {
    const raw = await readFile(join(dir, file), "utf8");
    cards.push({ file, card: JSON.parse(raw) });
  }
  return cards;
}

const root = await sparseClone();
try {
  const commit = git(["rev-parse", "HEAD"], root);

  // Prima l'inglese: serve a ricavare il tipo carta per l'ordinamento delle azioni.
  const actionRankByFile = new Map();
  for (const { file, card } of await readFolder(root, LANGUAGES.en, "tcg_action")) {
    const rank = ACTION_TYPE_RANK[card.attributes?.card_type] ?? 99;
    actionRankByFile.set(file, rank);
  }

  const output = {
    meta: {
      title: "Genshin Impact — Genius Invokation TCG cards",
      site: SITE,
      dataRepo: "https://github.com/dvaJi/genshin-data",
      dataCommit: commit,
      fetchedAt: new Date().toISOString(),
      languages: LANGUAGES,
      counts: {},
      ordering: {
        characterCards: "_id crescente (raggruppa per elemento)",
        actionCards: "card_type (equipaggiamento, supporto, evento), poi _id crescente",
        enemyCards: "_id crescente",
      },
      notes:
        "Dati presi dal repo dvaJi/genshin-data, la stessa sorgente usata da genshin-builds.com/en/tcg. " +
        "Le carte sono organizzate in characterCards (personaggi giocabili), actionCards (azioni) e " +
        "enemyCards (mostri/nemici). Alcune descrizioni abilità contengono '?' al posto dei valori " +
        "numerici: è un limite della fonte, non sono stati inventati né completati.",
    },
  };

  const counts = { characterCards: 0, actionCards: 0, enemyCards: 0, total: 0 };

  for (const [shortLang, repoLang] of Object.entries(LANGUAGES)) {
    output[shortLang] = {};
    for (const [key, folder] of FOLDERS) {
      const entries = await readFolder(root, repoLang, folder);
      const sortKey = (entry) => {
        const rank = key === "actionCards" ? actionRankByFile.get(entry.file) ?? 99 : 0;
        return [rank, entry.card._id];
      };
      entries.sort((a, b) => {
        const [ra, ia] = sortKey(a);
        const [rb, ib] = sortKey(b);
        return ra - rb || ia - ib;
      });
      output[shortLang][key] = entries.map((e) => e.card);
      if (shortLang === "en") counts[key] = entries.length;
    }
  }

  counts.total = counts.characterCards + counts.actionCards + counts.enemyCards;
  output.meta.counts = counts;

  await writeFile(OUT_FILE, JSON.stringify(output, null, 2) + "\n", "utf8");
  console.log(`Commit dati: ${commit}`);
  console.log(
    `Scritto ${OUT_FILE} (${counts.total} carte: ${counts.characterCards} personaggi, ` +
      `${counts.actionCards} azioni, ${counts.enemyCards} nemici — x ${Object.keys(LANGUAGES).length} lingue)`,
  );
} finally {
  await rm(root, { recursive: true, force: true });
}
