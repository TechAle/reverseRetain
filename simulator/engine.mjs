// Genius Invokation TCG sandbox engine (shared by web frontend and headless CLI).
// Focus: manual/assisted testing of decks vs a 100 HP dummy, with undoable actions
// and automation of common card/skill effects. Not an official rules engine.

export const ELEMENTS = ['Cryo', 'Hydro', 'Pyro', 'Electro', 'Anemo', 'Geo', 'Dendro', 'Omni'];
export const BASIC_ELEMENTS = ELEMENTS.slice(0, 7);
export const ELEMENT_ICON = { Cryo: '❄', Hydro: '💧', Pyro: '🔥', Electro: '⚡', Anemo: '🌪', Geo: '🪨', Dendro: '🌿', Omni: '✳' };
export const ELEMENT_COLOR = {
  Cryo: '#7bd8ee', Hydro: '#4aa3ff', Pyro: '#ff6b4a', Electro: '#c084fc', Anemo: '#5fe0c0', Geo: '#f2c14e', Dendro: '#8bd450', Omni: '#f5f0e6',
};

// Official deck share-code decoder (port of GI-Code-Converter / gicc algorithm).
export function decodeShareCode(code) {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  code = String(code || '').trim();
  if (code.length !== 68) throw new Error(`Il codice deve essere di 68 caratteri (ora ${code.length})`);
  let raw = 0n;
  for (const ch of code) {
    const v = chars.indexOf(ch);
    if (v < 0) throw new Error('Carattere non valido nel codice: ' + ch);
    raw = (raw << 6n) | BigInt(v);
  }
  // 68 base64 chars = 51 bytes; last byte is a per-code offset added to every byte.
  const bytes = [];
  for (let i = 0; i < 51; i++) bytes.push(Number((raw >> BigInt(8 * (50 - i))) & 255n));
  const last = bytes.pop();
  const reordered = [];
  for (let i = 0; i < 25; i++) reordered.push((bytes[2 * i] - last) & 0xff);
  for (let i = 0; i < 25; i++) reordered.push((bytes[2 * i + 1] - last) & 0xff);
  reordered.push(0);
  const ids = [];
  for (let i = 0; i < 17; i++) {
    ids.push((reordered[i * 3] << 4) + (reordered[i * 3 + 1] >> 4));
    ids.push(((reordered[i * 3 + 1] & 0xf) << 8) + reordered[i * 3 + 2]);
  }
  ids.pop();
  return ids;
}
export function encodeShareCode(shareIds) {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  if (shareIds.length !== 33) throw new Error('Servono 33 share ID');
  const padded = [...shareIds, 0];
  const reordered = [];
  for (let i = 0; i < 17; i++) {
    reordered.push(padded[i * 2] >> 4);
    reordered.push(((padded[i * 2] & 0xf) << 4) + (padded[i * 2 + 1] >> 8));
    reordered.push(padded[i * 2 + 1] & 0xff);
  }
  const original = [];
  for (let i = 0; i < 25; i++) {
    original.push(reordered[i] & 0xff);
    original.push(reordered[i + 25] & 0xff);
  }
  original.push(0); // offset = 0
  let raw = 0n;
  for (const b of original) raw = (raw << 8n) | BigInt(b);
  let code = '';
  for (let i = 0; i < 68; i++) {
    const shift = BigInt(408 - (i + 1) * 6);
    code += chars[Number((raw >> shift) & 0x3fn)];
  }
  return code;
}
const clone = (o) => JSON.parse(JSON.stringify(o));
function shuffle(arr) {
  const a = [...arr];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}
export function rollDice(n = 8) {
  return Array.from({ length: n }, () => ELEMENTS[Math.floor(Math.random() * ELEMENTS.length)]);
}
const capitalize = (s) => s ? s[0].toUpperCase() + s.slice(1) : s;
const TYPE_LABEL = { element: '', same: 'Matching', unaligned: 'Unaligned', energy: 'Energy', arcane: 'Arcane Edict' };

export class Game {
  constructor(cardsData, deck) {
    this.cards = cardsData.cards;
    this.shareMap = cardsData.shareMap;
    this.history = [];
    this.log = [];
    this.loadDeck(deck);
  }
  getCard(id) { return this.cards[String(id)]; }
  makeEntry(id, extra = {}) { return { id: String(id), cr: 0, emp: 0, ...extra }; }
  entryCard(e) { return this.getCard(typeof e === 'string' ? e : e.id); }
  cloneState() {
    const s = {};
    for (const k of ['phase','round','dice','active','characters','hand','deck','discard','enemy','deckName','arcaneUsed','log','playerSummons','enemySummons','playerEffects','enemyEffects','freeSwitch','pendingFeast','flowingRings','nextNaBonus','startingTalentCount','playerSupports','enemySupports','pendingTada']) s[k] = clone(this[k]);
    return s;
  }
  restoreState(s) { for (const k of Object.keys(s)) this[k] = s[k]; }
  pushHistory() { this.history.push(this.cloneState()); if (this.history.length > 200) this.history.shift(); }
  undo() {
    if (!this.history.length) return { ok: false, message: 'Nessuna azione da annullare' };
    this.restoreState(this.history.pop());
    return { ok: true, message: 'Azione annullata' };
  }
  addLog(text) { this.log.push({ round: this.round, text }); if (this.log.length > 300) this.log.shift(); }

  loadDeck(deck) {
    const { name, characters, cards } = deck;
    this.deckName = name || 'Deck';
    this.round = 1;
    this.phase = 'mulligan';
    this.active = 0;
    this.enemy = { name: 'Dummy', hp: 100, maxHp: 100 };
    this.arcaneUsed = false;
    this.log = [];
    this.history = [];
    this.playerSummons = [];
    this.enemySummons = [];
    this.playerEffects = [];
    this.enemyEffects = [];
    this.playerSupports = [];
    this.enemySupports = [];
    this.freeSwitch = 0;
    this.pendingFeast = 0;
    this.pendingTada = 0;
    this.flowingRings = false;
    this.nextNaBonus = 0;
    this.characters = characters.map((id) => {
      const c = this.getCard(id);
      return { id: String(id), name: c?.name || id, hp: c?.hp ?? 10, maxHp: c?.hp ?? 10, energy: 0, maxEnergy: c?.energy ?? 2, equipment: { weapon: null, artifact: null, talents: [], technique: null } };
    });
    const actionCards = [...cards];
    this.startingTalentCount = actionCards.filter((id) => (this.getCard(id)?.tags || []).includes('Talent')).length;
    const arcane = [], rest = [];
    for (const id of actionCards) {
      if ((this.getCard(id)?.tags || []).includes('Arcane Legend')) arcane.push(this.makeEntry(id)); else rest.push(this.makeEntry(id));
    }
    const shuffled = shuffle(rest);
    const hand = [...arcane];
    while (hand.length < 5 && shuffled.length) hand.push(shuffled.shift());
    this.hand = hand;
    this.deck = shuffled;
    this.discard = [];
    this.dice = [];
    this.addLog(`Caricato ${this.deckName}: ${this.characters.map(c => c.name).join(', ')}. Fase mulligan: pescate 5 carte, scegli quali scambiare.`);
    return this.getState();
  }

