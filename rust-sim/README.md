# gi-tcg-dummy (Rust)

A from-scratch **Rust** sandbox for Genius Invokation TCG **7.3.50**, built for testing Linnea decks against a **100 HP dummy**.

- **Headless CLI is the primary interface** (interactive REPL + `--script`).
- **Desktop GUI** with `eframe/egui` (not web) on top of the same engine.
- Inspired by the structure and rules of [piovium/genius-invokation](https://github.com/piovium/genius-invokation): phase flow (`initActives → initHands → roll → action → end → gameEnd`), per-player state (characters, hand, dice, supports, summons, combat statuses, equipment, declared end / charged attack / legend used), reaction table, and the layout idea of enemy on top, characters in the middle, dice + hand + skills + log around them. The implementation here is independent Rust code, not a port of its TypeScript runtime.

## Data
- `data/cards.json`: 653 cards from the local `genshin-tcg` 7.3.50 dataset (+ synthetic tokens such as Turnfire, Remelting, Countdown 2/1, Flamestrider: Full Throttle).
- `data/decks.json`: the 20 updated preset decks (cards and characters embedded at compile time with `include_str!`).
- Share codes: official 68-character decoder **and** encoder are implemented in `src/model.rs`.
- Rules rulings embedded in the engine include (audited against `gts-data` for decks 8/19): gts cost-reduction priority `Aligned(same) → specific element (Cryo/Hydro/Pyro/Electro/Anemo/Geo/Dendro) → Void(unaligned)` for Cost Reduction, Omni deductions and talent/support discounts; Prepare Skill lock (when Varka/Dehya has a ready prepared skill, only that skill can be used and the turn ends after it); Elemental Tuning is not a Discard and cannot tune Omni/current element; no discard-pile reshuffle; Lunar reactions (Lunar-Charged summons Thundercloud with no damage bonus, Lunar-Bloom +1 DMG + CR on non-free hand card, Lunar-Crystallize +1 DMG + Moondrift Harmony); Lunar Domain (+2 Lunar-Charged DMG, Thundercloud 3, 3 CR / 3 Moondrift Harmony, 3 Conductive on Lunar-Charged, usage 3 refreshed to max 3); Gravity Interference normal 1 matching elemental DMG once/round, can react/shield; Gravity Ripple effect refreshed max usage 2; Moondrift/Moondrift Harmony; Quicken Catalyzing Field; Summon DMG Increase / Universal Revelry / Nightingale's Song consume one stack per damage instance; Linnea/Furina/Illuga/Varka/Sethos/Columbina kits (Salon/Singer, Moonsign, Varka Sturm/infusion/prepared skills/Azure Devour, Sethos Twilight/Black Kite lowest-HP Piercing/Thunder Convergence, Moonsign CR on hand + top non-free deck card); item supports (Parametric Transformer, NRE, Red Feather Fan, Treasure-Seeking Seelie, Seed Dispensary, Memento Lens, Lumenstone Adjuvant, Kusava); and duel-side Zeitlind/Rather Lose/Boar/Gambler/Lotus/Shield/Conductive/Swirl sync.

## Build / run

```bash
cd rust-sim

# Headless (no GUI deps compiled; fastest)
cargo run --release --no-default-features

# Headless with a deck and an interactive shell
cargo run --release --no-default-features -- --deck 2

# Headless script (commands separated by ';')
cargo run --release --no-default-features -- --deck 7 --script "mulligan; active 0; start; state"

# List presets
cargo run --release --no-default-features -- --list-decks

# Desktop GUI (eframe/egui native window)
cargo run -- --deck 2
# or
cargo run -- gui
```

## Headless commands

| Command | Meaning |
|---|---|
| `decks` | list preset decks |
| `load <idx\|name\|68-char code>` | load a preset, name substring, or share code |
| `state` | print full state, hand costs/CR/Emp, supports, summons, effects, last logs |
| `mulligan [i,j,..]` | confirm mulligan; no args = keep all; indices are cards to shuffle back |
| `active <idx>` | choose starting character / switch active (switch costs 1 die or free with Changing Shifts) |
| `start` | begin Round 1 (roll 8 dice, auto Lava Blessing if applicable) |
| `roll [n]` / `adddie <Elem>` / `rmdie <idx>` / `setdie <idx> <Elem>` / `cycle <idx> [dir]` | dice tools |
| `draw [n]` / `addcard <name>` / `discard <handIdx>` / `tune <handIdx> <dieIdx>` | hand/deck tools |
| `card <handIdx> [charIdx]` | play a card (interactive for choices; equipment can take target index) |
| `option <A\|B\|indice>` / `equip <charIdx>` / `summon <idx>` / `cancel` | resolve a pending card option, equipment target, summon choice, or cancel it |
| `skill <idx>` | use active character's skill (`state` shows indices and costs) |
| `end` | declare End Phase, resolve effects/summons, advance round, roll/draw next round |
| `undo` / `reset` | undo last action / reload current deck |
| `dmg <n>` / `setenemyhp <n>` / `heal <charIdx> <n>` / `energy <charIdx> <n>` | manual tools |
| `log [n]` / `help` / `quit` | log / commands / quit |

Example script:

```text
load J6Dh8l8PASAg494OJzDy5H8OBELiRGogJjKgA8EgDGISBoIYKKIgBPQgD0FCAyoQIjAA;
mulligan; active 0; start; addcard Master Adventurer; card 5 0;
state; end
```

## Desktop GUI (board view, inspired by piovium's 本地模拟 / 开始对局 view)

The desktop app uses the in-game board layout rather than a plain control panel:
- **Top bar**: deck selector, reset, undo, round/phase, toast message.
- **Enemy / Dummy area (top)**: 100 HP bar, elemental aura, shield, enemy summons and supports.
- **Board (center)**: player character cards with card art (portrait, HP, Energy, equipment, Carapace/Nightsoul/Fighting Spirit/statuses); active character highlighted; click a character to choose starting active or switch. Skill buttons sit beside the characters with full effect tooltips. Player summons/effects/supports are displayed on the board.
- **Hand (bottom)**: cards rendered with the downloaded card images, current cost, CR/Emp badges; hover shows full card text; click selects it for the left detail panel; buttons `Gioca`, `Tune`, `Scarta`. Draw 1/2, add any action card by name, deck/discard counters.
- **Right panel**: vertical dice board (click cycles forward, right-click backward, `✕` removes a die, `Tira 8`, `+ Omni`, `− ultimo`), End Turn / End Phase button, manual damage/HP/heal/energy tools.
- **Left panel**: full selected card detail with image, type, current cost, complete effect; active character kit; scrollable log.
- Phase flow matches the reference app: mulligan → choose active → **开始对局 / Inizia partita** ("Start Match") → action phase. Equipment opens a target picker; Tuning opens a die picker.
- **Assistente AI (policy step-by-step)**: top-bar toggle `🤖 AI ON/OFF` opens the assistant window. It loads the deck's matching `.policy` from `policies/` once and shows the next suggested action (mulligan, start, cards, skills, tuning, switches, end round). **→** executes exactly one action, **←** (or Ctrl/Cmd+Z) undoes it and restores the policy stage/flags; all manual actions stay undoable too. Every AI action is recorded with a before/after state snapshot: select it in the history, vote 👍/👎, add a note, add a note on the current state, then **Copia feedback** (clipboard) or **Salva JSON** (`ai_feedback.json`) to share feedback. Manual controls remain available at any time.
- Card art is loaded lazily from `../simulator/images/<slug>.png` (199 images already present in this workspace); tokens without art fall back to a readable text card. UI actions use the same `Game` methods and undo history as headless.

### PvP locale contro Retaim v7 (`--pvp-retaim`)

Modalità PvP interattiva **integrata nella GUI principale** (stesso board, carte, dadi, mano, log; nessuna GUI separata):
- avvio: pulsante **`⚔️ PVP RETAIM`** nella barra in alto della GUI normale oppure `./target/release/gi-tcg-dummy --pvp-retaim`;
- default: **umano deck 20 mirror** (`Linnea + Jahoda + Hydro Tulpa`, come il bot; `--pvp-deck <idx>` per cambiare) contro Retaim v7 deck 20; il mulligan e la scelta attivo usano la schermata normale della GUI prima di premere Inizia partita;
- il pulsante diventa `⚔️ PVP RETAIM ON`: in modalità PvP usa le normali azioni della board (gioca carte, skill, switch, tuning, fine turno); i tool manuali/undo/AI sono bloccati per evitare desync; il pannello mobile “⚔️ PvP — Retaim v7” mostra round/turno/esito, **Consiglio dal bot** (Retaim v7 come advisor per la prossima mossa umana) e **Cronologia attacchi Retaim**, con “Nuova partita PvP” (torna al mulligan) e “Esci PvP”;
- le carte con scelte mostrano un modal con opzioni selezionabili (es. **Lost Legacies in the Sand**: Opzione A = bottoma la carta più costosa della mano avversaria, Opzione B = cicla la mano; **Windbound Execution**; **Friendly Companion**; **Quick Knit**; **A Blessing From 'M'**); il Consiglio dal bot indica anche l'opzione da scegliere;
- **PvP Retaim v7 headless** (senza GUI): `./target/release/gi-tcg-dummy --pvp-headless [--pvp-deck 20] [--pvp-bot-deck 20] [--pvp-rounds 15] [--script "mulligan; active 0; start; card 0; option A; quit"]` (alias `--pvp-cli`, oppure `--pvp-retaim --headless`). Usa lo stesso `PvpRetaim` della GUI: mulligan/attivo (`mulligan [i,j,..]`, `active <idx>`, `start`), `actions`/`act <n>`, `card <handIdx>`, `skill <idx>`, `switch <charIdx>`, `tune <hand> <die>`, `end`, scelte in sospeso (`option <A|B|indice>`, `equip <idx>`, `summon <idx>`, `cancel`), `advice`, `state`, `log [n]`, `restart`, `quit`. Le carte interattive (Lost Legacies A/B, Windbound Execution, Friendly Companion, Quick Knit, A Blessing) sono selezionabili anche headless; il bot e il consiglio usano lo stesso bridge/checkpoint v7;
- **worker bridge/bot freschi per partita (default)**: `RetaimBridge`/`RetaimLease` avviano un worker Python bridge + `retaim-ai bot` nuovo per ogni sessione (`PvpRetaim`, GUI “Nuova partita PvP”, `restart` headless, `--duel`, `SpectatorRetaim`, bench v9). È necessario perché senza inviare `GAME_END` il processo bot conserva la sessione Retaim (history, extensions, entità/variabili): riusarlo tra partite diverse contaminava le feature osservate e i benchmark. Il vecchio pool process-wide resta disponibile solo come opt-in diagnostico con `RETAIM_BRIDGE_REUSE=1` (non usarlo per benchmark); `shutdown_pool()` chiude comunque tutto in modo pulito all’uscita. Worker concorrenti (thread/jobs) ottengono processi distinti;
- il binario `~/retaim-v7/retaim-ai` + checkpoint v7 e il bridge `~/retaim-v7/pybridge/retaim_bridge.py` vengono lanciati automaticamente; bridge piovium protobuf locale (SSE + RPC) che traduce stato/azioni legali dal nostro engine;
- per ora il deck del bot è il deck 20 mirror (deck code fisso nel bridge); il deck umano è quello caricato nella GUI;
- smoke test headless: `./target/release/gi-tcg-dummy --pvp-smoke --pvp-deck 8 --pvp-bot-deck 20`.

### Spettatore v9 deck24 vs deck23 con anteprima policy (`--spectate-v9`)

- avvio: pulsante **`👁 V9 SPECT`** nella barra in alto della GUI normale oppure `./target/release/gi-tcg-dummy --spectate-v9`;
- gioca una partita completa **Retaim v9 deck24 (P0, `Linnea + Lyney + Illuga`) vs Retaim v9 deck23 (P1, `Linnea + Furina + Jahoda`)** con due worker bridge v9 indipendenti, ciascuno legato al proprio deck share code (`RETAIM_DECK_CODE` per lato);
- se `RETAIM_ROOT`/`RETAIM_CKPT` non sono impostati, la modalità spettatore usa automaticamente `~/retaim-v9` e `~/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors` (se presenti); i valori espliciti nell'ambiente restano rispettati;
- usa la **board grande principale del simulatore**: in basso (lato giocatore) vedi il deck23 P1 con mano, dadi, personaggi, equip, summon, supporti, skill e log; in alto (pannello nemico + campo nemico in alto a destra) vedi il deck24 P0 con personaggi/HP/energia/aura, summon e supporti; gli input della board sono bloccati in modalità spettatore per non desincronizzare la partita;
- finestra flottante **“👁 V9 SPECTATOR — deck24 (P0) vs deck23 (P1)”** con `⏭ Passo` (avanzamento manuale di una azione visibile, default all'avvio), `▶ Auto` per riprodurre automaticamente con slider ritardo (`50–2000 ms`), `↻ Nuova partita`, `← Simulatore` e log della battaglia (danni, KO, End Phase, cambi round);
- dentro la stessa finestra, riquadro **“🤖 COSA FAREBBE LA POLICY”**: valuta la policy selezionata (default `linnea_furina_jahoda_livemeta096_vs_lyney_illuga.policy`; selettore per le altre policy LiveMeta-096) sullo **stesso stato attuale del lato deck23 (P1)** senza mutare la partita, mostrando la prossima azione consigliata; dopo ogni mossa di P1 mostra anche il confronto tra ciò che ha fatto v9 e ciò che avrebbe fatto la policy;
- componente `SpectatorRetaim` in `src/duel.rs` (step di una sola azione visibile, transizioni automatiche di fine turno/fine round) e bridge `RetaimLease::acquire_v9`; diagnosi headless: `./target/release/gi-tcg-dummy --spectate-v9-smoke [--steps N]`;
- **benchmark ponte v9 (worker freschi, default)**: `./target/release/gi-tcg-dummy --spectate-v9-bench --games 500 --jobs 8 --p0 24 --p1 23` (e con `--p0 23 --p1 24` per l'altra sede). 1000 partite fresche totali (500+500): deck23 50.8% (CI95 47.7–53.9) vs deck24 49.2%, 0 errori, seat split deck23 57.0% come P0 / 44.6% come P1; coerente con il riferimento native `retaim-ai arena` (deck23 52.5%, CI95 49.4–55.6);
- il bridge v9 ora traduce anche: entità/token ufficiali (`Moondrift Harmony` 211 / `Moondrift` 212, `Aedon` 116121, `Countdown 2/1` 332033/332034, `Grin-Malkin Hat` 113101, `Prop Surplus` 113102, `Shield` 203), variabili visibili/nascondi (`has_usage_per_round` per Master Adventurer/Heart/Gladiator/tecnica, `effect` Fell/Moondrift, `dmg_stacks`), mano avversaria nascosta, ID entità stabili, attachment mano (CR/Emp), target/choice (`A Blessing`, `Friendly Companion`, `Lost Legacies` A/B via SelectOption, equip target, sostituzione supporto), e notifiche con mutazioni sintetiche per history/extension/public played buckets/round skill log. Restano drift noti sui target slot di carte non implementate nel motore custom (`Aedon` target libero, tecnica `Koholasaurus`) e differenze di regolamento del simulatore (es. vantaggio del primo giocatore ~+6 pt in questo engine).

### Torneo batch v9-vs-v9 (`--v9-tournament`)

- comando: `./target/release/gi-tcg-dummy --v9-tournament [opzioni]`; orchestra il binario esterno `retaim-ai arena` (native Metal FP16, policy v9 0-sim) su una lista di deck Linnea (`data/v9_linnea_decks.json`: i 29 deck del torneo v9 + la variante corretta attuale di LiveMeta-096) e produce `v9_tournament_out/report.md` + `results.json`;
- formato consigliato accuratezza/tempo: **Swiss** (default 5 turni × 60 partite per incrocio) → taglio **top 8** → **round-robin** (100 partite per incrocio) → **finale top 4** (400 partite per incrocio); tutte le partite sono paired-mirror con seed dedicato e cache dei risultati per singolo incrocio (`pairs/*.json`, riutilizzata al riavvio; `--force` per ricalcolare);
- classifica con **Bradley-Terry Elo** (media 1500) + IC bootstrap 95%, winrate complessivo, punti Swiss, matrice H2H top cut/final cut e log di tutti i match;
- opzioni principali: `--decks-file <json>`, `--out-dir <dir>`, `--swiss-rounds`, `--swiss-games`, `--top-cut`, `--rr-games`, `--final-cut`, `--final-games`, `--seed`, `--workers`, `--ckpt`, `--bin`, `--force`;
- **worker Raspberry Pi opzionale**: `--remote alessandro@192.168.1.108 --remote-frac 0.045` (default remote bin/ckpt `/home/alessandro/xie4-pi/retaim-v9/...`) sincronizza i TOML via ssh/tar e scarica ~4–4,5% delle partite su Pi (misurato ~0,45 g/s su Pi ≈ +4–5% throughput del cluster); se il remote non è raggiungibile il torneo continua automaticamente in locale.

## GameLog review (Rust CLI + GUI Replay)

Official `gameLog (N).json` files (store + log snapshots) can be extracted and reviewed directly in the Rust app (no web layer):

- **CLI — Tool 1**:
  ```bash
  # Riepilogo Markdown su stdout (applica in automatico le annotazioni embedded se il match combacia)
  ./target/release/gi-tcg-dummy --extract-log "/percorso/gameLog (6).json"

  # JSON strutturato per replay/analisi + Markdown
  ./target/release/gi-tcg-dummy --extract-log "/percorso/gameLog (6).json" \
      --log-json /tmp/log.json --log-md /tmp/log.md

  # Annotazioni esterne (formato replay/annotations.json)
  ./target/release/gi-tcg-dummy --extract-log "/percorso/gameLog.json" --annotations /path/annotations.json
  ```
  Estrae metadati, deck completi (personaggi + 30 carte), timeline step-by-step con eventi dedotti per diff degli snapshot (carte giocate/ottenute tramite id runtime, skill, switch, dadi, HP/energia, summon usage/ferocity, supporti) e commenti/errori.

- **GUI — Tool 2**: dal simulatore premi **🎬 REPLAY LOG** nella top bar (oppure avvia `./target/release/gi-tcg-dummy gui --replay-log "/percorso/gameLog (6).json"`).
  - board completa per ogni step (personaggi, HP/energia/equip, dadi, mano, summon, supporti);
  - commento del coach per step + commento per round (annotazioni embedded per `gameLog (6)`; per altri log restano le note utente);
  - **note personali per ogni step**, salvate in `~/.gi-tcg-replay-notes.json`;
  - sezione **Punti dove hai sbagliato di più** ordinata per gravità, pulsanti **💥 Errore più grave** (`M`) e **⏭ Prossimo errore** (`E`);
  - timeline cliccabile, navigazione `←`/`→`, auto-play, toggle “Mostra mano avversario”;
  - caricamento di qualsiasi gameLog JSON da pulsante **📂 Sfoglia…**, input percorso o drag & drop nella finestra.
  - Di default apre il gameLog più recente in `~/Downloads`.

File dati: `data/log_names.json` (mappa id→nome carte/skill/token ufficiale, embedded), `data/replay_annotations.json` (commenti/errori embedded per `gameLog (6)`, abbinati per `startedAt` + `roomId`).

## Engine coverage / notes

- Implemented automation for all action cards in the 20 preset decks (plus generated tokens/talent items) and their main character skills/tokens: Linnea + Lumi + Master Adventurer/Silver/Friendly/Fierce, Furina, Jahoda, Albedo, Columbina (+ Lunar Domain/Gravity), Fischl, Eula, Freminet, Hydro Tulpa, Mavuika, Emperor of Fire and Iron, Xiangling + Guoba/Pyronado, Illuga (+ Aedon/Nightingale's Song), Klee, Varka (+ Sturm und Drang/Windbound Execution/Four Winds' Ascension/Azure Devour), Sethos (+ Twilight Meditation/Black Kite's Enigma/Thunder Convergence), and all 8 Item supports generated by Genius's Upgrade Technique.
- Reactions (Melt, Vaporize, Overloaded, Burning, Frozen, Superconduct, Electro-Charged, Bloom, Quicken, Swirl, Crystallize, Lunar variants), auras, shields, cost reduction, Elemental Tuning, hand limit 10, dice limit 16, support/summon zone limit 4.
- Unknown/other cards: card can still be added/played; a conservative text parser handles simple `Deals N <Element> DMG`, `Draw N`, `Heal N HP`; otherwise the effect is logged as `effetto non automatizzato` so the manual tools can finish it.
- Local data gaps are handled with explicit rulings in the code (e.g. Empowerment intrinsic text, Countdown 2/1, Moondrift/Moondrift Harmony, Windbound Execution event token and Varka prepared skills, Flamestrider options 2–3). This is a sandbox, not an official rules engine; honest simplifications remaining after the deck 8/19 audit:
  - Roll Phase reroll is not automated by policies/duel (dice are rolled once; CLI/GUI dice tools remain manual; natural dice are 8-sided incl. Omni).
  - `Lost Legacies in the Sand`: GUI/CLI/PvP headless expose **Opzione A** (bottom opponent's highest-current-cost hand card, synced in duel/PvP) and **Opzione B** (cycle hand); policies and automated `--simulate`/fuzz still default to option B (A is not selected by policy DSL).
  - `Aedon` and other multi-target event damage auto-target the opposing active character (no standby targeting UI in policy).
  - Potential support-zone plays at 4 supports are rejected rather than allowing replacement selection.
  - Standard reactions not present in these two decks (Overloaded forced switch, standard Electro-Charged/Superconduct standby AoE, Frozen/Petrify disable, Burning/standard Bloom fields) and Swirl standby aura/reaction recomputation are simplified; Quicken/Catalyzing Field is implemented.
  - Duplicate copies of the same Talent card override/refresh the existing talent entity (gts same-id override, old entity disposes), refresh its once-per-round usage (Master Adventurer discount / For None May Take reaction bonus) and trigger equipment-discard hooks (Boar Princess) once; different talents can coexist.
  - Duel trigger-window ordering is approximate in rare multi-trigger situations (mid-action KO aura resync, all cross-side triggers in exact priority order); `Windbound Execution` event auto-chooses Azure Devour only when Columbina is in team and enemy has Electro aura, otherwise Four Winds' Ascension (a player-choice heuristic; policies tested do not currently play the token).

## Bot-vs-policy duel simulator (HP-aware)

`src/duel.rs` runs two independent policy bots against each other. Each side keeps its own `Client`/`Game` state (deck, dice, hand, equipment, summons, supports, energy) while HP, auras, shields, KOs, active switches, damage instances, `Zeitlind`, `I'd Rather Lose Money Myself...`, `Gambler's Earrings`, `Heart of Khvarena's Brilliance` and `Lotus Flower Crisp` are synchronized across the table.

```bash
# Single duel with full trace (rounds 1..N)
./target/release/gi-tcg-dummy --duel policies/varka_sethos_columbina_pvp.policy \
    policies/linnea_furina_illuga.policy --duel-rounds 15 --simulate 1

# Headless batch; alternates who goes first; prints win rates, draws, average rounds/HP
./target/release/gi-tcg-dummy --duel policies/varka_sethos_columbina_pvp.policy \
    policies/linnea_furina_illuga_pvp.policy --duel-rounds 15 --simulate 5000

# Batch vs local Retaim: fresh bridge/bot worker per game (default, correct session state).
# --jobs defaults to min(CPU,4) in batch Retaim mode; pass --jobs N to override (e.g. 8 on M1 8GB).
./target/release/gi-tcg-dummy --duel policies/linnea_jahoda_hydro_tulpa_otk.policy \
    policies/linnea_jahoda_hydro_tulpa_otk.policy --retaim-bot 1 --duel-rounds 15 --simulate 1000 --jobs 4
```

Measured reuse on this machine (M1 8GB): 20 policy-vs-Retaim games in **6.94 s** (~0.35 s/game) with a single warmup/room and jobs=1; with persistent workers **100 games in 7.93 s with `--jobs 4`** (~79 ms/game, ~1.3 min per 1000, ~13 min per 10,000; ~326 MB total RSS across 4 workers) and **9.57 s with `--jobs 8`** (~9 min per 10,000; ~474 MB total RSS). `--pvp-headless` with three `restart` games in **1.12 s** and only 2 warmups total (main bot P1 + advisor P0), 0 errors and no residual processes after exit.

Flags: `--duel <policyA> <policyB>`, `--duel-rounds <N>` (default 15), `--simulate <N>` (default 1; `1` prints the trace, `N>1` prints summary stats), `--deck-a/--deck-b` optional deck overrides, `--retaim-bot <0|1>` (replace that seat with local Retaim v7 — with `--simulate N` it runs all N games in one process with a fresh bridge/bot worker per game; `RETAIM_BRIDGE_REUSE=1` opt-in riattiva il vecchio pool), `--jobs <N>` (parallel Retaim workers in batch; default `min(CPU,4)`). **Test standard (user instruction): use `--simulate 1000` by default for tests/benchmarks**, not 10–100 smoke games; use 10,000 only for final confirmation. For `N>1`, the summary also prints a split by who is first player (`Primo P0` / `Primo P1`; in the Varka-vs-Linnea commands Varka is P0 and Linnea P1). Action types follow the official rules: **Fast Actions** (most Action Cards, including Genius's Upgrade Technique, Moonsign, Cleaning Time, Strategize and Elemental Tuning) keep the turn; **Combat Actions** (skills, prepared skills, switches unless a Fast Action switch effect applies, cards with the `Combat Action` tag such as Master Adventurer / For None May Take / Aedon, and declaring Round End) pass the turn. The first player to declare Round End becomes first player of the next round and resolves End Phase effects first; both End Phases fully resolve before the next Round's roll/draw/Action Phase start. If the maximum round limit is reached without a winner the match is a **draw** (official rule); all-KO ends immediately. Damage is applied per engine damage instance, so multi-hit bursts/summons can carry over to the next character after a KO, and overkill on one target is discarded. Damage is applied per engine damage instance, so multi-hit bursts/summons can carry over to the next character after a KO, and overkill on one target is discarded. The duel layer uses the existing single-sided engine rather than the unwired `src/port/draft` engine; some complex cross-side edge cases remain simplified (notably reaction recomputation on a mid-action KO and exact ordering of all trigger windows).

Saved Varka/Sethos/Columbina deck 19 (`data/decks.json`, preset 19): 30-action deck with 1× Streaming Song, 2× For None May Take, 2× Boar Princess, 2× Lyresong, 2× Vennessa, 2× Strategize, 10 artifacts (2× Gambler's Earrings, 2× Shadow of the Sand King, 2× Flowing Rings, 2× Heart of Khvarena's Brilliance, 2× Gladiator's Triumphus), 2× Zeitlind, 2× I'd Rather Lose Money Myself..., 2× Lotus Flower Crisp, 2× Northern Smoked Chicken, 1× A Blessing From 'M'.

Policies:
- `policies/varka_sethos_columbina.policy` — dummy-optimized Varka policy (Arcane Legend turn 1 → Sethos skill → Varka talent/skill → Normal Attacks; Boar/artifact/Shadow/Lyresong draw engine and wind-safety lookahead). Dummy 100 HP @10k after the mechanics audit: **11.85** mean, median 12, P10–P90 8–15, max 21, 0 policy errors. It intentionally omits the voluntary Columbina tank switch for dummy throughput.
- `policies/varka_sethos_columbina_pvp.policy` — HP-aware Varka PvP policy (rounds 15, prepared-skill rules at the top of r1/r2): max 1 Zeitlind, Rather Lose and Zeitlind prioritized early, Gambler's Earrings used as tuning fodder (no KO-reward equip), no fallback artifact equips on the active non-Varka, late tank on the healthiest of Columbina/Sethos (R1 threshold Varka HP<=5, R2+ HP<=8), Lotus Flower Crisp when possible, lethal fast-path setup gating at enemy active HP<=4, `reset_flags_each_round` for multi-round play, and Sethos/Columbina fallback offense when Varka is KO. Current duel result vs saved Linnea PvP (Furina start + early Lost, 10k, 5k per first-player split, 0 draws, 0 errors): **37.3%** Varka / **62.7%** Linnea; Varka first 36.1% Varka / 63.9% Linnea; Linnea first 38.5% Varka / 61.5% Linnea; avg 4.12 rounds, final HP [2.2, 8.3]. (The older Linnea-start baseline 54.9/45.1 is superseded.) The engine now implements Windbound Execution's event token and locked prepared skills; adding a token-play rule to the Varka policy was A/B tested and was slightly negative (always-play 55.4%@5k, spare-dice variants ~56%@3k vs 57.3%@5k baseline), so it was not kept.
- `policies/linnea_furina_illuga.policy` — dummy-optimized Linnea policy. Dummy 100 HP @10k after the audit: **28.52** mean, median 29, P10–P90 25–33, max 39, MA R1 98.9%, 27.4 actions, 0 errors.
- `policies/linnea_furina_illuga_pvp.policy` — Linnea PvP policy (rounds 15, **start active Furina**) with **early Lost Legacies** (before Salon/tuning when no MA and no tutor in hand, hand<=8, arcane unused), free Furina-start engine (Woven, Genius→Moonsign→Cleaning, Flowing Rings, tune to Hydro), Salon as soon as possible, early switch to Linnea when MA is in hand/hand<=2 (otherwise draw/search MA while Furina is active), then normal MA/Capture/Narration/Silver/Fierce/Friendly/Memo/Countermeasure/Superduper/Moondrift plan; retains the `ally_alive <= 2` fast-race block and Illuga/Furina fallbacks when Linnea is KO. Current results (10k, 5k per first-player split, 0 draws/errors): **62.7%** vs Varka PvP (Varka 37.3%; Varka first Linnea 63.9%; Linnea first Linnea 61.5%); **27.3%** vs rotation-optimized Fell OTK with Lost-first/Strategize-before-Lost + A-Blessing-Silver + Jahoda tuning/burst + R1 second MA + Hydro Tulpa tuning/burst + dead-MA Hydro fodder (deck 20, 10k; Fell 72.7%; Linnea first 23.0%, Fell first 31.6%; avg 3.06 rounds, HP [8.5, 3.8]); earlier 27.2% vs the pre-Strategize-before-Lost opponent is superseded. This supersedes the 45.1% Linnea-start baseline; early Lost was +1.2 points over plain Furina start vs Varka (62.7 vs 61.5 @10k).
- `policies/linnea_furina_illuga_pvp_furina_start.policy` / `policies/linnea_furina_illuga_pvp_illuga_start.policy` — older pre-audit start-variant experiments (superseded by the new Furina-start saved policy above; Illuga start is dominated by Furina start).
- `policies/linnea_jahoda_hydro_tulpa_otk.policy` — policy for the exact deck-20 Fell OTK list Linnea + Jahoda + Hydro Tulpa (preset 20, share code `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA`): rounds 15, start Linnea. **R1 rotation**: **Lost Legacies first whenever no MA is equipped/in hand (arcane unused, hand<=8), except when Strategize is in hand and playable (gameLog(31): play Strategize first to grow the hand before the large Lost cycle)** (transferred from winning gameLog(23) P0: cycle before engine setup), engine (Countdown, early Cleaning after CR/Emp, Chang/Seelie/Narz/Strategize/Lost fallback), **late R1 Lost cycle when MA already held/equipped and hand>=4** (gameLog(26)), Countdown + early Narration → A Blessing on Toy (Branching Flow 2 Piercing + Half-Tulpa) → A Blessing on Half-Tulpa (heal Hydro Tulpa 2 + 2 dice), MA/Capture discounted, **R1 second Master Adventurer after the first discount is spent** (refresh MA discount + immediate Capture/energy + extra Rare→Silver/Friendly tokens; gameLog(26) TechAle step38), then Memo/Lumi/Silver/Fierce/Friendly, then **switch to Jahoda at the end of R1** (tank). **R2 rotation**: start Jahoda, play all non-Linnea actions (engine, Narration/ABlessing, Fell Dragon, Fierce/Silver/Lumi/Friendly, Ultimate Surfing Buddy **late** after summons, Purr any active), switch Linnea only when `can_skill_for` Memo/Capture/MA/ma_equipped and >=2 dice; after Linnea actions **switch back Jahoda** (flag `r2_linnea_done`, reset every round); Hydro Tulpa/Jahoda fallbacks, **Hydro Tulpa-active Hydro tuning** (gameLog(27): `tune "fodder"` toward 3-4 Hydro for **Thundering Tide** (energy>=3) or **Storm Surge** (total>=3), plus gameLog(28) bot tech: when Linnea is KO and active is Hydro Tulpa, dead **Master Adventurer** is also tuned as Hydro fodder; burst-first Hydro skill order **Thundering Tide > Storm Surge > Savage Swell**), **Jahoda-active Anemo tuning** (gameLog(26): `tune "fodder"` toward 3 Anemo for Hidden Aces when energy>=2, and toward 1 Anemo for Strike While the Arrow's Hot when total_dice>=3) and **burst-first Jahoda skill order** (Hidden Aces > Strike While the Arrow's Hot > Savvy Strategy). Results, 0 errors: vs Varka PvP **69.4%** Fell / 30.6% Varka @10k (Varka first 72.7% Fell; Fell first 66.0% Fell; avg 3.45 rounds, HP [2.9, 6.8]); vs saved deck 8 Furina-start **72.7%** Fell / 27.3% Linnea @10k (Linnea first 23.0%, Fell first 31.6%; avg 3.06 rounds, HP [8.5, 3.8]); vs user Fell Draw deck 21 **73.3%** @5k (70.6%/75.9% split; avg 3.11, HP [8.8, 3.8]); vs Fell Draw+Lotus deck 22 **72.3%** @5k (27.7% Linnea; avg 3.17, HP [8.3, 4.0]). The earlier 37.5% / 29.4% Fell versions were under-rotated models; rotation optimization (+27 pts vs Varka, +25 pts vs deck21), mirror A-Blessing-Silver, gameLog(23) Lost-first cycle and gameLog(26) Jahoda tuning/burst + late Lost cycle match why the real deck felt unbeatable in logs.
- `policies/linnea_furina_illuga_fell_draw_pvp.policy` — saved policy for the user's logged deck 21 (`Linnea + Furina + Illuga — Fell Draw (user log)`: −2 Shadow −2 To the Moon −1 Moon +2 Chang +2 Fell Dragon +1 Countdown vs deck 8), Furina-start+early-Lost base plus Chang/Countdown/R1+R2 Fell, and **no Narration Footnotes** (Narration gives the Fell OTK side a Toy Guard; their MA/Captures turn it into Friendly/Fierce tokens, and Fierce+Friendly wipes the board — seen in gameLog(21)). Vs pre-rotation deck 20 64.5% Linnea@5k; **now 26.7% vs rotation-optimized Fell OTK with Lost-first/Strategize-before-Lost + A-Blessing-Silver + Jahoda tuning/burst + R1 second MA + Hydro Tulpa tuning/burst + dead-MA fodder (73.3% Fell @5k; prior 27.1% vs pre-Strategize-before-Lost opponent is superseded)**; vs Varka 56.4%@3k. Saved deck 8 policy keeps Narration (62.7% vs Varka; vs updated Fell OTK it now wins 27.3% as above; old numbers were vs weaker opponent versions).
- `policies/linnea_furina_illuga_fell_draw_lotus_pvp.policy` — deck 22 variant of the user's Fell Draw replacing 2× Narration Footnotes with 2× Lotus Flower Crisp (Narration was a trap vs Fell OTK: it donates Toy Guard to opponent MA/Capture → Friendly/Fierce; Narration removed from policy, Lotus played on active Linnea while not already status). Vs pre-rotation Fell OTK 66.7% Linnea@5k; **now loses 27.7% vs rotation-optimized Fell OTK with Lost-first/Strategize-before-Lost + Jahoda tuning/burst + R1 second MA + Hydro Tulpa tuning/burst + dead-MA fodder (72.3% Fell @5k)**, so Lotus tech alone is not enough vs optimal opponent rotation. vs Varka 54.2%@3k. Non-Linnea alternatives tested and rejected vs the rotation-optimized opponent (before the later Lost-first/Jahoda/R1-second-MA/Hydro/MA-fodder/Strategize-before-Lost updates): Furina+Illuga never Linnea 15.7%@2k, one-action hit-and-run 20.4%@2k, safe-window after opponent ends ~10%@2k; the deck still needs Linnea active, so protect her with Lotus/no-Narration or use another deck (saved Varka PvP beat Fell OTK 62.9%@1k).

Policy DSL additions used by these policies: top-level `reset_flags_each_round`; metrics `ally_total_hp`, `ally_lowest_hp`, `ally_alive`, `enemy_total_hp`, `enemy_lowest_hp`, `enemy_alive`, `char_hp("Name")`, `active_dice`, `boar_omni`; predicates `has_artifact("Name")`, `active_status("status")`, `lyresong_discount`, `hp_ge("CharA","CharB")`.

## Architecture: single Client
- `src/client.rs` owns **everything**: embedded data, loaded deck, `Game`, pending choices (equip / switch confirmation / tuning), undo and messages.
- `src/cli.rs` (headless) and `src/gui.rs` (desktop) contain **no battle rules**: they only call `Client` methods and display `client.state()` / `client.log()`.
- GUI view-only state is limited to selection, open panels/windows, hover detail and toasts.
- No server, no networking, no web layer in the Rust crate. Only the ported core/battle engine (`src/port/` + `src/engine.rs`/`src/effects.rs`/`src/model.rs`).
- `gts-data/` contains the 202 vendored `.gts` definition files (historical `old_versions/` removed as unnecessary).

## Headless simulation self-test
```bash
cargo run --release --no-default-features -- --simulate 40 --deck 7
# or the prebuilt binary
./target/release/gi-tcg-dummy --simulate 40 --deck 7
```
The deterministic auto-player runs the full `Client` loop (mulligan → choose active → start → cards/equips/skills → end round → R2) against the 100 HP dummy and reports mean/median/P10/P90/max damage and MA R1 rate. This is a smoke test of the headless client, not an optimized deck AI.

## Source layout
- `src/model.rs` — card/deck structs, embedded data loading, synthetic tokens, share-code codec.
- `src/engine.rs` — state, phases, dice/cost solver, payment, draw, mulligan/start/end round, reactions, damage pipeline, undo, manual tools.
- `src/effects.rs` — card and skill effect automation, summons/effects resolution, token creation.
- `src/cli.rs` — interactive headless shell + script runner + state printer.
- `src/gui.rs` — native desktop UI (compiled only with default `desktop` feature), including the interactive AI policy assistant with feedback export and the Replay Log entry.
- `src/replay.rs` — official gameLog extractor (store/ref resolver, snapshot diff, Markdown/JSON, annotations, notes file helpers).
- `src/replay_gui.rs` — native egui Replay view (board, timeline, coach comments, notes, jump to mistakes, file browser/drag & drop).
- `src/policy/runner.rs` — policy runner (`run_policy_game`/`simulate_policy`) plus `PolicyRuntime` for single-step GUI execution and undo restoration.
- `src/duel.rs` — separate HP-aware policy-vs-policy duel simulator (`--duel`, `--duel-rounds`).
- `src/main.rs` — entrypoint (`gui`/`--gui` for desktop, otherwise CLI).


## Performance notes
- `Data` is parsed once (`OnceLock<Arc<Data>>`) and shared read-only across clients/games; `Game::reset` reuses the same Arc.
- Undo snapshots and log formatting can be disabled for bulk iterations (`Client::set_history_enabled(false)`, `Client::set_log_enabled(false)`); `--simulate` does this automatically (log kept only for the last game).
- Release profile: `opt-level=3`, thin LTO, single codegen unit, `panic=abort`.
- Benchmark on this machine (release headless, simple auto-player): **2000 full 2-round games in ~0.57–0.60 s** (~0.29 ms/game, ~3400–3500 games/s) for both deck 7 and deck 2.
- Lazy log formatting (`logf!`) skips all `format!` work when logging is disabled; state clones are skipped when history is disabled.
- **Parallel headless verified**: two simultaneous `--simulate 5000` processes (deck 7 + deck 2) both exit 0, ~1.47 s each / ~1.74 s wall total for 10,000 games (~5700 games/s aggregate). No shared mutable files/state; each process has its own `OnceLock` data cache.


## Extended stress tests / simulations
```bash
# 308 deterministic self-tests (init, share-code roundtrip, MA discount, duplicate Silver refresh, Lair support, CryoDendro reaction, deck 8/19 mechanics audit, cost priority/items/Quicken/duel sync, GUI stepper, all images)
./target/release/gi-tcg-dummy --self-test

# All preset decks auto-played (2 rounds each)
./target/release/gi-tcg-dummy --simulate-all 100

# Randomized fuzz: random cards, equips, skills, tuning, switches, dice edits, draws, manual tools, end phases, across all preset decks
./target/release/gi-tcg-dummy --fuzz 10000
```
Measured on this machine:
- `--simulate-all 100`: 2200 full games (22 decks) in ~0.44 s, 0 invariant violations.
- `--fuzz 10000`: 10,000 randomized games / **616,371 random actions** (97,629 card plays, 45,603 skills, 73,124 tunings, 46,255 switches, dice edits/draws/manual tools) in **2.76 s**, **0 invariant violations**.

## Policy DSL (headless instructions)

A `.policy` file describes deck instructions as **stages + ordered try/fallback rules + conditions**, compiled once to a compact IR and executed by `PolicyRunner` over `Client` (the GUI/headless still own nothing; `PolicyRunner` only calls `Client`).

Usage:
```bash
# Simulate N games with a policy (deck from policy "deck ..." or --deck override)
./target/release/gi-tcg-dummy --policy policies/linnea_furina_columbina.policy --simulate 1000

# Single game with full game log + optional rule-by-rule trace
./target/release/gi-tcg-dummy --policy policies/linnea_furina_columbina.policy --trace
```
The headless binary loads the `.policy` file passed with `--policy`; `--simulate N` runs N headless games with it. `--deck <idx>` overrides the deck declared in the policy; `--trace` prints stage/rule decisions and failed fallbacks.

Grammar summary:
- `policy "Name" { ... }`, `deck "..."`, `rounds 2`, `max_actions 60`, optional `reset_flags_each_round` (clears policy flags at every new round)
- `mulligan keep ["Master Adventurer", ...]` (Arcane Legends always kept; no `mulligan` = keep all)
- `start active "Linnea"` (or `start active 0`)
- `stage <name> { ... }` with rules:
  - `try play "Card Name" [on active|best|"Char Name"|index N] [if <cond>] [-> goto <stage>]`
  - `try skill "Skill Name"|skill <index> [if <cond>] [-> goto <stage>]`
  - `try switch "Char Name"`, `try tune ["Card"|"lowest"|"highest"] [worst|any|<Element>|index N]`
  - `set flag <name>` / `clear flag <name>`, `goto <stage>`, `stop`, `end_round`
  - `else <action>` is just another fallback rule; rules are tried in order and the first executable wins; if none matches → automatic `end_round`.
- Conditions: `and`, `or`, `not`, parentheses, comparisons (`< <= > >= == !=`), metrics (`round`, `hand_size`, `deck_size`, `discard_size`, `total_dice`, `dice("Geo")`, `summon_count`, `support_count`, `enemy_summon_count`, `active_energy`, `active_hp`, `active_dice`, `enemy_hp`, `ally_total_hp`, `ally_lowest_hp`, `ally_alive`, `enemy_total_hp`, `enemy_lowest_hp`, `enemy_alive`, `char_hp("Name")`, `boar_omni`, `hand_count("X")`, `summon_usage("X")`), predicates (`hand_has("X")`, `can_play("X")`, `can_skill("X")`, `can_skill_for`, `active_is("X")`, `ma_equipped`, `has_summon`/`has_summon("X")`, `has_support("X")`, `can_tune`, `can_switch`, `enemy_aura_is("Pyro")`, `has_artifact("X")`, `active_status("X")`, `lyresong_discount`, `hp_ge("A","B")`, `flag("name")`).
- Card names resolve exact first, then case-insensitive substring (so `"A Blessing From"` finds `"A Blessing From 'M'"`).
