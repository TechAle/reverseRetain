# LiveMeta-096 matchup optimization log

Policy base (general): `policies/linnea_furina_jahoda_livemeta096.policy` (F1, md5 `7ad9b55826629874a0d63729def822d6`).
Goal: optimize **deck23 LiveMeta-096** against specific v9 opponent decks, one matchup at a time.
Each matchup uses its own candidate policy, saved as `policies/linnea_furina_jahoda_livemeta096_vs_<opponent>.policy` only after a reproducible improvement vs v9.

## Test setup (Retaim v9 opponent)

```sh
export PATH="/opt/homebrew/anaconda3/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export RETAIM_ROOT="/Users/alessandrocondello/retaim-v9"
export RETAIM_CKPT="/Users/alessandrocondello/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors"
export RETAIM_DECK_CODE="<opponent deck share code>"
cd /Users/alessandrocondello/WebstormProjects/foundryWar/genshin-tcg/rust-sim
./target/release/gi-tcg-dummy --duel <CANDIDATE.policy> policies/linnea_furina_jahoda_livemeta096.policy \
  --deck-a 23 --deck-b <opponent deck index> --simulate 1000 --duel-rounds 15 --retaim-bot 1 --jobs 4
```

1000 games vs v9 has ~±1.5-2 pt run-to-run noise; confirm real gains with a second independent 1000-game run (2×1000) before adopting.

## Matchup 1 — 莉邪-4: Linnea + Lyney + Illuga (deck 24, v9 #2)

Opponent deck share code:
`KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB`

Opponent cards:
- Characters: Linnea (Geo), Lyney (Pyro), Illuga (Geo).
- 2× Master Adventurer, 2× Heart of Khvarena's Brilliance, 2× Gladiator's Triumphus, 1× Koholasaurus, 2× Chang the Ninth, 2× Treasure-Seeking Seelie, 1× Covenant of Rock, 2× Elemental Resonance: Woven Stone, 2× Elemental Resonance: Enduring Rock, 2× Moonsign: Ascendant Gleam, 2× Strategize, 2× Fell Dragon's Awakening, 2× Narration Footnotes, 2× "A Blessing From 'M'", 2× Witch's Homework, 1× Elk With Fanged Antlers, 1× Elemental Transfiguration: Lava Blessing.

Key opponent mechanics: Lyney Pyro burst/Prop Arrow + Grin-Malkin Hat; Illuga Geo skills + Aedon/Nightingale's Song; Linnea MA/Capture/Memo + Countermeasure Lumi; Enduring Rock shields (3), Heart draws when active takes DMG, Woven Stone free Geo die, Covenant of Rock gives 2 dice at 0 dice; Lava Blessing Pyro/Geo die fixing.

### Baselines (vs v9 deck24)

- **Initial general baseline — `policies/linnea_furina_jahoda_livemeta096.policy` (F1, md5 `7ad9b55826629874a0d63729def822d6`)**: **34.8% + 35.4% = 35.1%** over 2×1000 (0 errors; rounds 3.53/3.46, HP [3.4, 6.9]/[3.7, 7.0]; first/second seat split 37.8% / 31.8% on run 1).
- **Current matchup baseline — `policies/linnea_furina_jahoda_livemeta096_vs_lyney_illuga.policy` (created for deck24, md5 `db1bb0826a7ec37ddb2c93d231038e04`)**: **39.3% + 36.3% + 37.9% = 37.83%** over 3×1000 (0 errors). This is the baseline for any further deck24 optimization; general F1 remains the baseline for the other matchups.

### 64-trace analysis (22 wins - 42 losses)

- P0 in losses: Capture 2.05, MA 1.36, Memo 0.62, Countermeasure **0.00**, Lumi Impressive 1.64? vs wins Capture 3.41, MA 1.73, Memo 1.14.
- P0 damage dealt to P1 chars in losses: Lyney 7.4, Illuga 6.4; P1 ends around 10 HP (shields/heals + surviving Linnea).
- P0 Linnea first KO: R1 in 10/42 losses, R2 in 22/42, R3 in 10/42. P1 damage kills Linnea with aggro skills: Capture/Memo/Lyney Prop Arrow/Illuga Dawnbearing Songbird/Lumi + Fierce/Friendly, plus shields from Enduring Rock.
- P1 deck24 plays few setup cards and many skills (8.1/g in losses), while P0 spends dice on setup (27.6 cards played / 5.5 skills in losses).
- P1 uses Countermeasure ~1.07/g and Lumi Impressive ~1.74/g in losses; P0 uses Countermeasure 0.00/g.

