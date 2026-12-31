import { Game, ELEMENTS, BASIC_ELEMENTS, ELEMENT_ICON, ELEMENT_COLOR } from './engine.mjs';

const [cardsData, decks] = await Promise.all([
  fetch('data/cards.json').then((r) => r.json()),
  fetch('data/decks.json').then((r) => r.json()),
]);
let currentDeck = decks[0];
let game = new Game(cardsData, currentDeck);
let selectedHand = -1;
let mulliganSelected = new Set();
let pendingEquipHand = null;
let zoneTab = 'deck';
const allCards = Object.values(cardsData.cards);

const $ = (sel) => document.querySelector(sel);
const el = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html !== undefined) e.innerHTML = html; return e; };
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (m) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m]));

function toast(msg, isError = false) {
  let t = document.getElementById('toast');
  if (!t) { t = document.createElement('div'); t.id = 'toast'; document.body.appendChild(t); }
  t.textContent = msg;
  t.style.cssText = `position:fixed;left:50%;bottom:22px;transform:translateX(-50%);z-index:200;padding:10px 16px;border-radius:10px;font-size:13px;font-weight:600;max-width:80vw;text-align:center;box-shadow:0 8px 30px rgba(0,0,0,.45);transition:.2s;background:${isError ? '#5a1f2a' : '#1f4a33'};border:1px solid ${isError ? '#ff6b6b' : '#6fe07a'};color:#fff;`;
  clearTimeout(t._timer);
  t._timer = setTimeout(() => { t.style.opacity = '0'; setTimeout(() => t.remove(), 250); }, 2200);
}
function costText(cost) {
  if (!cost || !cost.length) return '0';
  return cost.map((c) => {
    const t = c.type === 'unaligned' ? 'Unaligned' : c.type === 'same' ? 'Matching' : c.type === 'arcane' ? 'Arcane Edict' : c.type[0].toUpperCase() + c.type.slice(1);
    return `${c.count} ${t}`;
  }).join(' + ');
}
function shortType(card) {
  if (!card) return '';
  if (card.kind === 'character') return `${card.element} · ${card.weapon} · ${card.faction?.join(', ') || ''}`;
  const tl = card.typeLine || '';
  return tl.replace(/^Type:\s*/, '');
}
function slugToImg(card) { return card?.image || ''; }

