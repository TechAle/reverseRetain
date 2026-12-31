# GTS runtime & data pipeline — Rust port plan

Source snapshot: `piovium/genius-invokation` (`packages/core/src/gts/*`,
`packages/core/src/runtime/*`, `packages/core/src/data/*`, `packages/data/src/*`).
Target: `genshin-tcg/rust-sim` (existing partial port in `src/port/`).

This document is a map of the current TypeScript implementation and a proposed
pure-Rust architecture for loading/executing the `.gts` data definitions
without Node.

---

## 1. High-level pipeline

```
.gts source
   │  @gi-tcg/gts-transpiler (build/plugin time)
   ▼
TS calling the GTS root view model (`packages/core/src/gts/vm_impl/index.ts`)
   │  importing `packages/data/src/index.ts` runs every definition module in
   │  a `Registry` registration scope (`begin.ts` … `end.ts`)
   ▼
ViewModel parsers (`gts/vm_impl/*`) build Model objects (`EntityModel`,
   `CardModel`, `CharacterModel`, `AttachmentModel`, `InitiativeSkillModel`,
   `TriggeredSkillModel`, `ExtensionModel`)
   │  Model.getEntry()/getSkills()/buildSkillDefinition() emits definition entries
   ▼
`registerEntity/registerCharacter/registerAttachment/registerInitiativeSkill/
   registerPassiveSkill/registerExtension` (core/src/data/registry.ts)
   │  `scope.end(); registry.freeze(); registry.resolve(createOfficialVersionResolver(version))`
   ▼
`GameData` (`extensions`, `entities`, `characters`, `attachments` maps)
   │  each definition carries SkillDefinition closures (`action`, `filter`) and
   │  target getters that run against `SkillContext` in runtime/
   ▼
Runtime engine: `runtime/skill.ts` (event descriptors, ListenTo),
   `runtime/skill_context.ts` (SkillContext reactive operation façade),
   `runtime/reactive/*` (Immer/Proxy reactive state views),
   `runtime/skill.ts + skill_context.ts + base/skill.ts` (SkillModel/SkillContext),
   `runtime/reaction_skills.ts` (built-in reaction effects).
```

Key point: **GTS is not a JSON schema.** Each `define ... { ... }` block is
compiled into TS that constructs a VM model and attributes, and `:` expressions
become JS closures that are stored on skill definitions. There are ~202 `.gts`
files / ~53k lines with arbitrary TypeScript inside them (imports, `const`,
`if`, loops, helpers, `.map/.filter`, `$` queries, `Math`, template strings).
A Rust port must therefore either embed a JS engine for those closures or
implement a GTS + TS-subset parser/interpreter (see §4).

---

## 2. External GTS runtime dependency (`@gi-tcg/gts-runtime`)

`packages/core/src/gts/runtime.ts` is only `export * from "@gi-tcg/gts-runtime"`
(catalog version `^0.8.1`; `packages/core/src/gts/vm.ts` re-exports the concrete
VMs). **The package source is not vendored in this snapshot** (no `node_modules`),
so its API is reconstructed from all call sites below. These are the primitives
that a Rust replacement must reproduce:

| Export | Semantics inferred from call sites |
| --- | --- |
| `defineViewModel(ModelCtor, attributesFactory, defaultMeta?)` | Defines a view model bound to a mutable `Model` instance class. `attributesFactory(h)` returns named attribute definitions. Result supports `.parse(subView, ...positionalArgs)`, `.bind(type)` (preset `type` in meta), `.narrow(meta)` (default meta), `.extend(ModelCtor, factory)` (subclass + extra attributes), `.attribute<...>(handler, asGetter?)`, `.simpleAttribute({uniqueKey?})(fn, asGetter?)`. |
| `defineActionViewModel<Fn>()` | View with a single callable action payload; no model state. Used for `StagedOperationVM`, `SnippetOperationVM`. `parse(subView)` yields `{ action }`. |
| `defineSimpleViewModel(optionsSchema, {booleanSwitch, recursive})` | Option-block parser. Attributes written inside a block are parsed as option fields/positionals into a plain options object. `booleanSwitch`: bare attribute name means `true`. `recursive`: nested option blocks merge recursively (used by variable/usage blocks). `.Model`, `.parse(subView)`, `.narrow(meta)`, `.extend(...)`. |
| `AR` (attribute runtime types) | Compile-time only: `AR.This<Meta>`, `AR.With<VM, Meta>`, `AR.WithRewriteMeta`, `AR.Done`, `AR.DoneRewriteMeta`. At runtime each attribute handler receives `(model, positionals[], subView)`; `h.attribute(handler, asGetter?)` handler mutates model, optional second arg computes the handle value returned by `as`. `h.simpleAttribute(opts)(fn, asGetter?)` calls `fn.apply(model, positionals)` and supports `uniqueKey` duplicate metadata checking. |
| Sub-view | The AST block attached to an attribute (e.g. `usage 1 { append 2; }`). Attribute handlers call `SomeViewModel.parse(subView)` to parse the block into a child model/options. `on event { ... }` and `~action` pass their block to `TriggeredSkillViewModel.parse(subView, model, event)` / action VM parse. |
| Meta narrowing / merge | Ordering/duplicate guards (`uniqueKey`: `id`, `version`, `name`, `type`, …) happen at compile/type level; runtime handlers just mutate model fields. `.bind("status")` sets the initial meta `type`; `.narrow(meta)` supplies default meta fields. |

The Rust draft (`gts_vm.rs`) replaces this dynamic attribute system with a
plain `View`/`AttrCall` tree (name, positionals, child block) interpreted by
static `parse_*` functions per VM, plus Rust structs for the options and
shared `SkillModelBase` / `TriggeredSkillModel` / `InitiativeSkillModel`
plumbing. The `AR` meta/type-level system is not needed at runtime in Rust.

---

## 3. File-by-file dependency map

### 3.1 `packages/core/src/gts/*`

| File | Role | Depends on |
| --- | --- | --- |
| `gts/runtime.ts` | Re-export `@gi-tcg/gts-runtime` for data `.gts` files (`runtimeImportSource` in `packages/data/package.json`). | external `@gi-tcg/gts-runtime` |
| `gts/vm.ts` | Public re-export barrel: default root VM (`vm_impl/index`), `CharacterModel/ViewModel`, `CardModel` + support/equipment/eventCard VMs, `EntityModel/ViewModel`, skill models, `AttachmentModel/ViewModel`. | `vm_impl/*` |
| `gts/vm_impl/index.ts` | **Root GTS view model** (`defineViewModel(class RootModel {}, ...)`). Attributes `character`, `skill`, `status`, `combatStatus`, `summon`, `support`, `equipment`, `eventCard`, `attachment`, `extension`. Each parses its sub-view with the corresponding VM and calls core registry `register*` unless entry is `RESERVED`. This is the entry point the transpiled `.gts` files call. | `gts-runtime`, `character.ts`, `card.ts`, `entity.ts`, `attachment.ts`, `extension.ts`, `skill.ts`, `reserved.ts`, `core/data/registry.ts` |
| `gts/vm_impl/entity.ts` | `EntityModel` (fields: id, type, tags, versionInfo, obtainable, disableTuning, varConfigs, declared usages, skillList, dispose flags, conflictWith, visibleVarName, hintText, descriptionDictionary, stagedOperations, contextOptions; methods getSubId, getSkills adding default defeated dispose + roundEnd cleanup, getEntry, setVariable/setUsage, createVariableConfig). `EntityViewModel` attributes: `id` (`as` handle), `reserved`, `associateExtension`, `since`, `until`, `tags`, `defineSnippet` (stores snippet operation in `contextOptions.gtsSnippets`), `prepare` (status preparing skill: replaceActionBySkill + switchActive skills), `variable`, `usage`, `nightsoulsBlessing`, `shield`, `duration`, `oneDuration`, `replaceDescription`, `hint` (+ dynamicPreset swirled/chpeDamaged skill generation), `conflictWith`, `noDefaultDispose`, `on` (`staged` for support/equipment or triggered skill), `once`. Exports `createVariableConfig`, VM meta types. | `gts-runtime`, `remeda`, `base/entity.ts` (constants/types/EntityTag), `base/state.ts`, `base/skill.ts` (SkillContextOptions, event args, LooseSkillOperation), `utils.ts` (getEntityArea, getEntityById, Writable), `runtime/skill.ts` (ListenTo, detailed event names/args, target getters), `base/version.ts`, `data/type.ts` (handles), `variables.ts` (`VariablesVM`), `data/utils.ts` (`createVariable`), `skill.ts` (`TriggeredSkillModel/ViewModel`), `data/index.ts` (`DamageType`), `entity_auxilary.ts` (`GlobalUsageVM`, `PrepareVM`, `NightsoulVM`, `HintVM`), `data/registry.ts`, `error.ts`, `base/attachment.ts`, `sub_id.ts`, `runtime/skill_context.ts`, `reserved.ts`, `base/mutation.ts` (`DEFAULT_VARIABLE_UPPER_BOUND`), `attachment.ts` state callback type, `base/reaction.ts` (`getSwirledElement`), `base/custom_event.ts` |
| `gts/vm_impl/variables.ts` | `GtsVariableOptions` (`append?: boolean \| number \| {limit?, value?}`, `forceOverwrite?`, `range?: number \| [min,max]`, `visible?`), `UsageVM` extension adding `name`, `GtsUsageOptions` (`autoDecrease?`, `autoDispose?`), simple view models `VariablesVM` and `UsageVM`. | `gts-runtime`, `@gi-tcg/utils` type builders, `utils.ts` (`Computed`) |
| `gts/vm_impl/entity_auxilary.ts` | Auxiliary option-only simple view models: `NightsoulVM` (`autoDispose?`), `GlobalUsageVM` (`autoDispose?`), `PrepareVM` (`usage?`, `hintCount?`, `nextStatus?`, `nextStatusCreateOpt?`), `FoodVM` (`injuredOnly?`, `noSatiated?`), `CombatFoodVM` (`satiatedFilter?: "existsNot"\|"allNot"`), `TechniqueNightsoulVM` (`alsoDisposeNightsoulsBlessing?`), `HintVM` (`dynamicPreset?: "swirled"\|"chpeDamaged"`). | `gts-runtime`, `variables.ts`, `base/skill.ts` types, `data` `CreateEntityOptions` |
| `gts/vm_impl/card.ts` | `PlayCardSkillModel` (playCard initiative skill, fast unless `action` tag), `CardModel` (playSkill, handSkills, doSameWhenDisposedSkillModel, onlySelfHci, satiatedTarget; equipment play = equip targets + staged ops; support play = dispose replaced target, moveEntity to supports/createSupport or dispose overflow + staged ops; setTalentInfo; getSkills assembling hand skills, play skill, satiated post-op, eventCard self-dispose pre-op, `selfDiscard =play` clone). `CardViewModel` attributes `id` (sets playSkill.id via getSubId), `undiscoverable`, `legend`, `disableTuning`; `EventCardViewModel` `on` (`selfDiscard` + `doSameMark:"=play"` -> `DisposeSameVM`; `selfHandCardInserted` + `onlyMark:"only"` -> `onlySelfHci`), `talent`, `food` (normal/combat, satiated filtering and target getter); `SupportViewModel` `adventureSpot`, `elementalBlessing` (auto-play triggered skill on actionPhase); `EquipmentViewModel` `weapon`, `artifact`, `technique` (delegates `TechniqueViewModel`), `talent`. | `gts-runtime`, typings `DiceType`, `base/entity.ts`, `base/state.ts`, `entity.ts`, `data/type.ts`, `runtime/skill.ts`, `entity_auxilary.ts` (`FoodVM`, `CombatFoodVM`), `query.ts` (`$`), `skill.ts` (`DisposeSameVM`, `InitiativeSkillModel`, `InitiativeSkillViewModel`, `initiativeSkillAttributes`, `TriggeredSkillModel`, `TriggeredSkillViewModel`), `runtime/skill_context.ts`, `data/index.ts`, `query/utils.ts`, `utils.ts` (`Computed`), `reserved.ts`, `base/skill.ts` (`InitiativeSkillEventArg`), `runtime/reactive/character.ts`, `technique.ts` (`TechniqueViewModel`) |
| `gts/vm_impl/character.ts` | `CharacterModel` (maxHealth=10, maxEnergy=3, tags, versionInfo, skillIds, associatedNightsoulsBlessingId, enabledLunarReactions, specialEnergy; getEntry emitting core variable configs health/energy/alive/aura/maxHealth/maxEnergy). `CharacterViewModel` simple attributes `id` (`as` CharacterHandle), `since`, `until`, `tags`, `health`, `energy`, `skills`, `associateNightsoul`, `enabledLunarReactions`, `specialEnergy`. | `gts-runtime`, `data/registry.ts` (`CharacterEntry`), `base/version.ts`, typings `Aura`/`LunarReaction`, `base/character.ts`, `data/type.ts` handles, `data/utils.ts` (`createVariable`), `entity.ts` (`WithIdVMMeta`) |
| `gts/vm_impl/skill.ts` | Shared skill models and VM attributes: `SkillModel` base (id, versionInfo, preOperations, action, postOperations, filters, userFilters, buildAction/buildFilter wrapping `SkillContext.wrapCallback(contextOptions, ...)`), `TriggeredSkillModel` (caller, detailedEventName/CustomEvent, enableHand/PileTriggering defaults by caller type, listenTo=SameArea, setUsage calling caller.setUsage + visibility filter + autoDecrease post ops, buildSkillDefinition adding default filters and event descriptor filter from `detailedEventDictionary`/`customEventDescriptor`), `TriggeredSkillViewModel` (`enableHandTriggering`, `enablePileTriggering`, `listenTo`, `when`, `usage` incl `perRound`, `asSkillType`, `bypassDefeatedFilter`, `~action`), `DisposeSameModel/VM` (`selfDiscard`, `when`, `abortPreview`), `InitiativeSkillModel` (skillType, omitEvents, hidden, gainEnergy, alwaysCharged/Plunging, targetGetters, cost map, buildInitiativeSkillConfig with normalizeCost/costSize/diceCostSize/buildTargetGetter, shouldFast), `CharacterSkillModel` (reserved/passiveSkillEntry, getEntry emitting initiative/passive skill entry), `initiativeSkillAttributes` (`prepared`, `hidden`, `noEnergy`, `cost`, `forcePlunging`, `addTarget`, `filter`, `~action`), `InitiativeSkillViewModel`, `CharacterSkillViewModel` (`id`, `reserved`, `skillType` normal/elemental/burst vs passive -> nested EntityViewModel.parse(...,"character",model)). | `gts-runtime`, `data/registry.ts`, `base/state.ts`, `query.ts`, `base/entity.ts`, `runtime/skill.ts` (`ListenTo`, `buildTargetGetter`, `customEventDescriptor`, `detailedEventDictionary`, event arg types), `runtime/skill_context.ts`, `entity.ts`, `data/type.ts`, `base/version.ts`, `utils.ts` (`costSize`, `diceCostSize`, `normalizeCost`, `Computed`), `base/skill.ts` (`SkillContextOptions`, `SkillType`, `InitiativeSkillConfig`, `SkillDefinition`, `SkillFilter`, `SkillDescription`), typings `DiceRequirement`, `variables.ts` (`UsageVM`), `base/custom_event.ts` (`isCustomEvent`), `error.ts`, `reserved.ts` |
| `gts/vm_impl/technique.ts` | `TechniqueSkillModel` (initiative skill with ownerType equipment, skillType technique, usage/per-round auto-decrement) and `TechniqueSkillViewModel` (`id`, `usage`), `TechniqueModel` wrapping CardModel and `TechniqueViewModel` (`target` setting playSkill.targetGetters, `nightsoul` adding beforeAction dispose-when-nightsoul-zero skill + optional selfDispose skill disposing nightsoulsBlessing, `skill` parsing TechniqueSkillViewModel and pushing skill). | `gts-runtime`, `c` typings, `skill.ts`, `entity.ts`, `query.ts`, `base/state.ts`, `runtime/skill_context.ts`, `base/skill.ts` (`DisposeEventArg`), `variables.ts` (`UsageVM`), `base/entity.ts`, `error.ts`, `entity_auxilary.ts` (`TechniqueNightsoulVM`) |
| `gts/vm_impl/attachment.ts` | `AttachmentModel` (modifications list of static or state-dependent `AttachmentModification`, overrides getAttachmentModifications), `AttachmentViewModel` extending EntityViewModel `.bind("attachment")`: `tags`, `addCost`/`deductCost` (constant or `CostCountFn` getter), `changeCostType`, `changeTuningTarget`, `makeEffectless`, `disableTuning`. | `utils.ts` (`getEntityById`), `base/attachment.ts`, `base/state.ts`, `entity.ts`, `gts-runtime` |
| `gts/vm_impl/extension.ts` | `ExtensionModel` (skillList, id, description, schema, initialState; getEntry; getSubId) and `ExtensionViewModel`: `idHint` (`EXTENSION_ID_OFFSET + id`), `schema`, `initialState`, `description`, `mutateWhen` (creates triggered skill actor wrapping `SkillContext.wrapCallback(SkillContextOptions.fromExtId(extId), ...)` that calls `context.setExtensionState` with user operation). | `gts-runtime`, `@gi-tcg/utils`, `base/extension.ts`, `base/state.ts`, `data/extension.ts` (`EXTENSION_ID_OFFSET`), `data/type.ts`, `utils.ts`, `base/skill.ts` (`SkillContextOptions`, events), `immer`, `runtime/skill_context.ts`, `base/version.ts`, `sub_id.ts` |
| `gts/vm_impl/sub_id.ts` | Global `Map<number, number>` counter; `getSubId(mainId)` returns `mainId + 0.01 * ++counter` and throws if counter >= 100; `resetSubId()` clears. Used to give generated skills distinct fractional ids under a definition id. | none |
| `gts/vm_impl/reserved.ts` | `RESERVED = Symbol.for("GiTcgCore/gts/reserved")` marker; `ReservedMeta` type. Models with `reserved` return `RESERVED` from `getEntry()` so root VM skips registration. | none |
| `gts/vm_impl/character.ts` also referenced by `vm_impl/index` for root `character` attr. | | |

Note: `gts/vm_impl/entity.ts` imports `VariablesVM`/types from `variables.ts`,
aux options from `entity_auxilary.ts`, `TriggeredSkillModel` from `skill.ts`,
`AttachmentViewModel` type from `attachment.ts`, and `createVariable` from
`data/utils.ts`. `card.ts` imports both model and view model symbols from
`entity.ts` and `skill.ts`, and `TechniqueViewModel` from `technique.ts`
(technique imports `CardModel` type only — a cycle broken at type level).

### 3.2 `packages/core/src/runtime/*`

| File | Role | Key dependencies |
| --- | --- | --- |
| `runtime/skill.ts` (~668 lines) | Runtime skill/event plumbing: `ListenTo` constants (`Myself`, `SameArea`, `SamePlayer`, `All`), `checkRelative` area matching, `detailedEventDictionary` mapping detailed event names (`roll`, `addDice`, `deduct*`, `beforeFastSwitch`, `modifySkillDamageType`, `increaseDamage`, `increaseSkillDamage`, `increaseTechniqueDamage`, `multiplySkillDamage`, `increaseDamaged`, `multiplyDamaged`, `decreaseDamaged`, `cancelHealed`, `decreaseHealed`, `beforeDefeated`, `roundBegin`, `roundEnd`, `actionPhase`, `endPhase`, `beforeAction`, `replaceActionBySkill`, `action`, `playCard`, `beforeSkill`, `beforeTechnique`, `useSkill`, `useTechnique`, `useSkillOrTechnique`, `declareEnd`, `switchActive`, `discard`, `discardOrTuneCard`, `selfDiscard`, `dealDamage`, `skillDamage`, `damaged`, `healed`, `damagedOrHealed`, `modifyReaction`, `reaction`, `dealReaction`, `selfEnter`, `entityEnter`, `selfDispose`, `entityDispose`, `defeated`, `generateDice`, `cancelConsumeNightsoul`, `consumeNightsoul`, `gainNightsoul`, `consumeUsage`, `gainUsage`, `consumeEffect`, `gainEffect`, `selectCard`, `selectOption`, `adventure`, `selfActivated`, `selfHandCardInserted`, `handCardInserted`, `drawCard`) to internal engine event + filter predicate. `customEventDescriptor`, `buildTargetGetter` (cartesian composition of target getter callbacks wrapped in context options), meta types (`GtsSkillMeta`, readonly/writable context meta, initiative target kinds), event arg type mapping. | `typings`, `base/skill.ts` (all EventArg classes), `base/state.ts`, `runtime/skill_context.ts`, `data/type.ts`, `base/entity.ts`, `utils.ts`, `error.ts`, `reactive`, `base/custom_event.ts` |
| `runtime/skill_context.ts` (~1979 lines) | The execution façade passed to skill closures/actions: `SkillContext` class wrapping `PrimitiveOperations` (`ops`), reactive proxies, `rawState`, `self`, `player`, `oppPlayer`, `state`, `get`/`query`/`queryAll`, `eventArg`, `rawEventArg`; all domain primitives: damage/apply/heal/immune/increaseMaxHealth/cleanAura, switchActive/useSkill/playCard, createEntity/characterStatus/equip/unequip/attach/attachCost*, dispose/moveEntity, get/set/addVariable, consumeUsage/consumeUsagePerRound, dice (convert/generate/absorb/reroll), cards (createHandCard/draw/undraw/createPile/discard/discardMaxCost/stealHand/swapHand), nightsoul gain/consume, extension state (`getExtensionState`/`setExtensionState`), command requests (`selectOption`/`selectAndSummon`/etc.), events (`emitCustomEvent`, `handleCustomEventInline`), `callSnippet`, `abortPreview`, `SkillContext.wrapCallback(options, callback)`, `SkillContextOptions` (`associatedExtensionId`, `gtsSnippets` map). `CallingAreaType`, `SkillContextMeta` types. | `base/skill.ts`, `base/state.ts`, `data/type.ts`, `utils.ts`, `query`, `reactive/*`, `error.ts`, `base/custom_event.ts`, `base/entity.ts`, `engine/primitive_operations` (type), `base/mutation` |
| `runtime/skill.ts` + `skill_context.ts` together define the target API that Rust closures/GTS operations must call. `reaction_skills.ts` (~156) | Built-in reaction skill definitions (`dealReaction` skills for each reaction) registered via core reaction runtime hooks, creating defs from reaction data. | `reactive`, typings, `base/skill.ts`, `data` etc. |
| `runtime/reaction_skills.ts` | Non-data built-in skill definitions for elemental reactions; part of runtime not GTS VM, needed once engine starts executing GTS skill callbacks. | `base/reaction.ts`, `typings`, runtime skill context, data |
| `runtime/reactive/{base,entity,character,attachment,variable,utils,index}.ts` (~1079 lines) | Immer/Proxy reactive state wrappers exposing `.latest()`, `.master`, `.getVariable`, `.element`, area typing, query integration, variable mutations. Used heavily by both SkillContext and `query`/data expressions (`:self.master`, `:self.variables.hintIcon`, `isMyTurn`, etc.). Must be redesigned for Rust (owned state + immutable snapshots vs proxy). | `base/state.ts`, `base/skill.ts` args, `query.ts`, `immer`, `utils.ts` |

### 3.3 `packages/data/src/*`

| Path | Role |
| --- | --- |
| `packages/data/src/begin.ts` | Creates `export const registry = new Registry()` and `export const scope = registry.begin()` — starts the ambient registration scope used by every VM's `register*` call. |
| `packages/data/src/commons.gts` (~800 lines) | Shared official definitions embedded in all versions: statuses (`ResistantForm` 100, `Frozen` 106, `Crystallize` 111, `BondOfLife` 122, `BattlePlan` 172, elemental infusions 173+, ...), combat statuses (`DendroCore` 116, `CatalyzingField` 117, `EfficientSwitch` 169, `AgileSwitch` 170, ...), summons (`BurningFlame` 115, ...), custom events (`BondOfLifeOnEndPhase`, `BondOfLifeOnDamaged` via `customEvent`). Exercises `variable/Duration/shield/usage/on/defineSnippet/query`. |
| `packages/data/src/cards/{equipment,event,support}/**/*.gts` | Official card definitions: equipment split by weapon type (`equipment/weapon/{bow,catalyst,claymore,pole,sword}.gts`), artifacts/techniques, event cards (`food`, `legend`, `other`), supports (`adventure`, `ally`, `blessing`, `item`, `place`). Uses `define equipment/support/eventCard`, `since`/`until`, `weapon`, `talent`, `food`, `legend`, `on`, `~action`, etc. |
| `packages/data/src/characters/{anemo,cryo,dendro,electro,geo,hydro,pyro}/*.gts` | 221 `define character` + their 682 `define skill` definitions (one file per character; ~53k total lines across all `.gts`). Uses `define character`, `define skill`, `skillType`, `cost`, `health/energy/tags/skills`, passive skills as `skill { skillType passive; ... }`, references via imported handles. |
| `packages/data/src/old_versions/v*.gts` | 37 historical version override files (`v3.3.0` … `v7.2.0`) declaring older definitions with `until` / earlier `since` and `private` names; same ids as current definitions, resolved by version. |
| `packages/data/src/index.ts` | Generated import order: imports `./begin.ts`, `./commons.gts`, all card/character files, all old_versions; then `export * from "./end.ts"` and default export from `end.ts`. Import for side-effect registration. |
| `packages/data/src/end.ts` | `scope.end(); registry.freeze(); export { registry }; export default (version?) => registry.resolve(createOfficialVersionResolver(version))`. |
| `packages/data/package.json` | Declares GTS integration: `gamingTs.runtimeImportSource = "@gi-tcg/core/gts/runtime"`, `providerImportSource = "@gi-tcg/core/gts"`; scripts use `gtsc`/`gts-transpiler`; build via `tsdown`. |

### 3.4 `packages/core/src/data/*` and related core runtime support

| File | Role |
| --- | --- |
| `core/src/data/index.ts` | Public data surface re-exported to `.gts` as `@gi-tcg/core/data`: `Registry`, `register*`, handle types, `typeHint`, `DiceType/DamageType/Aura/Reaction`, query `$`/types, `ListenTo`, `TargetGetter`, state types, `CharacterDefinition/EntityDefinition`, `customEvent`, `originalDiceCostOfCard`, `flip/pair/type/Pair`. No imperative chain APIs. |
| `core/src/data/registry.ts` | `Registry` (`clone`, `freeze`, `begin`, `resolve(...resolvers)`), ambient `RegistrationScope` singleton with `register(type, value)`, `CharacterEntry/PassiveSkillEntry/InitiativeSkillEntry` entry shapes, `GameData`, exported `registerCharacter/Entity/Attachment/PassiveSkill/InitiativeSkill/Extension`. Resolution merges character skillIds into skills, expands passive skill varConfigs/skills, links `associatedNightsoulsBlessing`, freezes result. `combineObject` rejects overlapping var config keys. |
| `core/src/data/type.ts` | Handle brands (`CharacterHandle`, `SkillHandle`, `PassiveSkillHandle`, status/support/equipment/etc.), `ExtensionHandle`, `ExEntityType = "character" \| EntityType \| "attachment"`, `HandleT`, `ExTag`. Compile-time mostly; runtime numeric ids. |
| `core/src/data/utils.ts` | `createVariable(initialValue, forceOverwrite=false)` -> `{initialValue, lowerBound: -(2**31), upperBound: 2**31-1, recreateBehavior: {type: overwrite/default}}`; `TypeHint`, `clampVariable`. |
| `core/src/data/extension.ts` | `EXTENSION_ID_OFFSET = 50_000_000`. |
| `core/src/base/skill.ts` (~1640) | `SkillContextOptions` (`associatedExtensionId`, `gtsSnippets`), `SkillDefinition` shapes (`InitiativeSkillDefinition`, `TriggeredSkillDefinition` draft shape?), `SkillContext.wrapCallback` target, event arg classes (`EventArg`, `PlayerEventArg`, `ActionEventArg`, `ModifyAction*`, `DamageEventArg`, `HealEventArg`, `ModifyDamage*`, `ModifyHeal*`, `DisposeEventArg`, `SwitchActiveInfo`, `UseSkillInfo`, `PlayCardInfo`, etc.), `EventNames`, `EventArgOf`, `InitiativeSkillEventArg`. Needed by runtime and `gts/vm_impl/skill.ts` filters/operations. |
| `core/src/base/state.ts` | Runtime `GameState`, `PlayerState`, `CharacterState`, `EntityState`, `AttachmentState`, definitions (`CharacterDefinition`, `EntityDefinition`, `SkillDefinition`), `EntryStatus`, damage info, etc. **Target `src/port/state.rs` is currently a simplified subset (no skill definitions, numeric `i64` ids, no reactive fields) and must be extended.** |
| `core/src/base/entity.ts` | `EntityTag` unions, `EntityType`, `USAGE_PER_ROUND_VARIABLE_NAMES` (16 names), `VariableConfig`, `ConflictWithConfig`, `EntityArea`, etc. Ported partially in `src/port/entity.rs`. |
| `core/src/base/character.ts` | `CharacterTag`, `CoreCharacterVariableNames`, `SpecialEnergyConfig`, core variable configs. |
| `core/src/base/attachment.ts` | `AttachmentTag`, `AttachmentModification` union, `ModificationGetter`. |
| `core/src/base/version.ts` | `Version`, `VersionInfo` (`{from:"official", value:{predicate:"since"\|"until", version}}` or custom/customData), `DEFAULT_VERSION_INFO`, `createOfficialVersionResolver(version)` choosing matching definition per id. |
| `core/src/base/custom_event.ts` | `CustomEvent`, `InlineCustomEvent`, `StandaloneCustomEvent`, `createCustomEvent`, `isCustomEvent`. |
| `core/src/base/reaction.ts` | `REACTION_MAP`, `getReaction`, `getSwirledElement`, reaction relations — needed by `entity.ts` `hint` dynamicPreset. Partially ported in `src/port/reaction.rs`. |
| `core/src/base/mutation.ts` | `DEFAULT_VARIABLE_LOWER_BOUND = -(2**31)`, `DEFAULT_VARIABLE_UPPER_BOUND = 2**31-1`, variable change semantics (see `apply_variable_change` in `src/port/state.rs`). |
| `core/src/error.ts` | `GiTcgDataError`, `GiTcgCoreInternalError`, `GiTcgPreviewAbortedError`. |
| `core/src/utils.ts` (~1215) | `getEntityArea`, `getEntityById`, `normalizeCost`, `costSize`, `diceCostSize`, `buildTargetGetter` helpers, `Writable`, etc. |
| `core/src/query.ts` + `query/*` | `$` query DSL builder (`$.my.character`, `$.opp.active`, `$.typeStatus.tag(...).at($.id(...))`, `.has`, `.exclude`, `.var`, `.def`, `.intersection`, `.union`, `$.not`, `$.any`) and expression compilation for skill context queries. Used in GTS data and card/technique VMs. |
| `core/src/index.ts` | Exports `createOfficialVersionResolver`, `Version`, registry/data types, runtime entry. |
| `packages/custom-data-loader/src/gts/vm.ts` | Custom-data extension of the VM (wraps models with `CustomMetadata`, adds `description/image/name/internal/dynamicDescription/playingDescription`, custom root VM registering via `getCustomDataRegistration`). Useful reference for `defineViewModel.extend`/`bind`/`narrow` semantics; not needed for official data port initially. |
| `packages/data/src/old_versions/*.gts` + generator scripts (`packages/data/scripts/generators`) | Not present in snapshot; old versions imported by index. |

### 3.5 GTS runtime dependency graph (simplified)

```
vm_impl/index
 ├─ character ──(base/character, data/type, data/utils, version)
 ├─ skill ──┬─ entity ──┬─ variables
 │          │           ├─ entity_auxilary
 │          │           ├─ skill (value import TriggeredSkillModel/ViewModel)
 │          │           ├─ data/utils, base/mutation
 │          │           └─ base/reaction (getSwirledElement)
 │          ├─ dictionary via runtime/skill (detailedEventDictionary,
 │          │   customEventDescriptor, ListenTo, buildTargetGetter)
 │          └─ runtime/skill_context types (wrapCallback, SkillContextOptions)
 ├─ entity (re-export/model for root attrs)
 ├─ card ──┬─ entity, skill (DisposeSameVM, InitiativeSkillVM, initiativeSkillAttributes,
 │         │          TriggeredSkillModel/ViewModel)
 │         ├─ technique (TechniqueViewModel)  [technique imports CardModel type only]
 │         ├─ entity_auxilary (FoodVM, CombatFoodVM)
 │         └─ query ($)
 ├─ attachment ── entity
 ├─ extension ── sub_id, SkillContext.wrapCallback, SkillContextOptions.fromExtId
 └─ reserved
external @gi-tcg/gts-runtime supplies defineViewModel/defineActionViewModel/
defineSimpleViewModel and AR attribute execution.
runtime/skill_context depends on reactive/*, query, base/skill; runtime/skill
depends on skill_context types + base/skill + reactive; reactive depends on
base/state + base/skill args + query.
```

---

## 4. Executing the `.gts` definitions without Node

### 4.1 Problem statement

The data is `.gts` (custom declaration blocks + TypeScript). `gtsc` /
`@gi-tcg/gts-transpiler` normally rewrites the declarations at build time into
JS/TS that calls the root VM. Skill operations are arbitrary JS closures
capturing imports, helper functions, local variables, `$` queries and event
arguments. Therefore a Rust runtime cannot just parse IDs/descriptions; to run
the official data it must evaluate those expressions.

GTS features observed in `packages/data/src` that must be supported:

- declaration blocks: `define character|skill|status|combatStatus|summon|
  eventCard|equipment|support|attachment|extension { ... }`, attributes without
  parentheses, positional args, trailing block sub-views (`usage 1 { ... }`,
  `on endPhase { ... }`, `hint ..., 1 { dynamicPreset swirled; }`), semicolons.
- named definitions `id 123 as Name;` (exported handles; `private Name`
  supported), `import`/`export` ESM between `.gts` files with `.gts` specifier
  rewritten/handled, top-level `export const ... = customEvent(...)`,
  `reserved;`.
- `:` expressions for skill-time code and `:self`, `:e`, `:rawEventArg`,
  `:variables.x`, `:query(...)`, mixed with ordinary TS statements in the same
  block (`const`, `if`, `for`, `.map/.filter`, array destructuring, template
  strings, `Math.*`, ternaries, spread, arrow callbacks, object/array
  literals, type assertions `as ...` which are erased).
- `$` query DSL and helper imports from `@gi-tcg/core/data` and other modules;
  runtime helper imports from `@gi-tcg/core/gts/runtime`.

### 4.2 Options

**Option A — Pure Rust GTS/TS-subset front end + bytecode interpreter (target architecture).**
This is the only way to be truly Node-free and JS-VM-free. Build:

1. **GTS parser** in Rust: lexer and parser for the declaration grammar that
   extracts attributes/positionals/sub-blocks and, for each colon expression or
   plain TS statement, raw token ranges for the embedded TS.
2. **Embedded TS-subset parser** (Pratt expression parser + small statement
   parser) supporting the feature set above, producing a portable AST/IR.
   Unknown/rare constructs fail fast with file/line diagnostics during data
   load; maintain a coverage test over all 202 `.gts` files.
3. **GTS module loader/evaluator**: resolves ESM imports/exports between `.gts`
   files, evaluates top-level `const`/functions, creates handles (`as Name` →
   numeric id), and invokes the Rust VM parser tree for each `define` block.
4. **Rust VM layer** (draft in `gts_vm.rs` / `gts_impl_entity.rs` /
   `gts_impl_card.rs` + remaining skill/character/attachment/technique/
   extension drafts): builds resolved definition structs and operation IR
   closures. Use `Rc<dyn Fn(&mut dyn SkillContextHost)>` for now or a compact
   opcode VM later; op IR should be serializable/inspectable for tests.
5. **Query DSL compiler** and **event descriptor table** ported from
   `query.ts` and `runtime/skill.ts`.
6. **Registry + version resolver** ported from `core/src/data/registry.ts`,
   `base/version.ts`: registration scopes not needed inherently in Rust — the
   loader can register into `Vec<Definition>` per category and resolve by
   version deterministically; keep begin/freeze semantics for fidelity.

**Option B — Embedded JS engine without Node (faster bridge; not pure Rust).**
Transpile `.gts` to JS once with the existing gts toolchain (or call transpiler
in a build script), then embed a small JS engine in Rust (e.g. `rquickjs` /
`boa_engine`) and provide the VM runtime as JS or Rust host functions. This
executes arbitrary TypeScript/JavaScript closures with much less parser work,
but adds a JS engine binary dependency and requires a `import` resolution,
`$` query and `SkillContext` host bridge. Useful as a differential oracle to
validate Option A: run both ports on the same definitions and compare emitted
models/skill traces.

**Option C — Build-time JSON IR.** Only viable if the transpiler is extended to
serialize VM trees *and* compile closures into an opcode IR. Raw TS closures
cannot be JSON. Could be combined with Option B as a temporary extraction of
declarative fields, but not a complete solution alone.

**Recommendation:** implement Option A in Rust, starting with the VM plumbing
and entity/card models (this draft), using a small internal IR for attributes
(`View`/`AttrCall`) that mirrors what the GTS transpiler produces. In parallel
use Option B as a test oracle if a JS toolchain is available in CI.

### 4.3 Minimal Rust module layout

```
rust-sim/src/port/
  draft/
    GTS_PORT_PLAN.md
    gts_vm.rs            (this draft: errors, reserved, sub-id, variables/aux
                          options, View/AttrCall, SkillContextOptions,
                          SkillContextHost trait, SkillModelBase,
                          TriggeredSkillModel, InitiativeSkillModel,
                          TargetGetter/build_target_getter, ListenTo)
    gts_impl_entity.rs   (EntityModel methods + EntityViewModel attribute parser)
    gts_impl_card.rs     (CardModel/PlayCardSkillModel + Card/EventCard/
                          Support/Equipment property parsing)
    gts_impl_skill.rs    (TODO: full skill.ts VM incl descriptor filters)
    gts_impl_character.rs(TODO)
    gts_impl_attachment.rs(TODO)
    gts_impl_technique.rs(TODO)
    gts_impl_extension.rs(TODO)
  gts_data/              (TODO: GTS lexer/parser/TS-subset IR/module loader)
  gts_registry.rs        (TODO: Registry + version resolver)
  runtime/               (TODO: SkillContext, query, event descriptors,
                          reactive/state accessors, reaction skills)
```

Minimal Rust VM architecture:

- **`View` + `AttrCall`** represent the attribute tree (`name`, positionals,
  child block). Each VM parser is a static function `parse_*(view, ...)`
  applying attributes in order; this is enough to replace
  `defineViewModel`/`attribute`/`simpleAttribute` dynamically.
- **Option structs + `create_variable_config`** replace `variables.ts` and
  `entity_auxilary.ts` simple view models (`append`, `forceOverwrite`,
  `range`, `visible`, `autoDecrease`, `autoDispose`, usage `name`).
- **Model structs** hold configuration; **entry structs** mirror registry
  entries; **`SkillDefinition`** stores filter/action callbacks plus initiative
  config, exactly like TS.
- **Closures / IR**: initially `Rc<dyn Fn(&mut dyn SkillContextHost)>` for
  actions/filters, with `SkillContextHost` mirroring the `SkillContext` methods
  used by GTS code. Later replace with an opcode IR or keep closures; closure
  semantics match TS `SkillContext.wrapCallback(options, ...)`.
- **IDs**: TS uses JavaScript `number`; `getSubId` returns fractional
  `mainId + 0.01*counter`. Existing Rust state uses `i64`/`u32` ids, which
  cannot represent sub-ids. Rust draft uses `f64` VM ids and `u32` main ids;
  before engine integration either migrate state ids to `f64` (or a
  `DefId` newtype) or allocate sub-skill ids from a separate table.
- **Global state**: `SubIdPool` and `Registry` registration scope in TS are
  process-global; Rust should own them in loader context (with reset helpers for
  tests) to avoid hidden globals.

---

## 5. Draft file semantics and gaps

`src/port/draft/gts_vm.rs` ports:

- error enum (`GiTcgDataError`/`GiTcgCoreInternalError`/preview abort),
- `Reserved` marker and `EntryResult`,
- `SubIdPool` (`get_sub_id`, `reset`),
- `GtsVariableOptions`/`GtsAppendSpec`/`GtsVariableRange`/`GtsUsageOptions`
  and `create_variable_config` (exact forceOverwrite/range/append rules),
- auxiliary option structs (`PrepareOptions`, `FoodOptions`,
  `CombatFoodOptions`, `TechniqueNightsoulOptions`, `HintOptions`, usage/nightsoul
  wrappers),
- `View`/`AttrCall` attribute-tree plumbing with typed accessors,
- `SkillContextOptions` with extension id and snippet map, shared
  `SkillModelBase` (pre/action/post operations, filters, wrapped callbacks),
- `TriggeredSkillModel` core (default filters, usage auto-decrement, `ListenTo`,
  serializability of trigger/filter/action; descriptor filter body is a TODO
  hook to the remaining `runtime/skill.ts` port),
- `InitiativeSkillModel` core (`build_initiative_skill_config`,
  target getter composition, cost normalization placeholders),
- `EntityDescriptionDictionary`/getter type.

`src/port/draft/gts_impl_entity.rs` ports `EntityModel` and
`EntityViewModel` attributes (including variable creation, usage/per-round
usage, prepare, nightsoulsBlessing, shield, duration/oneDuration,
replaceDescription, hint, conflictWith, noDefaultDispose, and placeholders for
`on`/`once` that need the remaining triggered-skill VM/skill-context op host).

`src/port/draft/gts_impl_card.rs` ports `CardModel`/`PlayCardSkillModel` and
the declarative attribute logic of `CardViewModel`, `EventCardViewModel`,
`SupportViewModel`, `EquipmentViewModel` (including initiative attributes,
talent/food/combat food, adventureSpot, elementalBlessing, weapon/artifact/
technique/talent). Hand-card trigger bodies (`on`) and `PlayCardSkillModel`
action closures depend on `SkillContextHost` and the remaining VM hosts.

### Remaining work

**VM files still to port:**

1. `gts_impl_skill.rs`: full `skill.ts` — `TriggeredSkillViewModel` attribute
   parser (`enableHandTriggering`, `enablePileTriggering`, `listenTo`, `when`,
   `usage` with `perRound`, `asSkillType`, `bypassDefeatedFilter`, `~action`),
   `DisposeSameVM`, `CharacterSkillViewModel` (`id`, `reserved`, `skillType`
   including `passive` nested `EntityViewModel.parse(..., "character", model)`),
   `initiativeSkillAttributes`, `InitiativeSkillViewModel`, `CharacterSkillModel`
   getEntry. This also supplies the descriptor filter from
   `runtime/skill.ts` (`detailedEventDictionary` + `customEventDescriptor`).
2. `gts_impl_character.rs`: `CharacterModel`/`CharacterViewModel` (core var
   configs, `Aura.None`, handle ids, nightsoul association, lunar reactions,
   special energy).
3. `gts_impl_attachment.rs`: `AttachmentModel` modifications + all cost/tuning
   attributes and `CostCountFn` state-dependent modifier closures.
4. `gts_impl_technique.rs`: `TechniqueSkillModel/ViewModel` usage semantics and
   `TechniqueModel/ViewModel` (`target`, `nightsoul` beforeAction/selfDispose
   skills, `skill` nested initiative skill id defaulting).
5. `gts_impl_extension.rs`: `ExtensionModel` + `idHint` offset, `schema`,
   `initialState`, `mutateWhen` wrapping extension state setter.
6. Root `vm_impl/index.ts` wiring: attribute dispatch to registers, `RESERVED`
   filtering; custom-data-loader extensions optionally later.
7. Full `runtime/skill.ts` descriptor dictionary + `ListenTo` relative checks;
   `runtime/skill_context.ts` `SkillContext`/`SkillContextOptions::wrapCallback`
   and all primitives needed by data closures; `runtime/reactive/*` state API
   (Rust equivalent) and `runtime/reaction_skills.ts`.
8. Query DSL (`$`, expression evaluation) and `createOfficialVersionResolver`.
9. GTS front end: lexer/parser for declaration grammar + TS-subset evaluator,
   module loader/registration, old_versions selection; snapshot coverage tests
   over all 202 `.gts` files.
10. Engine state integration: migrate `src/port/state.rs` ids to support
    fractional sub-ids or add sub-id table; add `SkillDefinition` storage to
    entity/character/attachment definitions; then execute skill filters/actions.

---

## 6. Suggested next steps (ordered)

1. Port `gts_impl_skill.rs` + runtime event descriptors (`runtime/skill.ts`
   dictionary/checkRelative) so `TriggeredSkillViewModel` and
   `InitiativeSkillViewModel` fully build skill definitions.
2. Port `character.rs`, `attachment.rs`, `technique.rs`, `extension.rs` VM
   wrappers; then wire root `vm_impl/index` registration semantics and registry
   (`begin/end/freeze/resolve`) in Rust.
3. Define the Rust `SkillContextHost`/`SkillContext` operation interface and
   port the subset of `runtime/skill_context.ts` + `reactive/*` used by data
   expressions; port query DSL.
4. Implement the GTS + TS-subset front end (or an interim embedded-JS bridge
   using transpiled output) and load `commons.gts`, then cards/characters;
   validate emitted `GameData` against the TS oracle.
5. Migrate `src/port/state.rs` IDs and definition shapes, then execute
   `SkillDefinition` filters/actions in the simulator engine.