### Correzione importante — regole Countermeasure/Lumi Super-duper = dead code

Verifica su **60 trace fresche** con la policy matchup attuale vs v9 deck24 (18W-42L):
- **0 cast di Countermeasure** e **0 di Lumi Super-duper** da parte di P0 in 60/60 partite. Anche i 12 giochi con shadow probe non mostrano mai l'azione P0.
- Motivo: la regola di upgrade richiede `hand_has("Lumi Unleashes an Impressive Strike!") && can_skill("Countermeasure")`. L'unica fonte di Lumi Impressive è il burst `Memo` (o la stessa Countermeasure, circolare), e dopo Memo restano di solito <2 dadi Geo oppure scatta prima lo switch Furina sull'ultimo dado. La regola top `Lumi Super-duper` è quindi irraggiungibile.
- Di conseguenza `d24_counter_burst` ha comportamento identico a F1 nella quasi totalità delle partite: il +2.7 pt registrato (37.83% vs 35.1%) è plausibilmente **rumore di campionamento** (1000 giochi ~±1.5-2 pt; il rerun della policy salvata ha dato 37.2%, coerente con ~36-37% reale).
- La policy salvata resta il baseline di matchup richiesto, ma le due regole Countermeasure/Super-duper non vanno considerate un vero miglioramento finché non vengono rese effettivamente eseguibili.

### Analisi 60 trace recenti (policy matchup attuale, 18W-42L)

- **Dove muore Linnea (P0)**: R1 6/42, R2 25/42, R3 7/42, R4 3/42, sopravvissuta 1/42. In 6 sconfitte P0 muore in R1, in 25 in R2.
- **Vincite vs sconfitte (P0 per partita)**: Capture 3.67 vs 1.95; Memo 1.17 vs 0.79; Lumi Impressive 1.17 vs 0.79; Fierce 1.00 vs 0.48; Friendly 0.89 vs 0.45; Silver 2.11 vs 1.57; Master Adventurer 1.61 vs 1.29. Azioni P0 in R1: 18.17 vs 14.67.
- **P1 (deck24) nelle sconfitte**: Capture 4.62, Memo 1.69, Fierce 2.93, Silver 4.19, Countermeasure 0.95, Lumi Super-duper 0.31; nelle vincite P0 P1 scende a Capture 2.50, Memo 1.00, Fierce 1.00, Silver 2.61. È una gara di engine/board: chi tiene Linnea viva e converte Capture+token vince.
- **Seat split 1000g policy salvata**: P0 primo 41.8%, P0 secondo 32.6%; il matchup è molto più duro quando v9 parte per primo.
- **Shadow comparison (v9 chiamato sullo stato P0 con deck23)**: nelle 96 decisioni probe P0 e v9 divergono spesso; v9 tende a preferire Lumi Impressive 0-cost e draw/setup (Witch/Strategize/Genius/Lost) prima di impegnare dadi in Memo/Capture/Fierce, e a volte switcha su Jahoda invece di Furina. Però un test 200g facendo pilotare il deck23 direttamente a v9 dà solo **38/200 = 19%** vs v9 deck24: imitare v9 alla lettera non è la strada; servono regole nostre che aumentino board/danno senza perdere Linnea.

### Come gioca v9 deck24 (analisi 60 trace + shadow query su stati P0)

Metriche per partita media (60 game, P0=policy attuale, P1=v9 deck24):

| | P0 card | P1 card | P0 skill | P1 skill | P0 tune | P1 tune | P0 switch | P1 switch |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Tutta la partita | 29.78 | 15.63 | 5.33 | 8.05 | 2.63 | 5.70 | 2.15 | 3.82 |
| Entro R2 | 21.80 | 10.25 | 3.52 | 4.72 | 1.82 | 2.90 | 1.73 | 2.68 |

Switch per target (P0 / P1, totale e <=R2): Furina 0.97/0.00 (0.87/0), Jahoda 0.13/0 (0.13/0), Linnea 1.05/0.97 (0.73/0.52), Lyney 0/1.77 (0/1.40), Illuga 0/1.08 (0/0.77).