function render() {
  const st = game.getState();
  $('#deckTitle').textContent = st.deckName;
  $('#btnUndo').disabled = !st.canUndo;

  // phase banner
  const banner = $('#phaseBanner');
  if (st.phase === 'mulligan') {
    banner.innerHTML = `<div class="phase-msg">🃏 <b>Fase mulligan</b> — hai pescato 5 carte. Clicca le carte che vuoi rimettere nel mazzo (selezionate: ${mulliganSelected.size}) e conferma.</div><div class="phase-btns"><button class="btn primary" id="btnConfirmMulligan">Conferma mulligan</button><button class="btn" id="btnSkipMulligan">Tieni tutte</button></div>`;
    $('#btnConfirmMulligan').onclick = () => { const r = game.confirmMulligan([...mulliganSelected]); mulliganSelected = new Set(); toast(r.message); selectedHand = -1; render(); };
    $('#btnSkipMulligan').onclick = () => { const r = game.confirmMulligan([]); mulliganSelected = new Set(); toast(r.message); selectedHand = -1; render(); };
  } else if (st.phase === 'choose') {
    banner.innerHTML = `<div class="phase-msg">🧭 <b>Scegli il personaggio attivo</b> cliccando una carta personaggio (ora: <b>${esc(st.characters[st.active]?.name || '')}</b>), poi inizia la partita.</div><div class="phase-btns"><button class="btn primary" id="btnStartGame">▶ Inizia partita</button></div>`;
    $('#btnStartGame').onclick = () => { const r = game.startGame(); toast(r.ok ? r.message : r.message, !r.ok); render(); };
  } else {
    banner.innerHTML = `<div class="phase-msg">⚔ <b>Round ${st.round} — Action Phase</b> · Dummy ${st.enemy.hp}/100 HP · Dadi: ${st.dice.length}${st.freeSwitch ? ' · cambio gratuito pronto' : ''}</div>`;
  }

  // enemy
  const pct = Math.max(0, Math.min(100, (st.enemy.hp / st.enemy.maxHp) * 100));
  $('#enemyPanel').innerHTML = `
    <div class="enemy-head"><div><div class="enemy-name">${esc(st.enemy.name)}</div><div class="hint">Round ${st.round} · ${st.phase === 'action' ? 'Action Phase' : st.phase}</div></div><div class="enemy-hp-num">${st.enemy.hp}<span style="font-size:13px;color:var(--muted)">/${st.enemy.maxHp}</span></div></div>
    <div class="hpbar"><i style="width:${pct}%"></i></div>
    ${st.enemy.hp <= 0 ? '<div style="color:var(--green);font-weight:800">🏆 DUMMY SCONFITTO!</div>' : ''}
    <div class="summon-row">${st.enemySummons.length ? st.enemySummons.map(s => `<span class="summon-pill">${esc(s.name)} · usage ${s.usage}${s.dmgStacks ? ' · +' + s.dmgStacks + ' DMG' : ''}</span>`).join('') : '<span class="hint">Nessun summon nemico</span>'}</div>`;

  // characters
  const chars = $('#characters');
  chars.innerHTML = '';
  st.characters.forEach((c, i) => {
    const div = el('div', `char-card${i === st.active ? ' active' : ''}`);
    div.innerHTML = `${i === st.active ? '<span class="char-badge">ATTIVO</span>' : ''}
      <img src="${slugToImg(c.card)}" alt="${esc(c.name)}" onerror="this.style.display='none'">
      <div class="char-name" title="${esc(c.name)}">${esc(c.name)}</div>
      <div class="char-stats"><span>❤ ${c.hp}/${c.maxHp}</span><span>⚡ ${c.energy}/${c.maxEnergy}</span></div>
      <div class="char-equip">${[c.equipmentNames?.weapon, c.equipmentNames?.artifact, ...(c.equipmentNames?.talents || []), c.equipmentNames?.technique].filter(Boolean).map(esc).join('<br>')}</div>`;
    div.onclick = () => { const r = game.chooseActive(i); if (r && !r.ok) toast(r.message || 'Errore', true); else if (r?.message) toast(r.message); render(); };
    chars.appendChild(div);
  });

  const psDiv = $('#playerSummons');
  psDiv.innerHTML = st.playerSummons.length ? st.playerSummons.map(s => `<span class="summon-pill">${esc(s.name)} · usage ${s.usage}${s.ferocity ? ' · Ferocity ' + s.ferocity : ''}${s.extraDmg ? ' · +' + s.extraDmg + ' DMG' : ''}${s.dmgStacks ? ' · +' + s.dmgStacks + ' DMG' : ''}</span>`).join('') : '';
  const peDiv = $('#playerEffects');
  if (peDiv) peDiv.innerHTML = st.playerEffects.length ? `<span class="effect-label">Effetti:</span>` + st.playerEffects.map(e => `<span class="summon-pill">${esc(e.name)} · usage ${e.usage}</span>`).join('') : '';

  // dice
  const diceDiv = $('#dice');
  diceDiv.innerHTML = '';
  st.dice.forEach((d, i) => {
    const b = el('button', 'die');
    b.style.background = ELEMENT_COLOR[d];
    b.title = `${d} — click: avanti, tasto destro: indietro`;
    b.innerHTML = `<span class="ico">${ELEMENT_ICON[d] || ''}</span><span class="el">${d}</span>`;
    b.onclick = (ev) => { game.cycleDie(i, ev.shiftKey ? -1 : 1); render(); };
    b.oncontextmenu = (ev) => { ev.preventDefault(); game.cycleDie(i, -1); render(); };
    diceDiv.appendChild(b);
  });
  if (!st.dice.length) diceDiv.innerHTML = '<div class="empty">Nessun dado. Usa “Tira 8” o “＋ Dado”.</div>';

  // skills
  const active = st.characters[st.active];
  const activeCard = active.card;
  const skillsDiv = $('#skills');
  skillsDiv.innerHTML = '';
  if (activeCard?.skills?.length) {
    activeCard.skills.forEach((s, idx) => {
      const row = el('div', 'skill-row');
      const meta = `${s.type || 'Skill'} · Costo: ${costText(s.cost) || (s.costText || '0')}`;
      row.innerHTML = `<div class="skill-main"><div class="skill-name">${esc(s.name)}</div><div class="skill-meta">${esc(meta)}</div><div class="skill-eff">${esc(s.effect)}</div></div>`;
      const btn = el('button', 'btn small primary', 'Usa');
      btn.onclick = () => { const r = game.useSkill(idx); toast(r.ok ? r.message : r.message, !r.ok); render(); };
      row.appendChild(btn);
      skillsDiv.appendChild(row);
    });
  } else skillsDiv.innerHTML = '<div class="empty">Nessuna skill.</div>';

  // hand
  $('#handCount').textContent = `(${st.hand.length}/10)`;
  const handDiv = $('#hand');
  handDiv.innerHTML = '';
  if (!st.hand.length) handDiv.innerHTML = '<div class="empty">Mano vuota — pesca o aggiungi carte.</div>';
  st.hand.forEach((h, i) => {
    const c = h.card;
    const cardDiv = el('div', `hand-card${selectedHand === i ? ' selected' : ''}`);
    const isMull = st.phase === 'mulligan';
    const sellClass = isMull ? (mulliganSelected.has(i) ? ' mulligan-selected' : '') : (selectedHand === i ? ' selected' : '');
    cardDiv.className = 'hand-card' + sellClass;
    const badges = `${h.cr ? `<span class="badge-cr">CR ${h.cr}</span>` : ''}${h.emp ? `<span class="badge-emp">Emp ${h.emp}</span>` : ''}`;
    const costLabel = h.costText || (c.kind === 'character' ? 'Personaggio' : '0');
    cardDiv.innerHTML = `<img src="${slugToImg(c)}" alt="${esc(c.name)}" loading="lazy" onerror="this.style.display='none'">
      <div class="hand-info"><div class="hand-name">${esc(c.name)}${badges}</div><div class="hand-cost">${esc(costLabel)}${h.discounted && h.baseCostText && h.baseCostText !== h.costText ? ` <s style="opacity:.6">${esc(h.baseCostText)}</s>` : ''}</div></div>
      ${st.phase === 'action' ? `<div class="hand-btns"><button class="btn tiny primary" data-play="${i}">Gioca</button><button class="btn tiny" data-tune="${i}">Tuning</button><button class="btn tiny danger" data-discard="${i}">Scarta</button></div>` : ''}`;
    cardDiv.onclick = (ev) => {
      if (ev.target.closest('button')) return;
      if (st.phase === 'mulligan') { if (mulliganSelected.has(i)) mulliganSelected.delete(i); else mulliganSelected.add(i); render(); return; }
      selectedHand = (selectedHand === i ? -1 : i);
      render();
    };
    if (st.phase === 'action') {
      cardDiv.querySelector('[data-play]').onclick = (ev) => {
        ev.stopPropagation();
        const r = game.playCard(i);
        if (!r.ok && r.needsTarget) { pendingEquipHand = i; renderEquipTargets(c.name, r.targets); openModal('#equipModal'); return; }
        toast(r.ok ? r.message : r.message, !r.ok); selectedHand = -1; render();
      };
      cardDiv.querySelector('[data-tune]').onclick = (ev) => { ev.stopPropagation(); showTuning(i); };
      cardDiv.querySelector('[data-discard]').onclick = (ev) => { ev.stopPropagation(); const r = game.removeFromHand(i); toast(r.message || '', !r.ok); selectedHand = -1; render(); };
    }
    handDiv.appendChild(cardDiv);
  });

  // detail
  const detail = $('#cardDetailBody');
  const selEntry = selectedHand >= 0 ? st.hand[selectedHand] : null;
  const selCard = selEntry?.card || null;
  if (selCard) {
    const effects = selCard.kind === 'action' ? selCard.effect : (selCard.skills || []).map((s) => `• ${s.name} (${s.type} · ${costText(s.cost) || s.costText || '0'}): ${s.effect}`).join('\n');
    detail.innerHTML = `<img src="${slugToImg(selCard)}" onerror="this.style.display='none'">
      <div class="detail-text"><h4>${esc(selCard.name)}</h4>
      <div class="muted">${esc(shortType(selCard))} ${selCard.kind === 'action' ? '· Costo: ' + esc(selEntry?.costText || costText(selCard.cost) || '0') : ''}</div>
      <p>${esc(effects)}</p></div>`;
  } else detail.textContent = 'Clicca una carta in mano per vederne i dettagli.';

  // log
  const logDiv = $('#log');
  logDiv.innerHTML = st.log.slice(-60).map((l) => `<div class="entry"><b>R${l.round}</b> ${esc(l.text)}</div>`).join('') || '<div class="empty">Nessuna azione.</div>';
  logDiv.scrollTop = logDiv.scrollHeight;

  // zones
  renderZone(st);

  // support zones
  const psBox = $('#playerSupports'); const esBox = $('#enemySupports');
  if (psBox) psBox.innerHTML = st.playerSupports.length ? st.playerSupports.map(x => `<span class="support-pill">${esc(x.name)}${x.usage != null ? ` · usage ${x.usage}` : ''}</span>`).join('') : '<span class="hint">Nessun supporto</span>';
  if (esBox) esBox.innerHTML = st.enemySupports.length ? st.enemySupports.map(x => `<span class="support-pill enemy">${esc(x.name)}${x.usage != null ? ` · usage ${x.usage}` : ''}</span>`).join('') : '<span class="hint">Nessun supporto</span>';

  // manual hp input sync
  $('#enemyHpInput').value = st.enemy.hp;
  $('#btnUndo').disabled = !st.canUndo;
  const inAction = st.phase === 'action';
  ['#btnEndRound','#btnDraw1','#btnDraw2','#btnAddCard','#btnDiscardSel','#btnTuneSel','#btnRoll','#btnAddDie','#btnRmDie','#btnDmg','#btnSetEnemyHp','#btnEnergyPlus','#btnEnergyMinus','#btnHealPlus','#btnHealMinus'].forEach(sel => { const b = $(sel); if (b) b.disabled = !inAction; });
  document.querySelectorAll('#skills button').forEach(b => { b.disabled = !inAction; });

}