  getState() {
    const mapEntry = (e) => {
      const card = this.entryCard(e);
      const eff = card && card.kind === 'action' ? this.effectiveCost(card, e) : card?.cost;
      return { ...e, card, costText: card?.kind === 'action' ? this.costText(eff) : '', baseCostText: card?.kind === 'action' ? this.costText(card.cost) : '', discounted: (e.cr || 0) > 0 || (e.emp || 0) > 0 };
    };
    return {
      deckName: this.deckName, round: this.round, phase: this.phase, dice: [...this.dice],
      active: this.active,
      characters: this.characters.map((c, i) => ({ ...c, card: this.getCard(c.id), active: i === this.active, equipmentNames: { weapon: c.equipment.weapon ? this.getCard(c.equipment.weapon)?.name : null, artifact: c.equipment.artifact ? this.getCard(c.equipment.artifact)?.name : null, talents: (c.equipment.talents || []).map(id => this.getCard(id)?.name), technique: c.equipment.technique ? this.getCard(c.equipment.technique)?.name : null } })),
      hand: this.hand.map(mapEntry), deck: this.deck.map(mapEntry), discard: this.discard.map(mapEntry),
      enemy: { ...this.enemy },
      playerSummons: [...this.playerSummons], enemySummons: [...this.enemySummons],
      playerEffects: [...this.playerEffects], enemyEffects: [...this.enemyEffects],
      playerSupports: this.playerSupports.map(x => ({ ...x, card: this.getCard(x.id) })), enemySupports: this.enemySupports.map(x => ({ ...x, card: this.getCard(x.id) })),
      arcaneUsed: this.arcaneUsed, freeSwitch: this.freeSwitch, pendingFeast: this.pendingFeast,
      log: [...this.log], canUndo: this.history.length > 0,
    };
  }

  // ---- cost helpers ----
  costText(cost) {
    if (!cost || !cost.length) return '0';
    const parts = cost.filter(c => c && c.count > 0).map((c) => `${c.count} ${c.type === 'unaligned' ? 'Unaligned' : c.type === 'same' ? 'Matching' : c.type === 'arcane' ? 'Arcane Edict' : capitalize(c.type)}`);
    return parts.length ? parts.join(' + ') : '0';
  }
  effectiveCost(card, entry) {
    const cost = clone(card.cost || []);
    let red = entry?.cr || 0;
    for (const c of cost) {
      if (!c || !c.count || red <= 0) continue;
      if (c.type === 'energy' || c.type === 'arcane') continue;
      const take = Math.min(c.count, red);
      c.count -= take; red -= take;
    }
    return cost.filter(c => c.count > 0);
  }
  costRequirements(cost) {
    const reqs = [];
    for (const c of cost || []) {
      if (!c || !c.count) continue;
      if (c.type === 'energy' || c.type === 'special_energy') reqs.push({ type: 'energy', count: c.count });
      else if (c.type === 'arcane') continue;
      else if (c.type === 'same') reqs.push({ type: 'same', count: c.count });
      else if (c.type === 'unaligned') reqs.push({ type: 'unaligned', count: c.count });
      else reqs.push({ type: 'element', element: capitalize(c.type), count: c.count });
    }
    return reqs;
  }
  solveDice(reqs, dice = this.dice) {
    const reqList = [];
    for (const r of reqs) {
      if (r.type === 'energy') continue;
      if (r.type === 'element') for (let i = 0; i < r.count; i++) reqList.push({ type: 'element', element: r.element });
      else if (r.type === 'same') reqList.push({ type: 'same', count: r.count });
      else reqList.push({ type: 'unaligned', count: r.count });
    }
    const used = new Set();
    const assignment = [];
    const solveAt = (idx) => {
      if (idx === reqList.length) return true;
      const r = reqList[idx];
      if (r.type === 'element') {
        const candidates = [];
        for (let i = 0; i < dice.length; i++) if (!used.has(i) && dice[i] === r.element) candidates.push(i);
        for (let i = 0; i < dice.length; i++) if (!used.has(i) && dice[i] === 'Omni') candidates.push(i);
        for (const i of candidates) {
          used.add(i); assignment.push(i);
          if (solveAt(idx + 1)) return true;
          used.delete(i); assignment.pop();
        }
        return false;
      }
      if (r.type === 'same') {
        for (const e of ELEMENTS) {
          const exact = [], omni = [];
          for (let i = 0; i < dice.length; i++) if (!used.has(i)) { if (dice[i] === e) exact.push(i); else if (dice[i] === 'Omni') omni.push(i); }
          if (exact.length + omni.length >= r.count) {
            const useExact = Math.min(exact.length, r.count);
            const useOmni = r.count - useExact;
            if (useOmni <= omni.length) {
              const pick = [...exact.slice(0, useExact), ...omni.slice(0, useOmni)];
              for (const i of pick) used.add(i);
              assignment.push(...pick);
              if (solveAt(idx + 1)) return true;
              for (const i of pick) used.delete(i);
              assignment.length -= pick.length;
            }
          }
        }
        return false;
      }
      const avail = [];
      for (let i = 0; i < dice.length; i++) if (!used.has(i)) avail.push(i);
      const pick = avail.slice(0, r.count);
      if (pick.length < r.count) return false;
      for (const i of pick) used.add(i);
      assignment.push(...pick);
      if (solveAt(idx + 1)) return true;
      for (const i of pick) used.delete(i);
      assignment.length -= pick.length;
      return false;
    };
    if (!solveAt(0)) return null;
    return [...assignment];
  }
  canPay(cost, charIndex = this.active) {
    const reqs = this.costRequirements(cost);
    const energyReq = reqs.filter(r => r.type === 'energy').reduce((a, r) => a + r.count, 0);
    const ch = this.characters[charIndex];
    if (energyReq > (ch?.energy ?? 0)) return { ok: false, reason: `Energia insufficiente (${ch?.energy ?? 0}/${energyReq})` };
    const diceIdx = this.solveDice(reqs, this.dice);
    if (diceIdx === null) return { ok: false, reason: 'Dadi insufficienti o colori sbagliati (clicca sui dadi per cambiarli)' };
    return { ok: true, diceIdx, energyReq };
  }
  payCost(cost, charIndex = this.active) {
    const check = this.canPay(cost, charIndex);
    if (!check.ok) return check;
    const paid = check.diceIdx.map(i => this.dice[i]);
    if (check.energyReq) this.characters[charIndex].energy -= check.energyReq;
    const remove = new Set(check.diceIdx);
    this.dice = this.dice.filter((_, i) => !remove.has(i));
    return { ok: true, paidDice: paid, energy: check.energyReq };
  }