Skill chiave P0 vs P1 (totale, <=R2): Capture 2.47 vs 2.65 (2.08 vs 1.47); Memo 0.90 vs 1.48 (0.82 vs 0.92); **Countermeasure 0.00 vs 1.08 (0.00 vs 0.87)**; Soloist 1.00 vs 0 (0.47 vs 0); Dawnbearing 0 vs 0.83 (0 vs 0.42); Prop Arrow 0 vs 0.65; Bewildering Lights 0 vs 0.65.
Carte chiave P0 vs P1 (totale, <=R2): Lumi Impressive 0.90 vs 1.73 (0.82 vs 1.10); Lumi Super-duper 0 vs 0.33 (0 vs 0.28); Fierce 0.63 vs 0.88; Friendly 0.58 vs 0.73; Silver 1.73 vs 1.13; Witch 0.17 vs 0.85 (0.17 vs 0.70); Fell 1.33 vs 0.28 (0.67 vs 0.07).

Lettura:
- v9 gioca **metà delle carte entro R2** (10.25 vs 21.80) ma **più skill** (4.72 vs 3.52), più tune (2.90 vs 1.82) e più switch (2.68 vs 1.73). Converte in fretta in Countermeasure/Lumi/Lyney/Illuga invece di continuare a ciclare.
- Aperture R1 v9: Moonsign 17/60, Chang 16/60, Strategize 11/60, Heart 7/60, Witch 5/60; poi MA -> Capture -> Memo/Countermeasure/Lumi -> Silver/Fierce/Friendly -> switch Lyney/Illuga e skill.
- Quando v9 viene interrogato sugli stati della nostra deck23 (shadow, 96 stati), preferisce spesso: `Witch's Homework` prima di Memo (dove la nostra policy non ha nemmeno una regola play R2 con MA equipaggiato), `Lumi Impressive` 0-cost prima di Capture/Fierce, `Silver Capybara` token prima di Capture/fine turno, carte economiche (Genius/Moonsign/Chang/Seelie) prima di impegnare dadi, e a volte switch su Jahoda invece di Furina.
- Ipotesi Fell: P0 gioca Fell entro R2 in 32/60 game con winrate 25.0% vs 35.7% quando non lo gioca entro R2; Fell R1 7/60 con winrate 14.3%. v9 invece lo usa pochissimo (0.28/g). Togliere Fell dal mulligan (`m_nofell` 37.2%) o solo R1 (`nofell_r1` 37.1%) da solo è neutro: va tolto l'investimento (Fell protetto dal tune + loop Narration/Blessing) e sostituito con danno immediato.

### Experimenti successivi (vs v9 deck24, 1000 games unless noted)

| Candidate | Change | Score | Errors | Decision |
|---|---|---:|---:|---|
| baseline saved rerun | policy matchup salvata (comportamento ≈F1) | 37.2% | 0 | riferimento recente |
| d24_reentry_ge6 | blocca rientro Furina→Linnea se Linnea HP<6 | 33.2% | 0 | rejected |
| d24_reentry_ge5 | blocca rientro Furina→Linnea se Linnea HP<5 | 36.2% | 0 | non migliora |
| c1_upgrade_top | regola Countermeasure upgrade Lumi Impressive in cima a R1/R2 | 35.2% | 0 | rejected (0 cast effettivi in 24 trace) |
| c2_up_upgrade_endcreate | c1 + Countermeasure create a fine turno se 0 Lumi | 34.6% | 0 | rejected |
| c3_up_memo_early | c1 + Memo anticipato se total_dice≥5 | 37.8% | 0 | neutro (0 Countermeasure in 24 trace) |
| c4_up_endcreate_memo | c1+c2+c3 | 35.5% | 0 | rejected |
| no_r1_jahoda | rimuove switch Jahoda fallback a fine R1 | 35.7% | 0 | rejected/neutro |
| mull_nowitch | toglie Witch dal mulligan keep | 36.4% | 0 | rejected/neutro |
| m_nonarration | toglie Narration dal mulligan keep | 36.7% | 0 | rejected/neutro |
| m_nofell | toglie Fell dal mulligan keep | 37.2% | 0 | neutro |
| m_addcleaning | aggiunge Cleaning Time al keep | 35.3% | 0 | rejected |
| m_addgenius | aggiunge Genius's Upgrade al keep | 35.1% | 0 | rejected |
| buddy_r1 | gioca Ultimate Surfing Buddy in R1 se summon>=2 | 35.9% | 0 | rejected |
| silver_refresh | rifà Silver token anche se Silver è già in campo | 35.8% | 0 | rejected/neutro |
| m_addlost | aggiunge Lost Legacies al keep | 37.3% | 0 | neutro |
| m_addblessing | aggiunge A Blessing al keep | 35.2% | 0 | rejected |
| m_addclean_genius | aggiunge Cleaning+Genius al keep | 35.3% | 0 | rejected |
| cards_first | rimuove Memo anticipato R1/R2 + Witch prima di Memo | 35.0% | 0 | rejected (Memo early serve) |
| lumi_guard_top | gioca Lumi Impressive 0-cost in cima se non castabile Countermeasure | 36.8% | 0 | neutro |
| cards_first_lumi | cards_first + lumi_guard_top | 33.4% | 0 | rejected |
| cards_first_lumi_silver | cards_first + lumi + Silver top | 33.5% | 0 | rejected |
| ma_early | MA giocata prima del combo Venessa/Countdown | 36.1% | 1 | rejected (errore transitorio) |
| delay_narration_r1 | Narration R1 spostata dopo MA | 36.2% | 0 | neutro |
| no_narration_r1 | Narration R1 rimossa | 32.9% | 0 | rejected |
| fell_late | Fell fuori mulligan, regole R1/R2 rimosse, Fell solo a fine turno | **26.1%** | 0 | **rejected forte: Fell resta core in deck23** |
| cm_tune_upgrade | tune fodder→Geo per forzare upgrade Countermeasure su Lumi | 33.7% | 0 | rejected |