function renderZone(st) {
  const z = $('#zoneContent');
  let items = [];
  if (zoneTab === 'deck') items = st.deck.map((x) => `<div class="zone-item"><span>${esc(x.card.name)}</span><span class="muted">${esc(shortType(x.card).split('·')[0])}</span></div>`);
  else if (zoneTab === 'discard') items = st.discard.length ? st.discard.map((x) => `<div class="zone-item"><span>${esc(x.card.name)}</span><span class="muted">${esc(shortType(x.card).split('·')[0])}</span></div>`) : ['<div class="empty">Discard vuoto</div>'];
  else items = [
    ...st.characters.map((c) => `<div class="zone-item"><span><b>${esc(c.name)}</b> — ${esc(c.card?.element || '')} / ${esc(c.card?.weapon || '')} / ${esc((c.card?.faction || []).join(', '))}</span><span class="muted">HP ${c.maxHp} · Energy ${c.maxEnergy}</span></div>`),
    ...st.deck.map((x) => `<div class="zone-item"><span>${esc(x.card.name)}</span><span class="muted">deck</span></div>`),
  ];
  z.innerHTML = items.join('');
}

function openModal(id) { $(id).classList.remove('hidden'); }
function closeModal(id) { $(id).classList.add('hidden'); }

function renderEquipTargets(cardName, targets) {
  $('#equipModalTitle').textContent = `Equipaggia ${cardName} su...`;
  const box = $('#equipTargets');
  box.innerHTML = '';
  targets.forEach((t) => {
    const b = el('button', 'preset-btn');
    b.disabled = !t.valid;
    b.style.opacity = t.valid ? '1' : '.45';
    b.innerHTML = `<b>${esc(t.name)}</b><small>${t.valid ? (t.current ? 'Sostituisce: ' + esc(t.current) : 'Slot libero') : esc(t.reason)}</small>`;
    b.onclick = () => {
      if (!t.valid) return;
      const r = game.playCard(pendingEquipHand, t.index);
      pendingEquipHand = null; closeModal('#equipModal'); selectedHand = -1;
      toast(r.ok ? r.message : r.message, !r.ok); render();
    };
    box.appendChild(b);
  });
}
function showTuning(handIndex) {
  const st = game.getState();
  const box = $('#tuningDice');
  box.innerHTML = '';
  if (!st.dice.length) { $('#tuningHint').textContent = 'Nessun dado da convertire.'; openModal('#tuningModal'); return; }
  const elName = st.characters[st.active]?.card?.element || 'Omni';
  $('#tuningHint').textContent = `Scegli quale dado convertire in ${elName} (personaggio attivo: ${st.characters[st.active]?.name}). La carta verrà scartata.`;
  st.dice.forEach((d, i) => {
    const b = el('button', 'die');
    b.style.background = ELEMENT_COLOR[d];
    b.innerHTML = `<span class="ico">${ELEMENT_ICON[d] || ''}</span><span class="el">${d}</span>`;
    b.title = `Converti questo dado in ${elName}`;
    b.onclick = () => { const r = game.elementalTuning(handIndex, i); closeModal('#tuningModal'); selectedHand = -1; toast(r.ok ? r.message : r.message, !r.ok); render(); };
    box.appendChild(b);
  });
  openModal('#tuningModal');
}