  // ---- dice ----
  setDie(index, element, save = true) {
    if (!ELEMENTS.includes(element)) return { ok: false, message: 'Elemento non valido' };
    if (index < 0 || index >= this.dice.length) return { ok: false, message: 'Indice dado non valido' };
    if (save) this.pushHistory();
    this.dice[index] = element;
    return { ok: true, message: `Dado ${index + 1} → ${element}` };
  }
  cycleDie(index, dir = 1) {
    if (index < 0 || index >= this.dice.length) return { ok: false };
    const i = ELEMENTS.indexOf(this.dice[index]);
    this.pushHistory();
    this.dice[index] = ELEMENTS[(i + dir + ELEMENTS.length) % ELEMENTS.length];
    return { ok: true, message: `Dado ${index + 1} → ${this.dice[index]}` };
  }
  addDie(element = 'Omni', save = true) {
    const el = ELEMENTS.includes(element) ? element : 'Omni';
    if (save) this.pushHistory();
    this.dice.push(el);
    return { ok: true, message: `Aggiunto dado ${el} (tot ${this.dice.length})` };
  }
  removeDie(index) {
    if (index >= 0 && index < this.dice.length) { this.pushHistory(); this.dice.splice(index, 1); return { ok: true }; }
    return { ok: false };
  }
  rollDice(n = 8) {
    this.pushHistory();
    this.dice = rollDice(n);
    return { ok: true, message: `Tirati ${n} dadi: ${this.dice.join(', ')}` };
  }

  // ---- hand / deck ----
  drawEntries(n, predicate = null) {
    const drawn = [];
    for (let i = 0; i < n; i++) {
      let idx = -1;
      if (predicate) idx = this.deck.findIndex((e) => predicate(this.entryCard(e)));
      if (idx < 0 && !predicate) idx = 0;
      if (idx < 0 && predicate && this.discard.some((e) => predicate(this.entryCard(e)))) {
        this.deck = shuffle([...this.deck, ...this.discard.map(e => ({ ...e, cr: 0, emp: 0 }))]);
        this.discard = [];
        idx = this.deck.findIndex((e) => predicate(this.entryCard(e)));
      }
      if (idx >= 0 && idx < this.deck.length) {
        const [e] = this.deck.splice(idx, 1);
        this.hand.push(e);
        drawn.push(this.entryCard(e)?.name || e.id);
      } else if (!predicate) {
        if (!this.deck.length && this.discard.length) { this.deck = shuffle(this.discard.map(e => ({ ...e, cr: 0, emp: 0 }))); this.discard = []; i--; continue; }
        break;
      }
    }
    while (this.hand.length > 10) this.discard.push(this.hand.pop());
    return drawn;
  }
  draw(n = 1) {
    this.pushHistory();
    const drawn = this.drawEntries(n);
    this.addLog(`Pesca ${drawn.length}: ${drawn.join(', ') || '—'}`);
    return { ok: true, message: `Pescasti ${drawn.length} carte`, drawn };
  }
  addCardToHand(cardId, extra = {}) {
    const c = this.getCard(cardId);
    if (!c) return { ok: false, message: 'Carta sconosciuta' };
    this.pushHistory();
    this.hand.push(this.makeEntry(cardId, extra));
    this.addLog(`Aggiunta in mano: ${c.name}`);
    return { ok: true, message: `Aggiunto ${c.name} in mano` };
  }
  removeFromHand(index) {
    if (index < 0 || index >= this.hand.length) return { ok: false };
    this.pushHistory();
    const e = this.hand.splice(index, 1)[0];
    this.discard.push(e);
    return { ok: true, message: `Scartata ${this.entryCard(e)?.name}` };
  }

