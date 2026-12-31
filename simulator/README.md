# Genshin TCG Simulator (sandbox)

Sandbox locale per testare i deck Linnea contro un **dummy con 100 HP**. Funziona sia da **browser** che **headless** (Node).

## Avvio rapido

```bash
cd simulator

# Frontend (apri http://localhost:4173)
node server.mjs

# Headless interattivo
node headless.mjs

# Headless con script
node headless.mjs --script "load 0; dice 0 Geo; skill 0; card 1; end; state"
node headless.mjs --demo
```

## Cosa può fare

- **Dadi**: 8 dadi iniziali; click su un dado per ciclare l'elemento, tasto destro per tornare indietro, pulsanti per tirare 8 dadi / aggiungere / rimuovere dadi.
- **Carte in mano**: pesca, aggiungi qualsiasi carta del dataset (anche token/generati), scarta, gioca; costo pagato automaticamente se possibile, altrimenti modifica i dadi.
- **Skill**: usa Normal Attack / Elemental Skill / Burst del personaggio attivo (paga dadi+energia, +1 Energy per NA/Skill).
- **Effetti**: per testi semplici ("Deals N DMG", "Heal N", "Draw N") l'effetto è applicato in automatico; per tutto il resto ci sono gli strumenti manuali (danno, cura, energia, tuning, aggiungi carta) — ogni azione è annullabile con **Undo** (anche Ctrl/Cmd+Z).
- **Deck**: 12 preset dei nostri deck finali + import da codice share ufficiale di 68 caratteri (decodifica locale).
- **Loadout/Zone**: visualizza deck, discard e loadout; personaggi con HP/Energy; cambio personaggio attivo cliccando la carta.
- **Fine turno**: End Phase → nuovo round con 8 dadi e pesca 2.
- **Immagini**: cartelle `images/` locali (non incluse nel repository per copyright). Per scaricarle localmente: `node fetch-images.mjs --all`.

## File

- `engine.mjs` — motore condiviso (stato, dadi, pagamento costi, undo, decoder share code).
- `headless.mjs` — CLI headless.
- `app.js` / `index.html` / `style.css` — frontend.
- `server.mjs` — server statico.
- `data/cards.json` — dataset compatto (643 carte) generato da `../cards.json` + `../nanoka-7.3.50-en.json` + `../md/`.
- `data/decks.json` — 12 preset.
- `images/` — immagini carte (locale, ignorata da git).
- `build-data.mjs`, `fetch-images.mjs` — rigenerazione dati/immagini.

## Headless — comandi principali

```
load <preset|code>   carica preset o codice share 68 char
decks                elenco preset
state                stato completo
roll                 tira 8 dadi
dice [i] [Elemento]  mostra/imposta dado; cycle i; adddie El; rm die i
skill <idx|nome>     usa skill del personaggio attivo
card <idx>           gioca carta dalla mano
draw [n]; addcard <nome>; rmcard <i>
active <idx>
dmg <n>; sethp <n>; heal <charIdx> <n>; energy <charIdx> <n>
end                  fine round (nuovi dadi + pesca 2)
undo; log [n]; help; quit
```