// ---- events ----
$('#btnLoadDeck').onclick = () => { renderPresets(); openModal('#deckModal'); };
$('#closeDeckModal').onclick = () => closeModal('#deckModal');
$('#btnAddCard').onclick = () => { $('#cardSearchInput').value = ''; renderCardSearch(''); openModal('#addCardModal'); };
$('#closeAddCardModal').onclick = () => closeModal('#addCardModal');
$('#btnHelp').onclick = () => openModal('#helpModal');
$('#closeHelpModal').onclick = () => closeModal('#helpModal');
document.querySelectorAll('.modal').forEach((m) => { m.addEventListener('click', (ev) => { if (ev.target === m) m.classList.add('hidden'); }); });

$('#btnUndo').onclick = () => { const r = game.undo(); toast(r.message, !r.ok); selectedHand = -1; render(); };
$('#btnReset').onclick = () => { game = new Game(cardsData, currentDeck); selectedHand = -1; mulliganSelected = new Set(); toast('Deck ricaricato'); render(); };
$('#btnRoll').onclick = () => { const r = game.rollDice(8); toast(r.message); render(); };
$('#btnAddDie').onclick = () => { game.addDie('Omni'); render(); };
$('#btnRmDie').onclick = () => { if (game.dice.length) { game.removeDie(game.dice.length - 1); render(); } };
$('#btnEndRound').onclick = () => { const r = game.endRound(); toast(r.message); selectedHand = -1; render(); };
$('#btnDraw1').onclick = () => { const r = game.draw(1); toast(r.message); render(); };
$('#btnDraw2').onclick = () => { const r = game.draw(2); toast(r.message); render(); };
$('#btnDiscardSel').onclick = () => { if (selectedHand < 0) return toast('Seleziona una carta in mano', true); const r = game.removeFromHand(selectedHand); toast(r.message || ''); selectedHand = -1; render(); };
$('#btnTuneSel').onclick = () => { if (selectedHand < 0) return toast('Seleziona una carta in mano', true); showTuning(selectedHand); };
$('#closeEquipModal').onclick = () => closeModal('#equipModal');
$('#closeTuningModal').onclick = () => closeModal('#tuningModal');
$('#btnDmg').onclick = () => { const n = Number($('#dmgInput').value) || 0; const r = game.damageEnemy(n); toast(r.message); render(); };
document.querySelectorAll('[data-dmg]').forEach((b) => { b.onclick = () => { const n = Number(b.dataset.dmg); const r = game.damageEnemy(n); toast(r.message); render(); }; });
$('#btnSetEnemyHp').onclick = () => { const r = game.setEnemyHp(Number($('#enemyHpInput').value)); toast(r.message); render(); };
$('#btnEnergyPlus').onclick = () => { const r = game.addEnergy(game.active, 1); toast(r.message); render(); };
$('#btnEnergyMinus').onclick = () => { const r = game.addEnergy(game.active, -1); toast(r.message); render(); };
$('#btnHealPlus').onclick = () => { const c = game.characters[game.active]; const r = game.healCharacter(game.active, 1); toast(r.message); render(); };
$('#btnHealMinus').onclick = () => { const c = game.characters[game.active]; const r = game.healCharacter(game.active, -1); toast(r.message); render(); };
document.querySelectorAll('.tab').forEach((tab) => { tab.onclick = () => { zoneTab = tab.dataset.zone; document.querySelectorAll('.tab').forEach((t) => t.classList.toggle('active', t === tab)); render(); }; });