### Original experiments (vs v9 deck24, 1000 games unless noted)

| Candidate | Change | Score | Errors | Decision |
|---|---|---:|---:|---|
| baseline F1 (run 1) | saved general policy | 34.8% | 0 | reference |
| baseline F1 (run 2) | saved general policy | 35.4% | 0 | reference; baseline avg **35.1%** |
| d24_rescue5 | earlier Linnea→Furina rotation at HP≤5 (R1/R2, no guards), block Furina→Linnea reentry if HP<6 | 21.3% | 0 | rejected (loses engine tempo) |
| d24_counter_up (run 1) | cast Countermeasure on active Linnea when Lumi Impressive in hand (upgrade to Super-duper) before playing Lumi Impressive, R1+R2 | 37.4% | 0 | promising |
| d24_counter_up (run 2) | same | 33.9% | 0 | avg 35.65% — not enough alone |
| d24_counter_both | counter_up + Countermeasure create fallback when no Lumi in hand/summon | 33.3% | 0 | rejected |
| **d24_counter_burst (run 1)** | counter_up + play Lumi Super-duper at the top of R1/R2 (before setup), any active | **39.3%** | 0 | adopted candidate |
| **d24_counter_burst (run 2)** | same | **36.3%** | 0 | all runs > baseline max |
| **d24_counter_burst (run 3)** | same | **37.9%** | 0 | **avg 37.83% (+2.7 pt vs baseline 35.1%)** |
| d24_counter_burst_heal | burst + earlier Blubberbeast thresholds (Linnea≤10/Furina≤11/Jahoda≤9) | 35.3% | 0 | rejected |
| b2_imp_top | burst + play Lumi Impressive at top when no Countermeasure upgrade available | 34.8% | 1 transient bridge | rejected |
| b3_counter_top | burst + move Countermeasure upgrade to top before setup | 35.2% | 0 | rejected (uses Geo too early) |
| b1_lethal | burst + Soloist lethal fast-path enemy_hp≤2 active Furina | 35.3% | 0 | rejected |
| b4_purr4 | burst + Purr lethal fast-path threshold enemy_hp≤4 | 36.1% | 0 | rejected |
| d24_burst_salon | burst + Salon before Soloist when Linnea dead | 37.9% | 0 | neutral, not added |
| d24_burst_nofell_r1 | burst without R1 Fell Dragon | 37.1% | 0 | neutral/slightly lower, not added |
| d24_burst_mull_nofellwitch | burst + mulligan drop Fell/Witch from keep | 36.6% | 0 | rejected |

### Stato della policy matchup salvata

`policies/linnea_furina_jahoda_livemeta096_vs_lyney_illuga.policy` (md5 `db1bb0826a7ec37ddb2c93d231038e04`) resta il baseline di matchup richiesto, ma le due regole aggiunte rispetto a F1 (`Countermeasure` upgrade e `Lumi Super-duper` top) sono risultate **dead code** (0 cast reali in 60 trace; il +2.7 pt iniziale era rumore). General F1 resta `linnea_furina_jahoda_livemeta096.policy` md5 `7ad9b55826629874a0d63729def822d6`, intoccata. Nessun candidato di questa sessione ha superato il baseline in modo riproducibile: la policy salvata non viene modificata.