  // ---- start / mulligan / active / end ----
  confirmMulligan(indices = []) {
    if (this.phase !== 'mulligan') return { ok: false, message: 'Fase mulligan già conclusa' };
    this.pushHistory();
    const set = new Set(indices);
    const returned = this.hand.filter((_, i) => set.has(i));
    const kept = this.hand.filter((_, i) => !set.has(i));
    this.deck = shuffle([...this.deck, ...returned]);
    this.hand = kept;
    const drawn = [];
    for (let i = 0; i < returned.length; i++) {
      if (this.deck.length) { const e = this.deck.shift(); this.hand.push(e); drawn.push(this.entryCard(e)?.name || e.id); }
    }
    const returnedNames = returned.map(e => this.entryCard(e)?.name || e.id);
    this.addLog(`Mulligan: rimesse ${returned.length} carte, pescate ${drawn.length}.`);
    this.phase = 'choose';
    return { ok: true, message: `Mulligan: rimesse ${returned.length}, pescate ${drawn.length}. Ora scegli il personaggio attivo e inizia.`, returned: returnedNames, drawn };
  }
  chooseActive(index) {
    if (index < 0 || index >= this.characters.length) return { ok: false, message: 'Personaggio non valido' };
    if (this.phase === 'mulligan') return { ok: false, message: 'Prima completa il mulligan' };
    if (this.phase === 'choose') {
      this.pushHistory();
      this.active = index;
      this.addLog(`Personaggio iniziale scelto: ${this.characters[index].name}`);
      return { ok: true, message: `Attivo scelto: ${this.characters[index].name}` };
    }
    if (this.phase === 'action') {
      if (index === this.active) return { ok: true, message: 'Già attivo' };
      if (this.freeSwitch > 0) {
        this.pushHistory(); this.freeSwitch -= 1; this.active = index;
        this.addLog(`Cambio gratuito → ${this.characters[index].name}`);
        return { ok: true, message: `Cambio gratuito → ${this.characters[index].name}` };
      }
      if (!this.dice.length) return { ok: false, message: 'Serve 1 dado qualsiasi per cambiare personaggio' };
      this.pushHistory();
      const paid = this.dice.pop();
      this.active = index;
      this.addLog(`Cambio personaggio (pagato ${paid}) → ${this.characters[index].name}`);
      return { ok: true, message: `Cambio → ${this.characters[index].name} (pagato 1 dado ${paid})` };
    }
    return { ok: false, message: 'Azione non disponibile' };
  }
  startGame() {
    if (this.phase !== 'choose') return { ok: false, message: 'Prima conferma il mulligan e scegli il personaggio' };
    this.pushHistory();
    this.phase = 'action';
    this.dice = rollDice(8);
    this.addLog(`Inizia la partita! Round 1 — dadi: ${this.dice.join(', ')}.`);
    return { ok: true, message: `Partita iniziata! Dadi: ${this.dice.join(', ')}` };
  }
  endRound() {
    if (this.phase !== 'action') return { ok: false, message: 'Non siamo in Action Phase' };
    this.pushHistory();
    this.addLog(`Dichiara fine round ${this.round} → End Phase`);
    const results = [];
    // Resolve player summons in order (simple generic support)
    const pSummons = [...this.playerSummons];
    for (let i = 0; i < pSummons.length; i++) {
      const s = pSummons[i];
      if (!s || s.usage <= 0) continue;
      let dmg = 0;
      if (s.kind === 'toyguard') dmg = 1;
      else if (s.kind === 'lumiSuper') dmg = 2;
      else if (s.kind === 'lumiStandard') dmg = 1;
      else if (s.kind === 'fell') dmg = 1 + (s.dmgStacks || 0);
      else if (s.kind === 'salon') dmg = 2;
      else if (s.kind === 'moondrift') dmg = 1 + (s.extraDmg || 0);
      else if (s.kind === 'silver') { this.characters[this.active].hp = Math.min(this.characters[this.active].maxHp, this.characters[this.active].hp + 1); s.usage -= 1; if (s.usage <= 0) { if (s.ferocity > 0) { this.enemy.hp = Math.max(0, this.enemy.hp - s.ferocity); results.push(`Silver Capybara: ${s.ferocity} Physical`); } this.playerSummons = this.playerSummons.filter(x => x !== s); } continue; }
      if (dmg > 0) {
        this.enemy.hp = Math.max(0, this.enemy.hp - dmg);
        results.push(`${s.name}: ${dmg} dmg`);
        // feed Silver Ferocity for other friendly summons
        for (const other of this.playerSummons) if (other !== s && other.kind === 'silver') other.ferocity = (other.ferocity || 0) + 1;
      }
      s.usage -= 1;
      if (s.usage <= 0) this.playerSummons = this.playerSummons.filter(x => x !== s);
    }
    // Player effect statuses (e.g. Gravity Ripple): End Phase damage, NOT summons
    for (const e of [...this.playerEffects]) {
      if (!e || e.usage <= 0) continue;
      if (e.kind === 'gravity') {
        const dmg = 1;
        this.enemy.hp = Math.max(0, this.enemy.hp - dmg);
        results.push(`${e.name}: ${dmg} Hydro`);
      }
      e.usage -= 1;
      if (e.usage <= 0) this.playerEffects = this.playerEffects.filter(x => x !== e);
    }
    // Enemy summons
    for (const s of [...this.enemySummons]) {
      if (s.kind === 'rare') { s.usage -= 1; if (s.usage <= 0) this.enemySummons = this.enemySummons.filter(x => x !== s); continue; }
      if (s.kind === 'toyguard' || s.kind === 'enemyToy') {
        const ch = this.characters[this.active];
        const d = 1 + (s.bonus || 0);
        ch.hp = Math.max(0, ch.hp - d);
        results.push(`${s.name} colpisce ${ch.name}: ${d} Physical`);
        s.usage -= 1;
        if (s.usage <= 0) this.enemySummons = this.enemySummons.filter(x => x !== s);
      }
    }
    // Support zone usage decay (approximate: supports with Usage(s) lose 1 per End Phase)
    for (const zone of ['playerSupports', 'enemySupports']) {
      for (const sup of [...this[zone]]) {
        if (sup.usage != null) {
          sup.usage -= 1;
          if (sup.usage <= 0) this[zone] = this[zone].filter(x => x !== sup);
        }
      }
    }
    // Round transition + draws/dice
    this.round += 1;
    this.dice = rollDice(8);
    const extraDraws = 2 + 2 * this.pendingFeast + (this.pendingTada || 0);
    const extraDice = 2 * this.pendingFeast;
    if (extraDice) for (let i = 0; i < extraDice; i++) this.dice.push(BASIC_ELEMENTS[Math.floor(Math.random() * BASIC_ELEMENTS.length)]);
    const drawn = this.drawEntries(extraDraws);
    this.pendingFeast = 0;
    this.pendingTada = 0;
    this.addLog(`Round ${this.round}: 8 dadi${extraDice ? '+' + extraDice : ''} tirati, pescate ${drawn.length}${results.length ? '. End Phase: ' + results.join('; ') : ''}.`);
    return { ok: true, message: `Round ${this.round}: nuovi dadi + ${drawn.length} carte${results.length ? ' · End Phase: ' + results.join('; ') : ''}`, endPhase: results };
  }

  // ---- manual ----
  damageEnemy(n) { n = Number(n) || 0; if (n < 0) return { ok: false }; this.pushHistory(); this.enemy.hp = Math.max(0, this.enemy.hp - n); this.addLog(`Danno manuale al dummy: ${n} → HP ${this.enemy.hp}`); return { ok: true, message: `Dummy -${n} HP (${this.enemy.hp}/100)` }; }
  setEnemyHp(hp) { this.pushHistory(); this.enemy.hp = Math.max(0, Math.min(this.enemy.maxHp, Number(hp) || 0)); return { ok: true, message: `HP dummy = ${this.enemy.hp}` }; }
  healCharacter(index, n) { const c = this.characters[index]; if (!c) return { ok: false }; this.pushHistory(); c.hp = Math.max(0, Math.min(c.maxHp, c.hp + Number(n))); this.addLog(`Cura manuale ${c.name}: ${n > 0 ? '+' : ''}${n} → ${c.hp}/${c.maxHp}`); return { ok: true, message: `${c.name} ${n > 0 ? '+' : ''}${n} HP (${c.hp}/${c.maxHp})` }; }
  addEnergy(index, n) { const c = this.characters[index]; if (!c) return { ok: false }; this.pushHistory(); c.energy = Math.max(0, Math.min(c.maxEnergy, c.energy + Number(n))); this.addLog(`Energia manuale ${c.name}: ${c.energy}/${c.maxEnergy}`); return { ok: true, message: `${c.name} Energy ${c.energy}/${c.maxEnergy}` }; }

