## 📌 Deck 20 policy optimization — read `rust-sim/POLICY_LOOP_STATE.md` before continuing

- Active work: iterative mirror→trace→A/B optimization of `rust-sim/policies/linnea_jahoda_hydro_tulpa_otk.policy`; user asked to loop for at least 20 iterations (or until stopped). State, adopted changes, rejected candidates, test protocol, and actual deck-20 cards are in `rust-sim/POLICY_LOOP_STATE.md`. Default test = 1,000 games; adoption requires 3×1,000 confirmation vs saved policy + Varka PvP. Policy self-test 315/315.

## ⚠️ Persistent workflow rule (user instruction, do not forget)

- **Per i test / benchmark contro Retaim v7 o tra bot usare di default 1.000 partite** (user instruction, 2026-12-26): lanciare i batch con `--simulate 1000` (e `--jobs 4` di default per Retaim), non fermarsi a 10–100 partite di smoke. Usare 10.000 partite solo per conferma finale / richiesta esplicita; per confronti A/B o screening di migliaia di candidati si può partire da 1.000 partite ciascuno.
- **Parallelize independent tests whenever possible (user instruction):** run
  independent policy variants / simulations / deck probes in parallel (e.g. background
  jobs or xargs -P), writing each result to its own temp file to avoid interleaved
  output, then collect and compare. Only serialize tests that truly depend on each
  other or on a shared rebuild.
- **When optimizing an existing deck, ALWAYS start from its existing saved policy
  and deck as the base and improve incrementally (single-card/rule swaps, measure,
  keep only gains). NEVER rewrite/reinvent the policy from scratch.** The old
  `linnea_illuga_klee.policy` is the canonical starting point for the
  Linnea + Illuga + Klee Crystallize/Lava optimization (16.27 baseline on current
  build, 10k). Apply the same rule to every future deck optimization.

## 2026-12-30 — LiveMeta-096 (Linnea+Furina+Jahoda): Hall/collectibles policy (adopted)

- Dopo il default Hall + implementazione collectibles, il baseline della policy 096 vs Retaim v9 (P0 vs bot P1, 1000 g, deck23) era **41,6%** (0 errori): i trace mostravano **0 collectible giocati** (Ruin/Fungus/Blubber finivano sempre in tuning fodder) e Narz non era nel mulligan keep.
- Adottato nella policy salvata (`policies/linnea_furina_jahoda_livemeta096.policy`):
  - **Narz nel mulligan keep** (`The Narzissenkreuz Adventure`) → Hall+collectible già in R1;
  - **Collectible Ruin Grader**: giocato quando `total_dice <= 1` (net +1 dado Omni; con Hall in End Phase raddoppia anche i collectible assorbiti);
  - **Collectible Floating Dendro Fungus**: giocato presto se `ma_equipped || not hand_has("Master Adventurer")`;
  - **Collectible Blubberbeast**: ad alta priorità se un personaggio vivo è ferito (Linnea<=9, Furina<=10, Jahoda<=8), con guardia `not (active_is Furina && can_skill Salon && not has_summon Salon)`.