### Lezioni per continuare domani (vs deck24)

- Non copiare l'ordine “carte prima, Memo dopo” di v9: con deck23 il Memo anticipato serve; `cards_first`/`cards_first_lumi` peggiorano (33.4-35.0%).
- Fell è ancora centrale in deck23: correlazione con sconfitte ma `fell_late` crolla a 26.1%; il vantaggio di v9 è avere un engine Geo/danno più efficiente, non il fatto di scartare Fell.
- `Countermeasure` forzato con tuning peggiora (33.7%); va usato solo quando i 2 Geo sono naturalmente disponibili (upgrade Lumi) o per creare Lumi con dadi avanzati.
- Prossimi test suggeriti dall'analisi v9: `witch_r2_only` (Witch in R2 con MA equipaggiato, senza toccare il Memo early), `second_ma_early` (seconda MA subito per doppia Capture gratuita), `switch_target_hp` (Jahoda invece di Furina quando Furina è bassa), `countermeasure_create` (solo con 2 Geo avanzati), e monitorare le metriche di conversione: skill entro R2 (v9 4.72 vs nostro 3.52), switch entro R2 (2.68 vs 1.73), Countermeasure/Lumi (v9 1.08/1.73 vs nostri 0/0.90).

### Next steps

1. Domani ripartire dai 4 test sopra, sempre con 1000 game + conferma 2×/3×1000 e 0 errori; aggiornare questa sezione e sincronizzare docs/policy Pi se cambia la policy.
2. Continuare con gli altri matchup solo dopo aver chiuso o archiviato deck24.

---

## Sessione 2026-12-31 — Debug protocollo bridge Retaim v9 (deck23 vs deck24)

### Problema iniziale
Il pilota v9 via bridge Python/HTTP sul nostro engine perdeva ~88–90% con deck23 (10–12% winrate) contro deck24, mentre `retaim-ai arena` nativo dava deck23 **52.5%** (525–475 su 1000, Wilson [49.4, 55.6], 0 errori). L'ipotesi era un bug di traduzione stato/azione del bridge.

### Bug trovati e risolti
1. **Entità/token mappati a 0 o mancanti** (Retaim li sostituiva con la carta fallback `332004 Strategize`):
   - `Moondrift Harmony` → **211** (ufficiale; generata da Lunar-Crystallize di Linnea, molto frequente in deck23), summon `Moondrift` → **212**;
   - `Aedon` → **116121**, summon `Grin-Malkin Hat` → **113101**, status `Prop Surplus` → **113102**;
   - `Countdown to the Show: 2/1` → **332033/332034**, `The Show Begins!` → **332035**;
   - `Shield` combattimento → **203**.