  // ---- effect helpers ----
  addPlayerSummon(kind, name, usage, extra = {}) {
    const zoneMax = 4;
    if (this.playerSummons.length >= zoneMax) { this.addLog(`Summon zone piena: ${name} non evocato`); return false; }
    this.playerSummons.push({ kind, name, usage, ...extra });
    this.addLog(`Evocato: ${name} (usage ${usage})`);
    return true;
  }
  addEnemySummon(kind, name, usage, extra = {}) {
    if (this.enemySummons.length >= 4) return false;
    this.enemySummons.push({ kind, name, usage, ...extra });
    this.addLog(`Summon nemico: ${name} (usage ${usage})`);
    return true;
  }
  addPlayerEffect(kind, name, usage, extra = {}) {
    this.playerEffects.push({ kind, name, usage, ...extra });
    this.addLog(`Creato effetto: ${name} (usage ${usage})`);
    return true;
  }
  addEnemyEffect(kind, name, usage, extra = {}) {
    this.enemyEffects.push({ kind, name, usage, ...extra });
    this.addLog(`Effetto nemico: ${name} (usage ${usage})`);
    return true;
  }
  addDiceRaw(list, save = false) {
    if (save) this.pushHistory();
    for (const el of list) if (this.dice.length < 16) this.dice.push(el);
  }
  applyAutoText(text) {
    if (!text) return [];
    const applied = [];
    const clean = String(text).replace(/\n/g, ' ');
    // damage first
    const dmgMatches = [...clean.matchAll(/(?:Deals?|deals?)\s+(\d+)\s+(Physical|Cryo|Hydro|Pyro|Electro|Anemo|Geo|Dendro)\s+DMG/gi)];
    if (dmgMatches.length) {
      const n = Number(dmgMatches[0][1]);
      const bonus = this.nextNaBonus || 0;
      const total = n + bonus;
      if (bonus) this.nextNaBonus = 0;
      this.enemy.hp = Math.max(0, this.enemy.hp - total);
      applied.push(`-${total} HP al dummy (${dmgMatches[0][2]})`);
    } else {
      const dmg2 = clean.match(/^(\d+)\s+(Physical|Cryo|Hydro|Pyro|Electro|Anemo|Geo|Dendro)\s+DMG/i);
      if (dmg2) { const n = Number(dmg2[1]); this.enemy.hp = Math.max(0, this.enemy.hp - n); applied.push(`-${n} HP al dummy (${dmg2[2]})`); }
    }
    const healMatches = [...clean.matchAll(/[Hh]eal(?:s)?\s+(?:all(?:ied)? characters|your active character|this character|the target character|the most damaged character)[^.]*?(\d+)\s*HP/gi)];
    if (healMatches.length) {
      const n = Number(healMatches[0][1]); const all = /all/i.test(healMatches[0][0]);
      if (all) this.characters.forEach(c => { c.hp = Math.min(c.maxHp, c.hp + n); }); else this.characters[this.active].hp = Math.min(this.characters[this.active].maxHp, this.characters[this.active].hp + n);
      applied.push(`+${n} HP (${all ? 'tutti' : 'attivo'})`);
    }
    return applied;
  }
  // Find and return highest-current-cost hand entry (optionally only with predicate)
  highestCostHandIndex(predicate = () => true) {
    let best = -1, bestCost = -1;
    for (let i = 0; i < this.hand.length; i++) {
      const card = this.entryCard(this.hand[i]);
      if (!card || card.kind !== 'action' || !predicate(card)) continue;
      const c = this.effectiveCost(card, this.hand[i]).filter(x => x.type !== 'energy' && x.type !== 'arcane').reduce((a, x) => a + (x.count || 0), 0);
      if (c > bestCost) { bestCost = c; best = i; }
    }
    return best;
  }
  grantCRToHand(index, amount = 1) { if (index >= 0 && this.hand[index]) { this.hand[index].cr = (this.hand[index].cr || 0) + amount; this.addLog(`Cost Reduction +${amount} su ${this.entryCard(this.hand[index])?.name}`); return true; } return false; }
  grantCRToTopDeck(amount = 1) { if (this.deck[0]) { this.deck[0].cr = (this.deck[0].cr || 0) + amount; this.addLog(`Cost Reduction +${amount} sulla cima del deck (${this.entryCard(this.deck[0])?.name})`); return true; } return false; }