- Risultati conferma vs Retaim v9: **44,9%** e **48,4%** (1000 g ciascuna, 0 errori) → **46,65% medio su 2000**, +5,0 pt sul baseline 41,6%. MA R1 88,6% (invariato). Nei 15 trace post-adoption: Fungus 0,87/g, Blubber 0,40/g, Ruin 0,33/g; collectible usati come tuning scesi da 1,26/g a 0,27/g.
- Test scartati vs v9: fungus_late 42,4% (Fungus presto è meglio); narz_before_fungus 42,2%; lethal_first 44,9%; ruin_le2 44,9%; blubber_emergency 46,1%; genius_keep 47,0% (neutro). Self-play 5000g: policy saved vs se stessa dà P0 50,5% (bias sede); candidati micro 50,4-51,4 → nessun segnale reale, necessario filtro vs v9.
- Ricerca strutturale successiva (self-play 5000g baseline saved-vs-saved P0 50,5%; poi v9 se promettente): Lumi/Countermeasure 46,9% self-play (peggio); doppio Chang 49,9%; Witch R2 49,2%; Capture pagata solo ≥4 dadi 48,9%; Countdown aperto 50,2% self-play ma **44,5% vs v9**; togliere Fell dal mulligan 52,2% self-play ma **46,9% vs v9** (neutro); togliere Countdown/Narration/Chang/Seelie/Witch dal keep tra 49,0 e 51,2% self-play (non confermati). Nessuna adottata.
- Indagine Countdown (64 trace P0 policy vs P1 Retaim v9): P0 gioca Countdown **0,48/g** vs v9 **1,31/g**; P0 lo usa come fodder **0,73/g** (47 copie: 42 tune espliciti + 5 fodder generico; 20 in R1), v9 solo 0,33/g (0 in R1). v9 lo gioca 44 volte in R1, 27 in R2, 12 in R3; 51/84 dopo MA già giocato, 77/84 seguito da ≥3 azioni dello stesso giocatore. P0 lo gioca solo con regola `not ma_equipped && not hand_has MA` (31 giri totali, quasi tutti R3+ dopo KO). Nei trace non compaiono mai Countdown :2/:1 (play non chiama `on_discard_from_hand`; tuning non è discard). Tentativi self-play 5000g (bias 50,5) tutti peggiori: rimuovere i 5 tune espliciti **46,1%**; + play se MA in mano non giocabile **47,3%**; + play R2+ se ma_equipped e dadi≥6 **47,0%**; entrambi **47,7%** → scartati, nel piano attuale Countdown è soprattutto fodder Geo per MA/Capture. Nessuna modifica policy. V9 usa più Legend 1,52 vs 0,61, Seats 1,23 vs 0,00, Chang 1,75 vs 1,16, A Blessing 1,77 vs 1,34, MA 1,84 vs 1,44, Lumi 1,34 vs 0,66, Witch 0,81 vs 0,31, Memo 1,33 vs 0,70; P0 più Cleaning 1,31 vs 0,31, Fell 1,41 vs 0,59, Narration 1,52 vs 1,02, Capture 3,17 vs 2,42, Salon 0,72 vs 0,31, Soloist 1,17 vs 0,84 e collectibles.
- Approfondimento 64 trace (stessa policy vs v9, secondo campione): **Venessa** P0 0,69/g vs v9 1,70/g (R1: 5 vs 40 play; P0 usa condizione `dice_same_offcolor` = 3 dadi uguali off-color, ma "3 Matching Element" nel simulatore si paga con 3 dadi elementali qualsiasi: condizione troppo restrittiva). **Cleaning Time** P0 1,53/g vs v9 0,25/g: our 98 play creano 1 dado 64 volte, 2 dadi 24, 0 dadi 10 (≈1,14 dadi/play, 1,75 dadi/g); v9 lo usa soprattutto come fodder (1,11 tune/g) → il nostro Cleaning è un vantaggio, non uno spreco. **Memo/Lumi**: Memo 0,80 vs 1,44; Lumi Impressive 0,73 vs 1,53; 97,8% dei Memo v9 è seguito da Lumi nello stesso round; Countermeasure 0,02 vs 0,39 (0,30/g crea Lumi, 0,09/g converte Super-duper). **Switch**: Furina 1,59 vs 1,73, Jahoda 0,16 vs 0,94, Linnea 1,67 vs 0,89 → v9 non evita Furina, ruota molto di più Jahoda. **Draw espliciti** (pesca N top-level, esclusa descrizione Seelie): 13,4 vs 16,1 carte/g (+2,7 v9), quasi tutto Countdown (+3,8 carte/g); P0 compensa con Fungus (1,25 vs 0,41) e Lost (6,48 vs 5,98). **Seats** 0 vs 1,23/g (P0 lo tunea). Test Venessa relax (`dice_same_offcolor` rimosso): self-play 5000g **52,6%** (bias 50,5; guard MA 51,4%) ma vs Retaim v9 1000g **47,1%** (=baseline 46,65, nessun guadagno misurabile) → non adottato; anche combinare Countdown non è giustificato dai test (Countdown open 44,5% vs v9).
- **Adottata combo Venessa → Countdown** (2026-12-30, policy 096 salvata): quando in mano ci sono sia `The Legend of Vennessa` sia `Countdown to the Show: 3`, entrambe giocabili, `total_dice >= 5`, `hand_size <= 8`, viene settato il flag `vcombo` (stage main e r2). Con flag attivo si gioca **Venessa prima** (costa 3 dadi → crea 4 dadi diversi: net +1) e poi **Countdown** (3 dadi → pesca 4 e converte tutti i dadi rimasti in Omni), anche con MA in mano/equipaggiato. Risultati: self-play 5000g vs policy precedente **52,8%** P0 (bias 50,5); vs Retaim v9 2×1000g: **50,2%** (502-498) e **49,1%** (491-509), media **49,65%** (0 errori) contro baseline 46,65% → **+3,0 pt**. Varianti: `vcd_order` (solo ordine, senza flag/MA) self-play 50,8% neutra; `vcd_combo_loose` (senza gate total_dice>=5) self-play 52,4% non confermata vs v9 e non adottata.  Aggiornamento medie vs Retaim v9 (64 trace, 32-32 = 50,0%): carte giocate **27,58/g** (prima 25,72; v9 27,25), Venessa **1,14/g** (prima 0,69; v9 1,66), Countdown **0,80/g** (prima 0,44; v9 1,34), Cleaning 1,70 (v9 0,23), Chang 1,39 (v9 1,66), Strategize 1,72 (v9 1,58), MA 1,47 (v9 1,81), Lumi Impressive 0,84 (v9 1,48), Memo skill 0,86 (v9 1,36), Capture 3,59 (v9 2,25), Memo/Lumi; 35 coppie V→C dello stesso round in 32/64 game P0 (0,55/g; 1,09/game quando parte).  Ordine azioni (64 trace vs v9): entrambi giocano carte prima della prima skill; v9 92,8% round con skill preceduti da ≥1 carta, prima azione carta 73,4% vs skill 7,2%, 3,78 carte prima / 2,92 dopo; P0 96,0%, 86,7% vs 4,0%, 4,47 / 2,90. v9 usa Countdown prima della prima skill nel 53,1% dei play (43/81), dopo 12, in round senza skill esplicita 26 (spesso con MA/Capture automatica); P0 71,7% (33/46), dopo 6, no-skill 7. v9 gioca Countdown prima: 3,14 azioni precedenti in media (11 volte come primissima azione) vs P0 5,21 (2 volte). v9 top carte prima della skill: Venessa 1,14, MA 1,09, Genius 1,03, Moonsign 1,02, A Blessing 0,97, Chang 0,81, Strategize 0,81, Narration 0,78, Seelie 0,70, Countdown 0,67; dopo la skill soprattutto token: Lumi 1,53, Silver 1,02, Fierce 0,72, Fell 0,50.
- **Adottata catena engine 096 (2026-12-30, dopo combo)**: (a) Countdown giocabile anche con MA in mano/equipaggiato se `total_dice >= 5` (R1+R2+); (b) Venessa con condizione **2 dadi uguali off-color** al posto di `dice_same_offcolor` (3). Nota: la regola post-Countdown Omni>=3 non era nel candidato testato (bug generazione), non inclusa. Self-play 5000g **51,3%** (bias 50,5); vs Retaim v9 2×1000g **50,9%** (509-491) e **52,0%** (520-480) → media **51,45%**, 0 errori. Precedente combo: 49,65% medio; baseline iniziale 46,65%. Scartati: Countdown≥6 50,6 self-play, Witch anticipato 49,4, full chain 49,3.
- **Adottata catena Memo+Venessa post-Countdown (2026-12-30, dopo catena engine)**: aggiunte dopo il play di Countdown in R1 e R2+: (a) `Memo: Survival Guide` se Linnea active_energy>=2 e can_skill; (b) Venessa se in mano e can_play e hand_size<=8 e `dice("Omni") >= 3` (dopo Countdown/Omni). Self-play 5000g vs policy precedente 50,8% (bias 50,5); vs Retaim v9 2×1000g **53,0%** (530-470) e **52,5%** (525-475) → media **52,75%**, 0 errori (rispetto a 51,45% precedente, +1,3 pt; vs baseline iniziale 46,65% +6,1 pt). Scartati in screening: post-CD Venessa da sola 50,7%, Memo early da sola 50,2%, tuning generico Linnea 49,4%, full chain con tuning 50,4%.
- **Adottata catena Furina burst/Soloist (2026-12-30, dopo Memo+Venessa post-Countdown)**: in R1 e R2+, prima di Salon: (a) tuning fodder→Hydro se active Furina, active_energy>=2, non can_skill Let the People Rejoice, total_dice>=4, hand_size>=2, can_tune_useful; (b) burst `Let the People Rejoice` appena castabile (rimosso gate total_dice>=5); (c) `Soloist's Solicitation` prima di Salon Solitaire (prima Salon veniva prima e consumava 3 Hydro bloccando burst/energia; Soloist dà 2 Physical + energia + Seats). Risultati self-play 5000g **52,9%** (bias 50,5; entrambe sedi >50%); vs Retaim v9 2×1000g **55,4%** (554-446) e **54,9%** (549-451) → media **55,15%**, 0 errori (precedente 52,75%, +2,4 pt; baseline iniziale 46,65%, +8,5 pt). Scartati: burst order senza tune/Soloist 49,6% self-play; tune+burst order senza Soloist 49,7%; early second MA 46,5-48,2%; Witch fix/early 48,8-49,1%; double Chang 50,7% (non confermato); doppio Chang+Witch 47,6%.
- **Adottato tuning generico Linnea per Memo (2026-12-30, dopo Furina burst/Soloist)**: aggiunto `try tune "fodder" worst if active_is("Linnea") && active_energy >= 2 && not can_skill("Memo: Survival Guide") && can_tune_useful && total_dice >= 3 && hand_size >= 2` in coda ai blocchi di tuning pre-Memo in R1 e R2+ (permette di convertire fodder residuo a Geo e castare Memo quando i tune espliciti non coprono la carta). Self-play 5000g **51,0%** (bias 50,5); vs Retaim v9 2×1000g **57,5%** (575-425) e **56,1%** (561-439) → media **56,8%**, 0 errori (precedente 55,15%, +1,65 pt; baseline iniziale 46,65%, +10,15 pt). Scartati: Salon threshold 5/6/7 (self-play 49,2-49,6%), combo Memo-tune+Salon 50,0-50,6% (non confermati).
- **Adottato doppio Chang impilato (2026-12-30, dopo tuning Memo)**: rimossa la guardia `not has_support("Chang the Ninth")` dalle due regole play Chang (R1/R2+), permettendo 2 Chang simultanei come fa v9 (25/64 game con 2 Chang prima di 3 skill). Self-play 5000g 51,0%; vs Retaim v9 3×1000g **59,0%** (590-410), **56,3%** (563-437), **57,9%** (579-421) → media **57,73%**, 0 errori (precedente 56,8%, +0,93 pt; baseline iniziale 46,65%, +11,1 pt). Scartati: Seats Pneuma (43,3% self-play), Seats+Singer/Salon (42,0-42,4%), Chang2+Singer5 50,9% (non confermato).
- **Adottato tuning generico Linnea per Capture (2026-12-30, dopo doppio Chang)**: aggiunto `try tune "fodder" worst` in coda ai blocchi di tuning prima di discounted Capture (R1/R2+, `ma_equipped && ma_discount_available && not can_skill Capture`, dadi>=1, hand>=2) e prima di paid Capture (R1/R2+, `ma_equipped && not can_skill Capture`, dadi>=3, hand>=2). Self-play 5000g 53,0% (CT paid 52,8%, CT disc 52,0%); vs Retaim v9 2×1000g **63,8%** (638-362) e **64,6%** (646-354) → media **64,2%**, 0 errori (precedente 57,73%, +6,5 pt; baseline iniziale 46,65%, +17,55 pt!). Scartati: Witch smart 48,8% self-play; Countermeasure late R2 50,7%, both 47,5%, witch+CM 47,9%.
- **Ricerca strutturale dopo tuning Capture (2026-12-30, policy 096 resta a 64,2%)**: 64 trace vs v9 mostrano sample P0 38-26 (59,4%); P0 Memo 1,12 vs 1,34, Lumi 1,03 vs 1,44, Counter 0,02 vs 0,22, Canon Witch 0,17 vs 0,83, MA 1,47 vs 1,84; tuning P0 3,72 vs 6,53 (Anemo/Hydro/Geo). Testati e scartati (self-play 5000g salvo indicato): Countermeasure late R2 49,4% / both 48,0%; Salon threshold5/6 48,4/49,7%; Witch smart 49,0%, Witch keep (rimozione 7 tune Witch + R2 play) 48,2%; rotazione tank Jahoda 51,2% selfplay ma **62,0% vs v9** (1×1000) sotto 64,2; MA generic tune self-play 50,2% e **61,2% vs v9**; Countdown≥4 49,0%, combo≥4 50,0%, both4 50,1%; fodder tune hand_size>=1 50,2%; Witch timed 49,7%, energyguard switch Furina 49,6%, burstswitch 50,6%, combo 49,7%; switch Linnea senza ma_equipped 49,5% / senza MA-hand 48,7%; mulligan +A Blessing/Cleaning/Changing 49,7-50,3%; Fungus solo R1/no/h<=7 50,6-50,8%. Insight: nel piano attuale le carte extra (Cleaning/Fell/Surfing/collectibles) e il tuning per Memo/Capture sono il motore; copiare Seats/Singer, Witch early, Countermeasure o rotazione Jahoda danneggia il setup.
- **Ulteriore giro 096 (2026-12-30, policy resta 64,2%)**: 64 trace vs v9, sample P0 38-26 (59,4%); P0 play29,03 skill6,83 tune3,17 switch2,11 vs v9 27,28/6,84/6,61/3,19. Testati e scartati: item generati (Seed 49,7%, Parametric 47,7%, Lumenstone 51,3% selfplay ma **59,0% vs v9**, Furina burst switch 49,3%); A Blessing priorità usage2 Rare/Silver + rimozione guard Furina (AB_A/AB_B 50,6% selfplay; AB_A **60,4% vs v9**); Countdown hand_size<=8 48,4% selfplay; mulligan drop Narration/Fell/Witch/Seelie/Chang 49,6-50,4% selfplay. Nessuna adottata.
- **Giro lungo periodo + ledger opzioni equivalenti (2026-12-30)**: creato `rust-sim/POLICY_096_STRATEGY.md` con motore attuale, progressione benchmark, investimenti a lungo termine testati/scartati e ledger equivalenze. Nuovi test: Hall dice preservation (switch tank solo con dadi>=2/3) 48,3-50,0% self-play; Capture tuning paid-only 57,8% vs v9 (full CT 64,2% → entrambe le metà necessarie, non equivalenti); disco-only non migliore. Nessuna adozione; policy resta 64,2%.
- **Round subagent 096 (2026-12-30, 64 trace iter10 P0 42-22)**: 3 subagent read-only; proposte testate, nessuna adottata: Cleaning pre-Countdown/guard selfplay51,6% ma 61,0% vs v9; A Blessing retention (nuovo keyword runner poi revertito) 50,1% selfplay / 59,8% vs v9; Lost setup-before + vcombo guard 50,2% selfplay / 58,3% vs v9; Fell maturity delay 46,5-48,3%; Furina pre-switch R2 44,7-48,3%; Soloist max1 45,6-48,5%; switch-gate 50,0%; Witch post-Capture R2 49,7%; Moondrift 49,1%; Surfing early 48,9-50,3%; Flask≤2 49,2%. Dettagli in `POLICY_096_STRATEGY.md` sezione Subagent audit round. Policy resta 64,2%.
- **Test macro 096 (2026-12-30)**: free setup+combo al top 52,9% self-play ma 62,0% vs v9; combo al top 49,8%; Venessa nel keep 49,2%, Venessa+A Blessing 49,9%, Venessa al posto Narration 51,5% self-play / 64,0+62,6% vs v9 (media63,3% <64,2%) → nessuna adottata; policy resta 64,2%.
- **Round stati/fodder/endgame + adozione H9B (2026-12-30 sera)**: 64 trace con STATE pre-azione; 2 subagent read-only (endgame/Jahoda e fodder/ordering). Endgame: P0 non è inattivo dopo KO Linnea (≈12,6 azioni/game) ma 0 switch post-KO, Hidden 4, Savvy 0, burst 8; testati e scartati Savvy-first 49,7% self-play, endgame switch Hidden-only 50,1% self-play/**61,0% vs v9**, rotazione 3 pg 48,2%, Savvy defensive 51,1% self-play, Furina lethal-only 50,9%, dead MA/Witch fodder-only 49,7%, lethal+dead 52,4% self-play/**59,8% vs v9**, difese/items 49,9% (items-only 50,5%), Surfing Buddy spostato a fine round 51,7% self-play ma **58,4%/61,9% vs v9** (scartato: l'ordine early è prezioso), burst reservation B1 51,6% self-play/**59,9% vs v9**, B1+A 50,6%, A+dead+B 50,8%. Pneuma adattivo con nuovo predicato temporaneo `char_has_status` 49,2% self-play/**57,3% vs v9** (scartato, Ousia/Soloist confermato; predicato e trace-state poi revertiti). Fodder audit: P0 tune 3,4/g vs v9 6,5/g; P0 folda Seats/A Blessing/Countdown/Surfing/Witch/Ruin; proposte Seats-first+guardie active_is Linnea 49,2% self-play, selettore runner `fodder_junk` 49,2%, `seat_junk` 50,6% self-play/**61,6% vs v9**, guardia Surfing singolo 49,2%, Witch R2 tutor 48,6%, A Blessing early su Rare 48,9% → tutte scartate e sorgenti revertite. Mulligan Venessa al posto Witch 51,4% self-play/**57,6% vs v9** scartato. Friendly Fierce>Fell engine test 62,6% vs v9 (~baseline sessione 61%) non conclusivo, revertito. **Adottato H9B** (stati mano quasi piena): Strategize/Lost/Narz `hand_size<=9`; Moonsign/Chang/Seelie/Cleaning `hand_size<=10`; Venessa `hand_size<=10`. Self-play 5000g 51,4%; **v9 5×1000 clean: 64,5/62,5/63,6/62,1/63,8 = 63,3% medio** contro policy precedente stesso periodo **5×1000: 62,0/61,0/60,6/61,2/61,2 = 61,2%** (+2,1 pt paired, tutte le 5 run H9B sopra il max precedente). Nota: il 64,2% storico (2×1000) non è stato riprodotto in questa sessione (baseline corrente 61,2% stabile su 5 run); confronto paired same-session usato per il gate 2×1000. Varianti scartate: H9A 49,8% selfplay; H9C 50,0%; H9D 48,4%; B-only 52,3% selfplay ma 60,1% vs v9; B-only+L2 53,7% selfplay/62,9% vs v9. Policy salvata aggiornata a H9B; docs e copia Pi aggiornati.
- **Controllo overflow mano fine turno + adozione G16 (2026-12-31)**: richiesta utente: a fine turno non finire con >=9 carte, massimizzare riduzione per evitare overflow del +2 draw. Baseline H9B audit 300g vs Retaim v9 con `GI_TCG_END_HAND=1`: 25/982 round P0 finiti con mano>=9 (2,5%), 6 con >=10 (0,6%). Testati e scartati: cleanup bottom `fodder`/`lowest` da soli (poco effetto), cleanup top a ogni mano>=9 (hc5 34% self-play; t1/t2 44-45%: consuma dadi da skill), stage clean/goto (troppo costoso), dead-only 0,6% overflow/63,3% 300g, g2/g3/g5 1,3-1,5% overflow/64-69% 300g, g10-g13 guardie più strette Fungus/Seelie/Chang senza miglioramento coerente. **Adottato G16**: guardie draw (Strategize solo se mano<=7 o mano8 con dadi>=2 o mano9 con dadi>=3; Countdown mano<=5 o mano6 dadi>=4 o mano7 dadi>=5; Fungus<=5; Seelie<=9) + cleanup fine turno 0-cost (Seats/Changing Shifts/Ultimate/A Blessing su summon basso/Cleaning) + `tune "fodder_dead"` (nuovo selettore runner: solo Seats + item generati non-deck non-core) poi `lowest` + pre-tune quando mano>=8 e 1 dado (`fodder_dead`) o mano>=9 e 1 dado (`lowest`). Audit G16 300g vs v9: **4/981 round con mano>=9 (0,4%)**, 1/981 >=10 (0,1%); residui 4 tutti con 0 dadi convertibili/giocabili. Benchmark G16 2×1000 vs v9: **63,2% e 63,9% = 63,55%**, 0 errori (H9B precedente 63,3% media 5×1000 → winrate equivalente, overflow 2,5%→0,4%). Policy salvata aggiornata a G16; `fodder_dead` in `src/policy/runner.rs`; diagnostica `GI_TCG_END_HAND` mantenuta, `GI_TCG_ACTION_LOG` rimossa; docs/Pi inspiration da sincronizzare.
- **Modifica deck23 richiesta utente + Morning Mist (2026-12-31)**: in `data/decks.json` deck23 sostituita **1 Changing Shifts (332002, shareId 242)** con **1 `An Adventure Through the Morning Mist` (332059, shareId 554)**. Nuovo share code: `JlISOH4NFpDC2R0YJKJwf/QkEHEyugYgEDIyOAYYIKBCygMnJPBQyvQhG+KiKgQmJKAA` (da usare in `RETAIM_DECK_CODE`). Aggiunta in policy regola top `try play "An Adventure Through the Morning Mist" if can_play(...)` in main/r2: 0-cost, riduce mano di 1, ricicla in fondo fino a 2 carte low-cost e pesca stesso numero, triggera Adventure. Test: senza regola play (stesso deck) 62,5% 1×1000 vs v9; con regola **65,0% + 62,9% = 63,95% medio 2×1000**, 0 errori; selfplay 5000g 50,8% vs baseline 49,3%. Audit mano 300g: 6/1010 round P0 con mano>=9 (0,6%), 1 >=10 (0,1%). Policy salvata = G16 + Morning Mist; regole Changing Shifts ora dead; docs/Pi inspiration aggiornati.
- **Correzione deck23 (2026-12-31)**: l'utente intendeva **2× The Narzissenkreuz Adventure** (332057), non Morning Mist. In `data/decks.json` deck23 rimosso `332059` e aggiunta seconda copia `332057`: deck = 2× Narzissenkreuz, 0 Changing Shifts, 0 Morning Mist. Nuovo share code: `JlISOH4NFpDC2R0YJKJwf/QkEHEyugYgEDIyOAYYIKBCygMnJPBQyvQhG+KiHgQmJKAA`. Rimossa da policy la regola play Morning Mist; regole Narz esistenti giocano entrambe le copie. Benchmark nuovo deck in corso.
- **Deck23 corretto 2× Narzissenkreuz — benchmark (2026-12-31)**: primo run 1000g vs v9 con deck code nuovo `...KiHgQmJKAA`: **69,0%** (690-310, 0 errori, round medi 3,69, HP [9,2,3,2]); secondo run di conferma in corso. Secondo run: **66,0%** (660-340, 0 errori) → media **67,5%** (2×1000, 0 errori), +3,0 pt sul vecchio massimo 64,2 e +3,55 sul precedente 63,95. File temporanei 096/scratch e log Retaim rimossi; docs/policy sincronizzati su Pi inspiration.
- **Fallback skill endgame S8 (2026-12-31, adottato)**: dopo KO Linnea, Savvy Strategy prima di Strike se `(hand_size<=1 || total_dice<=4)`; fallback `tune "lowest"` per abilitare Hidden Aces se Jahoda energy>=2 e hand>=1; Salon Solitaire prima di Soloist se no Salon/Singer e `(hand_size==0 || (active_dice>=4 && total_dice>=6))`. 32 trace selfplay: Savvy 5, Salon 1, Hidden 1 (prima 0/0/0 nei 64 trace vs v9); selfplay 5000g 50,3%→51,3%; v9 2×1000 64,7%+66,9%=65,8% (vs 67,5% precedente, entro rumore; adottato per copertura richiesta endgame). G16 e deck 2× Narz mantenuti; docs sincronizzati su Pi inspiration.
- **Fix perdite vs v9 — rotazione emergenza Linnea F1 (2026-12-31, adottata)**: analisi 64 trace fresche vs v9 (48-16 P0); nelle 16 sconfitte P0 Capture 2,75 vs 3,96 nelle vittorie, Memo 1,00 vs 1,44, Fierce 0,38 vs 0,71, Friendly 0,31 vs 0,92, più Strike/Soloist; molti KO di Linnea da burst end-phase avversari (Fierce/Friendly/Fell/Silver) dopo aver speso l'ultimo dado in carte 1-cost senza poter ruotare. **Adottata F1** in testa a main/r2: se active Linnea, can_switch, Furina viva, total_dice<=1, Linnea<=6 HP, hp_ge(Furina,Linnea) e Memo/Capture/MA non castabili/giocabili → switch Furina (R2+ set flag `r2_linnea_done` poi switch; reset a round, blocca il rientro Linnea). Self-play 5000g 50,1-50,2% vs saved concorrente 48,1-49,8% (neutro/non negativo); vs v9 2×1000 **67,3% (673-327) + 65,9% (659-341) = 66,6%**, 0 errori, contro saved pre-F1 stessa sessione 2×1000 **64,3% + 64,5% = 64,4%** (+2,2 pt, entrambe le run F1 sopra entrambe le baseline). Scartati (self-play 5000g salvo indicato): Witch protect 50,0% / all 49,8%; base Capture fallback 50,3%; Friendly su Silver/Toy 50,0%; guardie switch/tank 48,6-50,9% (emergency healthiest 50,9% selfplay ma **63,6% vs v9 1000**); Countermeasure R2 upgrade+create 50,6% selfplay e **65,6%+63,7%=64,65% vs v9 2×1000** (neutro vs saved 64,4%, scartato); burst tuning fallback 49,6%; tune hand>=1 48,9%. Dettagli in `POLICY_096_STRATEGY.md` sezione F1. Policy salvata md5 `7ad9b55826629874a0d63729def822d6`; docs/Pi inspiration sincronizzati; temp puliti.
- **Follow-up F1 (2026-12-31, nessun ulteriore guadagno)**: 128 trace freschi vs v9 con F1 saved: **87-41 (68,0%)**; nelle 41 sconfitte persistono gap Memo (P0 0,73/g vs P1 1,83/g), Capture 2,73 vs 3,63 nelle vittorie, Countermeasure 0,00 vs P1 0,41, Salon 0,10 vs P1 0,34; Linnea primo KO in R2 in 18/41. Testati su F1 e scartati: soglie HP (<=5 v9 65,2%; <=7 v9 66,5%), dado<=2 (v9 62,2%), threat Fierce/summon>=3 (v9 64,4%), spostamento F1 dopo collectibles (selfplay 50,8%, v9 68,9%+64,8%=66,85% neutro), dopo Ruin (v9 63,8%), guardie rientro Linnea HP>=5 (v9 64,6%)/HP>=7, protezione Furina→Jahoda (49,2-49,8% sp), priorità Memo (switch+cast v9 62,1%; con HP>=5 v9 64,7%; guardia Countdown v9 65,4%), Countermeasure tardivo (49,6% sp vs 51,1 base), free-switch 49,3%, switch su Capture non letale 48,3%, Narration pre-switch 51,0% sp. Nessuna variante riproduce/beat F1 66,6% 2×1000 → policy salvata invariata (md5 `7ad9b55826629874a0d63729def822d6`); dettagli in `POLICY_096_STRATEGY.md` sezione follow-up F1; docs/Pi inspiration sincronizzati; temp puliti.
- **Analisi cause sconfitte con state-log (2026-12-31, nessun cambio policy)**: strumentazione temporanea `GI_TCG_STATE_LOG` (poi rimossa, release ricompilata pulita) su 160 partite vs v9 (107-53=66,9%). Nelle sconfitte: mano iniziale con Fell 0,43 vs 0,27, Witch 0,28 vs 0,21, Seelie 0,26 vs 0,44, Narration 0,28 vs 0,40 (winrate condizionale Fell 55,8% vs 72,2%, Witch -9,6, Seelie +16,4, Narration +11,4); R1 azioni 14,1 vs 16,9, MA totale 1,17 vs 1,75, Capture 2,17 vs 3,52, Memo 0,74 vs 1,34; Linnea primo KO in R2 nel 45% sconfitte vs 33% vittorie; dadi sprecati fine round 2,89 vs 1,37. Memo non è bug di priorità (39/47 cast immediati quando attivo e castabile). Testati su F1 e scartati: mulligan drop Fell (selfplay 51,3%, v9 65,7%), drop Fell+Witch (selfplay 51,3%, v9 67,3+63,7=65,5), keep aggressivo +Venessa/Blessing (selfplay 51,1%, v9 64,0); fallback tune lowest per Memo (49,1-49,8% vs 50,3); Countdown guard memo (selfplay 51,5% vs 48,9%, v9 65,4% singola non confermata); tune lowest Furina/Jahoda (v9 w3 63,5); switch endgame Jahoda→Furina Soloist (selfplay 52,0%, v9 66,3+64,2=65,25); switch cast-check Furina 49,3% vs51,1%; Linnea 50,0% vs50,8%; rescue mid-turn Linnea HP<=4/3/5 44,2/47,3/44,1% vs48,7%; Countermeasure tardivo 49,6% vs51,1%; F1 dopo collectibles (selfplay 50,8%, v9 68,9+64,8=66,85 vs F1 66,6, rumore). Nessuna riproduce guadagno vs v9 → policy F1 salvata invariata (md5 `7ad9b55826629874a0d63729def822d6`); dettagli in `POLICY_096_STRATEGY.md` sezione state-log; docs/Pi sincronizzati; temp e log Retaim puliti.
- **Ramo mano debole + conversione lethal L5 (2026-12-31, OPZIONE — revertito a F1)**: dopo analisi state-log, implementate le due direzioni richieste: (1) flag `weak` in R1 se mano senza Seelie/Narration/Chang/Narz/Strategize (`weak_done` guard): in weak mani Fell R1 rinviato a `total_dice>=5` e Cleaning 0-status evitata salvo mano>=9; (2) fast-path lethal R2: Lumi Super-duper giocato con `enemy_hp<=3` su qualsiasi attivo (prima solo Linnea) e Soloist Furina con `enemy_hp<=2`. Screening 20.000 game self-play vs F1: **L5 10.331 (51,7%) vs F1 10.049 (50,2%) = +1,5 pt** (L1 lethal solo 51,0%; weak Fell/Cleaning 50,5%; L6 51,6%; L7 51,4%); secondo batch 20k L5-style 51,7% vs base49,9%. Vs Retaim v9 3×1000: **67,1% + 65,1% + 66,0% = 66,07%** (0 errori; F1 2×1000 66,6%, differenza entro rumore). Scartati: weak variants 5k 48,9-49,7% vs49,2; Purr<=4 51,0%/20k51,5%; Memo<=4 50,6%/51,1%; Lumi<=4 20k50,8%; Ult guard Fierce 49,8%; L1+Purr 50,5%. Policy salvata md5 `5d370e497d1bc99a830e53f4951e52de`; docs/Pi inspiration sincronizzati; temp/log puliti. **Esito v9: 3×1000 66,07% vs F1 66,6% (nessun miglioramento vs v9) → per regola utente revertito a F1; tenuto solo come opzione mirror.**
- **Follow-up stati/condizioni dopo revert L5 (2026-12-31, nessun guadagno v9)**: ripristinata policy F1 (md5 `7ad9b55826629874a0d63729def822d6`). Testati su F1 (screen 20.000 self-play vs F1 50,1%; v9 1000 dove indicato): Purr lethal<=4 mirror50,7% ma **v9 65,3%**; Countermeasure<=5 49,4%; Lumi Impressive fast 49,7%; Blubberbeast heal early 49,8%; combo 48,9%; R2 Fell post-summons 46,4% (rompe sinergia Friendly/Fierce), R1 Fell late 50,3%; Narration skip vs Fierce 50,2%, vs summon>=2 49,8%, >=1 49,2%; L1 lethal-only v9 2×1000 65,9+66,3=66,1% neutro; weak-only mirror<=50,5%. Nessuno migliora v9 → policy salvata F1 invariata; L5/L1 e varianti annotati come opzioni; docs/Pi sincronizzati; temp/log puliti.
- **Nuovo filone ottimizzazione multi-matchup 096 (2026-12-31/2027-01-01)**: creato `rust-sim/MATCHUP_096_OPTIMIZATION.md`; matchup 1 vs deck24 莉邪-4 (Linnea+Lyney+Illuga, share code `KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB`). Baseline F1 vs v9 deck24: 34,8%+35,4%=35,1% (2×1000). Adottata policy matchup `policies/linnea_furina_jahoda_livemeta096_vs_lyney_illuga.policy`: Countermeasure upgrade di Lumi Impressive→Super-duper prima del play + Lumi Super-duper giocato subito in testa a R1/R2 su qualsiasi attivo; 3×1000 **39,3/36,3/37,9 = 37,83%** (0 errori, tutte sopra baseline max 35,4; +2,7 pt). Scartati rescue5 21,3%, counter create 33,3%, heal 35,3%, imp top 34,8%, counter top 35,2%, lethal/purr 35,3-36,1%, salon 37,9 neutro, nofell 37,1/36,6%. Policy generale F1 invariata (md5 7ad9...).
- **Pass lungo periodo / partite lunghe (2026-12-31, nessun guadagno v9)**: 160 trace freschi vs v9 (98-62 sample 61,25%): 53/62 sconfitte sono R4+; long loss P0 Memo0,94 vs1,39 long win, Capture2,64 vs3,55, Lumi0,89 vs1,30, MA1,47 vs1,59; v9 scala board (Memo1,70, Capture2,98, Fierce1,17, Friendly1,19, Lumi1,89, Counter0,40, Salon0,45). R4 P0 5,38 azioni/0,96 skill/0,51 tune vs v9 8,28/1,91/2,43. Testati e scartati: priorità skill round>=3 (all 39,9%, Furina47,4%, Jahoda45,2%, Linnea50,1% selfplay vs~50); Salon prima di Soloist round>=3/4 49,3-50,0%; mulligan +A Blessing mirror50,8% ma **v9 63,3%**; +Venessa/A Blessing 49,6%; A Blessing Silver solo R1-2 mirror50,7% ma **v9 63,7%**; Lost thresholds 49,2-50,2%; engine Fierce priority 2000 **v9 63,0%** (sorgente revertito); Purr<=4 v9 65,3%. Nessuna condizione di lungo periodo migliora v9 → policy F1 invariata md5 `7ad9b55826629874a0d63729def822d6`; opzioni annotate; docs/Pi sincronizzati; temp/log puliti.
- **Tuning uso Morning Mist (2026-12-31, nessuna adozione)**: testati mulligan keep (add selfplay 49,8%/v9 61,4%; replace Witch 50,6%/v9 60,4%; replace Narration 50,3%; replace Chang 49,2%), selezione engine carte in fondo via env temporaneo (Seats+Item 63,1/64,1=63,6%; +duplicati 63,0%; +dead Cleaning/Narration/Seelie 63,3% vs saved 63,95%), timing late (selfplay 49,9%, v9 63,7%), Adventure spot Tonatiuh (60,8% vs Hall ~63,95%). Nessuno migliora; sorgente effects.rs riportato all'originale, policy/deck salvati invariati (nuovo deck + play immediato Mist + G16).
- **Morning Mist use() funzionale (2026-12-31, nessun guadagno)**: implementati temporaneamente `morning_mist_plan()` + metrica `mist_targets` (priorità Seats/item/dead Cleaning/Narration/Seelie tra carte a costo minimo, max2). Policy condizionali: play solo se `mist_targets>=1` 50,8% selfplay ma **61,5% vs v9**; se `>=2` 51,3% selfplay ma **61,2% vs v9**; search MA 50,3%; advance 50,0% → tutte sotto 63,95% saved. Planner engine con play immediato: Seats+Item 63,6%; +dup 63,0%; +dead 63,3% → sotto saved. Planner/metrica sorgenti revertiti. Conclusione: come ricerca mirata non migliora; resta il play immediato (+0,4 vs Changing Shifts, rumore). Da regola utente andrebbe sostituita la carta; in attesa scelta sostituto.
- **Morning Mist use() retry (2026-12-31, ancora nessun guadagno)**: planner debug 200 game selfplay: 353 play, 70 bottom2/139 bottom1/144 bottom0; carte min-costo quasi tutte core 0-cost. Condizioni di uso (mist_targets>=1/2, search MA, hand>=8, search Narz) selfplay 48,6–51,1% ma v9 61,2–61,9% vs saved 63,95%; planner aggressivo mode20 + play se hand>=8/missing MA selfplay 51,1% ma v9 61,9%. Tutto revertito (effects.rs/policy metric/protected), sorgenti puliti; Morning Mist resta solo come scarto 0-cost immediato, non ricerca mirata efficace. Da regola utente va sostituita: in attesa scelta carta (default tornare a Changing Shifts).
- Verifica richieste utente su Venessa/Lumi (self-play 5000g bias saved-vs-saved 50,5%; nessuna adozione):
  - **Savvy Strategy** costa **3 Anemo** in `data/cards.json`, genshin-db e trace (`pagati: Anemo×3`), non 2; i 2 dadi sono **Countermeasure: Lumi's Battle Cry!** (2 Geo).
  - **Venessa condizioni**: `2 dadi uguali off-color` (sostituendo `dice_same_offcolor` con OR di dice(**offcolor)>=2) → self-play **51,5%**, ma vs Retaim v9 1000g **43,8%** (peggio del baseline 46,65); `5 Geo / 5 Hydro` → self-play **47,3%**; `off2 || geo5/hydro5` → **50,8%**; `venessa_any` (già testato) self-play 52,6%, v9 47,1%. Tutte scartate: il collo di bottiglia Venessa non è la soglia colori, ma il timing/uso di dadi Geo-Omni nel nostro piano.
  - **Lumi/Countermeasure**: `lumi_convert` (dopo burst convertire Impressive→Super-duper con Countermeasure quando possibile) **49,6%**; `lumi_create` (Countermeasure per creare Lumi se manca Impressive) **48,8%**; `lumi_ready_counter` (Countermeasure prima di Memo se burst+Countermeasure disponibili e dadi>=5) **43,6%**; `lumi_ready_loose` (Countermeasure prima di Memo appena burst disponibile) **39,5%**. Tutti sotto il bias 50,5 → scartati. Memo burst resta prioritario: 3 Geo +2 energy = 3 dmg immediati + heal all 1 + Impressive gratis (Lumi Super 2 end) = 5 dmg; Countermeasure 2 Geo fa solo 2 end (o converte in Super-duper 3+1, +2 dmg per 2 dadi) ed è Combat Action che passa turno. Countermeasure resta solo lethal fast-path (`enemy_hp<=3`).

## 2026-12-30 — Adventure: assunzione Hall of a Thousand Pillars + collectibles implementati

- Per il caso LiveMeta-096 si assume **Hall of a Thousand Pillars** come spot di Adventure di default (prima era Tonatiuh). In `engine.rs` il default di `adventure()`/`adventure_with_spot(None)` ora è Hall; le policy con check Tonatiuh (096, 168, OTK, ecc.) accettano sia Tonatiuh sia Hall.
- Implementati/corretti tutti i **Collectible** nella engine (GTS):
  - **Ruin Grader**: refill dadi a `2 + floor(exp/6)` Omni, cap 4;
  - **Floating Dendro Fungus**: `2 + min(floor(exp/4),3)` eventi distinti (random subset senza replacement) + pesca pari quantità;
  - **Blubberbeast**: cura il più ferito vivo per `2 + min(floor(exp/4),3)` tramite `heal_most_injured` (prima era solo un log).
- `add_random_event_cards_to_deck(n)` ora seleziona eventi distinti (vale anche per The Chasm); test aggiunti per default Hall e per i 3 collectibles a exp 0/4/6/24. Self-test **341/341**, policy 096 validata senza errori.
- **Lyney**: audit kit nel simulatore (Prop Arrow, Grin-Malkin Hat, Prop Surplus, Bewildering Lights, Wondrous Trick, Conclusive Ovation, Gladiator's Triumphus, Heart of Khvarena, Frostmoon). Fix bug: Prop Arrow via `use_skill` dava **2 energia** (use_skill +1 e helper +1); ora dà esattamente 1 energia (Conclusive Ovation immediate Prop Arrow dà 1). Aggiunto self-test; suite **342/342**. Binario/source Pi non ancora risincronizzati con questo fix.

## 2026-12-26 — mirror analysis: hold Ultimate Surfing Buddy! for R2+ (adopted)

- Workflow per user: play 1 mirror game (deck20 saved policy vs itself), analyze trace, test candidate at 1000 games vs old policy and Varka deck; keep only improvements. Mirror game P0 used Ultimate Surfing Buddy! in R1 with only Toy Guard (zero/low value) and lost R2 after Linnea KO; the card is far more valuable R2+ after Fell/Fierce/Friendly/Lumi setup.
- Candidate `no_r1_ult`: remove the R1 `try play "Ultimate Surfing Buddy!"` rule (keep the R2+ rule). 3 independent 1000-game runs each:
  - vs old saved policy (mirror): 53.0%, 50.1%, 53.1% → **52.1% (1562/3000)**, 0 errors/draws.
  - vs Varka Sethos Columbina PvP (deck 19): 72.6%, 74.0%, 74.2% → **73.6% (2208/3000)**; old saved policy same 3×1000: 71.9%, 67.9%, 66.4% → **68.7% (2062/3000)**; gain **+4.9 pts**.
- Other mirror-derived candidates rejected at 1000 games: fast-race block with ally_alive<=2 (mirror 44.7-46.1%, Varka 64.9-69.4%; Linnea/Jahoda-only variants neutral/worse), `Ultimate` R1 requiring 2 summons (mirror 51.0%, Varka 68.7%), moving Fell Dragon top R2 (mirror 49.8%, Varka 71.2%), removing Ultimate totally (mirror 48.6%, Varka 65.0%). Saved policy updated: R1 Ultimate rule removed, held for R2+. Temp policy files removed; self-test 315/315.

## 2026-12-26 — mirror iteration: Witch's Homework after first discounted Capture (adopted)

- Continued mirror-analysis loop (1 mirror game per iteration, trace review, A/B candidate 1000 games vs current saved policy and Varka PvP). Game2 (P0 loss after early Lost/Narration/A Blessing, no MA) and game3 (P0 win) reviewed; candidates rejected at 1000-3000 games: `Fast-race ally_alive<=2` variants (44-46% mirror / 64-69% Varka), `Cleaning Time` R1/R2 condition/removal (49-50% mirror / 73-75% Varka, 3x neutral), `Fell` R1 moved earlier (47.5% mirror / 71.0% Varka), R2 `Ultimate` conditions (u1/u2/u3), R2 Linnea switch dice thresholds, `Flow Convergence` HP>=4 (49.0% mirror / 73.9% Varka neutral), Lumi R2 ordering, `A Blessing` on Rare early, Purr lethal/before Capture, Flowing Rings on bench, mulligan keep changes, Lost R2 any-summon.
- **Adopted `wh1`**: after the first discounted `Capture Protocol` in R1, if Linnea has MA equipped and no second MA in hand, play `Witch's Homework` to tutor the second MA for the second-MA block (previously Witch's Homework was only played before first MA was equipped, so it sat dead once MA was equipped).
- 3×1000-game confirmation of wh1: mirror vs current saved = 51.1%, 50.9%, 48.3% → **50.1% (1503/3000)** neutral; vs Varka PvP = 76.7%, 74.7%, 75.2% → **75.5% (2266/3000)** vs saved baseline 73.6% (2208/3000) → **+1.9 pts**; earlier single 1000 run 74.8% (4-run avg ~75.3%). 0 errors/draws. Saved `linnea_jahoda_hydro_tulpa_otk.policy` updated (R1 Witch's Homework rule only; R2 Witch variant neutral/worse). Temp policy files removed; self-test 315/315.

## 2026-12-26 — mirror iteration: To the Moon also after first MA equipped (adopted)

- Follow-up to `Witch's Homework` second-MA tutor: after first MA is equipped, R1 `To the Moon` still refused to play (`not ma_equipped`), even though it fetches `Stormterror's Lair` which draws the second Master Adventurer. Removed the `not ma_equipped` guard from the R1 `To the Moon` rule (R2 already allowed it); condition still requires no MA in hand and no Lair in hand/field.
- 3×1000-game confirmation vs current saved (which includes wh1): mirror = 52.5%, 51.4%, 51.9% → **51.9% (1558/3000)**; vs Varka PvP = 75.7%, 72.8%, 73.0% → **73.8% (2215/3000)** (baseline 73.6% saved; neutral/maintained), 0 errors/draws. Saved policy updated. Temp removed; self-test 315/315.

## 2026-12-26 — mirror iteration: skip MA/Lair tutors when Linnea is KO (adopted)

- Mirror game5 (P0 loss): after Linnea was KO, P0 still played `Witch's Homework` R2 and drew a dead Master Adventurer (no Linnea to equip it). Added `char_hp("Linnea") > 0` guards to the MA/talent tutor rules (`To the Moon`, `Witch's Homework`, `Stormterror's Lair`) in both R1 and R2 so dead tutors are not played when Linnea is KO (and `To the Moon`/Lair not used for dead Talents).
- 3×1000 confirmation vs current saved (wh1+tm1) and Varka: mirror = 48.6%, 51.5%, 50.3% → **50.1% (1504/3000)** neutral; vs Varka PvP = 73.1%, 76.5%, 74.5% → **74.7% (2241/3000)** vs baseline ~73.8% → **+0.9 pts** (earlier single 75.2%). Logical consistency guard; 0 errors/draws. Saved policy updated; temp removed; self-test 315/315.

## 2026-12-26 — mirror iteration: reserve last R1 die for Jahoda tank switch (adopted)

- Mirror game6 (P0 loss): P0 spent its last dice on R1 `Fell Dragon's Awakening`, ending R1 with Linnea active and 0 dice left, so the R1 `switch Jahoda` tank rule could not fire; P1 killed P0 in R2. Added residue guards to R1 spending rules `Fell Dragon's Awakening` (`total_dice >= 3 || not can_switch`) and `Purr-loined Treasure Flask` (`total_dice >= 5 || not can_switch`) so when a tank switch is possible one die is kept for `switch Jahoda`.
- 3×1000 confirmation vs current saved (wh1+tm1+dt3): mirror = 50.3%, 52.3%, 51.1% → **51.2% (1537/3000)** (+earlier single 52.9%); vs Varka PvP = 74.1%, 74.5%, 73.9% → **74.2% (2225/3000)** (baseline ~73.8%; earlier single 76.1%), 0 errors/draws. Saved policy updated; temp removed; self-test 315/315.

## 2026-12-26 — mirror iteration: do not replay duplicate Silver Capybara (adopted)

- Mirror game7 analysis: P0 replayed a second `Silver Capybara` while one was already on field; refresh is minor and any non-initial-deck card play feeds opponent `Zeitlind` heals. Added `not has_summon("Silver")` guards to R1 and R2 Silver Capybara play rules (matching Fierce/Lumi duplicate guards).
- 3×1000 confirmation vs current saved: mirror = 49.4%, 48.0%, 51.8% → **49.7% (1492/3000)** neutral (mirror has no Zeitlind); vs Varka PvP = 74.3%, 75.9%, 76.2% → **75.5% (2264/3000)** vs baseline ~74.2% → **+1.3 pts** (earlier single 74.1%; 4-run avg ~75.1%). 0 errors/draws. Saved policy updated; temp removed; self-test 315/315.
- **Correction**: the earlier `To the Moon` R1 change (tm1) is a no-op for deck 20 because `To the Moon` and `Stormterror's Lair` are not in this 30-card deck; its apparent 51.9% mirror was RNG noise, not a real behavior change. `Witch's Homework` guard remains valid (card is in deck 20). Dead-card rules in the policy are harmless but should not be counted as tested improvements.

## 2026-12-26 — mirror iteration: R2 lethal fast-path at enemy active HP <=3 (adopted)

- Mirror games8/9 analysis: policy spent dice on setup/draw while enemy active was low; added an R2/R3 top-priority lethal block before free setup: Memo/Superduper/Countermeasure/Capture Protocol (MA), paid Capture at enemy HP<=2, Purr at <=3, Jahoda Strike at <=2, Hidden Aces at <=3 (only when active and playable).
- 3×1000 confirmation vs saved policy (with silver guard): mirror = 50.7%, 50.7%, 52.6% → **51.3% (1540/3000)**; vs Varka PvP = 75.7%, 76.7%, 78.1% → **76.8% (2305/3000)** vs baseline ~75% (earlier single 76.7%; 4-run avg ~76.8%), 0 errors/draws. Also tested lethal in both R1+R2 (worse mirror 49.3%) and kept R2-only. Saved policy updated; temp removed; self-test 315/315.

## 2026-12-26 — mirror iteration: only one Treasure-Seeking Seelie support (adopted)

- Mirror game10 analysis: P0 played two Treasure-Seeking Seelie supports, filling support slots (Chang×2 + Seelie×2) for a marginal second clue engine; added `not has_support("Treasure-Seeking Seelie")` to R1/R2 Seelie play rules. Also tested `Lost` keeping drawn Flow/Genius before cycle: mirror 50.3%, Varka 75.6% → rejected.
- 3×1000 confirmation of Seelie guard vs current saved: mirror = 51.5%, 52.0%, 53.0% → **52.2% (1565/3000)** (earlier single 51.3%); vs Varka PvP = 78.4%, 77.3%, 78.8% → **78.2% (2345/3000)** vs baseline ~76.8% → **+1.4 pts** (4-run avg ~77.8%). 0 errors/draws. Saved policy updated; temp removed; self-test 315/315.

## 2026-12-26 — 20-iteration screenshot loop: R2 Flow-before-Seelie + R2 Toy-guard A Blessing (adopted)

- Auto-harness (1,000 games single screen, 3×1,000 confirm for promising) adopted 2 of 20 candidates; all others rejected (details `rust-sim/POLICY_LOOP_STATE.md`, raw log `rust-sim/POLICY_LOOP_LOG.md`).
- `10_r2_flow_before_seelie`: move R2 Flow Convergence before Treasure-Seeking Seelie → mirror 51.23% avg (3×1000), Varka 78.10% vs 77.43% (+0.67) → adopted.
- `19_r2_abless_toy_usage2`: R2 A Blessing with Toy Guard requires `summon_usage("Toy Guard") >= 2` → mirror 52.20% avg, Varka 77.83% vs 78.10% (-0.27 noise, within tolerance) → adopted. New Varka base ~77.83%.
- Self-test 315/315; temp policies removed.

## 2026-12-26 — loop batches 2–3 (52 more candidates): no new gains; flow-order adoption effectively neutral

- Batch 2 (28 candidates) + batch 3 (24 candidates) screened at 1,000 games each: only 1 confirm3 per batch passed screen (`swap Storm/Savage` 50.23% mirror / 78.20% Varka; `R2 switch Jahoda dice>=3` 50.57% / 77.77%) and both rejected. Near-miss confirm3 (R2 Purr before burst, R2 Sunyata early, R1 Strategize before Lost, R1 switch Jahoda dice>=2) all regressed/neutral → rejected.
- Follow-up 12×1,000 re-check of `10_r2_flow_before_seelie` (original Seelie-before-Flow order vs current): 50.15% (combined 24k mirror runs ~50.4% for original order, Varka -0.5) → adopted change is neutral/noise, kept as-is, not a strong gain.
- Details in `rust-sim/POLICY_LOOP_STATE.md` and `rust-sim/POLICY_LOOP_LOG.md`; self-test 315/315; temp files removed.

## 2026-12-26 — 20 trace-driven cycles (mirror full-trace analysis): 2 adopted

- Cycle loop: 1 mirror game (full trace) → targeted policy fix → 1,000-game screen vs saved policy and Varka PvP → 3×1,000 confirmation for promising candidates. 20 cycles → 2 adoptions, 18 rejected.
- **Adopted (R2 switch Linnea)** `switch "Linnea"` rule now requires `!can_skill("Savvy Strategy")`: lets Jahoda cast Savvy Strategy (2 Anemo + Flask + auto-switch) before switching to Linnea. 7×1,000 mirror avg ~50.1 (neutral); 4×1,000 Varka avg 79.05% vs 77.13% pre-change (+~1.9). Confirmed.
- **Adopted (Friendly Companion high-value)** R1/R2 `Friendly Companion` now only `Fierce/Lumi/Half-Tulpa/Fell` (dropped Toy Guard/Silver): 4×1,000 mirror avg 51.95% (+1.95), Varka 78.6% (neutral). Confirmed.
- Rejected after tests: Genius no hand_size guard, global fodder tuning, R2 Ultimate summon thresholds, remove unconditional Cleaning Time, free Seed Dispensary, Gambler's Earrings, Narration slot guard, general Countermeasure/Superduper conversion, generated-item tuning priority, fodder-first tuning, Friendly-protection fodder, Savvy before Strike, R2 Witch's Homework before setup, early R2 MA switch, single-ULB fodder protection. Details `rust-sim/POLICY_LOOP_LOG.md` and `rust-sim/POLICY_LOOP_STATE.md`.
- Post-session current policy vs Varka 3×1,000: 77.8/77.1/77.6 (avg 77.5); self-test 315/315; temp files removed.

## 2026-12-26 — Varka neural-net deck override + Varka mirror policy optimization

- Found Retaim v7 neural-net meta Varka deck in `decks/meta.toml` (`Columbina-Sethos-Varka (Lunar-Charged Varka)`, weight 1.5, share code `HVJST3YkJvLCe3gnJ7CB1n8NF2LwfZgPCUGBA5MQGTEwDLQQC8FAEL0RCwHR1DUdE0AA`). Our old preset 19 (Varka+Sethos+Columbina "Stream", share code `HbJSfXYPJkDC9HgQJzGAA5cQCYFwCKQTCrFBOzEZE1ERlTMgE2ExC5MQGbEyDHsQJ8AA`) was NOT identical → overrode `rust-sim/data/decks.json` preset 19 with the meta deck cards/name `Varka + Sethos + Columbina — Lunar-Charged (Retaim v7 meta)` and rebuilt release (embedded decks).
- Tooling: patched `~/retaim-v7/pybridge/retaim_bridge.py` so `DEFAULT_DECK_CODE` honors `RETAIM_DECK_CODE` env (default unchanged Linnea deck20 mirror code); patched `rust-sim/src/retaim.rs` `legal_actions` to hide Minty Meat Rolls/Northern Smoked Chicken/Lotus Flower Crisp when active character is satiated (removed 61/1000 Retaim mask-drift food errors). Remaining rare Retaim errors (~0-2/1000) only for missing prepared-skill status in simplified bridge state.
- Rewrote `policies/varka_sethos_columbina_pvp.policy` (and dummy `policies/varka_sethos_columbina.policy`) for new Lunar-Charged Varka deck watching Retaim v7 actions:
  * start Sethos → Streaming Song → free setup/food → Ancient Rite applies Electro + auto-switch Varka → Northwind Avatar > For None May Take > Windbound Execution (when no Sturm) > Favonius Bladework > Windbound fallback; food Minty/Chicken on active before NAs; Gladiator/Instructor artifact on active; Vanarana no duplicate; Knights Library late; removed old tank switch at HP<=4.
  * Varka mirror vs Retaim v7 on same new Varka deck (`--retaim-bot 1`, `--jobs 4`, 1000 games): old saved policy **22.9% P0** (770 P1 wins, 1 error); first clean baseline **44.1%**; final v2 **62.8%** then fresh **60.7%** P0 wins (0 errors both; avg **~61.8%**; 50-50 target exceeded). Seat-swapped (Retaim P0): our policy P1 **64.8%** (2 errors). Round avg ~4.2, HP finals ~[14,4].
- Self-test 315/315; policy files saved; temp policies removed. All project changes uncommitted.

## 2026-12-26 — Varka mirror continuation (watch Retaim traces, 14×1000 screening): no further policy gain; bridge/legal-actions cleanup

- Fixed `rust-sim/src/retaim.rs` `legal_actions`: switches are no longer offered while a prepared skill lock is active (`prepared_skill_name().is_none()`), eliminating the last Retaim errors (`Preparazione in corso: devi usare Four Winds' Ascension`). Rebuilt release.
- Screened further trace-driven Varka policy variants at 1000 games each vs Retaim v7 (same new deck, bot P1): Instructor early (55.7%), broad Sethos/Columbina explicit tuning (59.1%), switch Sethos for Secret Rite (61.5%), switch Columbina for Moonlit burst (61.7%), Instructor priority over Gladiator (60.3%), Library after Parametric (62.4%), broadened tuning + dead Varka cards (61.7%, self-play 51.1% neutral), mulligan keep +Parametric/Legend/Library (60.8%), Secret Rite before Ancient Rite (62.1%), Minty threshold total_dice>=2 (61.7%), remove Library play (61.0%). D1 safe tuning looked positive vs Retaim (63.2/64.1/61.3) but lost head-to-head vs saved policy (48.4% over 3×1000) → rejected.
- Saved policy unchanged (v2); post-fix clean validation vs Retaim 1000: **61.3% P0, 0 errors** (best two earlier runs 62.8%, 60.7%, avg 61.6% over 3×1000). Target 50-50 remains exceeded; local heuristic policy near plateau vs Retaim on this bridge. Self-test 315/315; temp policies removed.

## 2026-12-26 — test temporaneo: sostituzione Jahoda → Illuga nel deck 20 (scartato)

- Creato preset temporaneo `Linnea + Illuga + Hydro Tulpa — Fell OTK` (stesse 30 carte del deck 20, personaggi `1614,1612,2206`) e policy derivata da `linnea_jahoda_hydro_tulpa_otk.policy` sostituendo Jahoda con Illuga (switch/skill Illuga `Dawnbearing Songbird`/`Shadowless Reflection`/`Oathkeeper's Spear`, `Aedon`, tuning Geo).
- Confronto 6×1.000 partite policy-vs-policy (3× P0 Illuga vs P1 Jahoda + 3× P0 Jahoda vs P1 Illuga, `--duel-rounds 15`): Illuga **2828/6000 = 47,1%**, Jahoda **52,9%**; 0 errori/pareggi, round medi ~2,7. True mirror Illuga vs Illuga ~50–52% P0 (normale).
- Conclusione: Illuga non batte Jahoda nel deck 20 con questa sostituzione; preset/policy temporanei rimossi, deck 20 salvato invariato, rebuild release fatto. Self-test 315/315.

## 2026-12-26 — Linnea deck20: Countdown to the Show: 3 solo se manca MA (adottato)

- Domanda utente: Countdown vale la pena se hai già MA? Analisi policy: le 2 regole di play R1/R2 lo giocavano sempre con `can_play && hand_size<=7` senza guardia MA; molti blocchi di tuning lo scartano come fodder quando serve.
- Controllo Retaim v7 su 15 partite mirror deck20 (`--retaim-bot 1`): v7 gioca Countdown 9 volte (4 prima di MA, 5 dopo MA) e lo usa come tuning fodder 6 volte; la nostra policy lo giocava 16 volte (8 prima MA, 8 dopo MA) e lo scartava solo 2 volte → v7 è più selettivo e lo butta di più quando serve.
- A/B policy: `no Countdown se ma_equipped` = 50.3% mirror (neutro); `Countdown solo se !ma_equipped && !hand_has("Master Adventurer")` (solo come tutor/engine prima di MA) = **56.7% / 54.2% / 54.1%** vs saved su 3×1000 (media **55.0%**, 0 errori), vs Varka PvP 88.1/87.4/87.1 vs saved 89.5/87.2/87.0 (neutro). Adottato: 2 regole di play R1/R2 ora richiedono `not ma_equipped && not hand_has("Master Adventurer")`; Countdown resta fodder di tuning.
- Self-test 315/315.

## 2026-12-26 — torneo tutti i deck Linnea della repo vs Retaim v7

- Metodo: ogni preset Linnea di `data/decks.json` con la propria policy dedicata come P0 vs Retaim v7 (default deck code J6Hi = deck 20 Linnea+Jahoda+Hydro Tulpa) come P1, 1000 partite per deck, 15 round, `--jobs 4`, 0 errori/pareggi in tutti i 22 matchup.
- Risultati P0 (deck Linnea vs v7): **#20 Linnea + Jahoda + Hydro Tulpa — Fell OTK 44.9%** (netto vincitore); poi #8 Furina+Illuga NEW 27.6%, #7 Amber+Xiangling 27.5%, #21 Fell Draw 27.1%, #22 Fell Draw+Lotus 26.1%, #9 Illuga+Mavuika 16.1%, #0 Furina+Jahoda MA 11.5%, #1 Albedo 9.7%, #17 Jahoda+Mualani 9.3%, #5 Hydro Tulpa+Columbina 7.9%, #18 Silver OTK 7.1%, #13 Hydro Tulpa+Jahoda 6.2%, #2 Furina+Columbina 5.3%, #6 Mavuika+Furina 4.1%, #16 Columbina+Mualani 3.5%, #15 Pot of Greed 2.7%, #4 Eula+Freminet 2.4%, #12 Fell Dragon 2.3%, #10 Jahoda+Mavuika 1.7%, #3 Columbina+Fischl 1.2%, #14 Klee MA 0.9%, #11 Klee no MA 0.7%.
- Conclusione: il deck 20 (Linnea+Jahoda+Hydro Tulpa Fell OTK) è il più forte della repo contro v7; nessun altro deck Linnea supera il 28%. Temp script/results rimossi.

## 2026-12-26 — CORREZIONE: torneo v7 vs v7 dei veri deck Linnea del repo Retaim v7

- Precisazione utente: non i nostri preset+policy contro v7, ma i deck Linnea del repo Retaim v7 con **v7 vs v7** entrambi i seat. Estratti 29 deck unici con personaggio Linnea (shareId 638) dai pool Retaim v7 (`community.toml` 9, `meta.toml` 2, `live_meta.toml` 18) decodificando gli share code; esclusi i 125 trovati per errore prima (erano Sethos shareId 469).
- Metodo: `~/retaim-v7/retaim-ai arena` nativo Metal f16, policy raw 0-sim (stesso comportamento del nostro bridge con `--search-sims 0`), checkpoint v7.0 uguale su A e B, deck A = candidato, deck B = riferimento deck20 `J6Hi...`, 1000 partite per candidato (500 coppie, seat swap, seed 42, paired), 0 errori.
- Classifica top (score A vs deck20): **1. 莉邪-4 (Linnea-Lyney-Illuga) 53.20%** (Wilson [50.10,56.27], McNemar p=0.0488) — **migliore**; 2. LiveMeta-168 (Illuga-Linnea-HydroTulpa) 52.40% (Wilson 49.30–55.48, p=0.155); 3. Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3) 51.60%; 4. LiveMeta-139 (Mavuika-Illuga-Linnea) 50.60%; 5. [v7.3] 3. 邪龙OTK7.1 = deck20 riferimento 50.10%; 6. 莉邪-5 (Linnea-Illuga-Mavuika) 49.70%; 7. LiveMeta-128 49.20%; 8. LiveMeta-096 48.10%; 9. [v7.3] 1. 林莉叶 47.00%; 10. LiveMeta-136 46.20%. Resto sotto 45%; peggiori LiveMeta-123 7.2% e LiveMeta-113 6.0%.
- Conclusione: il deck Linnea più forte nel pool v7 vs v7 è **莉邪-4 (Linnea-Lyney-Illuga)** share code `KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB`; top 4 sono vicini (CI ±3%), solo il #1 supera il 50% con p<0.05 McNemar. Il deck20 addestrato di v7 si conferma ~50% in mirror (50.10%), sopra la maggioranza degli altri Linnea. Temp scripts/pools rimossi.

## 2026-12-26 — conferma 5000 partite top 5 deck Linnea v7 vs v7 (vs deck20)

- Arena nativa Metal f16, v7.0 vs v7.0 (raw 0-sim), deck A = candidato vs deck B = deck20 `J6Hi...`, 5000 partite per candidato, seed 42, seats scambiati, 0 errori:
  1. **莉邪-4 (Linnea-Lyney-Illuga)** `KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB`: **54.64%** (2732W-2268L, Wilson [53.26,56.02], McNemar p<0.0001) — confermato migliore.
  2. **LiveMeta-168 (Illuga-Linnea-HydroTulpa)** `J/LiRQsgJjHSuh0nGPCi9DIJI3CC2WogD2JABMokG3GiigMgJkKgR8ojJCJQBtknJyAA`: **53.14%** (Wilson [51.75,54.52], p<0.0001) — chiaramente sopra 50.
  3. Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3): **49.98%** (p=1.0; il 51.6% a 1k era rumore).
  4. LiveMeta-139 (Mavuika-Illuga-Linnea): **50.46%** (p=0.54).
  5. `[v7.3] 3. 邪龙OTK7.1` = deck20 riferimento: **50.06%** (p=0.90, sanity mirror).
- Conclusione: due deck Linnea battono davvero il deck20 sotto v7: 莉邪-4 (Linnea-Lyney-Illuga) e LiveMeta-168 (Illuga-Linnea-HydroTulpa); il #1 è avanti di ~1.5 punti sul #2 (CI parzialmente sovrapposti, non ancora test diretto H2H). Temp script/toml rimossi; self-test 315/315.

## 2026-12-26 — testa a testa top 3 deck Linnea v7 vs v7 (5000 partite per coppia)

- Arena nativa Metal f16, v7.0 vs v7.0 (raw 0-sim), deck A vs deck B con seat scambiati e seed 42, 5000 partite per coppia, 0 errori:
  - **LiveMeta-168 (Illuga-Linnea-HydroTulpa) batte 莉邪-4 (Linnea-Lyney-Illuga)**: 3015-1985 = **60.30%** per LiveMeta-168 (Wilson A per 莉邪-4 [38.35,41.06], McNemar p<0.0001).
  - **莉邪-4 batte Mavuika-Illuga-Linnea (Evil Dragon OTK v7.3)**: 2577-2423 = **51.54%** (p=0.0304).
  - **LiveMeta-168 batte Mavuika-Illuga-Linnea**: 2706-2294 = **54.12%** (p<0.0001).
- Round-robin top3: **LiveMeta-168 2-0 (migliore in H2H)**; 莉邪-4 1-1; Mavuika-Illuga-Linnea 0-2. Nota: il ranking vs deck20 non è transitivo — 莉邪-4 aveva il miglior score vs deck20 (54.64%) ma perde 40-60 contro LiveMeta-168; LiveMeta-168 è il vincitore H2H e comunque 53.14% vs deck20. Temp script/toml rimossi; self-test 315/315.

## 2026-12-26 — Review gameLog (32): TechAle deck20 vs bot #2🔥1莉叶林v7final (Linnea+Illuga+Lyney)

- P0 TechAle (deck20 manuale) perde R2 contro bot live `#2🔥1莉叶林v7final` (Linnea+Illuga+Lyney, Lava Blessing/Conclusive Ovation/In the Name of Extreme/Sunyata/Narz/Hall→Blubberbeast). P0 R1 buono: Chang/Strategize/MA+Capture/Capture/A Blessing Half/Narz/Narration/Memo/switch Jahoda/Lumi/Silver.
- Errori chiave: (1) P0 R1 step25 **Narration Footnotes** regala Toy Guard a bot che lo cattura (step38) → **Fierce Companion**; R2 bot chiude con Fierce+Friendly+Lumi (step49-52) su Linnea 8 HP. (2) R2 step42 Witch's Homework inutile con MA già equipaggiato (pesca Flow ma non lo gioca). (3) step44 switch Jahoda→Hydro Tulpa e step48 Hydro Tulpa→Linnea: 2 dadi + passaggi turno senza attaccare; secondo switch passa turno al bot. (4) zero pressione R2: Flow Convergence appena pescata non giocata, nessun danno a P1 (resta ~5 HP).
- Lezione: contro bot con Linnea/Capture evitare Narration se non puoi catturare subito il Toy Guard (altrimenti nutre Fierce/Friendly); in R2 non spendere dadi in Witch/switch a vuoto, giocare Flow/danno o chiudere. Nessuna modifica policy applicata (partita manuale).
## 2026-12-29 — Retaim v9.0.0 verificata vs v7 locale

- Release ufficiale v9.0.0 (27/12/2026) + pesi `weights/v9.0-gi7.3-bw-d384-l8-final-2157m` (`pt_bw_v9_deep_l8_final.ema.safetensors`). Arch v9-Deep: 13.02M params (v7: 9.32M), L=8 vs L=6, schema v9.0 2448-dim / GLOBAL_FEAT 144 (v7 2436/132), 2.16B step totali (v7 1.32B), STATIC_SEM_V3, DECK_LEGAL flags, mps_prior_v2. Binario v9 non carica checkpoint v7 (schema-breaking).
- Installato in `~/retaim-v9` (`retaim-ai` Metal + checkpoint). Patch `~/retaim-v7/pybridge/retaim_bridge.py`: env `RETAIM_ROOT`, `RETAIM_BIN`, `RETAIM_CKPT` per testare v9 col bridge (default resta v7). Bridge compatibile col protocollo v9 (0 errori nei batch locali).
- Benchmark ufficiali v9 vs v7 (576g paired-mirror): meta raw 70.31% (+149.8 Elo), live_meta raw 55.47% (+38.2 Elo), live_meta 4w×16s+mps_prior 57.03% (+49.2), community raw 52.34% (+16.3).
- Test locale (nostra policy P0 vs bot P1, stesso deck, 1000 partite, 0 errori): Varka Lunar deck19 nostra policy vince 61.3% vs v7 → 57.0% vs v9 (v9 +4.3 pts); Linnea deck20 nostra policy vince 45.9% vs v7 → 42.4% vs v9 (v9 +3.5 pts). Bridge locale semplificato quindi stima conservativa; v9 più lento nel bridge (Varka 1000 game ~77s vs ~55s v7).
## 2026-12-29 — Torneo deck Linnea con Retaim v9 (29 deck, 1000 partite ciascuno)

- Estratti dal repo `piovium/retaim-invokation` tag `v9.0.0`: **29 deck unici con Linnea**, stessi share code del pool v7 (nessun nuovo codice Linnea).
- Test v9 vs v9 (checkpoint `~/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors`, arena Metal FP16, raw 0-sim, seed 42, paired-mirror, 0 errori) vs deck20 di riferimento. 1000 partite per deck.
- Top 5: **LiveMeta-096** (Jahoda/Linnea/Furina) **57.8%**; **莉邪-4** (Linnea/Lyney/Illuga) **57.2%**; **LiveMeta-168** (Linnea/Hydro Tulpa/Illuga) **56.2%**; **`[v7.3] 1. 林莉叶`** (Linnea/Illuga/Lyney) **53.1%**; **LiveMeta-139** (Linnea/Illuga/Mavuika) **52.2%**. Top3 entro CI reciproco → conferma 5k/H2H non ancora fatta.
- Deck20 riferimento 49.6% con v9. Confronto v7→v9 (1000): LiveMeta-096 48.1→57.8 (+9.7), 莉邪-4 53.2→57.2 (+4.0), LiveMeta-168 52.4→56.2 (+3.8), Mavuika 51.6→52.0, LiveMeta-139 50.6→52.2.
- Variante utente LiveMeta-096: −1 Skyward Harp, +1 Witch's Homework (2x) → code `JlISOH4NFpDC2R0YJKJwavQnEPIyKgYJEHIyRwYbIKJCAwMmJKFQivQMG6KifwQMJKAA`; test v9 1000 vs deck20 = **55.60%** (556W-444L, Wilson [52.50; 58.65], p=0.0004) vs originale 57.8% (−2.2 pt, rumore).
- Dettagli e tabella completa 29 deck in `genshin-tcg/V9_LINNEA_TOURNAMENT.md`. Deck extra su richiesta `J0Dh/GwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA` (Linnea/Furina/Illuga): 42.80% vs deck20 (1000 partite v9, 0 errori, Wilson [39.77;45.89], p<0.0001). Temp file di benchmark rimossi.

## 2026-12-29 — Policy per top 3 deck Linnea v9 (preset 23/24/25)

- Aggiunti preset `rust-sim/data/decks.json` 23/24/25 con i deck esatti del torneo v9: #1 LiveMeta-096 (Jahoda/Linnea/Furina), #2 莉邪-4 (Linnea/Lyney/Illuga), #3 LiveMeta-168 (Linnea/HydroTulpa/Illuga); release rebuild, self-test 330/330.
- Create policy dedicate (subagent paralleli, solo file policy toccati): `policies/linnea_furina_jahoda_livemeta096.policy` (deck "LiveMeta-096"), `policies/linnea_lyney_illuga_xie4.policy` (deck "莉邪-4"), `policies/linnea_illuga_hydro_tulpa_livemeta168.policy` (deck "LiveMeta-168").
- Test 1000 partite, 0 errori/pareggi: LiveMeta-096 mirror 52.3% P0 / vs Varka PvP 67.7%; 莉邪-4 mirror 48.5% P0 / vs Varka PvP 72.5% (dummy dmg 135.5); LiveMeta-168 mirror 48.8% P0 / vs Varka PvP 77.4%.
- Limitazioni note: Skyward Harp, Koholasaurus e Tideseal Stone non hanno effetto automatizzato nel motore locale (trattate da fodder/supporto); Lyney senza Conclusive Ovation usa kit base + Gladiator. Outcome single 1k screen.
- Benchmark diretto policy P0 vs Retaim v9 P1 stesso deck (1000 partite, `--retaim-bot 1 --jobs 4`): LiveMeta-096 **14.3% P0 / 85.7% v9** (0 errori, R 3.69, HP [1.2,12.1]); LiveMeta-168 **34.4% P0 / 65.6% v9** (0 errori, R 2.77, HP [2.6,5.8]); 莉邪-4 matchup **invalido: 973/1000 errori** per `Covenant of Rock` (bridge/engine legal mismatch, bot la gioca con dadi >0). Rispetto a deck20 policy ~42.4% vs v9: le policy heuristiche top3 NON sono forti quanto v9 (gap enorme; deck2 da fixare).

## 2026-12-29 — Skyward Harp implementata nel motore locale

- Aggiunto effetto in `rust-sim/src/engine.rs`: +1 DMG passivo al personaggio equipaggiato; +1 DMG aggiuntivo ai Normal Attack una volta per round (status `skyward_harp_used`, reset in `reset_round_flags`); messaggio equip in `effects.rs`.
- Self-test aggiunti in `src/cli.rs`: equip su Linnea bow, primo NA 2→4 (arma +1 + harp +1), secondo NA stesso round 2→3 (solo +1 arma). Self-test **333/333**; release rebuilt. La policy 096 non è stata modificata (tratta ancora la carta come fodder finché non si aggiunge/testa una regola di play).

## 2026-12-29 — LiveMeta-096: sostituita Skyward Harp con 2ª Genius's Upgrade Technique

- Test arena Retaim v9 (1000 g, seed 42, vs deck20) sostituendo Skyward Harp: Genius×2 **61.9%** (+4.1 vs 57.8% originale), Narzissenkreuz Adventure 61.4%, Gambler×2 61.2%, Bestest Travel Companion 59.4%; Witch×2 55.3% (già scartata). Scelta **Genius×2** (miglior score, e la policy 096 già gioca Genius).
- Aggiornato preset 23 in `rust-sim/data/decks.json` (`311203`→`332060`), release rebuilt, self-test 333/333. Nuovo share code `JlISOH4NFpDC2R0YJKJwavQnEPIyKgYJEHIyRwYbIKJCAwMjJIFQivQMG6KifwQMJKAA`.
- Test locale policy 096 col nuovo deck vs Retaim v9 (1000 g, 0 errori): 43.5% (in linea/rumore col baseline ~44%, mentre il deck in arena v9 sale 57.8→61.9).

## 2026-12-30 — LiveMeta-096: ricerca combinazioni (Witch + Narz + Changing)

- Test arena v9 (1000 g, seed42, vs deck20) partendo dalla combo -Skyward +2ª Genius (61.9%): aggiunta Witch's Homework rimuovendo via via Narz 62.9, 1 Cleaning 62.9, 1 Countdown 61.6, 1 Legend 61.5, 1 Ultimate 63.7, 1 Narration 64.7, 1 Strategize 65.3 (ma H2H scarso), 1 Gambler 65.3 (miglior H2H).
- Scelta finale: **−Skyward Harp, +2ª Genius, −An Adventure Through the Morning Mist, −Gambler's Earrings, +The Narzissenkreuz Adventure, +Changing Shifts, Witch's Homework mantenuta**; share code `JlISOH4NFpDC2R0YJKJwf/QkEHEyugYgEDIyOAYYIKBCygMnJPBQyvQhG+Ci8gQmJKAA`.
- Risultati: vs deck20 65.3% (Wilson [62.3,68.2]); H2H vs 096_genius 53.1%; H2H vs base noWitch (Narz+Changing) 52.4%; vs meta Varka 83.6%; vs meta Columbina 92.3%.
- Policy 096 aggiornata con play rule Narz + Changing; preservate regole Witch; test locale vs Retaim v9: **45.2%** (1000 g, 0 errori), in linea/meglio del ~43-44% precedente; self-test 333/333. Preset 23 aggiornato in decks.json.

# Memory / State — Genshin TCG work
- **Risultati completi torneo Retaim v7 Linnea (29 deck, top5 5k, round-robin top3 H2H)**: salvati in `V7_LINNEA_TOURNAMENT.md` (vincitore H2H LiveMeta-168 Illuga+Linnea+Hydro Tulpa; miglior score vs deck20 莉邪-4 Linnea+Lyney+Illuga; l'utente tiene Jahoda+Hydro Tulpa per divertimento).

Persistent state for resuming after context compaction. All knowledge files are
in `/Users/alessandrocondello/WebstormProjects/foundryWar/genshin-tcg/`.

## Current objective / next step

- **Phase 1 done (character combinations, local-only subagents):** see
  summary below.
- **Next step:** build/evaluate 30-card action decks for the chosen
  character combos (Linnea + 2), with R1 Master Adventurer consistency +
  max damage by end of Round 2 (through End Phase of 2nd round).
- User speaks Italian; knowledge-base files are in **English only**.

## Phase 1 findings — Linnea character combos (local files only)

- **No deterministic named tutor for Master Adventurer.** Best R1 access:
  - 52.4% natural 2× MA + full mulligan.
  - 96.6% with 8-card package: 2× MA + 2× Witch's Homework + 2× Stormterror's
    Lair + 2× To the Moon (only MA Talent, only Lair Location; no Arcane).
  - 97.9% with 10-card package adding 1× In Every House a Stove + 1 other
    Talent (2 distinct Talents → Stove draws 1; pair with tutors).
  - ~99%+ adding Strategize/Countdown:3/An Adventure Through the Morning Mist.
  - Furina/Jahoda/Escoffier only add battle-start hand cards (Lost Legacies
    draw 5→6→7; tuning fodder), not direct MA draw odds.
- **Token data gaps in local files:** Silver Capybara / Lumi strike /
  Seeds of Deceit / Aedon have no cost field; Moondrift Harmony/Moondrift
  keyword text empty; Cost Reduction magnitude empty; free immediate
  Capture Protocol discount timing, R2 Summon DMG Increase trigger, and
  Friendly/Fierce Usage-check timing are not fully specified locally.
  High-ceiling numbers below depend on assumptions (tokens 0-1 cost, etc.).
- **Top ceilings reported (high-roll, specific openers):**
  - Eula + Freminet 40 (14 R1 + 26 R2; ceiling 45) with MA + 2× Feasting +
    2× Woven Ice; Freminet fallback 39.
  - Furina + Columbina 34 with 2× Woven Waters (28 without).
  - Nefer + Xingqiu 28 core / 34 with 2× Feasting + Sashimi/Heavy;
    Nefer + Yelan 33 / 36.
  - Columbina + Flins 31 base / 35 with Silver / 37 with buffs;
    Columbina + Nefer 30 / 32 / 36; Columbina + Fischl 30 / 33.
  - Illuga + Columbina or Albedo 27; Furina + Jahoda 27 with Aqua (23
    without) + 96.6-97.9% R1 MA access; Furina + Illuga 27/28.
- **Documented / no-unknown-token lines:** Yanfei + Diluc 20 base / 23-24 /
  26 ceiling (Pilgrimage + Woven Flames + Heavy/Guoba); Faruzan + Dvalin/
  Jahoda 18-19 (21 conditional); Cyno/Razor + Raiden 16-24; Xiangling+Eula
  Melt 26; Collei+Emilie/Tighnari 28/30.
- **Hybrid candidates to quantify next:** Furina + Albedo (2 Geo Woven Stone,
  Furina extra hand card, Albedo 2 Talents → Stove D=4).

## New / important cards learned (Rust simulator session)

- **"Revelrous Beats"** (`332055`, share ID `519`, 2 Unaligned Standard Event):
  **Draw 2 cards. Then if your hand has more than 1 Weapon card, create 1 Omni
  Element; if it has more than 1 Artifact card, create 1 Omni Element** (max 2
  Omni). Counts are evaluated **after** drawing; only cards tagged Weapon/Artifact
  count (Master Adventurer is a Talent, not an Artifact). This was a missing
  draw+Omni engine piece — keep it in mind as a candidate for artifact/weapon-heavy
  decks (e.g. 2× Shadow of the Sand King, Flowing Rings, Boar/Lyresong shells).
  Implemented in `rust-sim/src/effects.rs`; card data/docs already present in
  `data/cards.json`, `md/standard-event-cards.md`.
- **Quick Knit** (`332012`, share ID `252`, 1 Matching Standard Event):
  **Choose one friendly Summon and grant it +1 Usage.** Implemented with
  auto-target choosing the highest-value friendly summon (Fierce Companion >
  Fell Dragon > Lumi Super > Guoba/Pyronado > ...). In the 2-round simulator it
  only adds damage if used in **R1** on a **usage-1** summon (Fierce, Lumi
  Super/Standard, Fell) so it survives to trigger again at R2 End Phase;
  usage-2 summons already trigger in both rounds. Prefer playing it late in R1
  with spare dice, not before core actions.
- **Kachina** (`1610`, Geo Polearm Natlan, HP 10, Energy 3) — full kit implemented
  and self-tested:
  - Skill `Go, Go Turbo Twirly!` (2 Geo): attach **Turbo Twirly** to self (technique
    slot), enter Nightsoul's Blessing, gain 2 Nightsoul points; cannot be used again
    while Nightsoul's Blessing is active.
  - Technique **Twirly Twirly Bam Bam** (1 Geo, requires Turbo Twirly + Nightsoul > 0):
    consume 1 Nightsoul, 2 Geo DMG + 1 Piercing to next opposing standby (3 Geo + 2
    Piercing if Turbo Drill Field active; consumes 1 field charge). Single dummy only
    takes the Geo part.
  - Switching Kachina out with Nightsoul > 0 consumes 1 Nightsoul and summons
    **Turbo Twirly: Let It Rip** (usage 1; End Phase 1 Geo, or 2 Geo with field; plus
    Piercing to standby). At 0 Nightsoul, Turbo Twirly is discarded and Nightsoul's
    Blessing ends. Note Linnea's Summon DMG Increase adds +1 when Let It Rip enters.
  - Burst `Time to Get Serious!` (3 Geo + 3 Energy): 3 Geo DMG + **Turbo Drill Field**
    (usage 3; Turbo Twirly Geo/Piercing +1, consumes 1 usage per trigger; persists
    through End Phase until used).
  - Talent **Night Realm's Gift: Heart of Unity** (`216101`): draw 1 once/round when
    Turbo Twirly or Let It Rip triggers.
- **King's Squire** (`311206`, Bow weapon, 3 Matching): equipped character deals +1
  DMG on all Character-source damage (Linnea captures/burst/normal); when played, next
  Talent card or Elemental Skill this round costs 2 fewer Elemental Dice.
- **Other interesting cards from the Kachina deck (now implemented)**:
  - **Heart of Khvarena's Brilliance** (0-cost Artifact): after the equipped active
    character takes DMG, draw 1 once/round. Enemy **Toy Guard** from Narration Footnotes
    hits your active character at End Phase, so this reliably draws 1/round on active
    Linnea; replacing it with Shadow also triggers The Boar Princess (+1 Omni).
  - **Gambler's Earrings** (1 Matching Artifact): after an opposing character is
    defeated, if attached character is active create 2 Omni (max 3/match). Inert vs the
    100 HP dummy in 2 rounds, but real-game strong.
  - **Quick Knit + Kachina Let It Rip**: Let It Rip usage 1 -> Quick Knit makes it 2,
    triggering in both R1 and R2 End Phase; Linnea Summon DMG Increase adds +1 when Let
    It Rip enters and Turbo Drill Field adds +1 (and +1 Piercing). Good 1-die extra
    damage engine when Kachina is active.
  - **Artifact-density package**: Heart/Gambler/Shadow + Boar/Lyresong + Revelrous Beats
    has natural synergy (Revelrous draws 2 + Omni if >1 Artifact in hand after draw;
    Boar +1 Omni on artifact replacement; Lyresong bounces Shadow for cheap repeated draw)
    though sequencing is dice-hungry in the 2-round sim.
- **Arlecchino kit (`1314`)** implemented and tested: Bond of Life status, Blood-Debt
  Directive (enemy side, 3 uses; damage to enemy adds Bond2 to enemy target and our
  Arlecchino), Invitation to a Beheading (2 Physical, consumes target Bond up to3 for
  +DMG, becomes Pyro with own Bond), All Is Ash (2 Pyro + directive), Balemoon Rising
  (4 Pyro, consumes own Bond to heal per stack), All Reprisals talent (+3 Bond, consume
  1 to negate1 DMG). Enemy Bond tracked in `State.enemy_bond_of_life`.
- **Related cards implemented**: Vortex Vanquisher, Tenacity of the Millelith, Opera
  Epiclese, Tada! through friendly damage helper, Art of Sleepy Meditation, Lotus Flower
  Crisp. External Linnea + Arlecchino + Illuga (Lava Pyro/Geo) result ~13.48 mean
  (median14, P10 8, P90 17, max25, 20k); many dead/fodder cards vs dummy; policy rewards:
  Lumi on Pyro aura for Crystallize -> Turnfire; Invitation after Blood-Debt Bond;
  branch second Countermeasure on dice; tune dead cards to Pyro; Vortex with shield.
  Self-tests 158/158 final (14 presets; at Dehya test time 137/137 after cleanup,
  140/140 with temp preset).
- **Dehya kit** (`1309`) implemented and tested: Molten Inferno (3 Pyro -> Fiery
  Sanctum Field usage 3, End Phase 1 Pyro; if field exists first 1 Pyro then refresh),
  Leonine Bite (3 Pyro + prepare Incineration Drive synthetic skill 3 Pyro), Sandstorm
  Assault (2 Physical), Fiery Sanctum protection (-1 DMG to active non-Dehya once/round
  if field exists; Dehya 1 Piercing if HP>=7), Nightingale's Song Geo +1/consumed stack,
  Elk every 2 consumed stacks -> Aedon, End of the Line fishing stacks, Song of Days
  Past, Eye of Ibni-Belum, Seymour, Rainbow Macarons, Puff Pops, Fell Dragon match-long
  support/summon discard counters, and Lava Blessing roll-phase dice fix (auto support
  name mismatch). External Linnea + Illuga + Dehya deck result **19.44 mean** (median
  21, P10 12, P90 23, max 31, MA R1 84.6%, 30k; ~19.4 over 60k): start Dehya Molten R1
  to set Pyro aura at End Phase -> Linnea MA/Capture R1; R2 Memo/Illuga/Aedon Geo hit
  triggers Pyro Crystallize -> Turnfire (+1 Pyro/Geo 3/round with Enduring shield);
  mulligan keep only MA + Woven Stone + Elk; EOL not played (fodder), Song/Rainbow/Puff
  inert fodder. Temp preset removed; 14 presets clean.
- **Linnea + Hydro Tulpa + Cryo Hypostasis** (share code tested, temp preset
  removed): refined **19.43 mean** (median19, P10 14, P90 24, max36, MA R1 73.0%, actions 19.4, 30k) after card-iteration pass: Lumi conversion via Countermeasure first, Silver played last, duplicate Silver/Lair/Narration fallback tuning. Old baseline 18.87. Implemented
  Cryo Hypostasis kit, Sternfrost Prism, Flow Convergence (declare-end Tulpa -2
  Piercing + independent Half-Tulpa, standby equip), People of the Springs, Maiden's
  Fading Beauty, Mystique Soup adaptive pick, smart Friendly Companion targeting;
  fixed multiple independent Half-Tulpa kinds, Capture Protocol usage-before-consume
  mapping (2->Friendly,1->Fierce), Surfing enemy Toy through damage pipeline, A
  Blessing target heuristic. Key policy: People of the Springs implemented but not
  played in 2-round sim (extends Silver/Fell beyond horizon, -0.5/0.6 if played);
  Narration/Flow/Fell/MA/Blessing/Lair/Soup positive; Silver late for Ferocity;
  tune dead cards to Geo/Hydro. Self-tests 158/158 final.
- **Escoffier full kit** (`1115`, Cryo Polearm Fontaine, HP 10, Energy 2) implemented:
  passive creates All-Spectrum Multi-Use Cooking Mek support (usage 2; on any Cryo-related
  reaction creates random Gilded Hall / Autumn Frost / Wavekissed Sands / Verdant Gift;
  discard at usage 0 triggers Fell Dragon +1 Usage); skill Low-Temperature Cooking
  (3 Cryo, 1 Cryo DMG + Cooking Mek: Cold Storage Mode summon usage 2 EP 1 Cryo);
  burst Scoring Cuts (1 Cryo + heal all 2); normal 2 Physical. Food tokens implemented.
- **Streaming Song** (`330015`, Arcane Legend) implemented: needs 3 different elemental
  characters; play converts 3 dice to Omni; each Roll Phase rolls 3 Omni; on Elemental
  Reaction +1 DMG (3/round) and heal most injured 1 (3/round). Self-tested.
- **Silver and Melus** (`322023`) support implemented: records distinct elemental DMG
  types on opponent (max 4); End Phase if ≥3 discard, draw points (3) and trigger Fell
  Dragon +1 Usage.
- **Lyney kit** (`1310`) implemented: Prop Arrow, Bewildering Lights (Prop Surplus
  +dmg/heal), Miracle Parade, **Conclusive Ovation** (+2 to Lyney/Hat vs Pyro-affected,
  1/round, immediate Prop Arrow), **Grin-Malkin Hat** summon (EP 1 Pyro, usage stacks
  up to 2), **Gladiator's Triumphus** (Normal Attack -1 die if hand<=2, once/round),
  **The Other Side of the Frostmoon** (random CR on play + each Action Phase).
- **External Linnea + Hydro Tulpa + Lyney deck tested**: best arcane option = **Streaming
  Song 18.76** (25k: median 18, P10 14, P90 23; Frostmoon 14.51, Lost 14.49) (vs Lost Legacies ~14.6, Frostmoon base ~14.5). Gladiator/Changing
  Shifts neutral (~18.5-18.6) in 2-round dummy: Gladiator discount works (Prop Arrow 2
  dice when hand<=2) but hand management overcomplicates; Changing Shifts needs switches
  and starting Lyney rarely switches; removing Tideseal hurts Sunyata/Fell. Recommended:
  Streaming Song in place of Frostmoon, optionally Gladiator over inert Gambler's
  Earrings. Self-tests now 109/109 after cleanup.
- **External Linnea + Escoffier + Hydro Tulpa deck tested**: 20.33 mean (median 20, P10
  16, P90 26, max 37, MA R1 41.5%, 20k games). Gameplan: if MA drawn use it; else 2x
  Countermeasure → Superduper Lumi; Streaming Song; switch Escoffier → Low-Temp Cooking
  (Cooking Mek) → Lumi Superduper; summons/reactions (Streaming Song bonus), Hydro Tulpa
  Branching Flow spawns Half-Tulpas; Fell Dragon gains from support/summon discards;
  Silver and Melus draws at End Phase; Hydro Tulpa Storm Surge triggers a summon EP. Many
  cards in list are inert vs dummy (Tideseal, I'd Rather, Hot Spring, Mystique Soup,
  Chang) used as tuning fodder. Key new strategy lessons: 2x Countermeasure (4) +
  Streaming Song (2) + Escoffier skill (3) = 9 dice > 8 base; without Narration+Blessing
  or Legend of Vennessa extra die, do 1 Countermeasure + skill instead (best policy
  branches). Lumi events playable from Linnea; only switch for Escoffier when >=3 dice
  available after free switch (or >=4 paid). In R2 Linnea-first then Storm Surge/Escoffier
  beat Escoffier-skill-first. Self-tests now 103/103 after cleanup.
- **External Linnea + Kachina + Illuga (3 Geo) deck tested**: ~16.7 mean (median 17,
  P10 11, P90 23, max 35, MA R1 ~81.4%, 20k games). Kachina is valuable in deck
  composition because Kachina + Illuga are duplicate Polearm and Linnea + Illuga are
  duplicate Nod-Krai faction, so **Narzissenkreuz Adventure** draws 1 + advances
  Tonatiuh (and all-Geo duplicate heals 1). Kachina's active Turbo Twirly line competes
  with Linnea's MA/Capture dice; best policy keeps Linnea active and only uses Kachina
  as spare-dice fallback. Self-test now 94/94.
- **External share-code note**: codes can occasionally be pasted with extra
  trailing base64 characters; official format is 51 decoded bytes (68 chars)
  with a `last` offset byte. A provided 70-char code decoded to a valid deck
  after removing trailing `Qd`.
- **External Linnea + Furina + Illuga variants tested (~15k–20k games each)**:
  - Variant A: 2 MA / 2 Narration / 2 Blessing / 2 Lyresong / Boar / etc. →
    ~21.3 mean (median 22, P10 15, P90 28, max 40; MA R1 ~66%).
  - Variant B: −Vennessa, −Power of Research, −Sing Your Heart Out, +Quick
    Knit, +2 Revelrous Beats → ~21.2–21.4 (MA R1 ~71–72%).
  - Both are ~2 below preset deck 8 (Linnea + Furina + Illuga, ~23.2), which
    has stronger MA tutors (Witch's Homework / Stormterror's Lair / To the Moon).
  - Details in `strategy.md` sections 3.9, 3.11, 4.

## Agreed assumptions (rules & context)

- **Elemental Transfiguration cards: max 1 copy per card in deck** (2 copies are illegal; user ruling). Fixed in `rules.md` and deck lists.
- **Emperor of Fire and Iron**: starts combat with **3 Armored Crab Carapace stacks** (user ruling overrides local text's 5). Its Carapace/shield conversion is **only for Emperor himself**; Buster Blaze/Searing Blast bonuses apply only to his own attacks.

- **Format:** single PvP match (3 character cards + 30 action cards), no
  collection limits.
- **Rules:** official 7.3 rules, no tournament errata / house rules.
- **Authoritative sources for rulings:** card texts (7.3.50) + `rules.md`.
- **Enemy/monster cards:** excluded from dataset and Markdown files on purpose.
- **Removed as useless from Markdown cards:** Flavor, Title, Source, Character
  origin line (`Character: Name (ID..., rarity)`), ID, Share ID.
- **Subagents:** available to the assistant (`explore`, `general`), run in
  background with fresh context, can be used for parallel analysis.
- **Subagent data policy (user requirement):** subagents must use **only local
  files** under `genshin-tcg/` (`md/`, `rules.md`, `linnea.md`, `cards.json`,
  `nanoka-7.3.50-en.json`) — **no websearch/webfetch/browser/online sources and
  no parametric memory** for card facts. Every fact must be cited to a local
  file. Token/status details are in `nanoka-7.3.50-en.json` (cards/keywords/
  cardIndex), not all in `md/`.

## Files

- `README.md` — project/data overview (English).
- `rules.md` — **rules reference** (English), sources Fandom / HoYoWiki /
  Bilibili wiki. Includes phases, deckbuilding, card types, costs, reactions,
  resolution order, checklist. User-emphasized rules are in it:
  - **Arcane Legend:** max 1 played per player per match; always in starting
    hand (5 arcane legends in deck → 5-card starting hand; if more, random
    selection). Deckbuilding: 1 copy per Arcane Legend card.
  - **Elemental Transfiguration:** requires **exactly** the two specified
    elements and **no other elements** on the team (e.g. Superconduct Blessing
    = at least 1 Cryo + 1 Electro, zero other elements).
- `cards.json` — raw ordered dataset: **643 cards** (149 characterCards + 494
  actionCards) × `en`, `it`, `zh`; no enemyCards. From genshin-builds /
  `dvaJi/genshin-data` commit `90786ed3c1d7d20b015c5c22928bb1cc41566e63`
  (game 7.3). Raw skill text may still have `?` placeholders.
- `nanoka-7.3.50-en.json` — resolved Nanoka CC data (642 cards + keyword/card
  index) used to replace `?`/placeholders with real numbers/names.
- `fetch-cards.mjs` — sparse-clones dvaJi/genshin-data, rebuilds `cards.json`.
- `fetch-nanoka.mjs` — downloads Nanoka 7.3.50 resolved card JSONs.
- `organize-cards.mjs` — regenerates `md/` from `cards.json` + Nanoka cache.
  **Warning:** it deletes/recreates `genshin-tcg/md/`; do not put manual files
  inside `md/` (rules.md and linnea.md live in `genshin-tcg/` root).
- `linnea.md` / `linnea.pdf` — resolved English reference for Linnea (1614),
  Lumi tokens (Lumi Unleashes an Impressive Strike! / Super-duper; Super Power
  Form / Standard Power Form) and talent card Master Adventurer (216141) with
  its capybara tokens (Rare-Colored, Silver, Friendly Companion, Fierce
  Companion). PDF generated via headless Chrome from temp HTML in
  `/private/var/folders/.../T/opencode/linnea-en.html`.
- `md/index.md` — knowledge base map + conventions + rg examples.
- `md/character-cards.md` — 149 playable character cards (player cards).
- `md/equipment-cards.md` (274) + subtype files:
  `weapon-cards.md` 49, `artifact-cards.md` 60, `talent-cards.md` 155,
  `technique-cards.md` 10.
- `md/support-cards.md` (92) + subtype files: `companion-cards.md` 35,
  `location-cards.md` 38, `item-cards.md` 8,
  `elemental-transfiguration-cards.md` 11.
- `md/event-cards.md` (128) + subtype files: `standard-event-cards.md` 66,
  `food-cards.md` 25, `elemental-resonance-cards.md` 15,
  `simulanka-cards.md` 4, `special-event-talent-cards.md` 3,
  `arcane-legend-cards.md` 15.
- `md/card-index.md` — alphabetical index (Card | Type | File), no IDs.
- `md/enemy-cards.md` — **removed** (do not expect it).

## Card entry format in `md/`

Action card:
```
### Name
**Type:** ... · **Category:** ... · **Tags:** ...
**Cost:** N Type + M Type
**Effect:** ...
```
Character card:
```
### Name
**Type:** Character Card · **Element:** ... · **Weapon:** ... · **Faction:** ... · **HP:** N · **Energy:** N
**Talent card:** Name
**Skills:**
- **Name** (Type · Cost: ...) — effect
```
No ID, Share ID, Source, Character origin, Title or Flavor.

## Key verified card facts (for quick reference)

- **Linnea** (Geo/Bow/Nod-Krai, HP 11, Energy 2):
  - Capture Protocol (Normal, 1 Geo + 2 Unaligned): 2 Physical DMG.
  - Countermeasure: Lumi's Battle Cry! (Skill, 2 Geo): create Lumi Unleashes
    an Impressive Strike!; if already in hand convert a random one into
    Super-duper version.
  - Memo: Survival Guide in Extreme Conditions (Burst, 3 Geo + 2 Energy):
    **3 Geo DMG**, heal all allies 1 HP, create Impressive Strike in hand.
  - Passive: Hydro Crystallize → Lunar-Crystallize; after summons on both
    sides enter field gain Summon DMG Increase (+1 next summon damage, stack)
    once per round.
  - Lumi tokens: Impressive Strike → summons Lumi: Super Power Form (End
    Phase 2 Geo DMG, 1 use); Super-duper Strike → 3 Geo DMG + summons Lumi:
    Standard Power Form (End Phase 1 Geo DMG, 1 use).
  - Talent **Master Adventurer** (Equipment/Talent/Combat Action, 1 Geo + 1
    Unaligned): equip on active Linnea; on equip summon enemy Rare-Colored
    Capybara and immediately use Capture Protocol; Capture Protocol costs 2
    fewer Unaligned (once/round) and after use reduces 1 random enemy summon
    usage by 1, creating hand card by target (Rare-Colored → Silver Capybara;
    other summon ≥2 uses → Friendly Companion; <2 uses → Fierce Companion).
- **Furina** (Hydro/Sword/Fontaine, HP 12, Energy 2):
  - Normal Attack creates Seats Sacred and Secular in hand once per round if
    absent (1 Hydro + 2 Unaligned, 2 Physical DMG).
  - Passive **Arkhe: Seats Sacred and Secular**: when battle begins, create 1
    Seats Sacred and Secular in hand.
- **Jahoda** (Anemo/Bow/Nod-Krai, HP 10, Energy 2):
  - Skill (3 Anemo): 2 Anemo DMG, 1 Agile Switch, switch to next character;
    create Purr-loined Treasure Flask in hand (or give all flasks Cost
    Reduction if already have one).
  - Passive **Moonsign Benediction: Rooftop Dash**: when battle begins, create
    1 Purr-loined Treasure Flask in hand; after Lunar Reaction or Swirl attach
    Cost Reduction to all flasks in hand (twice per round).
- **Lost Legacies in the Sand** (Arcane Legend Event, cost 1 Arcane Edict):
  choose either place opponent's highest-Current-Dice-Cost card from hand at
  bottom of their deck, or place ALL cards from your hand at bottom of your
  deck then draw the same number + 1.
  - Solved example: Linnea + Furina + Jahoda, 5 Arcane Legends → starting
    hand 5 Arcane (all guaranteed) + 2 created cards (Seats Sacred and Secular
    + Purr-loined Treasure Flask) = 7; play Lost Legacies → 6 left; put all 6
    bottom + draw 6+1 = **7 cards in hand**. (Without Furina/Jahoda creations:
    4 left → draw 5 → 5 cards.)

- **Combo lab (pre-mass optimization)**: temporary lab decks removed. Findings:
  Summon/Ferocity/Fell homebrew (Linnea+Hydro Tulpa+Furina, People's/Quick Knit/Soup)
  17.51 vs dedicated ~19.4 (dead-card fodder/tempo wins); Lunar/Moondrift shell 15.77;
  SelfHeal/Song/Maiden/Tenacity/Flow loop 17.63 (heals fixed through heal helper,
  Tenacity/Heart trigger from piercing; slower than direct damage); Seelie draw replacing
  dead People's 17.87; Quick Knit replacing dead People's 17.69; 3-round new deck 29.06
  (People's still worse 27.88). Implemented **Furina Universal Revelry** (active
  DMG/heal stacks +1 next damage; 4 Hydro+2E hard in 2R) and fixed Silver/Memo heal
  hooks. Audit: Seelie already implemented; all Transfigurations except Lava still
  missing = biggest untapped combo area; Katheryne/Tideseal/Singer(items/food) inert.
  Follow-up: all 11 Elemental Transfiguration primaries + secondary tokens/hooks saved
  in engine/data (Wild Waves, Electric Surge, Overgrow, Cold Vine, Wind Force, Vortex,
  Frost Rupture damage hooks; other secondaries approximate/inert); Vaporize lab
  (Dehya+Hydro Tulpa+Furina, no Linnea) 14.56 on 8k, below ~19.4 Linnea MA benchmark.
  Follow-up card-iteration session: implemented **Broken Sea** (discard support ->
  Fell usage/counter + Simulanka summons +1 usage/+1 effect; auto-target supports) and
  Toy Guard effect damage `1+extra_dmg`; engine self-test covers Narration Toy ->
  Broken Sea -> Fell -> A Blessing (Half-Tulpa + Fell stack). Friendly Companion target
  scoring now prefers stacked Fell/Moondrift over Fierce when free trigger damage is
  higher. Future Fell/support-discard leads: Sunyata Flower + Broken Sea chain, Chang
  the Ninth self-discard draw2+Fell usage, Opera/Seelie/Lair/People's expiry; Calligraphy
  Tavern/origami summons need implementation. New policy card-iteration gain documented
  (Lumi conversion, Silver late, dead duplicate Silver/Lair/Narration fodder).
  **Adventure subsystem (follow-up)**: all 5 spots (Tonatiuh, Chenyu Vale, Tower of
  Ipsissimus, The Chasm, Hall of a Thousand Pillars) + sources (Adventurers' Guild,
  Seymour, Bona and Cocouik incl. Technique, Narzissenkreuz dup faction, An Ancient
  Sacrifice, Morning Mist discard, Fell Dragon's Monocle, Nymph's Dream + Adventure
  Completed bonus) implemented; Reforge Blade charged +5, Chasm in Effect, collectibles.
  Spot sweep on Fell Dragon Hydro Tulpa+Jahoda deck (10k): disabled 19.70, Tonatiuh
  20.24 (best), Tower 19.92, Hall 19.90, Chasm 19.74, Chenyu 19.73. Replacing 2 Narz +
  Morning Mist with 2 Shadow + Genius scored 20.69, so Adventure is a niche Fell/
  support-discard enabler (+~0.5 in that deck) but not competitive in 2-round damage
  benchmark; pick Tonatiuh if used. Lab env `GI_ADVENTURE_SPOT`, `GI_ADVENTURE_DISABLED`.
  Self-tests **174/174** final (14 presets, temp decks removed).
  **Targeted mechanic labs (follow-up, no deck optimization)**: implemented Netochka
  (Lunar reaction -> Battle Plan 1/round), Scions of the Canopy (Daredevil point starts1
  -> non-initial card original cost>=point generates die, point+1), The Power of
  Research (1-cost event, 3 charges; played card original cost>=3 creates random basic
  die), Calligraphy Tavern + 3 missing Origami tokens (301034 Squirrel usage2 +1
  Efficient Switch, 301035 Frog usage2 draw1, 301036 Hamster usage1 heal2; Calligraphy
  creates random origami on play, declareEnd triggers 1 random Simulanka summon EP
  usage3); Eye of Ibni-Belum CR fixed to 4 distinct non-free hand cards, To the Moon
  discount verified (6->2 with 3 supports). Lab single-card substitutions (8k, same
  build baselines Furina+Jahoda 25.40 / HydroTulpa+Columbina 22.94 / Furina+Columbina
  20.66): Eye lab 24.28 (Eye played 5/100 traced games; To the Moon tutors it; cost 6
  same too inconsistent), Netochka lab 22.58 (Lunar-Crystallize 40/60 traces mostly R2,
  Netochka trigger ~6/60), Scions lab 24.68 (~14 triggers/100 games, only Fierce cost1
  first trigger), Research lab 20.31 (~4 trigger occurrences/100 traces; cost-neutral),
  Calligraphy/Origami lab 20.65 (all origami work; Frog draws, Squirrel switch,
  Hamster heal; low damage). Temp lab decks removed; self-tests **185/185** final.
  **Follow-up idea (Power of Research + "xibo" = Sing Your Heart Out, 333027 Food)**: Sing
  was missing from engine; implemented draw2 + next2 switches free (`efficient_switch`)
  + Satiated approximation (`sing_used_round`, blocks second copy same round). Self-tests
  verify Power of Research charge consumed by Sing, random basic die created, draw2 and
  2 free switches consumed. Unoptimized Furina+Jahoda lab (baseline 25.40 at 8k): 1+1
  replacing Ultimate Surfing Buddy + Moon and Homeland = 23.08 (10k, median25, P10 15,
  P90 29, max36, MA 99.2%, actions27.9); 2+2 replacing 4 cards = 20.65 (10k, median21,
  max31). Traces confirm Research->Sing refund, draw2 and free switches; not a drop-in
  upgrade without dedicated switch/high-cost shell/policy. Temp deck removed; self-tests
  **188/188** final (14 presets).
- **Optimization pass Linnea+Illuga+Klee Crystallize/Lava (strategy 3.18)**: started from
  old policy/deck (16.27 @10k) per persistent workflow rule, incremental changes only.
  No-MA final: -1 Calx's Arts +1 Narration Footnotes; policy fixes (Strategize after
  Klee Pyro/switch, Shadow only on Linnea, Vennessa only Linnea, R1 Linnea tuning guard
  preserves >=2 Pyro for Turnfire, Moon copies Lumi Superduper, safe R2 prep stages,
  mulligan Narration/Woven/Moonsign/Pounding/Changing/Leave): **17.94 @30k** (median18,
  P10 14, P90 22, max26, actions19.7). MA final: -2 Calx, -Tideseal, -Library, -1 Elk;
  +2 MA +2 Witch's Homework +1 Narration; mulligan MA/Witch/Narration/Woven/Moonsign/
  Strategize/Leave: **18.36 @30k** (median19, P10 14, P90 22, max27, actions20.3, MA R1
  59.0%). Rejected card swaps/packages documented in 3.18. Presets now 15 (new MA preset
  added, no-MA updated), policies updated/new, self-tests **200/200**, simulate-all 100
  clean; table/deck testati updated (Klee rows Sì).
- **Optimization pass Linnea+Hydro Tulpa+Jahoda — Fell Dragon (strategy 3.21)**:
  stayed on saved deck/share code; policy-only incremental pass. Current-build saved
  baseline 20.27@30k (historical 20.84@25k). Wins, each kept after 30k: remove R1
  second-MA block (+0.53); move burst/Lumi before Fell/Sunyata/Blessing/Fierce/Silver
  (R1+R2, +0.77); R2 To the Moon enabled when MA missing + relax redundant total_dice
  guards (+0.23); stop playing Countdown:3 x2 and Morning Mist (keep as fodder, +0.67);
  move Cleaning Time after burst/extra Capture before Fell (+0.38); R2 burst before
  discounted Capture + extra paid Capture after burst/Cleaning (+0.31). Final **23.15
  @30k** (median24 P10 17 P90 29 max37, MA R1 94.8%, actions24.2). Rejected card swaps
  (Chang/Opera/Seelie/mixed; dead slots are useful tuning fodder; Opera ties at best and
  lowers MA R1), Moondrift/Countermeasure/mulligan/fodder query variants. Deck unchanged;
  policy overwritten `policies/linnea_hydro_tulpa_jahoda.policy`; temp XLab presets removed,
  15 presets clean, self-test 200/200, simulate-all 100 clean. Key reusable lessons:
  burst/Lumi before summons; extra paid Capture late/after burst not early; R1 second MA
  can hurt (R2 second MA is strong); dead cards as tuning fodder beat many active swaps;
  move Cleaning Time after draw/setup statuses.
- **Optimization pass Linnea+Columbina+Fischl — MA (strategy 3.22)**: saved policy was a
  Furina+Illuga template with dead Furina stages but working Linnea rules; re-run baseline
  20.07@30k (table historical 21.75@25k). Policy-only incremental wins: burst Geo-tuning
  fallback before late burst (+0.8; old fallback blocked by tokens in hand; burst 116→145/100),
  Geo-tuning fallbacks for discounted Capture/full Capture/R1 MA equip (+0.6; captures
  236→276/100, MA R1 98.3%), Energy Capture before burst when active_energy<2 (+0.38;
  R2 burst 90%), R2 MA2 tune + early Silver (+0.08). Nod-Krai package follow-up: added DSL predicates
  hand_has_cr/hand_has_emp, reordered Genius<=9 → Moonsign → gated Cleaning Time; Cleaning
  was creating 0 dice in 20/30 plays; final **21.98@30k** (median22 P10 19 P90 25 max32,
  MA R1 98.0%, actions25.4). Extra Genius/Cleaning copies G1-G9 tested ~21.87-21.96@10k
  no gain. Rejected card swaps (Narz/Chang/
  Seelie/Opera/extra Genius/Cleaning/Moon), Columbina Eternal Tides switch package (neutral/
  worse after tuning), Shadow late, Cleaning later, Countermeasure tune, mulligan variants;
  deck/share code unchanged. Temp XLab presets removed (15 presets), self-test 200/200,
  simulate-all 100 clean. Runner now supports hand_has_cr/hand_has_emp predicates. Lesson: explicit Geo-tuning fallbacks for MA/discount Capture/
  paid Capture/burst; old `not hand_has(token)` guards block tuning after Captures; paid
  Capture can charge energy to unlock burst.
- **Optimization pass Linnea+Furina+Columbina — Fell Dragon (strategy 3.23)**: saved
  baseline 20.70@30k (table old 22.04-22.12). Policy incremental: Geo-tuning fallbacks
  (MA/disc Capture/full Capture/burst/MA2; 20.70→21.66@10k), stop playing Countdown:3 x2
  + drop from mulligan (→22.35@30k), R2 Furina switch after fallback burst/Capture block
  (→22.59@30k), deck swap −2 Countdown +2 Opera Epiclese (→22.96@30k, clean rerun22.90;
  median23 P10 19 P90 27 max38, MA R1 95.2%, actions25.5). New share code
  `JzLhA2wKJkLCRX8kJ1LyBh0gJmCi4WoODBAQ8sETKBEiMYIQDzFAA/QgE0JhBDYkIGAA`.
  Rejected Fell summon_count<4 (hurt), disable Furina/Salon (hurt), energy Capture
  (neutral), Fell protect-Blessing (neutral), Genius/Cleaning swaps (22.6-22.7), Opera
  over other slots (~22.9). Saved policy, 15 presets clean, self-test 200/200,
  simulate-all 100 clean. Lesson: late R2 Salon switch was blocking Linnea burst; keep R1
  salon switch early but move R2 switch after burst; Opera Epiclese is a solid +1 free
  active-element die support swap for dead Countdown slots.
- **Optimization pass Linnea+Furina+Columbina — MA (strategy 3.24)**: saved baseline
  20.59@30k (old table 22.19@20k). Policy incremental: Geo-tuning fallbacks (MA/disc capture/
  full capture/burst/MA2 →21.12@10k), stop playing Countdown:3 (→21.83@10k), R2 Furina/Salon
  switch moved after fallback burst/Capture (→22.41@30k). Deck swap −2 Countdown +2 Opera
  Epiclese (→22.74@30k); new share code
  `J6LhKmwKJkLCRX8kJ1LyBh0gJmCi4WoODBAQ8sETKBEiMYIQDzFAA/QgE0JhBDYkImAA`.
  Mulligan tuning: remove Witch's Homework, add Opera Epiclese → **23.01@30k** (median23
  P10 19 P90 27 max37, MA R1 93.2%, actions26.0). Rejected energy Capture, R2 Silver early,
  Genius/Cleaning swaps, other mulligan variants beyond noise. 15 presets clean, self-test
  200/200, simulate-all 100 clean. Lesson repeat confirmed: R2 Salon switch after burst,
  Opera strong swap for dead Countdown slots, mulligan can gain ~0.25 by prioritizing
  Opera/removing Witch.
- **Optimization pass Linnea+Eula+Freminet — MA (strategy 3.25)**: saved baseline
  20.61@30k (old table 22.22). Policy: Geo-tuning fallbacks + no Countdown + energy
  Capture (→21.63@10k), preserve Silver/Fierce tokens from explicit tuning (remove
  explicit token tune lines, lowest discards dead 0-cost cards first; →21.97), stop playing
  useless Changing Shifts (→22.44), no early R1 Narration (→22.60@10k/22.56@30k). Deck
  swap −2 Vennessa +2 Opera Epiclese (→22.74@30k, median23 P10 19 P90 27 max32, MA R1
  95.2%, actions24.4). New share code
  `J/Dg3wYOGQBy4H8IJ0HyimogJkKgBMEbDKISBh0gD2BA8vQPKCEiMYITIhGiNioTDWAA`.
  Rejected protect-MA tunes (hurt), mulligan add Woven/Shattering, noVennessa, Silver
  early, other Opera slots. 15 presets clean, self-test 200/200, simulate-all 100 clean.
  Lesson: explicit token tune lines can starve Silver/Fierce; let lowest pick dead cards
  instead; useless 0-cost plays (Changing Shifts with no Furina) burn tuning fodder.
  Further audit found no gain: removing all remaining token tunes (22.72-22.74), Blessing/
  Surfing rules (22.66), Genius+Cleaning/Chang/Seelie card swaps (22.30-22.66); final
  22.72-22.74; 15 presets clean, self-test 200/200, simulate-all 100 clean.
- **Optimization pass Linnea+Jahoda+Mavuika — MA (strategy 3.26)**: saved baseline
  20.92@30k (old table 22.63). Policy: Geo-tuning fallbacks (→21.97@10k), energy Capture
  before burst (→22.52; Memo R1 97/R2 99 per 100), Genius→Moonsign→Cleaning gated on
  hand_has_cr/emp and clean_both (→22.72/22.87), no early R1 Narration (→22.80/22.87).
  Deck swap −2 Vennessa +1 Genius +1 Opera Epiclese (→23.05@30k, median23 P10 20 P90 27
  max34, MA R1 97.5%, actions25.6). New share code
  `J1LiRWEkHXLiR38gJ0LyBB0jJoKiBmobDKIQOMETKGEiMYITDxJARvQkImCipCoKJEAA`.
  Other swaps Z4 (2 Opera) 23.06 tie, Shadow/Mist swaps ~22.97-22.98, mulligan variants
  noise. 15 presets clean, self-test 200/200, simulate-all 100 clean.
- **Optimization pass Linnea+Furina+Illuga — NEW (strategy 3.27)**: saved baseline 21.69@30k
  (old table 23.19). Policy: Geo-tuning fallbacks + no Countdown + energy Capture
  (→22.78@10k), Genius→Moonsign→Cleaning both-status gate (→23.03; 17 plays/33 dice),
  R2 Furina switch after fallback burst/Capture (→23.08), no early R1 Narration (→23.18@10k
  /23.16@30k). **Key win**: remove Elk With Fanged Antlers (third Talent diluted Witch/Lair
  draws; removing makes tutors draw only MA) + add Opera Epiclese → **23.86-23.91@30k**
  (median24 P10 21 P90 27 max36, MA R1 96.7%, actions26.4). New share code
  `J5Dh6WwkJlLSRX8kJ3LyR2ogJkKgBMEgDGISBoIjKIIiOB0KD0BApPQTGBGhMYoTDmAA`.
  Tested alternative swaps ~23.87-23.91 tie or lower; 15 presets clean, self-test 200/200,
  simulate-all 100 clean. Lesson: watch Talent-pool dilution for Witch/Lair; a dead talent
  can block MA tutors.
- **Optimization pass Linnea+Mavuika+Furina — MA (strategy 3.28)**: saved baseline
  22.99@30k (old table 23.35). Moving R1 burst before Furina/Salon switch catastrophically
  hurt (19.4-21.6@10k); kept Salon-first (Salon R1 76%, Memo R1 ~2% by design). Policy:
  burst Geo-tuning fallback + Cleaning gate on hand_has_emp (→23.65@10k), plus Geo-tuning
  fallbacks for MA/disc Capture/full Capture/MA2 (→23.93@10k / 23.88@30k; energy Capture
  neutral). Deck swap −2 Morning Mist +2 Opera Epiclese → **24.23@30k** (median25 P10 16
  P90 29 max33, MA R1 94.3%, actions24.9). New share code
  `J0LhBN4gFkLABt4gHmAS8n8PJyHyMWojJoKgOMETDBASpIIkKHIhRzYbE6BgpPQbD6AA`.
  Mulligan variants within noise; 15 presets clean, self-test 200/200, simulate-all 100
  clean. Lesson: don't blindly move burst before switch in Furina-MA shells when Salon is
  the main R1 engine; verify R1/R2 burst split in traces.
- **Optimization pass Linnea+Illuga+Mavuika — MA (strategy 3.29)**: saved baseline 23.14@30k
  (old table 24.01). Policy: Geo-tuning fallbacks (→23.65@10k), no Countdown (→23.81),
  energy Capture (→24.19; Memo R1 100/R2 100), Cleaning gate any CR/Emp + Genius→Moonsign→
  Cleaning (→24.27), no early R1 Narration (→24.31@10k /24.29@30k). Deck swap −Mist
  −Surfing +Opera +Cleaning (2nd) →24.47@30k; mulligan add Opera → **24.53@30k**
  (median24 P10 22 P90 29 max33, MA R1 97.3%, actions25.4). New share code
  `J6Di9G0PHULiKn8gJ0LyBGobJqGgisEkDHISOIIgKGEgMd4kJ2EiMUQkJGFSNkUkDHAA`.
  Removing Elk hurts (23.12@10k; breaks Stove distinct-talent draw 2); other swaps ~24.38-
  24.41. 15 presets clean, self-test 200/200, simulate-all 100 clean. Lesson: Stove needs
  ≥2 distinct Talent names — don't remove the second talent; with no Furina in team, energy
  Capture + burst tuning gives 100% Memo both rounds.
- **Optimization pass Linnea+Furina+Albedo — MA (strategy 3.30)**: saved baseline 24.12@30k
  on current build (historical table 24.51@old build). R1 Salon 99%, R1 Memo1%, R2
  Memo94%, MA R2 only23%; Geo-Lunar 6.13/game. Standard fallbacks/energy neutral (24.10);
  R2 MA tutors/early MA hurt badly (23.45 / 21.39 / 23.05) — leave R2 MA2 late. Cleaning
  swaps neutral (24.00-24.03). Opera −1 Surfing 24.20@30k, −1 Shadow 24.23@30k; mulligan
  add Opera → 24.23-24.28. Final **24.23@30k** (−1 Shadow +Opera, mulligan +Opera; median24
  P10 20 P90 29 max34, MA R1 97.3%, actions24.1). New share code
  `J6Dh6WwOApDSpH8PJyDy8mogJkKgBMEgDGISBoIbKKEgA94QJzIQOPQTDxFCMSoTImAA`.
  15 presets clean, self-test 200/200, simulate-all 100 clean. Lesson: when Salon/Lunar R1
  is 99%, keep burst/tutor order; MA2 in R2 can be a trap when dice are better used for
  burst/Lunar/Capture.
- **Optimization pass Linnea+Hydro Tulpa+Columbina — MA (strategy 3.31)**: saved baseline
  22.99@30k on current build (old table 24.94@old build). Geo-tuning fallbacks →23.85@10k;
  energy Capture →24.21; Genius→Moonsign→Cleaning gate both CR+Emp →24.80; no early R1
  Narration →24.87@10k /24.84@30k (Memo R1 96/R2 87, MA R1 99/R2 80, Lunar 2.36). Deck swap
  −2 Morning Mist +Opera Epiclese +Flowing Rings(2nd) → **25.01@30k** (median25 P10 20
  P90 29 max39, MA R1 96.0%, actions25.1). New share code
  `J1LiRQsgJkLCBH8gJ2LyBmoYJqKgOMEjDIISR4IkKHEgA/QQDzJCRh0TDhEQNuETJBAA`.
  Variants: −2 Vennessa+2 Opera 24.95@30k, −2 Mist+2 Opera 24.87; clean any 24.62.
  15 presets clean, self-test 200/200, simulate-all 100 clean. Lesson: check Opera rule
  deployment marker (first S run lacked it); both-status Cleaning gate best here.
- **Furina+Jahoda re-audit (strategy 3.33b)**: tested further policy variants (LostEarly,
  early Fierce/Friendly, BlessLate variants, SaveDieReturn, MoonTutor, ShadowLinnea, Lumi
  order) and deck swaps (second Moon, Tada, Chang, Fell, Opera, Vanarana, Jade). Nothing beat
  27.60@30k materially; best second Moon replacing Surfing 27.63@30k (within noise, not kept).
  Engine note: Seats→Pneuma summons Singer of Many Waters which has no damaging EP handler
  (keep Ousia Salon). Final confirm 27.59@30k; 15 presets clean, self-test 200/200.
- **Emperor→Amber bench swap (strategy 3.32d)**: user correctly noted Emperor is never
  used actively; replacing him with Amber (Pyro) while keeping Xiangling preserves 2 Pyro +
  Pyro/Geo Lava legality, Crossfire legality and all damage. Preset renamed `Linnea + Amber
  + Xiangling — MA`, chars [Linnea, Amber, Xiangling], 30 cards unchanged; policy
  `linnea_amber_xiangling.policy`; **26.58@30k identical** (median26 P10 23 P90 30, MA R1
  97.5%, actions25.3). New official share code
  `J6Dg8hQPASAg494OJzDy5H8OBELiRGogJmKgBsEYDKISBIIgKEEgA/QQDzJCAyogIjAA` verified.
  Amber is unused bench / Pyro backup if Xiangling falls. Mirror simulator deck updated;
  15 presets clean, self-test 200/200, simulate-all clean. (3.32c was wrong-slot test
  Amber replacing Xiangling =22.35.)
- **Amber substitute test (strategy 3.32c)**: implemented Amber kit (Sharpshooter, Explosive
  Puppet/Baron Bunny, Fiery Rain, Bunny Triggered explosion 4 Pyro after normal attack; owner
  Amber). Variant Linnea+Emperor+Amber with Crossfire→Bunny Triggered scored only
  **22.35@10k / MA R1 91%** even with mulligan keep + dice-reservation thresholds; Baron
  Bunny is defensive, combo costs 6 dice for 6 dmg, no Guoba Pyro aura R2 → lose Fervent.
  Not saved; Amber engine kept; 15 presets clean; self-test 200/200.
- **CORRECTION Turnfire/Emperor (strategy 3.32b)**: engine bug found by user: Turnfire
  bonus counted `any character carapace > 0`; Emperor Armored Crab Carapace is self-only on
  the bench, so active Linnea NEVER had Shield for Turnfire. Fixed engine.rs Turnfire check
  to require player_shield>0 or active character carapace>0. Old Emperor+Xiangling claim
  26.76 was inflated; after fix old policy 25.90@30k; removing both Turnfire play rules
  (now pure tuning fodder) → **26.58@30k** final (MA R1 97.5%, actions25.3). Klee Lava decks
  rechecked 30k 18.39/17.91 (no material change). Docs updated; self-test 200/200.
- **Optimization pass Linnea+Furina+Jahoda — MA (strategy 3.33, FINAL DECK, DEEP PASS)**:
  saved baseline 25.38@30k current build (old table 25.70@old build). Final **27.60@30k**
  (pre-copy 27.56; median28 P10 25 P90 31 max41, MA R1 99.6%, actions28.2). Policy-only, deck
  and share code unchanged. Baseline trace: Salon R1 only 85.5% (no-Salon games mean20.1 vs
  26.7!); Memo missing16%, MA2 missing14%, Lunar missing27%; Cleaning 0-die 34.5%; Fierce
  played0.32 of0.63 generated; Friendly generated0.30 played0; Moondrift played0.
  Wins: **Salon100%** fixes (reserve4 dice/3 free before Capture, skip ToMoon/Lair pre-MA if MA
  in hand, disable pre-Salon Vennessa, r1_furina fodder+lowest Hydro tuning fallback, switch
  back only after Salon, fix r2_furina dead summon_usage<0→!has_summon Salon, r1_pre fallback
  Narration+Furina/Salon if no MA) +1.0+; LostLegacy R2 guard !hand_has MA; Cleaning gate
  hand_has_cr||hand_has_emp; burst tune lowest fallback when energy>=2 !can_skill Memo
  !hand_has MA; MA2 tune fallback; **Moon kept and played BEFORE tuning when Moon+MA in hand**
  so copies MA (MA2 90.5%, Moon copy0.225); **Friendly Companion play rule** after summons
  (doubles Fierce/Lumi/Silver; played0.155 mean30.2) +0.63; **Moondrift Harmony play when
  slot<4** +0.23; **A Blessing late** discards friendly Toy for dice+slot (played0.155 mean
  29.3); final keep MA,Witch,ToMoon,Strategize,FlowingRings,Narration,Moon (no Shadow/Genius
  keep). Rejected: MoonEarly/Any, CleanAnd, ShadowLinnea, Surfing, Seelie, early Fierce/
  Friendly, LostLegacy Fierce guard/late (early draw worth more), Rings2, tutor relax,
  StratFindMA. 15 presets clean, self-test 200/200, simulate-all100 clean.
- **Optimization pass Linnea+Emperor+Xiangling — MA (strategy 3.32, DEEP PASS)**: saved
  baseline 25.85-25.99@30k current build (old table 24.99@old build). Final **26.76@30k**
  (pre-clean 26.78; median26 P10 24 P90 30 max36, MA R1 97.4%, actions24.8). Deck/share code
  unchanged. Wins: Geo tune fallback+no Countdown (26.03), **MA2 before Capture** +0.25,
  **Turnfire after burst only if !hand_has MA** +0.27 (+early rule for R1-Turnfire +0.05),
  **R1 Lumi via Countermeasure+Impressive at end of r1_l** (+0.12-0.15, P10 23→24; triggers
  R1 EP Pyro Crystallize after Guoba, discards Lava→Turnfire R2), Friendly rule (+0.04),
  **Fell Dragon R2 finisher**: preserve Fell from R2 tuning, R1 tune only if 2 copies, play
  after Silver if summon_count<=2 (Blessing discards friendly Toy for slot+dice) before Lumi;
  R2 EP Guoba/Silver/Toy expirations give 3-4 Piercing while Lumi still fits; Fell played
  ~0.055/game → 26.74-26.78. Rejected: MA2 before burst (25.84@10k), energy Capture 25.79,
  Fervent stack neutral, double-burst neutral, Strategize early 25.92-25.97, R1 relaxes
  neutral, all deck swaps (Tada no gain@30k 26.48-26.50; Opera/Shadow/Genius+Cleaning/
  Monocle/Nymph/Chang/Revelrous/Liyue/Molten all worse; Molten dilutes talents MA R1 90.7),
  Fierce early 26.23 (blocks Lumi; retrigger ineffective R2). Mold: Tada draws NEXT round.
  **Engine additions kept**: Jade Chamber (roll adds 2 active dice/copy; Action Phase start
  if hand<=3 discard+1 Omni) and Vanarana (End Phase collect up to2 unused dice/copy via
  flags.vanarana_dice, reclaim next Action Phase) in engine.rs/effects.rs; tested but all
  variants 26.23-26.59@10k because being Locations dilutes To the Moon (Lair draw), hurting
  MA R1/support slots; not used in deck. 15 presets clean, 200/200 self-test (with extra
  presets it runs per-preset so count grows; final 15 =200/200), simulate-all 100 clean.

- **Next optimization in ascending order: Linnea+Hydro Tulpa+Cryo Hypostasis** (old policy
  /tmp/pol_tulpa_C4_extra2.policy, old 19.43): replace 1 Zeitlind with second Master
  Adventurer + tuned mulligan (MA/Witch/Lair/Strategize/Narration) -> **20.04 @30k**
  (median20 P10 15 P90 25 max37, MA R1 86.7%, actions19.8). New share code
  `J0Di9AsPFGAS9n8bFKFSug4gEzIxAzMgG0JxBLcgDGIQBsEmHKIhasIdJ0Gw1N4nD/AA`; policy saved
  `policies/linnea_hydro_tulpa_cryo.policy`; rejected list in strategy 3.20. Temp preset
  removed, 15 presets clean, self-test 200/200.
  Further audit (user asked if more is possible): tested Chicken/Minty (non-talent slots;
  note Sternfrost removal breaks 3-distinct-talent threshold), Chang/Seelie/Flowing/Shadow/
  Flickering/ToTheMoon/BrokenSea/Calligraphy/Scions/Frozen transfiguration/Nymph+Adventure+
  MorningMist/Genius/Cleaning/People's play, Soup condition, switch rules, Surfing condition,
  mulligan variants — no robust gain over **20.04** (best 10k noise ~20.1 = 20.01-20.08 at
  30k); conclusion plateau with fixed team/cards. Runner A Blessing protection experiment
  reverted; temp decks removed; self-test 200/200, simulate-all 100 clean.
- **Follow-up: foods/Sigil/Golden Wolflord implemented & damage-tested (strategy 3.17)**:
  Northern Smoked Chicken (0-cost food: next Normal Attack -1 unaligned) and Minty Meat
  Rolls (cost1 food: next 3 Normal Attacks -1 unaligned each) apply to Linnea Capture
  Protocol (Normal Attack; MA immediate capture free does not consume; later paid capture
  benefits; also applies to any Normal Attack skill incl talent-triggered via cost
  computation). Food sets per-char satiated round flag. Flickering Four-Leaf Sigil status:
  End Phase every round free switch to attached char (forced). Golden Wolflord implemented:
  normal 2 Phys; Howling 3 Geo=2 Geo+2 Golden Corrosion+Rifthound Skull usage2 (EP 1 Geo
  +1 corrosion); burst 3Geo+2E=3 Geo+corrosion; corrosion deals stacks Piercing/decrements
  at EP only if standby or Beastly Corrosion talent (4 Geo equip + immediate Howling,
  cap5 and active works, else cap3); Linnea passive makes first Rifthound 2 Geo. One
  Howling with talent+Linnea = 2+2+1+3+3=11 dmg over 2 rounds; without talent 5. Lab
  (Furina+Jahoda baseline 25.43 @10k): Chicken 25.08, Minty 24.49, Sigil 25.04 (all
  replacing Ultimate Surfing Buddy; unoptimized single-card probes). Sigil trace confirms
  Sigil on Linnea -> EndPhase returns Linnea for R2. Wolf naive lab deck/policy
  Wolf+Linnea+Furina 8k=9.43 (median9 P10 4 P90 17 max24) but traces/self-test confirm
  corrosion/skull/skill lines; needs dedicated shell. Actionable lines recorded in
  strategy 3.17: Northern one-of before paid Capture Protocol; Sigil on Linnea -> R1 end
  on Furina -> auto return Linnea for R2; Wolf dedicated shell with Beastly Corrosion +
  Howling + Linnea summon +1. Temp decks removed; self-tests **195/195** final
  (14 presets).
- **User candidate cards (recorded in strategy.md 3.16)**: Minty Meat Rolls (Food cost1:
  next 3 Normal Attacks cost 1 less unaligned; same-char 1 Food/Round), Northern Smoked
  Chicken (Food cost0: next Normal Attack costs 1 less unaligned), Flickering Four-Leaf
  Sigil (event cost0: attach to character, End Phase every round auto-switch to it -> user
  idea Linnea -> Furina -> Sigil on Linnea saves 1 switch die in R2; not implemented yet,
  promising small utility test), Golden Wolflord (Geo Monster HP10 E2; Skill 3Geo=2 Geo +
  2 Golden Corrosion + Rifthound Skull usage2 (EP 1 Geo + 1 corrosion); Burst 3Geo+2E=3
  Geo + standby piercing + corrosion; Golden Corrosion only triggers on standby unless
  Beastly Corrosion talent cost4 Geo equipped (max5 stacks, works active), inert vs single
  dummy without talent; not implemented; separate shell candidate). View: Linnea MA shell
  is saturated, but full card pool/mechanics and unplayed character shells are not.
## Useful commands

```bash
node genshin-tcg/fetch-cards.mjs      # rebuild cards.json from genshin-data
node genshin-tcg/fetch-nanoka.mjs     # refresh Nanoka 7.3.50 cache
node genshin-tcg/organize-cards.mjs   # rebuild md/
rg -n "Lumi" genshin-tcg/md           # search cards
```

## Context recap

- Session/thread titled **"linnea team"**; user researches Linnea TCG
  (Chinese: 莉奈娅; TCG: 七圣召唤).
- Workspace root is a Foundry VTT module repo (`foundryWar`); the TCG work is
  self-contained under `genshin-tcg/` (untracked files in git, not committed).
- Previous unrelated tasks (Silksong/BepInEx, Bilibili searches, etc.) are not
  part of this TCG work.
- **User's first Linnea deck decoded** (`J0HhA2wQ...`, Linnea+Furina+Illuga, 30 actions): 2 MA, 2 Narration, 2 Blessing, 2 Lyresong, Boar Princess, 2 Shadow, Flowing Rings, Heart of Khvarena, Gambler's Earrings, 2 Countdown, 2 Woven Stone, 2 Moonsign, Genius, Cleaning, Lost Legacies, 2 Strategize, 2 Vennessa, Power of Research, Sing Your Heart Out. Tested with adapted `linnea_furina_illuga.policy`: **21.23@30k** (median22 P10 14 P90 27 max35, MA R1 63.3%, actions24.2) — matches historical Variant A ~21.3. Many cards mostly inert/fodder (Boar/Lyresong/Heart/Gambler/Shadow package, PowerResearch+Sing, Countdown); missing modern tutors (Witch/Lair/To the Moon)/Opera. Current optimized Illuga deck8 list scores 23.86; top Furina+Jahoda 27.60. Temp preset removed; 15 presets clean; self-test 200/200.
- **External Linnea + Hydro Tulpa + Illuga tested** (temporary preset, not saved): closest shell deck8 (Linnea+Furina+Illuga) with Furina->Hydro Tulpa; baseline adapted policy 24.67@10k. Policy wins: A Blessing on player Toy, Friendly Companion play rule (targets Fierce/Lumi/Half-Tulpa), protect Fierce/Friendly/Narration from fallback tuning -> 25.71@30k. Best deck swap: -2 Countdown +2 Moon and Homeland -> **25.84@30k** (median25 P10 21 P90 31 max43, MA R1 95.5%, actions25.5, 0 errors). Share code `J2LiBgshJtLQOKQjCoJARcEkDFIQRukkDmKQR/QkD3JBajEmE6IRfzYnIPJCggQoICAA`. Rejected: Fell Dragon 24.7-25.5 (rarely played/tuned), Flow Convergence 24.01 (dilutes MA tutors, MA R1 90.4%, fills slots), Vennessa 24.81; Moon+Lumi/early Countermeasure/Storm Surge ~neutral. Key Tulpa loop: Branching Flow spawns multiple Half-Tulpas when Toy/Lumi/Fierce leave play (Tulpa HP>=3, 2 piercing each); Fierce/Friendly retrigger them for Hydro; Silvers Ferocity; Lunar-Crystallize with Lumi/Memo Geo. Temp XLab presets removed; 15 presets clean; self-test 200/200; simulate-all 100 clean.
- **External Linnea + Escoffier + Hydro Tulpa optimized** (temporary preset/policy, not saved): baseline saved P13 20.21@30k (historical 20.33@20k). Final **22.49@30k** (median22 P10 18 P90 28 max43, MA R1 45.1%, actions20.1, 0 errors). Deck swap -2 Tideseal Stone +2 Opera Epiclese; share code `IVFSlX4bIKGwusocDMGgzPIdD0Eg1PQgDzJAA/YgD0JhBAMgEGIxBjYnE9Jhf0onGfAA`. Policy gains: remove not can_skill Countermeasure from Escoffier switch, Kitchen Skills fallback, paid Capture fallback, Memo dead-card tuning, remove wasted switch Tulpa, mulligan [MA, Opera, Strategize, Narration, A Blessing], Friendly Companion play rule targeting Fierce/Lumi/Half-Tulpa/Cooking Mek (+0.7). Rejected: Flow Rings/Genius/Seelie/Witch/Lair/Vanarana/Jade/Silver2/Sunyata/Calligraphy swaps, Friendly extra targets, Moondrift, Fell early, A Blessing usage1, Escoffier fodder tuning. Temp XExt4 presets removed, 15 presets clean, self-test 200/200, simulate-all 100 clean; temp final policy `/tmp/esco_final_linnea_escoffier_tulpa.policy`.
- **Popular external Linnea + Jahoda + Mavuika optimized** (share code J0Hi...; temporary preset/policy, not saved): baseline adapted deck8-style policy 19.34@10k; final **23.48@30k** (median23 P10 20 P90 27 max38, MA R1 98.0%, actions26.3, 0 errors). Policy: stop Countdown, support/Fell/Friendly rules, mulligan [MA, Narration, Witch, Stormterror's Lair, To the Moon, Strategize, Flowing Rings, Opera, Moon]. Deck swaps: −Countdown2 −Humanity −Gambler −Scions −Surfing −Chang2 −Seelie2; +Rings2 +Genius2nd +Opera +Moon2 +Lair2 +ToMoon2. Final share code `J9LiHmEhHeLgOMEjDIIQRfQkD1JBRjEkE2IRRzYkIHIyagMmIKJCfwQnIPJiggYoISAA`. Temp XLab presets removed, 15 presets clean, self-test 200/200, simulate-all 100 clean; temp policy `/tmp/popmj_final_linnea_jahoda_mavuika.policy`.
- **Lava team Lyney swap tested** (Linnea+Amber+Lyney; temporary): baseline adapted Xiangling Lava policy 24.25@10k; best final **25.17@30k** (median25 P10 22 P90 29 max40, MA R1 97.3%, actions25.4, 0 errors) with −Crossfire −Countdown +Conclusive Ovation +Flowing Rings and mulligan +Ovation; share code `JyHgMRQgETKQA8EgDEIQBN4gDmIwBuMiDqJAKuQkD0IgavImD6JAf/QnEPIxggMoEiAA`. Conclusive Ovation main gain; Gladiator works (Prop Arrow 3→2 Pyro at hand<=2) but rare/24.96@30k; Flowing Rings/Chang neutral; Lyney R2 fallback neutral; Lyney 25.17 < Xiangling Lava 26.58. Temp XLab presets removed, 15 clean, self-test 200/200, simulate-all 100 clean; temp policy `/tmp/lava_lyney_final.policy`.
- **Lyney+Linnea combo recheck** (after 25.17 final): full Lyney kit (Prop Arrow stacks Hat usage/Prop Surplus, Bewildering Lights 3+Surplus, Wondrous Trick burst, Conclusive Ovation, Gladiator hand<=2 + hand-dump, Flowing Rings/Chang/Heart, Fervent R1, Turnfire, R2 Lyney) all ~24.9-25.18@10k; best remains 25.17@30k; extra Lyney casts drop MA R1 97→83-96 and/or consume fodder. Unimplemented cards that could be relevant: Echoes of an Offering, Machine Assembly Line, Gladiator's Finale, Thundering Poise, Raven Bow/Skyward Harp/Aqua dmg bonus. Temp XLab removed; 15 clean; self-test 200/200; simulate-all 100 clean.
- **Countdown to the Show: 3 in Furina+Jahoda top deck (user question)**: baseline 27.59@30k. Adding 1 copy replacing a low-value slot (Ultimate Surfing/Shadow/Vennessa) and letting policy play it: ~27.21-27.25@30k (−0.34 to −0.38); 2 copies 26.82 (−0.77). If never played (pure fodder) ~27.54@10k (−0.04). R1-only play ~27.46@10k (−0.12) less harmful than R2 play ~27.26@10k. Temp XLab removed; 15 clean; self-test 200/200; simulate-all 100 clean.
- **Fell Dragon's Awakening in Furina+Jahoda top deck (user question)**: baseline 27.59-27.60@30k. Adding 1 copy replacing low-value slot (Ultimate Surfing/Shadow) with R2 play rule: 27.52-27.61@10k / ~27.60@10k early rule; essentially neutral (played ~13% games, avg 0.54 Piercing/game overall; ~4.2 when played). 2 copies ~27.50@10k (−0.1). Unlike Countdown (~−0.35), Dragon is neutral because 2-dice cost only fits in ~13% games; temp XLab removed, 15 clean, self-test 200/200, simulate-all 100 clean.
- **Fell Dragon + Countdown together in Furina+Jahoda top deck (user question)**: baseline 27.59@30k. +1 Countdown +1 Fell replacing Ultimate+Shadow: 28.52@10k; +1 Countdown +2 Fell replacing 3 dead slots: 27.28@10k; +2 Countdown +2 Fell: 26.84@10k. 30k confirms fc1/fc4 ~27.2-27.3 (−0.3/-0.35), same as Countdown alone; Dragon neutral, cannot offset Countdown tempo loss. Temp XLab removed, 15 clean, self-test 200/200, simulate-all 100 clean.
- **Ultimate Surfing Buddy! audit/fix (user)**: engine effect was implemented, but legality was not enforced (play_card/can_play accepted it with <2 total summons). Added check in src/effects.rs play_card and src/client.rs can_play_hand_index requiring player+enemy summons >=2; added self-test (201/201). Policy top deck has no play rule and tunes it as fodder intentionally: adding indiscriminate play rule lowers 27.56→26.85-27.03@10k (random early trigger burns Salon/Silver/Fierce/Toy usage); restricted R2 favorable rule (no Salon/Silver, Moondrift/Lumi/Fierce/Fell present) ~27.59@10k = neutral, so saved policy unchanged.
- **Remove 1 Genius in Furina+Jahoda top deck (user question)**: baseline 27.57@10k / ~27.6@30k. −1 Genius +1 Moon 27.58@10k (30k ~27.6 neutral); +Tada 27.56; +Fell 27.56; +Opera 28.52 (−0.33). So 1 Genius is enough; second copy is semi-flex, not required; best neutral swap is 2nd Moon/Tada/Fell. Temp XLab removed, 15 clean, self-test 200/200, simulate-all 100 clean.
- **Rust GUI AI assistant (user request)**: added top-bar `🤖 AI` toggle + floating policy assistant in `rust-sim/src/gui.rs`. It auto-loads the deck's matching `.policy` from `policies/`, previews the next action, executes one visible action on `→` (mulligan/start/card/skill/switch/tune/end round), undoes on `←` or Ctrl/Cmd+Z restoring both game state and policy stage/flags via new `PolicyRuntime` in `src/policy/runner.rs`. Each AI action records before/after snapshots with 👍/👎, note, current-state note, clipboard copy and `ai_feedback.json` export. Self-test 203/203 (added stepper completion + undo checks), `--simulate-all 100` clean.

- **Rust GUI assistant stepper bug + Furina+Columbina feedback pass**: fixed `PolicyRuntime` internal `SetFlag` rule ignoring its `goto`, which left the GUI assistant stuck in `r2_mark_ma2` and forced premature end round after MA2 (now advances to `r2_linnea` and continues discounted Capture/Memo/Lumi/Capture). Added self-test 204/204 (`SetFlag goto` preview+step). Feedback-tested policy variants @30k/100k: tuning Seats before Lost Legacies neutral/slightly down (22.98 vs 23.00@30k) not kept; play A Blessing on Toy Guard u2 to fund Salon neutral/slightly down (22.93–23.02@30k; also impossible to reach 3 Hydro from 2 off-color dice + distinct basic dice + switch cost) not kept; discounted Capture before MA2 worse (22.70 skill-only / 22.02 block vs 23.02@50k) not kept; Seats→Geo tune to enable Lumi Battle Cry with 2 dice kept: 23.02→23.08@100k (23.07@30k), 0 errors. Table row updated; simulate-all 100 clean.

- **Jahoda deck user feedback corrections**: in `policies/linnea_furina_jahoda.policy` moved `Seats Sacred and Secular` tune rules before `A Blessing From 'M'`/`Lost Legacies in the Sand` in all tune blocks (Seats first fodder, 11 blocks), and gated the r1_post leftover `To the Moon`/`Stormterror's Lair` plays with `not hand_has("Master Adventurer")` (pre-MA To the Moon/Lair already gated). Variants @50k: base 27.59, no-To-the-Moon-with-MA 27.59, Seats-first 27.59, combined 27.57; final saved combined **27.56@30k / 27.58@100k**, 0 errors, MA R1 99.5%, 28.2 actions (neutral within noise, applied per explicit user request). GUI default deck changed to index 0 (Linnea + Furina + Jahoda); self-test 204/204, simulate-all 100 clean.

- **USER PREFERENCE (simulations)**: never run 30k/50k/100k games per A/B test; cap at **max 10,000** simulations per variant. Use small parallel 10k batches and stop; no brute-force mass simulations.
- **Team-aware tuning die (`DieSel::Worst`)**: in `rust-sim/src/policy/runner.rs`, `worst` now prefers a non-Omni die that is neither the active element nor any team character element (fallback active-other, then non-team, then non-Omni), avoiding converting Hydro/Anemo while off-team dice exist. Top deck base improved 27.58→27.66@50k (measured before 10k cap); self-test 204/204.
- **Jahoda feedback fixes (applied)**: (1) tune `Purr-loined Treasure Flask` before `Moonsign: Ascendant Gleam` when both in hand + can_tune_useful + hand_size>=3 (5 stages), so Moonsign CR doesn't hit Purr; (2) R2 `Lost Legacies in the Sand` skipped while `Witch's Homework` in hand (try MA tutor first); (3) `Genius's Upgrade Technique` played only with `Cleaning Time` in hand (Empowerment converted to dice). Final **27.54@10k**, MA R1 99.4%, 27.5 actions, 0 errors; `--simulate-all 100` clean; table row updated. Note: all feedback fixes are slightly below old greedy-mean (base 27.66@50k vs combined ~27.5-27.6), confirming the old pure-mean workflow was overfitting/inverted priority; workflow review pending.

- **Jahoda workflow v10 (user-directed logic)**: policy restructured: search MA efficiency order `Witch's Homework -> Stormterror's Lair -> To the Moon -> Strategize -> Shadow -> Lost Legacies`; in every contiguous tune block `Purr-loined Treasure Flask` and `Seats Sacred and Secular` are now first fodder (then Ultimate Surfing, A Blessing, etc., useful cards only as last resort); free combo (`Moonsign`/`Genius` only with `Cleaning Time`/`Cleaning Time`) before attacks; `can_switch_and_cast_tuned` in `client.rs` now allows any hand card as tuning fodder (not only Seats); R2 does discounted Capture first then searches second MA (moved Strategize/Shadow/Lost Legacies after first attack, ordered tutors before Lost Legacies). 10k A/B decisions: 4 dice after MA -> switch Furina+Salon 27.48 vs attack+burst 27.44 (keep switch+Salon when paid 4, attack+burst at 5+ or free switch); R2 search MA2 after first attack 27.44 vs no search 26.82 (+0.62, keep search). Final **27.45@10k** (median28 P10 25 P90 31 max37, MA R1 99.2%, 27.4 actions, 0 errors); self-test 204/204; simulate-all 100 clean. Simulation cap stays max 10k.

- **Jahoda feedback fixes #2**: engine Moonsign now attaches CR only to hand cards with >=1 elemental die cost (and top deck only if top card has >=1 die cost), fixing CR wasted on Cleaning Time/0-cost; added policy predicate `hand_has_costly` and gated all Moonsign play/tune-Purr rules on it; self-test now 205/205. Policy: r1_furina gained search rules in order Witch -> Stormterror -> To the Moon -> Strategize -> Shadow -> Lost Legacies (To the Moon before Shadow, added missing To the Moon rule); all Lost Legacies rules require no tutor in hand (Witch/To the Moon/Stormterror/Strategize/Shadow); Friendly Companion played before burst/tuning and never sacrificed; engine Friendly Companion priority now `salon`=700 > Toy Guard 450 > Silver, so it targets Salon Members. Final 27.09@10k (drop vs 27.45 due to Lost Legacies/To the Moon and Moonsign constraints requested), MA R1 99.5%, 25.5 actions, 0 errors; simulate-all 100 clean.

- **Jahoda Lost Legacies unlock rule (user clarification)**: Lost Legacies is unlocked after To the Moon -> Stormterror's Lair -> MA sequence (tutors/MA no longer in hand); if `flag two_ma` is set (both MA copies already played, no MA left in deck), Lost Legacies is allowed even with tutor cards in hand. Updated all 3 Lost Legacies play rules with `(flag two_ma || (no tutor in hand))`. Final 27.21@10k, MA R1 99.5%, 26.9 actions, 0 errors; self-test 205/205; simulate-all 100 clean.

- **Jahoda Lost Legacies/Lair with two_ma fix**: Lost Legacies now allowed after first MA (`ma_equipped`) for free cycle, or with `flag two_ma` even with tutors in hand; when `flag two_ma` is set, search plays To the Moon / Stormterror's Lair / Witch's Homework are blocked (no MA left in deck). This recovered the average: **27.66@10k** (median 28, P10 25, P90 31, MA R1 99.3%, 27.3 actions, 0 errors). Note: To the Moon -> Lair -> MA remains priority over Lost Legacies; Lost Legacies is last resort/cycle, not a better plan.

- **New experimental deck/policy: Linnea + Furina + Jahoda — Pot of Greed**: added preset [15] from user share code J0HhA2wQ... (decoded characters Linnea/Furina/Illuga → kept Linnea/Furina/Jahoda, cards unchanged except −2× Elemental Resonance: Woven Stone (illegal with only 1 Geo) +1× Genius's Upgrade Technique +1× The Power of Research). New policy `policies/linnea_furina_jahoda_pot_of_greed.policy` (name "Linnea + Furina + Jahoda — Pot of Greed"): draw-engine workflow (Genius+Cleaning, Moonsign+Seats/Purr, Boar Princess, Flowing/Heart, Narration+A Blessing dice, Countdown to Show 1/2/3 chain, Strategize, Sing Your Heart Out, Shadow/Lyresong replay, Lost Legacies last), attack core MA/Capture/burst/Lumi/Salon. Engine fixes: Countdown discarded from hand now places next Countdown on top of deck (deck end = draw top), Moonsign CR only cost>=1, Friendly Companion prioritizes Salon; added policy predicate `any_artifact`. Final **17.74@10k** (median 19, P10 7, P90 24, MA R1 75.3%, 27.4 actions, 0 errors); self-test 210/210; simulate-all 100 clean. Deck share code J6Hh3GwgJkIQBJcgCmJABqQhD9JAOPQjEIIxRQMkEFKBRwgkE3IRXjMlE+Kxf4onGPAA.

- **Pot of Greed draw shell adapted from user example decks** (decoded Ineffa+Hilichurl/Tulpa+Flins lists: both run Revelrous Beats ×2, Narzissenkreuz Adventure ×2, Boar ×2, Countdown ×2, Strategize ×2, Cleaning ×2, Heart/Lyresong/Shadow): swapped Pot of Greed deck −Gambler's Earrings −1× Genius −1× Power of Research −Sing Your Heart Out, +2× Revelrous Beats +2× The Narzissenkreuz Adventure. Policy added draw rules for Narzissenkreuz (draw1+Adventure, dup Bow/Nod-Krai in our team) and Revelrous Beats (draw2 + Omni if >1 Artifact in hand). New share code `J0LhBGwgJmIQBqQgCnJAB/QhD9JBHgMhEOIxOAgkEFKBRTEkE3IxRzslGOKhf4onIPAA`; **17.75@10k**, median19, P10 8, P90 24, MA R1 80.3%, 28.2 actions, 0 errors. Still not guaranteed full-deck R1; examples rely also on Ineffa/Flins Electro shell.

- **Linnea + Furina + Illuga optimized**: deck 8 updated −2× Countdown to the Show: 3 −Opera Epiclese +2× The Legend of Vennessa +Moon and Homeland (keep Woven Stone ×2 for free Geo dice); policy rewritten from Jahoda top workflow v10 + Woven Stone play rules. Variants @10k: I1 old deck + new policy 26.17; I2 new deck 27.43 (best; MA R1 98.9%, 27.2 actions, 0 errors); +copy Fierce 27.42; +2nd Moon 27.37; exact Jahoda deck with Illuga 27.25; −Woven+Changing 27.23; −Vennessa+Opera 27.46 (within noise, lower MA R1 98.0, not kept). New share code `J0LhBmwgJmLQHaQjCoJAOMEkDFIQRekkDmKQR/QkD3JBagMmEKIxfzEnE/ISggQoICAA`; row moved near top (27.43). Temp XIlluga removed (16 presets), self-test 210/210, simulate-all 100 clean. Gap vs Jahoda 27.66 (~0.23) is Jahoda's free Purr fodder; 30 avg still needs more dice/damage efficiency.
- **Jahoda top deck + draw/dice shell test**: swapped Ultimate Surfing + Changing Shifts (and 2nd Flowing in J3) for Revelrous Beats / Narzissenkreuz Adventure with policy play rules: J1 (Revelrous+Narz) **27.64@10k** MA R1 99.7%, J2 (2 Revelrous) 27.60, J3 (2 Revelrous+Narz) 27.57 vs baseline **27.66@10k** → neutral/slightly worse; top deck already 99.6% MA R1 and draws enough, extra draw cards cost dice that are better spent on damage. Temp XJahoda removed (16 presets), self-test 210/210, simulate-all 100 clean.
- **Jahoda top deck + Boar/Gladiator/0-cost artifacts dice engine test**: D1 −Ultimate −Changing +Boar Princess +Gladiator's Triumphus (policy plays Boar before artifacts, Gladiator/Heart/Golden on Furina to replace and trigger Boar Omni): **27.36@10k**; D2 −Ultimate −Changing −Flowing −Shadow +Boar +Gladiator +Heart +Golden: **26.86@10k** vs baseline **27.66@10k** → worse. Boar caps 2 Omni/round and replacement destroys Flowing/Shadow value; extra 0-cost artifact slots don't pay back. Temp XJahoda D removed (16 presets), self-test 210/210, simulate-all 100 clean.
- **Illuga MA deck + dice cards test** (Power of Research, Boar Princess, Opera Epiclese): K1 (replace Blessing/Flowing/Shadow) 26.44, K2 (Blessing/Genius/Shadow) 26.46, K3 (2 Blessing/Shadow/Flowing +2 Power) 25.80, L1 (Lost+Moon -> Power+Opera) 25.89, L2 (Lost+Moon -> Power+Boar) 25.96 vs baseline 27.43 → all worse. Boar needs equipment replacement (only Flowing/Shadow artifacts, replacing loses draw); Power costs 1 die for random die only on cost>=3 cards (net ~0); Opera costs 1 die for 3 dice but only 2 rounds and takes a slot from core engine. Temp XIlluga removed (16 presets), self-test 210/210, simulate-all 100 clean.
- **Illuga MA deck + Fell Dragon package test**: F1 (−Lost −Moon +2 Fell Dragon's Awakening, policy plays Fell and Friendly triggers it) 25.34@10k; F2 (−Lost −Genius +2 Fell) 25.31 vs baseline 27.43 → worse without kill rewards. Engine already supports Fell Dragon + Friendly Companion/Fierce trigger and Gambler's Earrings (+2 Omni on opposing character defeat), but benchmark dummy has 100 HP single target and never dies in 2 rounds, so kill-based dice snowball (real-game Fell+Lumi/Friendly kills + Gambler) is absent from simulator benchmark. Temp XIlluga removed (16 presets), self-test 210/210, simulate-all 100 clean.
- **Share code format update (new official obfuscated format)**: current game codes are 68 base64 chars = 51 bytes; last byte is an offset added to every byte, remaining 50 bytes are even/odd reordered and packed as 34 12-bit IDs (last 0). Old codes (last byte 0 / ending AA) are a special case. Updated `decode_share_code`/`encode_share_code` in `rust-sim/src/model.rs` and `simulator/engine.mjs`; verified against 2026 TapTap code and our old codes. (Our encoder emits offset 0; valid but may not avoid blocked-word filter.)
- **Community Linnea + Hydro Tulpa + Jahoda Fell Dragon deck decoded**: `KMLjiwwZJ6ITu4AcKKPxBJghDTOhBcshIkPTB0YhJWNRH/UiEONCKwQkEYMySE0lFXEB` = Linnea/Hydro Tulpa/Jahoda; 2 MA, 1 Gambler's Earrings, 2 Chang the Ninth, 1 Lost Legacies, 2 Moonsign, 2 Strategize, 2 Vennessa, 2 Sunyata Flower, 2 Countdown to Show 3, 2 Ultimate Surfing Buddy, 2 Fell Dragon's Awakening, 2 Narration Footnotes, 2 Blessing From M, 2 Narzissenkreuz Adventure, 1 Morning Mist, 1 Genius, 2 Cleaning Time. Adapted preset-13 policy + Friendly Companion rules: 18.26@10k (MA R1 68.2%, P10 2, max 42); mulligan expansion 17.32; −Gambler +Witch's Homework 19.52. Worse in dummy benchmark than preset 13 (23.15) because Gambler's Earrings is inert vs 100HP dummy and the deck cut tutors (Witch/Lair/To the Moon/Flowing) for kill-reward/real-game cards (Gambler/Chang/Vennessa/Ultimate). Confirms kill-snowball deck is built for real opponents, not damage-only dummy. Temp decks removed (16 presets), self-test 210/210, simulate-all 100 clean.
- **Linnea + Illuga + Mavuika — PvP (bot Retaim list)**: preset 9 replaced with community PvP list (Lost, Witch×2, Humanity's Name, Strategize×2, Scions, Moonsign×2, Countdown×2, Blessing×2, Cleaning×2, Gambler's, Ultimate×2, Fell×2, Lava Blessing, Narration×2, MA×2, Chang×2, Seelie×2, Genius); policy `policies/linnea_illuga_mavuika.policy` rewritten from preset 13 + Scions/Seelie/Flamestrider/Friendly/Aedon/Illuga/Mavuika rules, fighting_spirit metric added to policy engine (mod/parser/runner), mulligan MA/Narration/Witch/Strategize, Countdown/Lost fallback, full Capture fallback, second MA R1, Illuga switch when Linnea cannot Capture, Mavuika burst when fighting_spirit≥3. Dummy @10k: 21.40 (median 22, P10 14, P90 27, max 41, MA R1 88.9%, 23.1 actions, 0 errors); lower than dummy-optimized decks as expected (PvP list). Share code `JzLiA20gHULgBJcgDGKgBsohDdKQONkkD0JARfQkGFKhR4okG3KRaromG6Khf+EnIPAA`. Table row updated/moved.
- **Mavuika Fighting Spirit engine fix**: Mavuika passive now gains +1 Fighting Spirit on every Normal Attack by any of your characters (Linnea Capture Protocol included), matching official card text; previously only Mavuika's own NA/ring triggered. Linnea+Illuga+Mavuika PvP policy re-tested @10k: 21.51 (MA R1 89.9%, 23.1 actions, 0 errors; max 40). Table updated 21.51.
- **Linnea + Columbina + Mualani — PvP (莉邪-3, Tideseal → Vennessa)**: added preset 16 with 2× Vennessa replacing 2× Tideseal Stone; new share code `J2HiTGwYG6HBir4gJzLyBH8gB0LQBn0gEGIxHgMhIeLSOEUkJHJQR/QlD+JBagYmEKAA`; policy `policies/linnea_columbina_mualani.policy`. Engine additions: Mualani (Cooling Treatment/Surfshark Wavebreaker/Boomsharka-laka + Shark Missile summon), Fruit of Fulfillment (+1 dmg, draw 2, catalyst weapon), Where Is the Unseen Razor? (return weapon to hand + next weapon -2 dice), Night Realm's Gift: Crests and Troughs (Mualani switch-in triggers random friendly summon End Phase 1/round), Mualani added to talent owners, policy predicate any_weapon_equipped. Dummy @10k: 18.05 (median 18, P10 12, P90 24, max 33, MA R1 90.8%, 21.3 actions, 0 errors). Value/control PvP list, lower dummy score expected.
- **Linnea + Jahoda + Mualani — PvP (莉邪-2)**: added preset 17 from user share code KKL... (Linnea+Jahoda+Mualani; MA×2, Gambler's, Chang×2, Seelie×2, Lost, Moonsign×2, Strategize×2, Countdown×2, Ultimate×2, Fell×2, Narration×2, Blessing×2, Narzissenkreuz×2, Genius, Cleaning×2, Witch×2, Night Realm's Gift). Policy `policies/linnea_jahoda_mualani.policy`; dummy @10k 19.96 (median 21, P10 14, P90 25, max 36, MA R1 90.2%, 22.3 actions, 0 errors). Better than 莉邪-3 Vennessa (18.05) on dummy; PvP value/snowball list.
- **Linnea+Furina+Columbina Fell/Fruit test (temp)**: deck variant: −2 To the Moon, −2 Stormterror's Lair, −1 Genius, −1 Shadow of the Sand King; +1 Fell Dragon's Awakening, +1 Gambler's Earrings, +1 The Power of Research, +1 Where Is the Unseen Razor?, +1 Fruit of Fulfillment, +1 Woven Waters; chars Linnea/Furina/Columbina. Policy adapted from top + Salon R1 + Fruit/Razor/Fell/Woven rules. @10k: 22.93 (median 24, P10 15, P90 30, max 37, MA R1 92.0%, 24.6 actions, 0 errors) vs baseline 27.66 and no-Salon 21.80 → +1.13 over no-Salon but −4.73 vs full Salon baseline; MA R1 dropped from 99.4/99.6 to 92.0 due losing To the Moon/Lair tutors. Temp preset removed (18 presets). Self-test 220/220, simulate-all clean.
- **Isolated Jahoda → Columbina test (same deck 0 list/policy)**: Linnea+Furina+Columbina with identical 30 cards (still no Woven Waters/Fruit) and top policy @10k = 27.84 (median 27, P10 25, P90 31, max 38, MA R1 99.1%, 26.3 actions, 0 errors) vs baseline Jahoda 27.66 → NOT a drop (within noise/closer +0.18). Therefore the 22.93 drop in the Fell/Fruit combo came from cutting 2 To the Moon + 2 Stormterror + 1 Genius + 1 Shadow and adding 1-of Fell/Gambler/Power/Razor/Fruit/Woven (MA R1 99.6→92.0), not from Columbina. Temp preset removed (18 presets).
- **Fell-focused policy retest on temp Columbina combo (22.54@10k)**: adding early Narration/Blessing/Fell/Friendly/Ultimate rules to combo deck lowered to 22.54 (MA R1 89.6%) vs prior 22.93; early Narration/Blessing/Fell compete with MA setup. Fell scaling confirmed (1+Effect per trigger, up to 5; Friendly/Fierce retrigger; A Blessing discards Toy Guard +1 Effect), but with only 1 Fell and no support-discard usage engine/policy not optimized it doesn't offset losing To the Moon/Stormterror MA consistency. Temp preset removed (18 presets).
- **Fell R2 dedicated policy on Columbina combo deck**: hold Fell to R2, early Narration/Blessing on Toy for Fell stacks + dice, Woven/Power/Fruit/Razor, Fell R2 + Friendly (Fell included) + Ultimate when Fell/Fierce/Toy. @10k: 23.57 (median 25, P10 16, P90 30, max 39, MA R1 92.8%, 25.1 actions, 0 errors) vs 22.93 base combo / 22.54 earlier Fell attempt / 27.66 baseline. Confirms Fell scaling helps (+0.64 vs combo) but 1 copy + losing To the Moon/Stormterror tutors still leaves gap. Temp preset removed (18 presets).

- **New deck/policy: Linnea + Furina + Illuga — Silver OTK (preset 18)**: user deck `J0Dh/GwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA` decoded and saved as preset 18 (19 presets, no temp presets); dedicated policy `policies/linnea_furina_illuga_silver_otk.policy`. Engine: Quick Knit auto-target no longer scores Silver (prefers Salon/Fierce/Toy, avoids delaying Silver explosion). Policy findings: 2-round benchmark means Quick Knit is dead (usage extension never triggers extra End Phase); Silver must be played R1 after Salon and never replayed (refresh usage=2); Furina start casts Salon R1 with full-hand tuning fodder; R2 discounted Capture + second MA generate Friendly/Fierce tokens, played Fierce+Friendly before Silver explosion; spare dice upgrade Impressive Strike via Countermeasure; tuning hierarchy saves fodder and discards spare Silver tokens. Final **25.39@10k** (median 26, P10 18, P90 33, max 41, MA R1 73.4%, 24.6 actions, 0 errors); MA-R1 games avg ~28.1 vs no-MA ~18.7. Self-test 225/225, simulate-all 100 clean; table row added, `deck testati.md` reduced to the sorted table only.
- **Silver OTK R2-only variant test (user question)**: keeping Furina active in R1 for pure draw/setup (no MA/Silver/Capture R1) and doing Silver R2 one-shot scores 15.85@10k vs 25.39 for the saved policy: Silver played R2 only triggers once (usage 2→1) unless Fierce retriggers it, and Silver+Fierce token generation is unreliable; saved policy keeps Furina Salon R1 and plays MA/Silver R1 for guaranteed R2 explosion.
- **Quick Knit swap (user dislike) — Silver OTK preset 18**: replaced Quick Knit (`332012`, never played in 2-round benchmark) with **Opera Epiclese** (`321017`), added R1 rule `try play "Opera Epiclese" if can_play("Opera Epiclese") && (can_skill("Salon Solitaire") || hand_size >= 3)` (cost 1 R1 die, creates active-element die at R2 start), removed Quick Knit tune rules. @10k alternatives: Changing Shifts 25.31, Leave It to Me! 25.14, Moon and Homeland 24.98, second Genius 25.41, second Vennessa 25.38, second Heart 25.02, Opera 25.43 vs Quick Knit baseline 25.38. Final **25.49@10k** (median 26, P10 18, P90 33, max 40, MA R1 73.7%, 24.5 actions, 0 errors). New share code `J0HhNmwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA`; self-test 225/225, simulate-all 100 clean, temp presets/policies cleaned.
- **Opera Epiclese → Fell Dragon's Awakening (user request, Silver OTK preset 18)**: swapped card `321017`→`332051` (share id 310→515), removed R1 Opera rule, added late-R2 Fell rules (tune to 2 same, play after burst/Lumi/Countermeasure/final Capture so it is last summon and inherits expiring-summon stacks: up to 5 Piercing). Policy variants @10k: before draws 25.28, end after Capture 25.32, after draws before Capture 24.79, threshold 3 dice 25.13, mulligan keep Fell 25.25, Lost guard 24.95, A Blessing discard Toy 24.66; final saved run **25.24** (median 26, P10 17, P90 33, max 43, MA R1 72.3%, 24.3 actions, 0 errors) vs Opera 25.49 (slight user-directed tradeoff; single Fell copy as requested, Gambler's untouched). New share code `J0LhA2wQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA`; self-test 225/225, simulate-all 100 clean, temp files removed.

## Sessione 2026-12-24/25 — Fell Draw, replay log 11–12/14–17, lezioni PvP

- **Deck Fell Draw dell'utente (preset temp testato e rimosso; non promosso)**: share code `J3LhR2wgJkLSBH8gJ2LyBmojJoKgOMETDBESMR0QDzFAA/QgDjKQA+kMJKBSykUYJKAA`. Rispetto al preset 8 attuale: −2× Shadow of the Sand King, −1× Moon and Homeland, −2× To the Moon; +2× Fell Dragon's Awakening, +2× Chang the Ninth, +1× Countdown to the Show: 3; restano 2× Lair/Woven/Flowing/Genius/Cleaning/MA/Witch/Narration/Moonsign/Strategize/Legend, 1× Lost.
- **Benchmark Fell Draw @10k (dummy 2 round)**: preset 8 riferimento **27.46** (mediana 28, P10–P90 24–31, MA R1 98.9%, 27.1 azioni). Fell Draw: policy base che gioca Chang/Countdown **26.07**; policy utility (mulligan solo core senza Chang/Countdown/Fell, Countdown solo R1, Chang solo a fine turno con 0 dadi, Fell tardi R2) **26.60** (mediana 27, P10–P90 22–31, MA R1 97.5%, 26.3 azioni); policy damage-max (ignora Chang/Countdown) **26.86** (P10–P90 24–31, MA R1 96.3%, 26.0). Varianti peggiori: keep Fell in mulligan 26.03; Fell presto 25.44. Fell contribuisce pochissimo nel dummy (~+0.1, giocato ~13% partite); il valore è chiusura/Piercing PvP. Chang giocato presto −0.3/0.4 danno; Countdown R1 dà +1.2–1.4% MA R1 ma −~0.25 danno; Countdown R2 peggio. Preset e policy temp rimossi, repo pulito.
- **Lair prima di Witch (matematica)**: con 2 MA, se Lair è in mano in R1: Lair(2)+MA1 scontato(1)=3 e resta in campo; R2 Witch(1)+MA2 scontato(1)=2 → totale tutor+MA 5, contro Witch(1)+MA1(2)=3 e R2 Lair(2)+MA2(1)=3 → totale 6. Si risparmia **1 dado totale** (in R2), perché Lair sconta 1 Talent/skill costosa una volta per round e ha usage 3; Witch costa 1 ma non sconta. Con un solo MA, Witch è più economico; con 2 MA, Lair prima.
- **A Blessing From 'M' su Silver Capybara**: a usage 2 dà 2 dadi senza esplosione (official log game14/16); a usage 1 in official log detona Silver (danno = Ferocity; osservato game6 e P0 in game14 step77). Il simulatore Rust non modella ancora la detonazione a usage 1 di A Blessing su Silver.
- **Replay/annotazioni log 11–12/14–17**: aggiunti `data/replay_annotations_game14.json`, `game15`, `game16`, `game17` e relativi `GAME*_ANNOTATIONS_JSON` in `src/replay.rs` (oltre a game9–12). I log ufficiali continuano a troncarsi a `phase=end/action` senza `gameEnd` (probabile timeout/export): game14, 16, 17 finiscono prima della risoluzione di End Phase con posizione vincente di TechAle; game15 ha gameEnd winner P1 con TechAle ancora vivo (Furina 3 HP vs Columbina 9: probabile resa/timeout).
- **Game 14 (Fell Draw vs Linnea/Illuga/Mavuika)**: unico errore annotato step15 Witch prima di Lair (severità 1); step49 A Blessing su Silver u2 non detona, neutro perché secondo Silver in mano. Bene: R2 tank Illuga→3 preservando Furina 12; Fell usage 1 ma effect 4 + Lumi Super 2 = 6 esatti su P0 Linnea 6→0; finale switch Furina→Linnea 3 come sacrificio calcolato per salvare Furina 4 mentre Silver F2 chiude su Mavuika 1/2.
- **Game 15 (Fell Draw vs Lauma/Furina/Columbina, sconfitta)**: errori gravi: step27 switch Furina→Illuga a fine R1 (inutile, innesca 4 switch totali e fa prendere a Illuga 5 danni di fine R1 9→4); step56 switch Furina 10→Illuga 5 prima di End Phase (i 5 danni uccidono Illuga 5→0; restare su Furina scendeva a 5 e Illuga 5 sopravviveva). Matchup: P1 con **Zeitlind ×2** cura 1 ogni volta che TechAle gioca carte non iniziali (Silver, Toy, Lumi, Chang, A Blessing, Cleaning; fino a 2 trigger per round per copia) + Bloom Blessing: Amrita + Hall of a Thousand Pillars: ogni token cura l'avversario; servono burst/lethal concentrati, non tanti summon. Fell usage 1 effect 4 + Salon R3 hanno comunque ucciso Lauma 5→0 e portato Columbina 8→3.
- **Game 16 (Fell Draw vs Kokomi/Mona/Escoffier, 0 errori)**: apertura **Furina iniziale** → Salon R1 → un solo switch a Linnea per MA/Capture, risparmia 1 switch rispetto all'apertura standard. Kokomi KO a R2 roll poi **rianimata 0→1 da Teyvat Fried Egg** (finirla subito con qualsiasi danno). R2: 4 Capture Protocol su Escoffier, Lair→MA2, Friendly su Salon, Silver F7 a fine R2 elimina Escoffier e Mona; finale Linnea 7/Furina 8/Illuga 7, 8 dadi, Capture Protocol letale su Kokomi 1; log troncato prima del lethal.
- **Game 17 (Fell Draw vs Wayward/Neuvillette/Barbara, 0 errori dopo correzione)**: catena switch R3 Furina↔Illuga (step62/65/68/70/72) e switch a Linnea solo dopo fine turno P1 (step79): **motivo valido**, P1 con 2 dadi/carta può fare 1 danno Cryo e **Freezare** Linnea (bloccando burst/Capture); tenere Linnea in panchina fino a fine turno P1 è corretto. Costo: 4 switch extra Furina↔Illuga (4 dadi); se basta proteggere Linnea, restare su Illuga (senza aura, non Freezabile) per tutto il turno P1 risparmia quei 4 switch. Fine R3 board Salon u2 + Toy u2 + Fierce u1 + Fell effect 4 u2, Linnea10/Furina9/Illuga6 vs Wayward3/Neuvillette10/Barbara4: End Phase fortemente vinta ma log troncato prima della risoluzione.
- **Lezioni ricorrenti game 6–17**: (1) mai switch a Illuga a fine round per tankare (passivo in panchina; costa 1 dado e spesso innesca catene/ping-pong; eccezione: se il danno di fine turno ucciderebbe l'attivo più prezioso, sacrificare l'attivo a HP più basso — non il tank da 8-10 se subisce 5). (2) Non spendere la Combat Action per Capture extra/costose se mancano i dadi per switch Furina+Salon R1; un solo Silver basta, il doppione è fodder. (3) Lost Legacies solo dopo aver giocato engine 0-cost (Genius/Moonsign/Cleaning/Seats/Narration) e quando la mano è davvero morta. (4) Giocare le carte generate/0-cost nello stesso round (Lumi, Moondrift, Friendly, Fierce, MA2) e Fell in coda R2/R3 dopo gli scarti summon. (5) Salon prima di Silver; Narration prima delle Capture; se Salon viene rimosso, ricastarlo prima di altro. (6) Una Combat Action per turno: MA2 + burst non concatenabili; non contare missed lethal illegali. (7) Risparmiare tempo/timer: molti log finiscono senza gameEnd proprio con lethal/board a favore; chiudere appena il lethal è disponibile e non tirare partite a R4 contro engine di sustain.


## Sessione 2026-12-25 — Bot duel system + Varka/Linnea PvP policies

- **Varka/Sethos/Columbina policy (preset 19) dummy**: `policies/varka_sethos_columbina.policy` optimized from exploratory draft (mechanically correct but ~4-7 damage) to **11.47@10k** (median 12, P10-P90 8-15, max 21, 20.4 actions, 0 errors). Key rules: Streaming Song T1 → Sethos Ancient Rite → For None/Windbound → NAs; Boar/artifact replacement/Shadow/Lyresong engine; `wind_safe` lookahead prevents casting Windbound when the remaining dice cannot fund a follow-up NA (or when skipping enables two physical NAs); targeted tuning of disposable cards; energy/burst via burst-tuning when 3 energy and no NA discount. Engine fixes: Boar cap no longer resets on playing a second copy; `Lotus Flower Crisp` expires at end of round. Main dummy policy intentionally omits voluntary tank switch.
- **Separate bot-vs-policy duel system**: new `src/duel.rs` + CLI `--duel <pA> <pB> --duel-rounds N --simulate N` (and `--deck-a/--deck-b`). Each side owns independent `Client`; synchronized HP/auras/KOs/active switch/shields; `pending_damage` records each damage instance in the engine so multi-hit bursts/summons apply sequentially and carry to the next character on KO (overkill discarded). Cross-side mechanics implemented: Zeitlind heals when opponent plays a card not in their initial deck (copies×2 uses/round); I'd Rather Lose Money Myself... creates Omni (owner not ended) or Shield (owner ended) via engine `dice_gained_action` gross-gain counter (covers card-effect dice gains, Gambler/Boar/etc.); Gambler's Earrings +2 Omni on KO (max 3); Heart draw once/round; Lotus -3 next damage instance; `end_round` only for actor side, then sync to opponent. Simplifications documented in README (mid-action KO reaction recomputation on dummy aura, trigger-window ordering, etc.). `--self-test` 230/230, `--simulate-all 100` clean.
- **Policy DSL additions**: top-level `reset_flags_each_round`; metrics `ally_total_hp`, `ally_lowest_hp`, `ally_alive`, `enemy_total_hp`, `enemy_lowest_hp`, `enemy_alive`, `char_hp("Name")`, `active_dice`, `boar_omni`; predicates `has_artifact("Name")`, `active_status("status")`, `lyresong_discount`, `hp_ge("A","B")`.
- **Varka PvP policy** `policies/varka_sethos_columbina_pvp.policy`: keeps max 1 Zeitlind, plays I'd Rather Lose early (never tunes it), protects Lotus/Zeitlind/Rather Lose from tuning, HP-aware tank: switches to healthiest of Columbina/Sethos when Varka HP<=8 or only 1 die left (and not holding Lotus), keeps tank for rest of round; Lotus on active with leftover dice; Gambler for KO snowball; Sethos/Columbina fallback offense (Sethos Royal Reed Archery/Piercing, Columbina skills, tuning to active element) when Varka is KO; `reset_flags_each_round` lets generic R2+ stage repeat. Final 5k duels: **64.2%** vs standard Linnea policy, **44.1%** vs Linnea PvP policy (Linnea 55.9%; no draws).
- **Linnea PvP policy** `policies/linnea_furina_illuga_pvp.policy`: copy of deck8 MA policy + `char_hp("Linnea") > 0` guard on switch-back to Linnea, relaxed Furina burst/normal fallback, Illuga fallback (burst/Dawnbearing/Oathkeeper + tune) in both r2_furina and r2_linnea; rounds 8. Final 5k: **96.0%** vs standard Varka policy (49 draws), head-to-head 55.9% vs Varka PvP (near-even; both specialized policies win their baseline matchup).
- Policy `linnea_furina_illuga.policy` unchanged (standard dummy ~27.4). New files saved: `policies/varka_sethos_columbina_pvp.policy`, `policies/linnea_furina_illuga_pvp.policy`; README updated with duel usage/metrics; `deck testati.md` row added for preset 19 (11.47@10k) with PvP notes. Final self-test 230/230, simulate-all 100 clean, 10k Varka dummy benchmark recorded.

- **Varka PvP vs Linnea PvP — follow-up tuning (2026-12-25)**: fixed duel End Phase order to start with the first player (was always side 0). Varka PvP improved from 44.1% to final **53.3% vs Linnea PvP (10k, 0 draws)** and **79.3% vs standard Linnea (3k)**, mainly via: no Gambler equip (Gambler used as tuning fodder in every tune block, +~4-5%), no fallback artifact equips on non-Varka active (only active Chicken remains), Boar guard `char_hp("Varka") > 0`, RatherLose/Zeitlind moved to top of round stages, fallback artifacts removed, R2 tank threshold Varka HP<=8 (R1 stays <=5), lethal fast-path gating setup when active Varka, enemy active HP<=4 and NA/Windbound/Burst playable, mulligan keep core+PvP excluding Lotus/Rather (drawn copies still played). Rejected as harmful/noisy: early tank at HP<=6 (or even <=3), tank threshold <=10, gating all setup/draw at low Varka HP, disabling fallback Ancient Rite when Sethos is last, fallback Vennessa, extra fallback tuning, Heart/other artifact final ordering, no-Lyresong/no-Shadow/no-Strategize, keeping Gambler. Final policy saved; self-test 230/230 and simulate-all 100 clean.
- **Linnea PvP refinement vs Varka PvP (2026-12-25)**: added a fast-race block at the top of `r2_furina` and `r2_linnea` guarded by `ally_alive <= 2` (any friendly KO). Before any setup/draw/tuning it plays immediate attacks: Linnea Memo burst (energy>=2), Super-duper Lumi, Countermeasure, Capture Protocol (first with ma_equipped, then paid even without MA), standard Lumi; Furina Let the People Rejoice, Soloist's Solicitation; Illuga Shadowless Reflection, Dawnbearing Songbird, Oathkeeper's Spear; plus Furina Salon Solitaire after the attacks if missing. This lifted Linnea PvP from ~46% to **69.0% vs Varka PvP (10k, 0 draws)** and **97.5% vs standard Varka (3k, 17 draws)**; Varka PvP is now 31.0% in the head-to-head. Key lesson: once one Linnea character is KO, greedy setup (Genius/Moonsign/Cleaning/tuning) gives Varka's Sethos/Columbina fallback free turns and loses the race; attacking immediately with every living character wins. Rejected/no-effect probes: broad A Blessing in R2 (+0.4 to +0.5 noise only, later fast A Blessing hurt), Furina burst at very top before setup (~same/slightly worse), early lethal-only attacks at enemy HP<=4 with no `ally_alive` guard (neutral), adding enemy_total_hp thresholds to the guard (worse than ally_alive<=2 alone), Linnea HP thresholds added to guard (worse), fast Fierce/Silver setup before attacks (roughly same as without). Saved `policies/linnea_furina_illuga_pvp.policy`; README/deck testati updated; self-test 230/230 and simulate-all 100 clean.
- **CORRECTION — Fast Actions vs Combat Actions in duel (2026-12-25)**: previous session explanation ("Genius/Moonsign/Cleaning/tuning waste a turn") was based on a simulator bug: every policy action alternated turns. Official rules (rules.md): Event cards such as Genius's Upgrade Technique, Moonsign: Ascendant Gleam, Cleaning Time, Strategize, Woven Stone, Narration, equipment/artifacts/supports, and Elemental Tuning are **Fast Actions** — the same player continues acting. Only Skills, switches (unless Fast Action via Leave It to Me / agile_switch / Katheryne), cards tagged `Combat Action` (Master Adventurer, For None May Take), and declaring Round End are **Combat Actions** that pass the turn. Also the first player to declare Round End becomes first player next round and resolves End Phase first. Fixed `DuelStepResult` (`pass_turn`) + duel loop/end-phase order. Corrected benchmarks with saved policies: Varka PvP vs Linnea PvP = Varka 30.2% / **Linnea 69.8%** (10k, 0 draws); Linnea PvP vs standard Varka = **99.2%** (3k, 11 draws); Varka PvP vs standard Linnea = 87.7% (3k, 0 draws); Linnea PvP without fast-race block (old `/tmp/linnea_pvp` fallback version) = 42.6% vs Varka PvP (2k), so fast-race block still worth ~+27 points. Real mechanism of fast-race: with one ally KO it prioritizes attacks with available dice before spending them on setup/draw, instead of "saving opponent turns"; Fast setup cards do not hand the turn over. Docs (README, deck testati) updated with corrected numbers and action-type description. Self-test and simulate-all to re-run after fix.
- **Linnea PvP start comparisons (2026-12-25)**: created `policies/linnea_furina_illuga_pvp_furina_start.policy` and `policies/linnea_furina_illuga_pvp_illuga_start.policy` (same PvP logic with start active Furina or Illuga; Illuga does Fast setup then switch Furina -> Salon -> Linnea; Furina does Salon -> Linnea). Added split-by-first-player stats to `DuelSimResult`/CLI (`Primo P0`/`Primo P1`). 10k duels each vs Varka PvP (5k per split, 0 draws):
  * Linnea start baseline: **Linnea 69.3%** overall · Linnea first **67.5%** · Varka first **71.0%** (Varka 30.7% overall).
  * Furina start: **Linnea 38.4%** overall · Linnea first **46.1%** · Varka first **30.6%** (Varka 61.6%).
  * Illuga start: **Linnea 30.1%** overall · Linnea first **31.1%** · Varka first **29.0%** (Varka 69.9%).
  Forcing Furina to stay active R1 (removing r1_furina switch-to-Linnea) was quickly screened at 300 games and dropped to ~26% Linnea win, so the start variants above are the intended adapted policies. Conclusion: preserving Linnea by starting Furina/Illuga loses too much tempo/MA setup; starting Linnea remains best overall. Furina start has a large first-player dependency (+15.5 points when Linnea goes first) because Salon can be established before Varka's Sethos/Electro turn; Illuga start pays an extra switch with no benefit. Docs updated; self-test/simulate-all to verify.
- **CORRECTION — Gravity Interference / Columbina passive (2026-12-25)**: user asked whether Gravity Interference after Lunar-Charged reapplies Electro. Checked `gts-data/characters/hydro/columbina.gts` id 112174: once per Round after opponent receives Lunar-Charged/Bloom/Crystallize, Gravity Interference deals **1 normal matching elemental DMG** to opposing active (Electro for Lunar-Charged), NOT Piercing and NOT no-reaction. After Lunar-Charged consumes auras, this 1 Electro hit **reapplies Electro** and can be shielded/reduced/trigger reactions (Reaction bonus itself was already +1; Gravity Interference extra hit is a separate normal damage instance). Fixed `src/engine.rs` Gravity Interference call from `DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true }` to `DamageOpts::effect()`, and updated log text. Reran all final benchmarks with fix (10k each, split 5k):
  * Start Linnea Linnea PvP vs Varka PvP: Varka 34.5% / **Linnea 65.5%** (Linnea first 63.3%, Varka first 67.6%).
  * Start Furina: **Linnea 35.1%** (Linnea first 41.9%, Varka first 28.2%).
  * Start Illuga: **Linnea 28.2%** (Linnea first 28.1%, Varka first 28.3%).
  * Linnea PvP vs standard Varka: **99.1%** (3k, 10 draws).
  * Varka PvP vs standard Linnea: **91.0%** (3k).
  * Old Linnea PvP without fast-race block vs Varka PvP: 44.0% (2k), so fast-race block still ~+21 points. Updated README, deck testati, strategy.md. Self-test 230/230, simulate-all 100 clean. Earlier numbers (69.8% Linnea etc) were before this Gravity Interference correction and are superseded.
## Mega mechanics audit — decks 8/19 (2026-12-25)

- **Scope**: deck 8 Linnea+Furina+Illuga and deck 19 Varka+Sethos+Columbina, including all generated tokens/Items and shared core rules; authoritative source `gts-data` 7.3.50 and `src/port` constants/reaction helpers. 298/298 self-tests pass; `--simulate-all 100` 20 decks 0 invariant failures.
- **Engine/duel fixes**: gts cost-reduction priority same→element→unaligned for CR/omni reductions; Elemental Tuning rules (not Discard; no Omni/current element); no discard reshuffle; overdraw no hand/discard triggers; end-of-round draw keeps old per-round usage then resets before Moon/action-phase start; To the Moon CR on drawn card; Moonsign topmost non-free deck card; Cleaning Time distinct basic dice; Summon DMG Increase one stack (+1) per summon hit; Universal Revelry stack per hit/heal incl. 0-damage events; Linnea external summon notifications; Varka Sturm/infusion/event token/prepared skills + official Prepare Skill action lock (Varka/Dehya) and immediate For None May Take after-skill hooks; Sethos Twilight/Black Kite lowest-HP Piercing metadata/Thunder Convergence ordering/Ancient Rite non-damage reactions; Columbina Moondew passive + full Lunar Domain (LEC no bonus, Thundercloud 2/3, Bloom CR, Crystallize Moondrift, 3 Conductive, usage 3 max-refresh); Gravity Interference normal matching DMG; Gravity Ripple refresh; Moonshift/Moondrift Harmony 2 Geo; Quicken Catalyzing Field; Illuga passive name/positive-cost/once; Nightingale/Salon/Singer/MA/Lumi/tokens verified; all 8 Genius Item supports implemented (Parametric/NRE/Red Feather/Treasure Seelie/Seed/Memento/Lumenstone/Kusava); Rather Lose max-3 refresh + chains; Zeitlind owner initial deck + per-copy uses; Boar/KO/Lyresong/Gambler/Streaming Song/Cost artifacts verified; duel End Phase first-declarer full order, summon mirror transfer (Rare/Toy), shields/Piercing/Lotus/lowest/Swirl/Conductive/self-KO Gambler/Parametric cross-side; timeout draw rule and 15-round default.
- **Remaining honest simplifications**: roll-phase reroll not automated in policies/duel (manual dice tools only); Lost Legacies option B only; Aedon/multi-target cards auto-target opposing active; support zone full at 4 rejects play (no replacement picker); non-deck standard reactions (Overloaded forced switch, standard EC/Superconduct AoE, Frozen/Petrify, Burning/standard Bloom) and Swirl standby reaction recomputation approximate; Windbound Execution event auto-choice heuristic (Azure only if Columbina + enemy Electro aura, else Four Winds); duel rare trigger-window ordering simplified.
- **Duplicate talent override fix**: same-definition equipment IDs override existing entity in gts; replaying duplicate Master Adventurer/For None May Take now replaces/refreshes (MA discount usages reset, Varka talent round flag reset) and disposes old equipment (Boar +1 Omni); different talents coexist. Re-benchmarked after this fix.
- **Final benchmarks (post-audit, 10k, 5k per first-player split, 0 draws/errors)**:
  - Duel Varka PvP (P0) vs Linnea PvP (P1) 15-round cap: **Varka 54.9% / Linnea 45.1%**; Varka starts 51.8/48.2; Linnea starts 58.1/41.9; avg 4.17 rounds, final HP [3.6, 5.1].
  - Dummy @10k, 2 rounds: deck 8 saved policy **28.52** (median 29, P10-P90 25-33, max 39, MA R1 98.9%, 27.4 actions); deck 19 saved policy **11.85** (median 12, P10-P90 8-15, max 21, 20.3 actions).
  - Policy files updated: PvP rounds 15; Varka PvP prepared-skill rules at top of r1/r2. A/B tested variants not kept (≤10k cap): Windbound Execution token play always 55.4%@5k (vs 57.3@5k baseline) / spare dice 56.0-55.8%@3k; Linnea Aedon/Moondrift/Genius+Item variants mixed within noise (≤5k). Pre-audit duel numbers (Varka 34.5%/Linnea 65.5% etc.) superseded.
- **Docs**: updated README, strategy.md (3.11 corrections + 3.48 audit), deck testati.md rows deck 8/19 (sorted Italian table only). Temp policies in `/private/var/folders/.../opencode` to remove after session (varka_base/linnea_base etc).

## Opponent Fell OTK deck 20 + winning Linnea-Furina-Illuga strategy (2026-12-25)

- Identified gameLog(18) loss opponent `#5🔥3莉雅水v7final` as Retaim `[v7.3] 3. 邪龙OTK7.1` (share code `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA`), chars Linnea+Jahoda+Hydro Tulpa; 30/30 card match confirmed by decode plus subagent (unique deck; also in community/universal/universal_v6/v6_curriculum).
- Added preset 20 exact opponent deck + policy `policies/linnea_jahoda_hydro_tulpa_otk.policy` (rounds 15, Linnea start, Chang/Seelie/Narz/Fell/Flow/Countdown engine, A Blessing on Toy/Rare + Hydro Tulpa Branching Flow/Half-Tulpa, Jahoda/Tulpa fallbacks). Added preset 21 = user's logged Fell Draw deck (Linnea+Furina+Illuga; −2 Shadow −2 To the Moon −1 Moon +2 Chang +2 Fell +1 Countdown) + policy `policies/linnea_furina_illuga_fell_draw_pvp.policy`.
- **Promoted saved `policies/linnea_furina_illuga_pvp.policy`** to Furina start + early Lost (the old Linnea-start baseline superseded): vs Varka PvP @10k 62.7% Linnea (Varka 37.3%; Varka first Linnea 63.9%, Linnea first 61.5%; avg 4.12 rounds, HP [2.2, 8.3]); vs Fell OTK deck20 @10k **70.6%** Linnea (opponent first 76.1%, Linnea first 65.2%; avg 3.70, HP [3.3, 11.1]); user deck21 Fell Draw policy vs Fell OTK **70.1%** (avg 3.64, HP [3.4, 11.2]). Old Linnea-start on deck21 ~50% (2k). Matchup screens: no-Narration 71.2% vs 71.0% (neutral; avoids feeding enemy Toy to A Blessing/Hydro Tulpa/Fell engine), R1 A Blessing 70.8% (neutral), early Lost+A/B rejects covered in strategy 3.49.
- Strategy vs Fell OTK: Furina start Salon turn1 + Linnea clean/full HP; early Lost cycle; fast MA/Capture/Narration/Silver/Fierce/Memo burst; kill Linnea before their R3 Fell Dragon/Half-Tulpa burn; beware their Branching Flow (any owned summon leaving HP>=3 → 2 Piercing + Half-Tulpa) and Fell stacks from summon/support discards (loss trace: 5-Piercing Fell Dragon End Phase). Docs updated (README policy/benchmarks, deck testati rows 8/19, strategy 3.49 status + 3.50, MEMORY). Self-test 308/308; temp policies/traces removed.

## Opponent Fell OTK policy v2 mirrors real log20 play (2026-12-25)

- Reviewed gameLog(20): user manual Fell Draw lost because engine/burst was not used (no Lost, Chang, Countdown, Fell, A Blessing, Strategize; Narration×2 drawn R2 unused; 3 wasted switches; Linnea killed at R2). Real opponent did NOT follow first-pass policy: opened Countdown turn1, Cleaning after Moonsign CR, early Narration → A Blessing on Toy → Branching Flow (2 Piercing + Half-Tulpa) → A Blessing on Half-Tulpa (heal Hydro Tulpa 2 + 2 dice) before MA, plus Friendly Companion, Fell R2, Purr. Updated `policies/linnea_jahoda_hydro_tulpa_otk.policy` to mirror that (early Cleaning/Narration/ABlessing loop, Countdown ordering, Friendly, Purr). Opponent win rate vs saved Linnea PvP rose 29.4%→36.7%@5k (Linnea 63.3%; opponent first Linnea 67.9%, Linnea first 58.7%; HP [4.6, 9.9]) and vs user Fell Draw policy 37.5% (Linnea 62.5%@5k). Added `strategy.md` §3.51 review + piloting checklist; README/deck testati/MEMORY updated. Temp policy files removed; self-test remains 308/308.

## GameLog(21) review: Narration donates Fierce/Friendly to Fell OTK (2026-12-25)

- P0 followed Furina-start engine much better (Moonsign, Witch→MA, Salon R1, Lost, Countdown, 2× Vennessa, Strategize, Lair, MA/Capture/Silver) but lost R2 to opponent Fierce+Friendly combo. Trap: P0 Narration gave Toy Guard to both sides; opponent's MA/Capture converted P0's Toy Guard into Friendly then Fierce; their R2 Fierce+Friendly retrigger chain killed Linnea (4 HP) and Furina (3 HP). P0 never played Memo (2 energy), Fell Dragon (drawn R1) or Countermeasure/Super-duper, and switched Linnea at 4 HP into their board.
- Fix: skip Narration vs Fell OTK; play Fell Dragon R1 if drawn. Updated `policies/linnea_furina_illuga_fell_draw_pvp.policy` to no-Narration + R1 Fell: vs improved deck20 opponent **64.5% @5k** (was 62.5%; opponent first 67.5%, Linnea first 61.6%); vs Varka 56.4%@3k. Saved deck8 policy keeps Narration: vs Varka 62.7% with vs 53.2% without @3k; vs improved Fell OTK 63.3% with vs 64.2% without @5k (matchup-optional remove). Added `strategy.md` 3.51 follow-up, README/deck testati/MEMORY updated; temp policies/logs removed; self-test 308/308.

## Non-Linnea alternatives fail; Lotus tech protects Linnea (2026-12-25)

- Tested vs improved deck20 Fell OTK: no-Linnea Furina+Illuga 15.7%@2k; hit-and-run Linnea 20.4%@2k; safe-window Linnea after opponent Round End ~10%@2k (added uncommitted experimental `opponent_ended` policy flag sync in src/duel.rs; not used by saved policies). Linnea must be active for the deck's damage; protecting her is key.
- Added preset 22 = Fell Draw deck21 −2 Narration +2 Lotus Flower Crisp; policy `linnea_furina_illuga_fell_draw_lotus_pvp.policy` plays Lotus on active Linnea (not already lotus status). Result vs improved Fell OTK **66.7% @5k** (opponent 33.3%; opponent first 69.8%, Linnea first 63.6%; HP [4.1,11.1]); vs Varka 54.2%@3k. Alternative counter deck: saved Varka PvP 62.9%@1k. Docs updated (README, strategy 3.52, MEMORY); temp files removed; self-test 308/308.

## Opponent Fell OTK rotation optimized — now beats our deck and Varka (2026-12-25)

- Optimized `policies/linnea_jahoda_hydro_tulpa_otk.policy` rotation only (deck20 list fixed optimal): R1 bottom switch Linnea→Jahoda tank (+18 pts vs Varka 35.6→53.6@3k); R2 relax non-Linnea active guards, Purr any active, switch Linnea in when combo-ready (can_skill_for Memo/Capture/MA/ma_equipped && dice>=2), switch back to Jahoda with `r2_linnea_done` flag reset each round (+3.8 pts 57.4→59.8); remove early Ultimate Surfing Buddy free-setup lines and play it late after summons/Fell/Fierce (+3.3, 59.8→63.1@3k). Hydro Tulpa tank worse; thresholds/Countdown variants neutral.
- Final @5k 0 errors: Fell 64.1% vs Varka PvP; Fell 61.5% vs saved deck8 Furina-start; Fell 62.5% vs Fell Draw deck21; 62.0%@3k vs deck22 Lotus. Earlier our 63-67%/Varka 64% were against under-rotated opponent; superseded. Docs updated README/strategy 3.53/deck testati/MEMORY; temp policies removed; self-test 308/313 pass.

## Replay-driven opponent policy checks (logs 18-21)

- Used all four opponent logs (18/19/20/21) to confirm rotation and test extra ideas: Lumi Super first, Silver refresh guard, A Blessing Silver, Gambler equip, mulligan no Fell, Countdown <=9, start Jahoda, Hydro Tulpa tank, early Rare Blessing. All neutral/worse vs Varka @3k/5k; kept `policies/linnea_jahoda_hydro_tulpa_otk.policy` at final 64.1% vs Varka, 61.5% vs deck8, 62.5% vs deck21 @5k. Temp files removed; self-test 313/313.

## Mirror gameLog(22) review and tests

- P1 used A Blessing Rare/Half, MA/Capture/Memo/Jahoda switch, R2 Hydro Tulpa Storm Surge with Fierce; P0 manual mis-ordered Narration/Chang/Witch/Seelie, left Half-Tulpa as Capture token, and Ultimate at R2 step59 triggered enemy Silver explosion killing own Jahoda (3→0). Tested Ultimate safety/skip-vs-Silver, Hydro Tulpa Storm-Surge rotation: mixed/neutral or worse vs main benchmarks (Varka 62.0-64.1@3k, deck8 59.3-60.5@3k, mirror 48.9-51.7@1k) vs saved 64.1%@5k Varka / 61.5%@5k deck8; Mirror move adopted: **A Blessing on Silver** (P1 step43) added in both R1/R2 after existing Toy/Rare/Half rules → vs deck8 61.5%→63.3%@5k, Varka 64.1%@5k unchanged, deck21 63.0%@3k, deck22 61.0%@3k. Rejected: Lumenstone only 62.0%@5k, Items bundle 62.8/62.1%@5k, Ult safety 62.0/59.3, Storm rotation 62.7/60.5, skip-Ult-Silver 64.1/60.2 (mixed), early Rare neutral. Saved policy updated; docs updated; temp removed; self-test 313/313. Temp files removed; self-test 313/313.

## GameLog(23) winning opponent review — Lost Legacies first adopted (2026-12-25)

- P0 #9莉雅水v7final beat TechAle mirror: first action R1 **Lost Legacies in the Sand before Moonsign/Countdown/Narration setup**; R2 switch Linnea + equip Gambler's Earrings (+2 Omni after Capture KO) + Strategize + Adventure×2 Chenyu Vale (2 Chenyu Brew + Cleaning) + Capture KO + Fierce/Friendly/Narration. Extractor `gioca/scarta` + die conversion = tuning (Purr step6, Kusava step44, Moondrift Harmony step51, MA step68), not plays.
- A/B: moving bad-opening Lost rule to top of R1 (round==1 && !ma_equipped && !hand_has(MA) && can_play && hand_size<=8 && !arcane_used) gave **Varka 66.2%@10k** (was 64.1%@5k), **deck8 69.1%@10k** (Fell perspective; Linnea 30.9%, was 63.3%), **deck21 69.1%@5k** (was 62.5%), **deck22 68.5%@5k** (was 61.0%@3k). Saved in `policies/linnea_jahoda_hydro_tulpa_otk.policy`.
- Rejected variants: Moondrift Harmony R2 (64.1% Varka@5k, 63.3% deck8@10k noise), Kusava R1/R2 (Varka 62-64%@3k, deck8 61.4-63.9%@3k), Gambler keep+equip R2 (worse due to lost MA tuning), early Linnea switch R2 (neutral/worse), always Lost (61.1%@3k Varka), Moondrift+Kusava worse. Updated README/deck testati/strategy 3.54/MEMORY; temp policies/logs removed; self-test 313/313.

## GameLog(26) review — Jahoda tuning/burst + late R1 Lost cycle adopted (2026-12-25)

- P1 #7莉雅水v7final vs TechAle: late R1 Lost Legacies step30 cycled 5 dead cards (Collectible Ruin Grader/Countdown/Lost/Purr/Ultimate); tuned Seed Dispensary step40; after Linnea KO active Jahoda tuned Narration/Seelie/Witch/Narration to Anemo (steps70-72,76), played Strategize/Cleaning/Fell usage4, Hidden Aces step77, Strike step79 KO Hydro Tulpa. TechAle used Collectible Floating Dendro Fungus (Starsigns generated), Seed Dispensary support, Savvy Strategy.
- Added to `policies/linnea_jahoda_hydro_tulpa_otk.policy`: Jahoda-active `tune "fodder" worst` to Anemo for Hidden Aces (energy>=2, total>=3, hand>=2) and Strike (dice Anemo<1, total>=3); burst-first order Hidden Aces > Strike > Savvy; late R1 Lost before switch when MA held/equipped, !arcane_used, hand>=4.
- Results: **Varka 66.9%@10k** (was 66.2), **deck8 71.3%@10k** (was 69.1), **deck21 71.4%@5k** (refresh 71.0), **deck22 69.0%@5k** (baseline 68.0). Isolated: jahoda_tune_burst 66.8/70.2@10k; keep-Savvy-first 66.6/69.2; late R1 Lost alone 66.1/70.3; late R2 Lost neutral; no-Narration-dead worse 65.8/70.4. Rejected variants removed. Docs updated; temp removed; self-test 313/313.

## GameLog(26) combo follow-up — R1 second Master Adventurer adopted (2026-12-25)

- User praised combo: A Blessing/Flow → Half-Tulpa Hydro aura → Linnea Memo Geo Lunar-Crystallize (+1 dmg =4, creates Moondrift Harmony); Friendly can trigger Half-Tulpa; Moondrift Harmony adds damage. Log26 TechAle: step26 A Blessing Silver→Half-Tulpa, step38 **second MA R1** after first Capture discount, step44 Friendly Half (Hydro), step45-46 tune Geo, step47 Memo 4 kill.
- Saved policy was missing R1 second MA (only R2 had). Added block after first discounted Capture: round==1 && active Linnea && ma_equipped && !ma_discount_available && hand_has MA + same Geo tuning → equips second MA, refreshes discount + immediate Capture/tokens.
- Results: deck8 **72.2%@10k** (70.7 fresh), deck22 **70.9%@5k** (68.0 fresh), deck21 **71.3%@5k** (71.0 fresh), Varka **66.7%@10k** (66.9 fresh neutral). Rejected combo-on-top variants: Friendly pre-Memo Half (any 69.9%@10k deck8; reserve no extra), Memo early on Hydro aura (71.2%@10k noise), Moondrift play (71.0%@10k noise), early Linnea switch (worse). Updated docs; temp removed; self-test 313/313.

## GameLog(27) review — Hydro Tulpa tuning/burst adopted (2026-12-25)

- P0 #1🔥7v7final mirror vs TechAle: Lost first (already), Narration/Strategize/Chang/MA/Capture/Adventure Hall→Collectible Fungus/Purr tuning/Silver/switch Jahoda; R2 lost Linnea+Jahoda, active Hydro Tulpa **tuned Countdown/Bestest/Countdown/Adventure to Hydro (steps50-51,54-55)** then Storm Surge (52), Fell (56), Friendly (57), Gambler equip (58). TechAle used A Blessing Silver→Half-Tulpa/Fell/Fierce/Friendly×2.
- Added Hydro Tulpa active tuning (`tune "fodder" worst` toward Thundering Tide energy>=3 total>=4 or Storm Surge total>=3) + burst-first order **Thundering Tide > Storm Surge > Savage Swell** (was Storm first).
- Results: **Varka 68.6%@10k** (was 66.7), **deck21 72.3%@5k** (was 71.3), **deck22 71.3%@5k** (was 70.9), **deck8 72.1%@10k** (neutral vs 72.2; 3k 74.0). Isolated 3k: hydro_order 72.8/67.7, hydro_tune 71.6/68.6, burst_tune_only 72.4/66.7, savage_tune 71.9/67.5. Saved; docs updated; temp removed; self-test 313/313.

## GameLog(28) review — TechAle loss analysis + dead-MA Hydro fodder (2026-12-25)

- TechAle lost mirror to bot #1莉雅水v7final R3. Key mistake: R1 step19 used second A Blessing on Half-Tulpa consuming it before Friendly Companion (step21) could trigger Half-Tulpa End Phase Hydro; Memo step25 dealt 3 (bot Linnea 7→4) instead of 4 Lunar-Crystallize + Moondrift Harmony; with +1 bot Linnea would have died at R2 roll via Lumi Super instead of surviving at 1 HP. Also Lost-cycled away Silver (step16); R2 good Gambler-on-Jahoda equip + Friendly killed bot Linnea (+2 Omni) but then spent dice on 2 Strategize/Adventure/Seelie/Savvy, switched Hydro Tulpa with 1 Omni left and ended without Hydro skills; Flow Convergence unplayed.
- Bot inspiration: kept Half-Tulpa, A Blessing on Rare, tuned Countdown+dead Master Adventurer to Hydro with active Hydro Tulpa (steps58-59) then Storm Surge (60). Added dead-MA Hydro fodder rule (`active_is Hydro && char_hp Linnea<=0 && hand_has MA && total_dice>=3 && can_tune_useful`).
- Results: Varka **68.8%@10k**, deck8 **72.8%@10k** (Linnea 27.2), deck21 **72.9%@5k**, deck22 **70.9%@5k**; slight net positive vs prior. Rejected skip/guard A Blessing on Half (70.9-71.9 deck8@3k vs 73.4 baseline), Friendly pre-Memo, broader MA fodder. Saved; docs updated; temp removed; self-test 313/313.

## GameLog(30) review — tested bot long-game tech, no gain (2026-12-25)

- Bot #1🔥2莉雅水v7final vs TechAle long R4: big Lost cycle step11 (bottomed 7 cards after MA/Capture), Friendly Half→Memo Lunar (steps21-22), Hydro/Jahoda switches, Ultimate step43, Savvy step50, Hidden Aces step69, Collectible Blubberbeast step64 (Hall spot), R4 Moondrift Harmony step101, Gambler equip step103, Witch's Homework step104, Storm Surge step105.
- A/B @3k baseline 73.3 deck8 /70.3 Varka vs variants: Friendly pre-Memo geo3 73.5/68.4, total4 72.2/67.8, total5 73.8/69.1; Moondrift any 71.4/66.8, late 73.0/68.1; Witch r2 71.8/67.5, r1 72.5/70.5, both72.9/70.2, late72.1/67.2; Hydro Gambler73.5/67.5, late71.9/68.9; Lost mid4/5/6 72.5/66.8,71.0/69.2,74.1/67.9; Strategize-before-Lost72.4/69.6; late all72.4/66.5. None beat saved policy across matchups; policy unchanged. Docs strategy 3.59/MEMORY updated; temp removed; self-test 313/313.

## GameLog(31) review — Strategize-before-Lost adopted (2026-12-25)

- Bot #8🔥13v7final vs TechAle: Strategize×2 then huge 8-card Lost cycle step7 before setup; Narration/A Blessing Toy→Half, Chang×2, Countdown→MA, double Capture, Silver, A Blessing Rare, Flow/Seelie tuning, Memo; R1 Moonsign×2, Cleaning, Lumi, Adventure Hall→Collectible Ruin Grader, Witch's Homework, Friendly, second MA R1+Capture kills Linnea, second Capture Jahoda, Fierce; R2 after Linnea KO switch Hydro, Fierce, Genius→Seelie tuning Hydro, Countdown, Cleaning, Moondrift, Fell. TechAle Savvy kill Linnea switch Hydro.
- Adopted: if Lost-first condition holds but Strategize in hand & playable, play Strategize first (top rule) and keep Lost after; results Varka **69.4%@10k** (68.8), deck8 **72.7%@10k** (72.8 neutral), deck21 **73.3%@5k** (72.9), deck22 **72.3%@5k** (70.9). Rejected explicit Flow/Seelie/Adventure/Fell tuning (@3k 72.5-73.2 deck8 /68.2-69.5 Varka vs 73.3/70.3 baseline); collectibles Hall spot not default. Saved policy; docs updated; temp removed; self-test 313/313.