// add dice quick buttons
const addDiceQuick = $('#addDiceQuick');
['Geo', 'Hydro', 'Cryo', 'Pyro', 'Electro', 'Anemo', 'Dendro', 'Omni'].forEach((e) => {
  const b = el('button', 'btn tiny', `${ELEMENT_ICON[e]} ${e}`);
  b.onclick = () => { game.addDie(e); toast(`+1 dado ${e}`); render(); };
  addDiceQuick.appendChild(b);
});

// deck modal
function renderPresets() {
  const list = $('#presetList');
  list.innerHTML = '';
  decks.forEach((d, i) => {
    const b = el('button', 'preset-btn', `${esc(d.name)}<small>${d.characters.map((id) => esc(cardsData.cards[id]?.name || id)).join(' · ')} — ${d.cards.length} carte</small>`);
    b.onclick = () => { currentDeck = d; game = new Game(cardsData, d); selectedHand = -1; mulliganSelected = new Set(); closeModal('#deckModal'); toast(`Caricato: ${d.name}`); render(); };
    list.appendChild(b);
  });
  $('#importMsg').textContent = '';
}
$('#btnImportCode').onclick = () => {
  try {
    const code = $('#shareCodeInput').value.trim().replace(/\s+/g, '');
    const d = Game.deckFromShareCode(cardsData, code, 'Deck condiviso');
    if (d.cards.length !== 30) throw new Error(`Carte azione decodificate: ${d.cards.length} (attese 30)`);
    currentDeck = d; game = new Game(cardsData, d); selectedHand = -1; mulliganSelected = new Set(); closeModal('#deckModal'); toast(`Deck importato: ${d.characters.map(id => cardsData.cards[id]?.name).join(', ')}`); render();
  } catch (e) { $('#importMsg').textContent = 'Errore: ' + e.message; $('#importMsg').style.color = '#ff6b6b'; }
};

