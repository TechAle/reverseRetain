# Porting tracker — piovium/genius-invokation → Rust

Source repo: https://github.com/piovium/genius-invokation (AGPL-3.0-or-later).
We port file-by-file into `rust-sim/src/port/`, keeping the existing sandbox (`engine.rs` / `effects.rs`) working while modules are migrated.

## Legend
- [x] ported and compiling in Rust
- [~] partially ported / data types only, runtime logic pending
- [ ] not ported yet

## packages/typings/src
- [x] `common_enums.ts` → `src/port/enums.rs` (DiceType, DamageType, Aura, Reaction, LunarReaction, tags)
- [ ] `index.ts` (PbDiceRequirement / PreviewData / ActionValidity / select types) — pending

## packages/core/src/base
- [x] `reaction.ts` → `src/port/reaction.rs` (full REACTION_MAP incl. CryoDendro, LUNAR remap, relatives, swirl, query helpers; integrated in `engine.rs::apply_reaction`)
- [x] `entity.ts` → `src/port/entity.rs` (EntityType, tags constants, VariableConfig/RecreateBehavior, EntityDefinition, EntityArea)
- [x] `character.ts` → `src/port/character.rs` (element/weapon/nation/arkhe tags, CharacterDefinition, SpecialEnergyConfig, core vars)
- [x] `attachment.ts` → `src/port/attachment.rs` (AttachmentModification variants, AttachmentDefinition)
- [x] `state.ts` → `src/port/state.rs` (PhaseType, PlungingStatus, EntryStatus, GameConfig, VersionBehavior, PlayerState/CharacterState/EntityState/AttachmentState/AnyState, variable recreation)
- [x] `random.ts` → `src/port/random.rs` (minstd LCG)
- [x] `extension.ts` → `src/port/extension.rs`
- [x] `custom_event.ts` → `src/port/custom_event.rs`
- [x] `version.ts` → `src/port/version.rs` (VERSIONS, comparison)
- [x] `skill.ts` → `src/port/draft/skill.rs` (definitions, events, info, EVENT_MAP/REQUEST_MAP, cost helpers)
- [x] `mutation.ts` → `src/port/draft/mutation.rs` (all mutation structs + apply_mutation)

## packages/core/src/query
- [x] `query/*` → `src/port/draft/query/*` (Expression, schema, S-expr, builders, relations, binary, ordered, Dollar/macros, QueryRunner)

## packages/core/src/engine
- [x] `primitive_operations.ts` → `src/port/draft/engine/primitive_operations.rs`
- [x] `skill_resolver.ts` → `src/port/draft/engine/skill_resolver.rs`
- [x] `event_batch.ts` → `src/port/draft/engine/event_batch.rs`
- [x] `state_mutator.ts` → `src/port/draft/engine/state_mutator.rs`
- [x] `contracts.rs` (draft shared contracts for engine)

## packages/core/src/gts
- [~] `vm.ts`/`runtime.ts` + shared VM plumbing → `src/port/draft/gts_vm.rs` (draft)
- [x] `vm_impl/entity.ts` → `src/port/draft/gts_impl_entity.rs` (draft)
- [x] `vm_impl/card.ts` → `src/port/draft/gts_impl_card.rs` (draft)
- [x] `vm_impl/skill.ts` → `src/port/draft/gts_impl_skill.rs`
- [x] `vm_impl/character.ts` → `gts_impl_character.rs`
- [x] `vm_impl/attachment.ts` → `gts_impl_attachment.rs`
- [x] `vm_impl/technique.ts` → `gts_impl_technique.rs`
- [x] `vm_impl/extension.ts` → `gts_impl_extension.rs`
- [x] porting plan → `src/port/draft/GTS_PORT_PLAN.md`

## packages/core/src/runtime
- [x] `skill.ts` → `src/port/draft/runtime/skill.rs`
- [x] `skill_context.ts` → `runtime/skill_context.rs`
- [x] `reaction_skills.ts` → `runtime/reaction_skills.rs`
- [x] `reactive/*` → `runtime/reactive/*.rs`

## packages/core/src/game + utils + data
- [x] `game/game.ts` (1315), `game/player.ts`, `game/preview.ts` → `src/port/draft/game/*.rs`
- [x] `utils.ts` (1215) → `src/port/draft/utils/mod.rs`
- [x] `data/registry.ts` (262), `data/type.ts`, `data/extension.ts`, `data/utils.ts` → `src/port/draft/data/*.rs`
- [x] `log.ts` → `draft/log.rs`, `io.ts` → `draft/io.rs`, `error.ts` → `draft/error.rs`

## packages/data/src (53k lines GTS card definitions)
- [ ] `begin.ts`, `end.ts`, `commons.gts`, `index.ts`
- [ ] `characters/*.gts` (149 characters) — pending
- [ ] `cards/*.gts` (494 action cards) — pending
- [ ] `old_versions/*.gts` (optional historical versions)

## Current compile status
- `src/port/draft/` is wired via `pub mod draft;` in `src/port/mod.rs`; all modules compile with both `cargo check --no-default-features` and `cargo check` (GUI).
- 68 Rust files under `src/port/`, ~35.6k lines ported (drafts included).
- Remaining: GTS front-end/TS-subset evaluator or compiled `.gts` data pipeline, all 149 character + 494 action `.gts` definitions, and wiring the ported generic core in place of the sandbox's hardcoded preset handlers.

## Integration plan in Rust
1. Replace string-based reaction logic in `engine.rs` with typed port (done for reactions; CryoDendro dual aura now supported).
2. Introduce generic `EntityState`/`CharacterState`/`PlayerState` runtime store; migrate hand/support/summon/effect slots to typed definitions.
3. Port query runtime + event batch + primitive operations + skill resolver; make card/skill handlers data-driven.
4. Port GTS VM + compile/embed `packages/data/src` card definitions; remove hardcoded preset handlers.
5. Keep `gi-tcg-dummy` headless + GUI as frontends over the ported core.

## GTS language repo (piovium/gts)
Cloned source: https://github.com/piovium/gts (v0.8.1 bindings used by genius-invokation).
- [x] `packages/runtime/src/*` → `src/port/draft/gts_lang_runtime/*`
- [x] `packages/transpiler/src/*` → `src/port/draft/gts_transpiler/*` (pure-Rust lexer/parser/transform, Volar/JS printer omitted)
- [x] `.gts` data vendored in `gts-data/`; `--gts-scan` parses all 202 files / 2413 defines with 0 failures
- [ ] Loader/evaluator over `TransformedProgram` (resolve imports, top-level constants, register bindings) and feed VM parsers/definitions
- [ ] Runtime evaluator for TS expression/query closures (`~action`/filters/target getters) so skill bodies execute in Rust
- [ ] Wire the generic ported Game/engine to the dummy frontends
