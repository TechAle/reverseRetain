#!/usr/bin/env node
// Headless CLI for the Genshin TCG simulator.
// Usage:
//   node headless.mjs                    interactive shell
//   node headless.mjs --script "load 0; roll; skill 0; end; state"
//   node headless.mjs --demo             quick demo run
import { readFile } from 'node:fs/promises';
import { createInterface } from 'node:readline';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Game, ELEMENTS, ELEMENT_ICON } from './engine.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const data = JSON.parse(await readFile(join(HERE, 'data', 'cards.json'), 'utf8'));
const decks = JSON.parse(await readFile(join(HERE, 'data', 'decks.json'), 'utf8'));
let game = new Game(data, decks[0]);

const C = {
  reset: '\x1b[0m', bold: '\x1b[1m', dim: '\x1b[2m', green: '\x1b[32m', red: '\x1b[31m', yellow: '\x1b[33m', cyan: '\x1b[36m', magenta: '\x1b[35m',
};
function diceStr(dice) { return dice.map((d, i) => `${i}:${ELEMENT_ICON[d] || d}`).join(' '); }
function printState() {
  const st = game.getState();
  console.log(`\n${C.bold}=== ${st.deckName} · Round ${st.round} · fase: ${st.phase} ===${C.reset}`);
  if (st.phase === 'mulligan') console.log('Fase mulligan: usa "mulligan" per tenere tutte o "mulligan 1,3" per scambiare carte (indici).');
  if (st.phase === 'choose') console.log('Scegli il personaggio attivo con "active <idx>" poi "start".');
  console.log(`Dummy: ${C.red}${st.enemy.hp}/100 HP${C.reset}`);
  console.log('Dadi:', diceStr(st.dice), `(${st.dice.length})`);
  console.log('Personaggi:');
  st.characters.forEach((c, i) => {
    const act = i === st.active ? '▶ ' : '  ';
    const eq = [c.equipmentNames?.weapon, c.equipmentNames?.artifact, ...(c.equipmentNames?.talents || []), c.equipmentNames?.technique].filter(Boolean);
    console.log(` ${act}${i}. ${c.name} — HP ${c.hp}/${c.maxHp} · Energy ${c.energy}/${c.maxEnergy}${i === st.active ? ' ★' : ''}${eq.length ? ' · Equip: ' + eq.join(', ') : ''}`);
  });
  console.log('Mano:');
  if (!st.hand.length) console.log('  (vuota)');
  st.hand.forEach((h, i) => {
    const c = h.card;
    const cost = h.costText || (c.costText || '0');
    const badges = `${h.cr ? ` CR${h.cr}` : ''}${h.emp ? ` EMP${h.emp}` : ''}`;
    console.log(`  ${i}. ${c.name}${badges} ${C.dim}[${c.typeLine || c.kind} · costo ${cost}]${C.reset}`);
    if (c.effect) console.log(`     ${C.dim}${c.effect.slice(0, 180)}${c.effect.length > 180 ? '…' : ''}${C.reset}`);
  });
  console.log(`Effetti tuoi: ${st.playerEffects.length ? st.playerEffects.map(x => x.name + (x.usage != null ? ' (u' + x.usage + ')' : '')).join(', ') : '—'}`);
  console.log(`Supporti tuoi: ${st.playerSupports.length ? st.playerSupports.map(x => x.name + (x.usage != null ? ' (u' + x.usage + ')' : '')).join(', ') : '—'}`);
  console.log(`Supporti nemici: ${st.enemySupports.length ? st.enemySupports.map(x => x.name + (x.usage != null ? ' (u' + x.usage + ')' : '')).join(', ') : '—'}`);
  console.log(`Deck: ${st.deck.length} carte · Discard: ${st.discard.length}${st.arcaneUsed ? ' · Arcane Legend già giocata' : ''}`);
}
function printLog(n = 10) {
  for (const l of game.log.slice(-n)) console.log(` [R${l.round}] ${l.text}`);
}
function findByQuery(listIds, query) {
  const q = query.trim().toLowerCase();
  return listIds.findIndex((id) => {
    const c = data.cards[String(id)];
    return c && (c.name.toLowerCase() === q || c.slug === q || String(id) === q || c.name.toLowerCase().includes(q));
  });
}
function doCommand(line) {
  const raw = line.trim();
  if (!raw) return true;
  const [cmd, ...args] = raw.split(/\s+/);
  const c = cmd.toLowerCase();
  try {
    switch (c) {
      case 'help':
        console.log(`Comandi:
  load <preset|code>     carica deck preset (vedi decks) o codice share 68 char
  mulligan [i,j,..]      conferma mulligan (senza arg = tieni tutte; con indici = scambia quelle carte)
  start                  inizia la partita (dopo aver scelto il personaggio con active <idx>)
  decks                  elenco deck preset
  state                  stato completo
  roll                   tira 8 dadi
  dice                   mostra dadi; dice <i> <Elemento> imposta; cycle <i> cambia elemento
  adddie <Elemento>      aggiungi dado; rm die <i> rimuovi dado
  skill <idx|nome>       usa skill del personaggio attivo
  card <idx> [charIdx]   gioca carta dalla mano (se equip, scegli personaggio)
  tune <handIdx> <dieIdx> Elemental Tuning: scarta carta e converti dado nell'elemento attivo
  hand                   mostra mano; draw [n] pesca; addcard <nome> aggiungi; rmcard <i> scarta
  active <idx>           cambia personaggio attivo
  dmg <n>                danno manuale al dummy; sethp <n> imposta HP dummy
  heal <charIdx> <n>     cura personaggio; energy <charIdx> <n> cambia energia
  end                    dichiara fine round (nuovi 8 dadi + pesca 2)
  undo                   annulla ultima azione
  log [n]                ultime righe di log
  quit                   esci`);
        break;
      case 'decks':
        decks.forEach((d, i) => console.log(`${i}. ${d.name} — ${d.characters.map(id => data.cards[id]?.name || id).join(', ')}`));
        break;
      case 'load': {
        const arg = args.join(' ');
        if (/^\d+$/.test(arg) && !args[1]) {
          const idx = Number(arg);
          if (!decks[idx]) { console.log('Preset non valido'); break; }
          game = new Game(data, decks[idx]);
        } else {
          const deck = Game.deckFromShareCode(data, arg.replace(/\s+/g, ''), 'Deck condiviso');
          game = new Game(data, deck);
        }
        console.log(`Caricato: ${game.deckName}`);
        break;
      }
      case 'state': printState(); break;
      case 'mulligan': {
        const idx = args.join(' ').trim();
        const arr = idx ? idx.split(/[,\s]+/).filter(Boolean).map(Number) : [];
        const r = game.confirmMulligan(arr);
        console.log(r.ok ? `${C.green}${r.message}${C.reset}` : `${C.red}${r.message}${C.reset}`);
        break;
      }
      case 'start': {
        const r = game.startGame();
        console.log(r.ok ? `${C.green}${r.message}${C.reset}` : `${C.red}${r.message}${C.reset}`);
        break;
      }
      case 'roll': console.log(game.rollDice(8).message); break;
      case 'dice':
        if (args.length === 0) console.log(diceStr(game.dice));
        else if (args.length === 1) { const i=+args[0]; game.cycleDie(i); console.log(diceStr(game.dice)); }
        else { const r = game.setDie(+args[0], args.slice(1).join(' ')); console.log(r.message); }
        break;
      case 'cycle': { const r = game.cycleDie(+args[0]); console.log(r.message); } break;
      case 'adddie': console.log(game.addDie(args[0] || 'Omni').message); console.log(diceStr(game.dice)); break;
      case 'rmdie': game.removeDie(+args[0]); console.log(diceStr(game.dice)); break;
      case 'skill': {
        const card = game.getCard(game.characters[game.active].id);
        let idx;
        if (/^\d+$/.test(args.join(' '))) idx = Number(args[0]);
        else idx = card.skills.findIndex(s => s.name.toLowerCase().includes(args.join(' ').toLowerCase()));
        if (idx < 0) { console.log('Skill non trovata'); break; }
        const r = game.useSkill(idx);
        console.log(r.ok ? `${C.green}${r.message}${C.reset}` : `${C.red}${r.message}${C.reset}`);
        break;
      }
      case 'card': {
        const idx = Number(args[0]);
        const target = args.length > 1 ? Number(args[1]) : null;
        const r = game.playCard(idx, target);
        if (!r.ok && r.needsTarget) {
          console.log(`${C.yellow}Scegli il personaggio (aggiungi l'indice come secondo argomento: card ${idx} <charIdx>)${C.reset}`);
          r.targets.forEach(t => console.log(`  ${t.index}. ${t.name} ${t.valid ? '' : '(non valido: ' + t.reason + ')'}${t.current ? ' [sostituisce ' + t.current + ']' : ''}`));
          break;
        }
        console.log(r.ok ? `${C.green}${r.message}${C.reset}` : `${C.red}${r.message}${C.reset}`);
        break;
      }
      case 'tune': {
        const r = game.elementalTuning(Number(args[0]), Number(args[1]));
        console.log(r.ok ? `${C.green}${r.message}${C.reset}` : `${C.red}${r.message}${C.reset}`);
        break;
      }
      case 'hand': printState(); break;
      case 'draw': console.log(game.draw(args[0] ? Number(args[0]) : 1).message); break;
      case 'addcard': {
        const query = args.join(' ');
        const card = Object.values(data.cards).find(c => c.name.toLowerCase() === query.toLowerCase() || c.slug === query.toLowerCase() || c.name.toLowerCase().includes(query.toLowerCase()));
        if (!card) { console.log('Carta non trovata'); break; }
        console.log(game.addCardToHand(card.id).message);
        break;
      }
      case 'rmcard': console.log(game.removeFromHand(Number(args[0])).message); break;
      case 'active': { const r = game.chooseActive(Number(args[0])); console.log(r.ok ? r.message : r.message); } break;
      case 'dmg': console.log(game.damageEnemy(Number(args[0])).message); break;
      case 'sethp': console.log(game.setEnemyHp(Number(args[0])).message); break;
      case 'heal': console.log(game.healCharacter(Number(args[0]), Number(args[1])).message); break;
      case 'energy': console.log(game.addEnergy(Number(args[0]), Number(args[1])).message); break;
      case 'end': console.log(game.endRound().message); break;
      case 'undo': console.log(game.undo().message); break;
      case 'log': printLog(args[0] ? Number(args[0]) : 15); break;
      case 'quit': case 'exit': return false;
      default: console.log(`Comando sconosciuto: ${cmd} (scrivi help)`);
    }
  } catch (e) {
    console.log(`${C.red}Errore: ${e.message}${C.reset}`);
  }
  return true;
}

const args = process.argv.slice(2);
if (args.includes('--demo')) {
  doCommand('load 0');
  doCommand('state');
  doCommand('skill 0');
  doCommand('end');
  doCommand('undo');
  doCommand('state');
  process.exit(0);
}
const scriptIdx = args.indexOf('--script');
if (scriptIdx >= 0) {
  const script = args[scriptIdx + 1] || '';
  for (const part of script.split(/[;\n]/)) if (!doCommand(part)) break;
  process.exit(0);
}

console.log(`${C.bold}Genshin TCG Simulator — headless${C.reset}`);
console.log('Scrivi "help" per i comandi. Deck caricato:', game.deckName);
printState();
const rl = createInterface({ input: process.stdin, output: process.stdout, prompt: 'tcg> ' });
rl.prompt();
for await (const line of rl) {
  if (!doCommand(line)) break;
  rl.prompt();
}
rl.close();