// add card modal
function renderCardSearch(q) {
  const query = q.trim().toLowerCase();
  const res = allCards.filter((c) => !query || c.name.toLowerCase().includes(query) || c.slug.includes(query) || (c.tags || []).join(' ').toLowerCase().includes(query)).slice(0, 120);
  const box = $('#cardSearchResults');
  box.innerHTML = '';
  res.forEach((c) => {
    const row = el('div', 'search-result');
    row.innerHTML = `<img src="${c.image}" loading="lazy" onerror="this.style.display='none'"><span>${esc(c.name)}</span><span class="muted">${esc(c.kind === 'character' ? 'Personaggio' : (c.typeLine || 'Carta'))}</span>`;
    row.onclick = () => { const r = game.addCardToHand(c.id); toast(r.message, !r.ok); closeModal('#addCardModal'); render(); };
    box.appendChild(row);
  });
  if (!res.length) box.innerHTML = '<div class="empty">Nessuna carta trovata.</div>';
}
$('#cardSearchInput').addEventListener('input', (ev) => renderCardSearch(ev.target.value));

// keyboard shortcuts
window.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape') document.querySelectorAll('.modal').forEach((m) => m.classList.add('hidden'));
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'z') { ev.preventDefault(); const r = game.undo(); toast(r.message, !r.ok); selectedHand = -1; render(); }
});

render();