  // Generic/specific card effect automation
  applyCardEffect(card, entry) {
    const name = card.name;
    const lower = name.toLowerCase();
    const applied = [];
    const draw = (n) => { const d = this.drawEntries(n); if (d.length) applied.push(`pesca ${d.length} (${d.join(', ')})`); };
    const drawType = (n, pred, label) => { const d = this.drawEntries(n, pred); if (d.length) applied.push(`pesca ${label} (${d.join(', ')})`); };
    // --- specific common cards ---
    if (lower.includes('moonsign: ascendant gleam')) {
      if (this.hand.length) { const idx = Math.floor(Math.random() * this.hand.length); this.grantCRToHand(idx, 1); }
      this.grantCRToTopDeck(1);
      return ['Moonsign: Cost Reduction applicata a 1 carta casuale in mano + cima deck'];
    }
    if (lower.includes("genius's upgrade technique") || lower.includes('genius’s upgrade technique')) {
      // grant Empowerment to 2 highest-cost cards in hand
      let count = 0;
      for (let k = 0; k < 2; k++) { const idx = this.highestCostHandIndex((c) => (this.hand.find(h => this.entryCard(h) === c)?.emp || 0) === 0); if (idx >= 0) { this.hand[idx].emp = (this.hand[idx].emp || 0) + 1; count++; } }
      const items = Object.values(this.cards).filter(c => c.kind === 'action' && (c.tags || []).includes('Item'));
      if (items.length) { const it = items[Math.floor(Math.random() * items.length)]; this.hand.push(this.makeEntry(it.id)); applied.push(`Item casuale: ${it.name}`); }
      applied.push(`Empowerment su ${count} carte in mano`);
      return applied;
    }
    if (lower === 'cleaning time' || lower.includes('cleaning time') && lower.includes('status')) {
      // count distinct status types in hand: cr, emp
      const handCards = this.hand.map(e => this.entryCard(e));
      void handCards;
      const hasCR = this.hand.some(e => (e.cr || 0) > 0);
      const hasEmp = this.hand.some(e => (e.emp || 0) > 0);
      const types = (hasCR ? 1 : 0) + (hasEmp ? 1 : 0);
      const dice = [];
      for (let i = 0; i < types; i++) dice.push(BASIC_ELEMENTS[Math.floor(Math.random() * BASIC_ELEMENTS.length)]);
      this.addDiceRaw(dice);
      return types ? [`Cleaning Time: +${types} dado/i (${dice.join(', ')})`] : ['Cleaning Time: nessuno status in mano → 0 dadi'];
    }
    if (lower === 'strategize') { draw(2); return applied; }
    if (lower.includes('shadow of the sand king')) { draw(1); return applied; }
    if (lower === 'witch\'s homework' || lower === "witch's homework") {
      drawType(1, (c) => (c.tags || []).includes('Talent'), 'Talent');
      if (this.startingTalentCount >= 3) {
        const idx = this.highestCostHandIndex((c) => (c.tags || []).includes('Talent'));
        if (idx >= 0) { this.grantCRToHand(idx, 1); applied.push(`CR su Talent: ${this.entryCard(this.hand[idx])?.name}`); }
      }
      return applied;
    }
    if (lower.includes('stormterror\'s lair') || lower.includes("stormterror's lair")) {
      drawType(1, (c) => (c.tags || []).includes('Talent'), 'Talent');
      return applied;
    }
    if (lower === 'to the moon') { drawType(1, (c) => (c.tags || []).includes('Location'), 'Location'); return applied; }
    if (lower.includes('countdown to the show: 3')) { this.dice = this.dice.map(() => 'Omni'); draw(4); applied.push('tutti i dadi → Omni'); return applied; }
    if (lower.includes('lost legacies in the sand')) {
      const n = this.hand.length;
      const bottom = this.hand.splice(0, this.hand.length);
      this.deck.push(...bottom);
      const d = this.drawEntries(n + 1);
      applied.push(`redraw mano: ${n} carte in fondo + pesca ${d.length}`);
      return applied;
    }
    if (lower.includes('an adventure through the morning mist')) {
      // bottom up to 2 lowest-current-cost cards, draw same number
      const entries = this.hand.map((e, i) => ({ i, e, c: this.effectiveCost(this.entryCard(e), e).filter(x => x.type !== 'energy' && x.type !== 'arcane').reduce((a, x) => a + (x.count || 0), 0) }));
      entries.sort((a, b) => a.c - b.c);
      const picked = entries.slice(0, Math.min(2, entries.length));
      const chosen = new Set(picked.map(x => x.i));
      const moved = this.hand.filter((_, i) => chosen.has(i));
      this.hand = this.hand.filter((_, i) => !chosen.has(i));
      this.deck.push(...moved);
      const d = this.drawEntries(moved.length);
      applied.push(`in fondo ${moved.length} carte, pesca ${d.length}`);
      return applied;
    }
    const elementDieCards = {
      'elemental resonance: woven waters': 'Hydro', 'elemental resonance: woven stone': 'Geo', 'elemental resonance: woven ice': 'Cryo',
      'elemental resonance: woven flames': 'Pyro', 'elemental resonance: woven winds': 'Anemo', 'elemental resonance: woven thunder': 'Electro', 'elemental resonance: woven weeds': 'Dendro',
    };
    if (elementDieCards[lower]) { this.addDiceRaw([elementDieCards[lower]]); return [`crea 1 dado ${elementDieCards[lower]}`]; }
    if (lower.includes('legend of vennessa')) { const picked = shuffle(BASIC_ELEMENTS).slice(0, 4); this.addDiceRaw(picked); return [`creati 4 dadi base di tipi diversi: ${picked.join(', ')}`]; }
    if (lower.includes('feasting in a shared toast')) { this.pendingFeast += 1; return ['prossimo round: +2 dadi, +2 carte extra']; }
    if (lower.includes('changing shifts')) { this.freeSwitch += 1; return ['prossimo cambio costa 0 dadi']; }
    if (lower.includes('leave it to me')) { this.freeSwitch += 0; return ['prossimo cambio Fast Action (nessuna azione extra simulata)']; }
    if (lower.includes('narration footnotes')) {
      this.addPlayerSummon('toyguard', 'Toy Guard', 2);
      this.addEnemySummon('toyguard', 'Toy Guard', 2);
      return ['entrambi i lati evocano Toy Guard (2 usage)'];
    }
    if (lower.includes('narration footnotes')) return applied;
    if (lower.includes('fell dragon')) {
      this.addPlayerSummon('fell', 'Fell Dragon', 1, { dmgStacks: 0 });
      return ['evocato Fell Dragon (1 Piercing, usage 1)'];
    }
    if (lower.includes('ultimate surfing buddy')) {
      // trigger one own and one enemy summon end-phase effect once (simple)
      let txt = 'Surfing Buddy: trigger casuale';
      if (this.playerSummons.length) { const s = this.playerSummons[Math.floor(Math.random() * this.playerSummons.length)]; let dmg = s.kind === 'toyguard' ? 1 : s.kind === 'lumiSuper' ? 2 : s.kind === 'lumiStandard' ? 1 : s.kind === 'fell' ? 1 + (s.dmgStacks || 0) : 0; if (dmg) { this.enemy.hp = Math.max(0, this.enemy.hp - dmg); txt += ` — ${s.name} ${dmg} dmg`; } if (s.usage > 0) s.usage -= 1; }
      if (this.enemySummons.length) { const s = this.enemySummons[Math.floor(Math.random() * this.enemySummons.length)]; if (s.kind === 'toyguard') { const ch = this.characters[this.active]; ch.hp = Math.max(0, ch.hp - 1); txt += ` / ${s.name} ci colpisce 1`; } if (s.usage > 0) s.usage -= 1; }
      return [txt];
    }
    if (lower.includes('heavy strike')) { this.nextNaBonus = (this.nextNaBonus || 0) + 1; return ['prossimo Normal Attack +1 danno']; }
    if (lower === 'tada!') { const ch = this.characters[this.active]; ch.hp = Math.max(0, ch.hp - 1); this.pendingTada = (this.pendingTada || 0) + 1; return ['1 Physical al tuo attivo; a fine round pesca 1 carta']; }
    if (lower.includes('flowing rings')) { this.flowingRings = true; return ['Flowing Rings equipaggiato: al prossimo Normal Attack pesca 1 carta']; }
    if (lower.includes('bestest travel companion')) { this.addDiceRaw(['Omni', 'Omni']); return ['creati 2 dadi Omni']; }
    if (lower.includes('a blessing from') ) {
      // discard first own summon and convert usages into up to 2 basic dice different types
      if (!this.playerSummons.length) return ['Nessun summon da scartare: effetto manuale'];
      const s = this.playerSummons.shift();
      const n = Math.min(2, s.usage || 1);
      const dice = [];
      for (let i = 0; i < n; i++) { const candidates = BASIC_ELEMENTS.filter(e => !dice.includes(e)); dice.push(candidates[Math.floor(Math.random() * candidates.length)]); }
      this.addDiceRaw(dice);
      if ((s.usage || 0) >= 3) { const ch = this.characters[this.active]; ch.hp = Math.min(ch.maxHp, ch.hp + 2); }
      return [`scartato ${s.name} → +${dice.length} dadi (${dice.join(', ')})`];
    }
    if (lower.includes('quick knit')) {
      if (this.playerSummons.length) { this.playerSummons[0].usage += 1; return [`${this.playerSummons[0].name} +1 Usage`]; }
      return ['Nessun summon da estendere'];
    }
    if (lower.includes('toss-up')) { this.dice = rollDice(this.dice.length); return ['reroll di tutti i dadi (approssimato)']; }
    if (lower.includes('master adventurer')) {
      // MA: summon Rare-Colored on enemy side, free Capture Protocol: 2 Physical, reduce rare usage 2->1, create Silver Capybara
      this.addEnemySummon('rare', 'Rare-Colored Capybara', 2);
      if (this.enemySummons.length) { const rare = this.enemySummons.find(s => s.kind === 'rare'); if (rare) rare.usage = Math.max(0, rare.usage - 1); }
      this.enemy.hp = Math.max(0, this.enemy.hp - 2);
      // add Silver Capybara token if exists in data
      const silver = Object.values(this.cards).find(c => c.name === 'Silver Capybara' && c.kind === 'action');
      if (silver) { this.hand.push(this.makeEntry(silver.id)); applied.push('aggiunta Silver Capybara in mano'); }
      applied.push('Capture Protocol gratuito: -2 HP (Physical), Rare-Colored 2→1');
      return applied;
    }
    // Token cards
    if (lower === 'silver capybara') { this.addPlayerSummon('silver', 'Silver Capybara', 2, { ferocity: 0 }); return ['evocato Silver Capybara (2 usage)']; }
    if (lower.includes('lumi unleashes an impressive strike')) { this.addPlayerSummon('lumiSuper', 'Lumi: Super Power Form', 1); return ['evocato Lumi: Super Power Form (2 Geo End Phase)']; }
    if (lower.includes('lumi unleashes a super-duper')) { this.enemy.hp = Math.max(0, this.enemy.hp - 3); this.addPlayerSummon('lumiStandard', 'Lumi: Standard Power Form', 1); return ['3 Geo DMG + evocato Lumi: Standard Power Form']; }
    if (lower === 'fierce companion') { this.addPlayerSummon('fierce', 'Fierce Companion', 1); return ['evocato Fierce Companion (2 Physical, poi trigger summon)']; }
    if (lower === 'purr-loined treasure flask') { this.enemy.hp = Math.max(0, this.enemy.hp - 3); return ['3 Anemo DMG (2+1)']; }
    if (lower === 'aedon') { this.enemy.hp = Math.max(0, this.enemy.hp - 1); return ['1 Geo DMG']; }
    if (lower === 'moondrift harmony') { if (this.playerSummons.some(s => s.kind === 'moondrift')) { const m = this.playerSummons.find(s => s.kind === 'moondrift'); m.extraDmg = (m.extraDmg || 0) + 1; return ['Moondrift potenziato +1 danno']; } this.addPlayerSummon('moondrift', 'Moondrift', 2, { extraDmg: 0 }); return ['evocato Moondrift']; }
    // Generic fallbacks
    const drawMatch = cleanText(card.effect).match(/Draw (\d+)(?: random)?(?: [A-Za-z]+)? cards?/i);
    if (drawMatch) draw(Number(drawMatch[1]));
    applied.push(...this.applyAutoText(card.effect));
    return applied;
  }

