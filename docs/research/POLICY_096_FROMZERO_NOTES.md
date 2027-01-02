# LiveMeta-096 — policy from zero: note e test da fare
- testare Countermeasure generica fuori dal lethal
- testare doppio switch R1 Linnea -> Jahoda -> Furina
- testare doppio Ultimate Surfing Buddy nello stesso turno
- prova narration dopo MA

- ricordati di mettere restrizioni (guardie/condizioni) alle carte che si giocano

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
- Purr-loined Treasure Flask: solo se letale con `enemy_hp == 3` (a 2 HP si usa l'attacco normale).
- Furina attiva: burst `Let the People Rejoice` prima delle skill; `Soloist's Solicitation` ha priorità su `Salon Solitaire` (come F1), Salon resta il fallback se manca Salon/Singer.
- Endgame (Linnea morta): oltre a playCard e attacchi normali, burst e skill di Furina/Jahoda (Let the People Rejoice, Soloist, Hidden Aces, Savvy Strategy prima di Strike se mano<=1 o dadi<=4).


## Ottimizzazioni verso il 50% (v0)

- `playCard` riordinata: setup gratuito, Narration, combo Vennessa/Countdown, A Blessing (Toy -> Rare -> Silver), Seelie, MA, Lost, collectibles, Witch, burst/Capture, Lumi, Fell/Narz/Companion, Strategize, Ultimate.
- `A Blessing` su Toy Guard prima di Rare; Silver Capybara generico spostato in basso per evitare il loop Silver <-> A Blessing che consumava dadi e fodder.
- `Furina`: Soloist prima di Salon in `can_skill`; tuning del burst solo con almeno 4 dadi (evita tuning inutile a 3 dadi); rimossi i bounce Furina <-> Jahoda con i dadi rimasti.
- `Jahoda` in `smartSwitch`: Hidden Aces e Strike prima di ruotare; Savvy resta solo con Linnea morta.
- `Countdown to the Show: 3` e `The Legend of Vennessa`: richiesto `can_play` (niente tuning forzato quando non sono giocabili).
- Dopo Moonsign (costo 0): Strategize, Narzissenkreuz, Witch, Fell, Countdown e Vennessa possono essere giocati anche con i dadi ridotti (`total_dice` oppure `can_play`).
- `Fell Dragon's Awakening` non letale: rimossa la soglia `fell_damage_ge_4` (resta solo `can_play`, summon libero e non duplicato).
- `Ultimate Surfing Buddy!`: giocabile dal round 2 in poi, anche con Linnea attiva (come F1); non forzata in round 1.
- `Witch's Homework` giocabile appena `can_play` (anche con 1 dado, utile dopo Moonsign).
- Test aggiornati: priorità Soloist/Salon, niente bounce R1, Ultimate R2+, Fell senza soglia danni, Countdown non tunata se non giocabile, Witch con 1 dado, scenari X dadi con al più 1 dado residuo.
- Verifica: duel 15k vs F1 **50.9%** (0 errori), `--policy-tests` 252/252, `--self-test` 336/336.