2. **Stato entità/variabili**:
   - `Fell Dragon` e `Moondrift`: `dmg_stacks`/`extra_dmg` → testo hint/var `effect`;
   - `Furina` pneuma/Ousia: mappatura definizione 1211/1212 e skill set corretto;
   - `has_usage_per_round` per equipaggiamenti/tecniche (Master Adventurer 216141, Heart of Khvarena 312021, Gladiator's Triumphus 312029, Koholasaurus 313003): senza questo flag Retaim azzerava `usagePerRound` e il shadow pensava lo sconto di MA non disponibile (causava drift `skill0` pb-only e feature OOD). **Questo fix da solo ha portato il wr deck23 da ~37–40% a ~50.6%**;
   - `player_shield`, `ma_discount_used`, `Heart/Gladiator` usage flags, `Elk` consumedNightingales;
   - mano avversaria **nascosta** (`definition_id=0`) come nel server ufficiale, invece di rivelare tutte le carte.
3. **Entità pb instabili**: il bridge riassegnava gli ID entità da 1000 a ogni snapshot, rompendo il ledger di `ShadowSession` (`initial_seen_by_pb_id`, pile, origin). Ora `StableIds` mantiene ID stabili per mano/support/summon/effect/equip.
4. **Protocollo mutazioni mancante**: il bridge inviava solo `State` senza `ExposedMutation`; Retaim quindi perdeva history (def_idx/dice/meta), `extensions` (`card_played`, `non_initial_played`, `disposed_support/summon`), `public_played_buckets`, `round_skill_log`. Ora il bridge sintetizza mutazioni coerenti da diff di stato + metadati azione (`ResetDice`, `RemoveEntity`/`MoveEntity`, `SkillUsed`, `SwitchActive`, `SetPlayerFlag`, `StepRound`, `HandleEvent` onPlayCard/onAction/onDispose, `ModifyEntityVar alive=0`) e notifica entrambi i bot dopo ogni azione.
5. **Target/choice/regole azione**:
   - `A Blessing` con target summon e `Friendly Companion` con target summon;
   - `Lost Legacies in the Sand` con scelta reale A/B via `SelectOption` (non più default B);
   - target multipli per equipaggiamenti/artefatti e sostituzione supporto quando la zona è piena (anche in `engine.rs`/`client.rs`);
   - fix engine: Jahoda non consuma più `Agile Switch` con lo switch automatico della skill; Robots cura 2 HP al più ferito a fine turno; support zone piena consente sostituzione.
6. **Worker riusati tra partite**: senza `GAME_END` il processo bot manteneva la stessa sessione Retaim tra giochi diversi (history/extension accumulate); i bench precedenti erano contaminati. Ora il default è **worker fresco per partita** (`RETAIM_BRIDGE_REUSE=1` solo opt-in diagnostico). Aggiunto retry startup Python per gli errori transitori `bridge json: EOF ...` al mulligan.

### Verifica finale (worker freschi)
Comando: `./target/release/gi-tcg-dummy --spectate-v9-bench --games 500 --jobs 8 --p0 ... --p1 ...` in entrambe le orientazioni:

| Test (500+500 g, 0 errori) | Deck23 win | Deck24 win |
|---|---:|---:|
| P0 deck24 vs P1 deck23 | 223 (44.6%) | 277 (55.4%) |
| P0 deck23 vs P1 deck24 | 285 (57.0%) | 215 (43.0%) |
| **Totale 1000 g** | **508 (50.8%, CI95 47.7–53.9)** | **492 (49.2%)** |

- Riferimento native v9-vs-v9 `retaim-ai arena`: deck23 **525/1000 = 52.5%** (CI95 49.4–55.6). Differenza 1.7 pt, CI sovrapposte → **parità statistica del bridge** dopo i fix.
- Seat split bridge: deck23 57.0% come P0 / 44.6% come P1 (vantaggio primo giocatore ~+6 pt per lato in questo engine custom; i due seat si compensano nel totale paired-mirror). Nel reference native lo split era 52.4/52.6: resta una differenza di **regolamento/engine custom** (non di traduzione bridge).
- Residui noti di mask drift (`shadow_only` target slot 1..3 vs pb target0): `Aedon` (target libero, il motore custom colpisce solo l'attivo) e tecnica `Koholasaurus` (abilitá non implementata nel motore custom). Non riguardano deck23.

### Impatto sui benchmark policy precedenti
I vecchi numeri policy-vs-v9 (~35–39% contro deck24 e 64–67% contro v9 mirror deck23) erano ottenuti con worker bridge **riusati** tra partite e con stato v9 handicappato (mancava `has_usage_per_round`, token/entità mappati a 0, ecc.): non sono comparabili 1:1 con i numeri freschi di questa sessione.

Rerun richiesto dall'utente dopo i fix — **F1 `policies/linnea_furina_jahoda_livemeta096.policy` (P0, deck23) vs Retaim v9 (P1, deck23 mirror)** con `--duel ... --deck-a 23 --deck-b 23 --simulate 1000 --retaim-bot 1 --jobs 4`, worker freschi, deck code deck23:
- **P0 policy 182/1000 = 18.2% · P1 v9 818/1000 = 81.8% · 0 errori**, round medi 3.28, HP finali [1.6, 11.0];
- seat split P0 primo 18.8%, P0 secondo 17.6%;
- controllo F1 vs F1 self-play engine: P0 484/1000 = 48.4% · P1 516 = 51.6% (policy funzionante; il crollo è specifico contro v9 non più handicappato dal bridge).

Le policy salvate non sono state modificate:
- `policies/linnea_furina_jahoda_livemeta096.policy` md5 `7ad9b55826629874a0d63729def822d6` (F1, intoccata);
- `policies/linnea_furina_jahoda_livemeta096_vs_lyney_illuga.policy` md5 `5e287dbdb5aa9f2039c3aa4328f92589` (N4 regola dura, invariata).

