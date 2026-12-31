# reverseRetain

**An independent research repository for studying how a neural-network agent reasons while playing Genshin Impact — Genius Invokation TCG, and for reverse-engineering its decision process into explicit, interpretable rules.**

## What this project is

This repository collects the simulator, datasets, policy experiments, traces, annotations, and research notes built while investigating **Retaim**, a neural-network player for Genius Invokation TCG, and while developing an independent rule-based policy from scratch.

It is a research workbench, not an official game client or a redistribution of game assets. It contains:

- **`rust-sim/`** — a from-scratch Rust rules engine and headless simulator for Genius Invokation TCG, with a policy DSL, replay/duel tooling, unit tests, and benchmark scripts.
- **`simulator/`** — a lightweight JavaScript/browser + Node sandbox for quickly inspecting game states, cards, and decks.
- **`data/`** — card datasets and resolved card metadata used by the simulator and analysis scripts.
- **`scripts/`** — tooling to refresh card data, resolve card text, and regenerate the Markdown card reference.
- **`docs/`** — game rules, card reference, tournament notes, policy development notes, replay annotations, and research findings.
- **`rust-sim/policies/`** — historical candidate policies and the current from-zero policy (`linnea_furina_jahoda_livemeta096_v0.policy`).

## Research objectives

The main goal is **not** merely to build a strong scripted bot, but to understand and reconstruct how the neural-network player makes decisions:

1. **Observe the neural network's behavior** across controlled game states, matchups, and traces.
2. **Reverse-engineer its policy**: identify the implicit priorities, card synergies, resource thresholds, switch logic, and endgame patterns that emerge from the network.
3. **Express those findings as explicit rules** in the policy DSL, with reusable functions, dynamic state transitions, and testable behavior.
4. **Compare the replicated policy against the neural network** in fresh, reproducible benchmarks, including mirror matches and cross-deck matchups.
5. **Document uncertainty**: distinguish observed behavior, hypotheses, failed experiments, and validated strategies.
6. **Build a reliable local testbed** — deterministic unit tests for policy functions and states, plus headless simulations for larger experiments.

In short: **this is a reverse-engineering study of how a neural-network Genshin TCG agent "thinks", and an attempt to turn that understanding into transparent, testable game logic.**

## Repository layout

```text
reverseRetain/
├── README.md
├── LICENSE
├── .gitignore
├── data/                      # raw/resolved card datasets
├── scripts/                   # dataset refresh + Markdown reference generators
├── docs/
│   ├── rules.md               # game rules reference
│   ├── linnea.md              # Linnea / Lumi / Master Adventurer reference
│   ├── decks.md               # tested deck lists
│   ├── strategy.md            # strategy notes
│   ├── card-reference/        # generated English card knowledge base
│   └── research/              # policy research, tournaments, replay analysis
├── simulator/                 # JS/Node sandbox (no copyrighted card images)
└── rust-sim/                  # Rust engine + policy DSL + policies + tests
```

## Quick start

### Rust simulator

```bash
cd rust-sim
cargo build --release
./target/release/gi-tcg-dummy --policy policies/linnea_furina_jahoda_livemeta096_v0.policy --deck 23 --simulate 100
./target/release/gi-tcg-dummy --policy-tests
```

### JavaScript sandbox

```bash
cd simulator
node server.mjs        # local web UI
node headless.mjs      # interactive CLI
```

### Refresh card data (optional)

```bash
node scripts/fetch-cards.mjs
node scripts/fetch-nanoka.mjs
node scripts/organize-cards.mjs
```

## Copyright and assets

**Card images, card art, and PDFs are intentionally not included in this repository.** They are copyrighted material and are excluded by `.gitignore`. Some scripts can download card art locally for personal testing, storing it in an ignored `simulator/images/` folder; do not commit or redistribute those files.

The repository contains third-party card metadata/datasets used for interoperability and research; see `docs/card-reference/` and the scripts for data sources and attribution.

## Status

The current policy (`linnea_furina_jahoda_livemeta096_v0.policy`) implements the base state machine, dynamic card/tuning logic, lethal checks, card synergies, endgame fallback, and a growing unit-test suite. Broader behavioral reverse-engineering, real-match validation, and additional card/strategy coverage remain active research topics documented in `docs/research/`.

## License

This project is licensed under the **GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)**, matching the Retaim and piovium projects. See [`LICENSE`](./LICENSE).