  elementalTuning(handIndex, dieIndex) {
    if (this.phase !== 'action') return { ok: false, message: 'Prima completa mulligan e inizio partita' };
    if (handIndex < 0 || handIndex >= this.hand.length) return { ok: false, message: 'Seleziona una carta in mano' };
    if (dieIndex < 0 || dieIndex >= this.dice.length) return { ok: false, message: 'Seleziona un dado da convertire' };
    const ch = this.characters[this.active];
    const el = this.getCard(ch.id)?.element || 'Omni';
    this.pushHistory();
    const e = this.hand.splice(handIndex, 1)[0];
    this.discard.push(e);
    const old = this.dice[dieIndex];
    this.dice[dieIndex] = el;
    const msg = `Elemental Tuning: scartata ${this.entryCard(e)?.name} → dado ${old} convertito in ${el}`;
    this.addLog(msg);
    return { ok: true, message: msg };
  }

  isEquipment(card) {
    return card?.kind === 'action' && /Equipment Card/i.test(card.typeLine || '');
  }
  equipSlot(card) {
    const tl = card.typeLine || '';
    const tags = card.tags || [];
    if (/Weapon/i.test(tl) || tags.includes('Weapon')) return 'weapon';
    if (/Artifact/i.test(tl) || tags.includes('Artifact')) return 'artifact';
    if (/Technique/i.test(tl) || tags.includes('Technique')) return 'technique';
    if (/Talent/i.test(tl) || tags.includes('Talent')) return 'talent';
    return 'artifact';
  }
  weaponTypeOf(card) {
    const names = ['Bow', 'Sword', 'Claymore', 'Polearm', 'Catalyst'];
    return (card.tags || []).find(t => names.includes(t)) || null;
  }
  talentOwnerName(card) {
    const t = card.effect || '';
    const m = t.match(/When your (?:active character is )?([A-Z][A-Za-z]+(?: [A-Z][A-Za-z]+)*?)(?:,| is | has | who | uses | equips |$)/);
    if (m) return m[1].trim();
    return null;
  }
  equipTargets(card) {
    const slot = this.equipSlot(card);
    const wtype = slot === 'weapon' ? this.weaponTypeOf(card) : null;
    const owner = (slot === 'talent') ? this.talentOwnerName(card) : null;
    return this.characters.map((c, index) => {
      const cc = this.getCard(c.id);
      let valid = true, reason = '';
      if (slot === 'weapon' && wtype && cc?.weapon !== wtype) { valid = false; reason = `Richiede arma ${wtype} (${c.name}: ${cc?.weapon || '—'})`; }
      if (slot === 'talent' && owner && c.name.toLowerCase() !== owner.toLowerCase()) { valid = false; reason = `Talent di ${owner}`; }
      const current = slot === 'weapon' ? c.equipment.weapon : slot === 'artifact' ? c.equipment.artifact : slot === 'technique' ? c.equipment.technique : null;
      return { index, name: c.name, valid, reason, current: current ? this.getCard(current)?.name : null };
    });
  }
  findEquipSlotForCard(card) { return this.equipSlot(card); }

  playCard(handIndex, targetIndex = null) {
    if (this.phase !== 'action') return { ok: false, message: 'Prima completa mulligan e inizio partita' };
    if (handIndex < 0 || handIndex >= this.hand.length) return { ok: false, message: 'Carta non valida' };
    const entry = this.hand[handIndex];
    const card = this.entryCard(entry);
    if (!card) return { ok: false, message: 'Carta sconosciuta' };
    const isArcane = (card.tags || []).includes('Arcane Legend');
    if (isArcane && this.arcaneUsed) return { ok: false, message: 'Hai già giocato una Arcane Legend in questa partita' };
    const isEquip = this.isEquipment(card);
    if (isEquip) {
      if (targetIndex === null || targetIndex === undefined || Number.isNaN(Number(targetIndex))) {
        return { ok: false, needsTarget: true, message: `Scegli il personaggio su cui equipaggiare ${card.name}`, targets: this.equipTargets(card) };
      }
      targetIndex = Number(targetIndex);
      const t = this.equipTargets(card).find(x => x.index === targetIndex);
      if (!t || !t.valid) return { ok: false, message: t?.reason || 'Personaggio non valido per questo equipaggiamento' };
    }
    const isSupport = card.kind === 'action' && /Support Card/i.test(card.typeLine || '') && !isEquip;
    if (isSupport && this.playerSupports.length >= 4) return { ok: false, message: 'Support Zone piena (max 4 supporti)' };
    const cost = card.kind === 'action' ? this.effectiveCost(card, entry) : (card.cost || []);
    const check = this.canPay(cost, this.active);
    if (!check.ok) return { ok: false, message: `${card.name}: ${check.reason}` };
    this.pushHistory();
    const paid = this.payCost(cost, this.active);
    if (isArcane) this.arcaneUsed = true;
    this.hand.splice(handIndex, 1);
    let equipMsg = '';
    let supportMsg = '';
    if (isEquip) {
      const slot = this.equipSlot(card);
      const ch = this.characters[targetIndex];
      if (slot === 'talent') {
        ch.equipment.talents = ch.equipment.talents || [];
        if (!ch.equipment.talents.includes(card.id)) ch.equipment.talents.push(card.id);
      } else {
        const old = ch.equipment[slot];
        if (old) this.discard.push(this.makeEntry(old));
        ch.equipment[slot] = card.id;
      }
      equipMsg = ` equipaggiato su ${ch.name}`;
    } else if (isSupport) {
      const usageMatch = (card.effect || '').match(/Usage\(s\):\s*(\d+)/i);
      const usage = usageMatch ? Number(usageMatch[1]) : null;
      this.playerSupports.push({ id: card.id, name: card.name, usage, maxUsage: usage });
      supportMsg = ` supporto in campo${usage != null ? ' (usage ' + usage + ')' : ''}`;
    } else {
      this.discard.push(this.makeEntry(card.id));
    }
    const applied = this.applyCardEffect(card, entry);
    const paidStr = paid.paidDice?.length ? paid.paidDice.join(', ') : '';
    const fullMsg = `${card.name}${equipMsg}${supportMsg}${paidStr ? ' (pagati: ' + paidStr + ')' : ''}${applied.length ? ' — ' + applied.join(', ') : ''}`;
    this.addLog(`Giocata carta: ${fullMsg}`);
    return { ok: true, message: fullMsg, applied };
  }

