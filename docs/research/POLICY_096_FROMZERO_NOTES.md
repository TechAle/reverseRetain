# LiveMeta-096 — policy from zero: note e test da fare

- testare se è meglio togliere Lost Legacies se abbiamo MA
- Lost Legacies post-MA: testato; la regola generale Lost (quando non c'è Toy Guard né Narration in mano) è stata aggiunta alla policy e ha dato un guadagno nel duel.
- testare 2 witch's homework
- testare in futuro se conviene stallare 1 turno con Linnea o iniziare con Furina
- ricordati che, dopo moonsight, dobbiamo controllare che carta abbiamo reso 0 dadi, e nel caso di giocarla se è una carta safe
- testare se con 2 dadi o minori play no ma se meglio doppio switch o 1 solo switch
- controllare le cose letali
- controllare se è meglio non riservare 4 dadi (1 switch + 3 Salon) per Furina skill quando Salon non è attivo

## Mulligan `muilang` (v0)

- `Lost Legacies in the Sand` sempre tenuta.
- `Master Adventurer` e `Witch's Homework` tenute: la presenza di una delle due attiva il ramo A.
- **Ramo A** (`Master Adventurer` oppure `Witch's Homework` in mano):
  - `Chang the Ninth`
  - `The Legend of Vennessa`
  - `Narration Footnotes`
  - `A Blessing From 'M'`
  - `Moonsign: Ascendant Gleam`
  - `Witch's Homework`
- **Ramo B** (né `Master Adventurer` né `Witch's Homework` in mano):
  - `The Narzissenkreuz Adventure`
  - `Strategize`
  - `Countdown to the Show: 3`
- Solo nel **ramo A**:
  - tenere `Genius's Upgrade Technique` se in mano c'è `Cleaning Time`
  - tenere `Cleaning Time` se in mano c'è `Genius's Upgrade Technique`

## Port dalla vecchia F1 (v0)

- Lethal fast-path in `playCard` con `enemy_hp <= 2/3`: Memo burst, Lumi Super-duper, Countermeasure upgrade, Capture Protocol, Purr, Strike, Hidden Aces, Soloist.
- Purr-loined Treasure Flask: in R1 solo post-MA con >=5 dadi o senza switch; dal R2+ sempre se giocabile.
- Furina attiva: burst `Let the People Rejoice` prima delle skill; Salon Solitaire prima se manca Salon/Singer, altrimenti Soloist (anche con Salon già attivo o come fallback senza Salon).
- Endgame (Linnea morta): oltre a playCard e attacchi normali, burst e skill di Furina/Jahoda (Let the People Rejoice, Soloist, Hidden Aces, Savvy Strategy prima di Strike se mano<=1 o dadi<=4).