  useSkill(skillIndex) {
    if (this.phase !== 'action') return { ok: false, message: 'Prima completa mulligan e inizio partita' };
    const ch = this.characters[this.active];
    const card = this.getCard(ch.id);
    const skill = card?.skills?.[skillIndex];
    if (!skill) return { ok: false, message: 'Skill non valida' };
    const check = this.canPay(skill.cost, this.active);
    if (!check.ok) return { ok: false, message: `${skill.name}: ${check.reason}` };
    this.pushHistory();
    const paid = this.payCost(skill.cost, this.active);
    let energyGain = 0;
    if (!/Burst/i.test(skill.type) && !/passive/i.test(skill.type) && !/cannot gain Energy|does not grant Energy/i.test(skill.effect)) {
      if (ch.energy < ch.maxEnergy) { ch.energy += 1; energyGain = 1; }
    }
    const applied = this.applySkillEffect(card, skill);
    const paidStr = paid.paidDice?.length ? paid.paidDice.join(', ') : '';
    this.addLog(`Usa skill: ${skill.name} (${ch.name})${paidStr ? ' — pagati: ' + paidStr : ''}${energyGain ? ' — +1 Energy' : ''}${applied.length ? ' — ' + applied.join(', ') : ''}`);
    return { ok: true, message: `${skill.name}!${paidStr ? ' (pagati: ' + paidStr + ')' : ''}${energyGain ? ' +1 Energy' : ''}${applied.length ? ' — ' + applied.join(', ') : ''}`, applied };
  }

  applySkillEffect(card, skill) {
    const lower = (card.name || '').toLowerCase();
    const skillName = (skill.name || '').toLowerCase();
    const applied = [];
    if (lower === 'linnea') {
      if (skillName.includes('capture protocol')) {
        this.applyAutoText(skill.effect);
        if (this.nextNaBonus) { /* handled by regex? auto text includes bonus only if regex; handle manually below */ }
        this.enemy.hp = Math.max(0, this.enemy.hp - 2);
        applied.push('-2 HP (Physical)');
        if (this.flowingRings) { const d = this.drawEntries(1); applied.push(`Flowing Rings pesca ${d.length}`); this.flowingRings = false; }
        return applied;
      }
      if (skillName.includes("lumi's battle cry")) {
        // create Impressive Strike or convert to Super-duper
        const imp = Object.values(this.cards).find(c => c.name === 'Lumi Unleashes an Impressive Strike!' && c.kind === 'action');
        const sup = Object.values(this.cards).find(c => c.name === 'Lumi Unleashes a Super-duper Impressive Strike!' && c.kind === 'action');
        const idx = this.hand.findIndex(e => this.entryCard(e)?.name === 'Lumi Unleashes an Impressive Strike!');
        if (idx >= 0 && sup) { this.hand[idx] = this.makeEntry(sup.id); applied.push('Impressive Strike convertita in Super-duper Impressive Strike'); }
        else if (imp) { this.hand.push(this.makeEntry(imp.id)); applied.push('aggiunta Lumi Unleashes an Impressive Strike! in mano'); }
        return applied;
      }
      if (skillName.includes('memo: survival guide')) {
        this.enemy.hp = Math.max(0, this.enemy.hp - 3);
        this.characters.forEach(c => { c.hp = Math.min(c.maxHp, c.hp + 1); });
        const imp = Object.values(this.cards).find(c => c.name === 'Lumi Unleashes an Impressive Strike!' && c.kind === 'action');
        if (imp) this.hand.push(this.makeEntry(imp.id));
        applied.push('-3 HP (Geo) · cura tutti 1 · aggiunta Impressive Strike in mano');
        return applied;
      }
    }
    if (lower === 'furina') {
      if (skillName.includes('salon solitaire')) { this.addPlayerSummon('salon', 'Salon Members', 2); return ['evocato Salon Members (2 usage)']; }
      if (skillName.includes('soloist')) {
        const seats = Object.values(this.cards).find(c => c.name === 'Seats Sacred and Secular' && c.kind === 'action');
        if (seats && !this.hand.some(e => this.entryCard(e)?.name === 'Seats Sacred and Secular')) { this.hand.push(this.makeEntry(seats.id)); applied.push('creata Seats Sacred and Secular in mano'); }
        this.applyAutoText(skill.effect); return applied;
      }
    }
    if (lower === 'albedo' && skillName.includes('abiogenesis')) { this.addPlayerSummon('solar', 'Solar Isotoma', 3); return ['evocato Solar Isotoma (1 Geo End Phase simulabile manualmente)']; }
    if (lower === 'hydro tulpa' && skillName.includes('storm surge')) { this.applyAutoText(skill.effect); return applied; }
    if (lower === 'illuga' && skillName.includes('dawnbearing')) { this.applyAutoText(skill.effect); const aedon = Object.values(this.cards).find(c => c.name === 'Aedon' && c.kind === 'action'); if (aedon) { this.hand.push(this.makeEntry(aedon.id, { cr: 1 })); applied.push('aggiunto Aedon in mano (CR 1)'); } return applied; }
    if (lower === 'xiangling' && skillName.includes('guoba')) { this.addPlayerSummon('guoba', 'Guoba', 2); return ['evocato Guoba (2 Pyro End Phase, usage 2)']; }
    if (lower === 'columbina' && skillName.includes('eternal tides')) { this.applyAutoText(skill.effect); this.addPlayerEffect('gravity', 'Gravity Ripple', 2); return applied.concat(['creato effetto Gravity Ripple (1 Hydro End Phase, usage 2)']); }
    if (lower === 'klee' && skillName.includes('jumpy dumpty')) { this.applyAutoText(skill.effect); return applied; }
    if (lower === 'johoda' || lower === 'jahoda') {
      if (skillName.includes('savvy strategy')) { this.applyAutoText(skill.effect); return applied; }
    }
    // generic damage/heal
    const auto = this.applyAutoText(skill.effect);
    applied.push(...auto);
    if (skillName.includes('normal attack') || /Normal Attack/i.test(skill.type)) { /* handled auto */ }
    return applied;
  }

  static deckFromShareCode(cardsData, code, name = 'Deck importato') {
    const ids = decodeShareCode(code);
    const byShare = cardsData.shareMap;
    const cardIds = ids.map((sid) => byShare[String(sid)]).filter(Boolean);
    if (cardIds.length < 33) throw new Error('Codice decodificato ma alcune carte non sono nel dataset locale');
    const chars = cardIds.slice(0, 3);
    const actions = cardIds.slice(3).filter(Boolean);
    return { name, characters: chars, cards: actions.slice(0, 30) };
  }
}
function cleanText(s) { return String(s || '').replace(/\n/g, ' '); }
