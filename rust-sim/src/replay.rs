// Official gameLog (.json) extraction + annotations + replay data.
// Pure data layer shared by CLI (--extract-log) and the Rust egui Replay mode.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

const NAMES_JSON: &str = include_str!("../data/log_names.json");
pub const DEFAULT_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations.json");
pub const GAME7_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game7.json");
pub const GAME8_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game8.json");
pub const GAME9_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game9.json");
pub const GAME10_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game10.json");
pub const GAME11_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game11.json");
pub const GAME12_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game12.json");
pub const GAME14_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game14.json");
pub const GAME15_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game15.json");
pub const GAME16_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game16.json");
pub const GAME17_ANNOTATIONS_JSON: &str = include_str!("../data/replay_annotations_game17.json");
pub const DICE: [&str; 9] = ["?", "Cryo", "Hydro", "Pyro", "Electro", "Anemo", "Geo", "Dendro", "Omni"];

#[derive(Debug, Deserialize)]
struct NamesDb {
    names: HashMap<String, String>,
    skills: HashMap<String, String>,
}

fn db() -> &'static NamesDb {
    static DB: OnceLock<NamesDb> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(NAMES_JSON).unwrap_or(NamesDb { names: HashMap::new(), skills: HashMap::new() }))
}

fn nm_id(id: Option<&Value>) -> String {
    match id {
        Some(Value::Number(n)) => {
            let key = n.to_string();
            db().names.get(&key).cloned().unwrap_or_else(|| format!("#{key}"))
        }
        Some(Value::String(s)) => db().names.get(s).cloned().unwrap_or_else(|| s.clone()),
        _ => "?".into(),
    }
}
fn def_name(v: &Value) -> String {
    nm_id(v.get("definition").and_then(|d| d.get("id")))
}
fn skill_name(id: i64) -> String {
    let key = id.to_string();
    db().skills.get(&key).or_else(|| db().names.get(&key)).cloned().unwrap_or_else(|| format!("#{key}"))
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct PlayerMeta {
    pub who: i64,
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LogMeta {
    pub room_id: Option<i64>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_seconds: Option<i64>,
    pub version: Option<String>,
    pub game_version: Option<String>,
    pub players: Vec<PlayerMeta>,
    pub winner: Option<i64>,
    pub last_phase: Option<String>,
    pub last_round: Option<i64>,
    pub log_entries: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct CardCount {
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct DeckInfo {
    pub who: i64,
    pub name: String,
    pub characters: Vec<String>,
    pub cards: Vec<CardCount>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CharState {
    pub name: String,
    pub id: Option<i64>,
    pub hp: i64,
    pub max_hp: i64,
    pub energy: i64,
    pub max_energy: i64,
    pub alive: bool,
    pub equipment: Vec<String>,
    pub statuses: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EntityState {
    pub name: String,
    pub id: Option<i64>,
    pub usage: Option<i64>,
    pub ferocity: i64,
    pub vars: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StatusState {
    pub name: String,
    pub usage: Option<i64>,
    pub vars: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub who: i64,
    pub active: Option<String>,
    pub active_id: Option<i64>,
    pub characters: Vec<CharState>,
    pub dice: Vec<String>,
    pub hand: Vec<String>,
    pub deck_count: usize,
    pub summons: Vec<EntityState>,
    pub supports: Vec<EntityState>,
    pub statuses: Vec<StatusState>,
    pub skills: Vec<String>,
    pub declared_end: bool,
    pub has_defeated: bool,
    pub legend_used: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct CoachNote {
    pub kind: Option<String>,
    pub severity: Option<i64>,
    pub title: Option<String>,
    pub text: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Annotations {
    #[serde(default, rename = "startedAt")]
    pub started_at: Option<String>,
    #[serde(default, rename = "roomId")]
    pub room_id: Option<i64>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default, rename = "roundComments")]
    pub round_comments: HashMap<String, String>,
    #[serde(default)]
    pub steps: HashMap<String, CoachNote>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Mistake {
    pub index: usize,
    pub round: i64,
    pub turn: Option<i64>,
    pub phase: String,
    pub event: String,
    pub severity: i64,
    pub title: String,
    pub text: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ReplayStep {
    pub index: usize,
    pub round: i64,
    pub turn: Option<i64>,
    pub phase: String,
    pub event: String,
    pub changes: Vec<String>,
    pub players: Vec<PlayerState>,
    pub winner: Option<i64>,
    pub coach: Option<CoachNote>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedLog {
    pub meta: LogMeta,
    pub decks: Vec<DeckInfo>,
    pub steps: Vec<ReplayStep>,
    pub coach_summary: Option<String>,
    pub round_comments: HashMap<String, String>,
    pub mistakes: Vec<Mistake>,
    pub good_plays: Vec<usize>,
}

fn as_arr(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::Array(a)) => a.as_slice(),
        _ => &[],
    }
}
fn as_i64(v: Option<&Value>) -> Option<i64> { v.and_then(|x| x.as_i64()) }
fn as_f64(v: Option<&Value>) -> Option<f64> { v.and_then(|x| x.as_i64().map(|z| z as f64).or_else(|| x.as_f64())) }
fn as_bool(v: Option<&Value>) -> bool { v.and_then(|x| x.as_bool()).unwrap_or(false) }

fn clean_vars(vars: Option<&Value>, skip: &[&str]) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(Value::Object(m)) = vars {
        for (k, v) in m {
            if skip.contains(&k.as_str()) { continue; }
            if v.is_number() || v.is_string() || v.is_boolean() { out.insert(k.clone(), v.clone()); }
        }
    }
    out
}

fn resolve(v: &Value, store: &[Value]) -> Value { resolve_depth(v, store, 0) }
fn resolve_depth(v: &Value, store: &[Value], depth: usize) -> Value {
    if depth > 40 { return Value::Null; }
    match v {
        Value::Array(a) => Value::Array(a.iter().map(|x| resolve_depth(x, store, depth + 1)).collect()),
        Value::Object(m) => {
            if m.len() == 1 {
                if let Some(Value::Number(n)) = m.get("$") {
                    if let Some(idx) = n.as_u64() {
                        if let Some(st) = store.get(idx as usize) { return resolve_depth(st, store, depth + 1); }
                        return Value::Null;
                    }
                }
            }
            if m.get("__type").and_then(|x| x.as_str()) == Some("map") {
                if let Some(Value::Array(entries)) = m.get("entries") {
                    let resolved = entries.iter().map(|e| {
                        if let Some(pair) = e.as_array() {
                            Value::Array(pair.iter().map(|x| resolve_depth(x, store, depth + 1)).collect())
                        } else { resolve_depth(e, store, depth + 1) }
                    }).collect::<Vec<_>>();
                    return json!({ "__type": "map", "entries": resolved });
                }
            }
            let mut out = Map::new();
            for (k, val) in m { out.insert(k.clone(), resolve_depth(val, store, depth + 1)); }
            Value::Object(out)
        }
        _ => v.clone(),
    }
}

fn collect_numbers(v: &Value, out: &mut Vec<i64>) {
    match v {
        Value::Number(n) => { if let Some(x) = n.as_i64() { out.push(x); } }
        Value::Array(a) => for x in a { collect_numbers(x, out); },
        Value::Object(m) => {
            if let Some(def) = m.get("definition") {
                if let Some(id) = def.get("id").and_then(|x| x.as_i64()) { out.push(id); }
            }
            for (k, x) in m {
                if k == "definition" { continue; }
                if let Some(n) = x.as_i64() { out.push(n); }
            }
        }
        _ => {}
    }
}

fn extract_skills(p: &Value) -> Vec<String> {
    let mut ids: Vec<i64> = vec![];
    if let Some(rl) = p.get("roundSkillLog") {
        if let Some(entries) = rl.get("entries").and_then(|x| x.as_array()) {
            for e in entries {
                if let Some(pair) = e.as_array() {
                    if let Some(val) = pair.get(1) {
                        let mut nums = vec![];
                        collect_numbers(val, &mut nums);
                        ids.extend(nums);
                    }
                }
            }
        }
    }
    ids.into_iter().map(skill_name).collect()
}

#[derive(Clone)]
struct RawPlayer {
    view: PlayerState,
    hand_ids: Vec<(Option<i64>, String)>,
    pile_names: Vec<String>,
}

fn parse_player(p: &Value) -> RawPlayer {
    let mut characters = vec![];
    for c in as_arr(p.get("characters")) {
        let vars = c.get("variables");
        let mut statuses = BTreeMap::new();
        if let Value::Object(m) = vars.unwrap_or(&Value::Null) {
            for (k, v) in m {
                if ["health", "maxHealth", "energy", "maxEnergy", "alive", "aura", "usagePerRound1", "plungingStatus"].contains(&k.as_str()) { continue; }
                if v.is_number() || v.is_string() || v.is_boolean() { statuses.insert(k.clone(), v.clone()); }
            }
        }
        let equipment = as_arr(c.get("attachments")).iter().map(def_name).collect::<Vec<_>>();
        characters.push(CharState {
            name: def_name(c),
            id: as_i64(c.get("id")),
            hp: as_i64(vars.and_then(|v| v.get("health"))).unwrap_or(0),
            max_hp: as_i64(vars.and_then(|v| v.get("maxHealth"))).unwrap_or(0),
            energy: as_i64(vars.and_then(|v| v.get("energy"))).unwrap_or(0),
            max_energy: as_i64(vars.and_then(|v| v.get("maxEnergy"))).unwrap_or(0),
            alive: vars.and_then(|v| v.get("alive")).map(|v| v.as_bool().unwrap_or(v.as_i64().unwrap_or(1) != 0)).unwrap_or(true),
            equipment,
            statuses,
        });
    }
    let active_id = as_i64(p.get("activeCharacterId"));
    let active = active_id.and_then(|id| characters.iter().find(|c| c.id == Some(id)).map(|c| c.name.clone()));
    let dice = as_arr(p.get("dice")).iter().map(|d| {
        let idx = d.as_i64().unwrap_or(0).max(0) as usize;
        DICE.get(idx).copied().unwrap_or("?").to_string()
    }).collect::<Vec<_>>();
    let hand_refs = as_arr(p.get("hands"));
    let hand = hand_refs.iter().map(def_name).collect::<Vec<_>>();
    let hand_ids = hand_refs.iter().map(|e| (as_i64(e.get("id")), def_name(e))).collect::<Vec<_>>();
    let parse_entities = |key: &str| -> Vec<EntityState> {
        as_arr(p.get(key)).iter().map(|s| {
            let vars = clean_vars(s.get("variables"), &["hintIcon"]);
            let usage = vars.get("usage").and_then(|x| x.as_i64());
            let ferocity = vars.get("ferocity").and_then(|x| x.as_i64()).unwrap_or(0);
            EntityState { name: def_name(s), id: as_i64(s.get("id")), usage, ferocity, vars: Value::Object(vars) }
        }).collect()
    };
    let summons = parse_entities("summons");
    let supports = parse_entities("supports");
    let statuses = as_arr(p.get("combatStatuses")).iter().map(|s| {
        let vars = clean_vars(s.get("variables"), &["hintIcon"]);
        let usage = vars.get("usage").and_then(|x| x.as_i64());
        StatusState { name: def_name(s), usage, vars: Value::Object(vars) }
    }).collect();
    let pile_names = as_arr(p.get("pile")).iter().map(def_name).collect::<Vec<_>>();
    let view = PlayerState {
        who: as_i64(p.get("who")).unwrap_or(0),
        active,
        active_id,
        characters,
        dice,
        hand,
        deck_count: pile_names.len(),
        summons,
        supports,
        statuses,
        skills: extract_skills(p),
        declared_end: as_bool(p.get("declaredEnd")),
        has_defeated: as_bool(p.get("hasDefeated")),
        legend_used: as_bool(p.get("legendUsed")),
    };
    RawPlayer { view, hand_ids, pile_names }
}

fn count_by(list: &[String]) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for x in list { *m.entry(x.clone()).or_insert(0) += 1; }
    m
}

fn multiset_subtract(a: &[String], b: &[String]) -> Vec<String> {
    let mut counts = count_by(a);
    for x in b {
        if let Some(c) = counts.get_mut(x) {
            if *c > 0 { *c -= 1; }
        }
    }
    let mut out = vec![];
    for (name, n) in counts { for _ in 0..n { out.push(name.clone()); } }
    out
}

fn summarize_list(list: &[String]) -> String {
    let counts = count_by(list);
    counts.into_iter().map(|(n, c)| if c > 1 { format!("{n} ×{c}") } else { n }).collect::<Vec<_>>().join(", ")
}

#[derive(Default)]
struct DiffPlayer {
    played: Vec<String>,
    gained: Vec<String>,
    gained_other: Vec<String>,
    skills_used: Vec<String>,
    switched_to: Option<String>,
    spent: BTreeMap<String, usize>,
    gained_dice: BTreeMap<String, usize>,
    char_changes: Vec<String>,
    summons_added: Vec<String>,
    summons_removed: Vec<String>,
    summons_changed: Vec<String>,
    supports_added: Vec<String>,
    supports_removed: Vec<String>,
    supports_changed: Vec<String>,
    deck_delta: i64,
    declared_end: bool,
    statuses_changed: bool,
}

fn diff_entities(prev: &[EntityState], cur: &[EntityState]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut added = vec![]; let mut removed = vec![]; let mut changed = vec![];
    let mut prev_map: HashMap<String, &EntityState> = HashMap::new();
    for e in prev { prev_map.insert(e.id.map(|i| format!("id:{i}")).unwrap_or_else(|| format!("name:{}", e.name)), e); }
    let mut cur_keys = HashSet::new();
    for e in cur {
        let k = e.id.map(|i| format!("id:{i}")).unwrap_or_else(|| format!("name:{}", e.name));
        cur_keys.insert(k.clone());
        match prev_map.get(&k) {
            None => {
                let mut label = e.name.clone();
                if let Some(u) = e.usage { label.push_str(&format!(" (usage {u})")); }
                if e.ferocity != 0 { label.push_str(&format!(" (ferocity {})", e.ferocity)); }
                added.push(label);
            }
            Some(old) => {
                let mut parts = vec![];
                if old.usage != e.usage { parts.push(format!("usage {}→{}", old.usage.map(|x| x.to_string()).unwrap_or("—".into()), e.usage.map(|x| x.to_string()).unwrap_or("—".into()))); }
                if old.ferocity != e.ferocity { parts.push(format!("ferocity {}→{}", old.ferocity, e.ferocity)); }
                if old.vars != e.vars && parts.is_empty() { parts.push("variabili aggiornate".into()); }
                if !parts.is_empty() { changed.push(format!("{}: {}", e.name, parts.join(", "))); }
            }
        }
    }
    for (k, e) in prev_map { if !cur_keys.contains(&k) { removed.push(e.name.clone()); } }
    // preserve old order for changed/removed where possible
    (added, removed, changed)
}

fn diff_player(prev: &RawPlayer, cur: &RawPlayer, round_changed: bool) -> DiffPlayer {
    let mut d = DiffPlayer::default();
    let prev_ids: HashSet<i64> = prev.hand_ids.iter().filter_map(|(id, _)| *id).collect();
    let cur_ids: HashSet<i64> = cur.hand_ids.iter().filter_map(|(id, _)| *id).collect();
    for (id, name) in &prev.hand_ids {
        if let Some(id) = id { if !cur_ids.contains(id) { d.played.push(name.clone()); } }
    }
    for (id, name) in &cur.hand_ids {
        if let Some(id) = id { if !prev_ids.contains(id) { d.gained.push(name.clone()); d.gained_other.push(name.clone()); } }
    }
    let prev_skills = if round_changed { vec![] } else { prev.view.skills.clone() };
    d.skills_used = multiset_subtract(&cur.view.skills, &prev_skills);
    if prev.view.active != cur.view.active { d.switched_to = cur.view.active.clone(); }
    let pa = count_by(&prev.view.dice); let pb = count_by(&cur.view.dice);
    let mut keys: HashSet<String> = pa.keys().cloned().collect();
    keys.extend(pb.keys().cloned());
    for k in keys {
        let a = *pa.get(&k).unwrap_or(&0) as i64;
        let b = *pb.get(&k).unwrap_or(&0) as i64;
        if b < a { d.spent.insert(k.clone(), (a - b) as usize); }
        if b > a { d.gained_dice.insert(k, (b - a) as usize); }
    }
    for i in 0..prev.view.characters.len().min(cur.view.characters.len()) {
        let a = &prev.view.characters[i]; let b = &cur.view.characters[i];
        let mut parts = vec![];
        if a.hp != b.hp { parts.push(format!("HP {}→{}", a.hp, b.hp)); }
        if a.max_hp != b.max_hp { parts.push(format!("MaxHP {}→{}", a.max_hp, b.max_hp)); }
        if a.energy != b.energy { parts.push(format!("Energia {}→{}", a.energy, b.energy)); }
        if a.alive != b.alive { parts.push(if b.alive { "rianimato".into() } else { "KO".into() }); }
        if a.equipment != b.equipment {
            parts.push(format!("Equip {}→{}", if a.equipment.is_empty() { "∅".into() } else { a.equipment.join(", ") }, if b.equipment.is_empty() { "∅".into() } else { b.equipment.join(", ") }));
        }
        if !parts.is_empty() { d.char_changes.push(format!("{}: {}", b.name, parts.join(", "))); }
    }
    let (sa, sr, sc) = diff_entities(&prev.view.summons, &cur.view.summons);
    d.summons_added = sa; d.summons_removed = sr; d.summons_changed = sc;
    let (pa2, pr2, pc2) = diff_entities(&prev.view.supports, &cur.view.supports);
    d.supports_added = pa2; d.supports_removed = pr2; d.supports_changed = pc2;
    d.deck_delta = cur.view.deck_count as i64 - prev.view.deck_count as i64;
    if prev.view.declared_end != cur.view.declared_end { d.declared_end = cur.view.declared_end; }
    d.statuses_changed = prev.view.statuses != cur.view.statuses;
    d
}

fn player_name(meta: &LogMeta, who: i64) -> String {
    meta.players.iter().find(|p| p.who == who).map(|p| p.name.clone()).unwrap_or_else(|| format!("Player {who}"))
}

fn describe_changes(meta: &LogMeta, d: &[DiffPlayer; 2]) -> Vec<String> {
    let mut lines = vec![];
    for pi in 0..2 {
        let x = &d[pi];
        let who = player_name(meta, pi as i64);
        if !x.played.is_empty() { lines.push(format!("{who} gioca/scarta: {}", summarize_list(&x.played))); }
        if !x.gained.is_empty() { lines.push(format!("{who} ottiene: {}", summarize_list(&x.gained))); }
        if !x.skills_used.is_empty() { lines.push(format!("{who} usa skill: {}", x.skills_used.join(", "))); }
        if let Some(sw) = &x.switched_to { lines.push(format!("{who} cambia attivo → {sw}")); }
        if !x.spent.is_empty() || !x.gained_dice.is_empty() {
            let sp = x.spent.iter().map(|(k, v)| format!("-{v} {k}")).collect::<Vec<_>>().join(", ");
            let ga = x.gained_dice.iter().map(|(k, v)| format!("+{v} {k}")).collect::<Vec<_>>().join(", ");
            let parts = [sp, ga].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / ");
            lines.push(format!("{who} dadi: {parts}"));
        }
        for c in &x.char_changes { lines.push(format!("{who} {c}")); }
        for s in &x.summons_added { lines.push(format!("{who} evoca {s}")); }
        for s in &x.summons_removed { lines.push(format!("{who} perde summon {s}")); }
        for s in &x.summons_changed { lines.push(format!("{who} {s}")); }
        for s in &x.supports_added { lines.push(format!("{who} gioca supporto {s}")); }
        for s in &x.supports_removed { lines.push(format!("{who} perde supporto {s}")); }
        for s in &x.supports_changed { lines.push(format!("{who} {s}")); }
        if x.deck_delta != 0 { lines.push(format!("{who} deck {:+}", x.deck_delta)); }
        if x.declared_end { lines.push(format!("{who} dichiara fine turno")); }
    }
    lines
}

fn infer_event(meta: &LogMeta, round: i64, phase: &str, turn: Option<i64>, winner: Option<i64>, d: &[DiffPlayer; 2], cur_decl_end: [bool; 2]) -> String {
    if round == 0 {
        return match phase {
            "initHands" => "Setup: carte iniziali".into(),
            "initActives" => "Setup: scelta personaggi attivi".into(),
            "roll" => "Setup: roll dadi".into(),
            _ => "Setup".into(),
        };
    }
    if phase == "gameEnd" || winner.is_some() {
        return format!("Fine partita — vincitore: {}", winner.map(|w| player_name(meta, w)).unwrap_or_else(|| "—".into()));
    }
    if phase == "roll" { return format!("Roll dadi (Round {round})"); }
    if phase == "end" { return format!("Fine Round {round} (End Phase)"); }
    let mut bits = vec![];
    for pi in 0..2 {
        let x = &d[pi];
        let label = player_name(meta, pi as i64);
        if !x.played.is_empty() { bits.push(format!("{label}: gioca {}", summarize_list(&x.played))); }
        if !x.skills_used.is_empty() { bits.push(format!("{label}: skill {}", summarize_list(&x.skills_used))); }
        if let Some(sw) = &x.switched_to { bits.push(format!("{label}: switch → {sw}")); }
        if x.declared_end { bits.push(format!("{label}: dichiara fine turno")); }
        if !x.gained.is_empty() && x.played.is_empty() && x.skills_used.is_empty() && x.switched_to.is_none() {
            bits.push(format!("{label}: ottiene {}", summarize_list(&x.gained)));
        }
    }
    let _ = (turn, cur_decl_end);
    if bits.is_empty() {
        let any = (0..2).any(|pi| {
            let x = &d[pi];
            !x.played.is_empty() || !x.gained.is_empty() || !x.skills_used.is_empty() || x.switched_to.is_some()
                || !x.spent.is_empty() || !x.gained_dice.is_empty() || !x.char_changes.is_empty()
                || !x.summons_added.is_empty() || !x.summons_removed.is_empty() || !x.summons_changed.is_empty()
                || !x.supports_added.is_empty() || !x.supports_removed.is_empty() || !x.supports_changed.is_empty()
                || x.deck_delta != 0
        });
        if any { bits.push("Effetto automatico / cambio stato".into()); }
        else { bits.push("Nessun cambiamento visibile".into()); }
    }
    bits.join("; ")
}

fn iso_to_epoch(s: &str) -> Option<i64> {
    // Parse "YYYY-MM-DDTHH:MM:SS..." (UTC, as official logs use Z).
    if s.len() < 19 { return None; }
    let y: i64 = s[0..4].parse().ok()?;
    let mo: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    let h: i64 = s[11..13].parse().ok()?;
    let mi: i64 = s[14..16].parse().ok()?;
    let sec: i64 = s[17..19].parse().ok()?;
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = mo + if mo > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + sec)
}

pub fn extract_game_log(raw: &Value) -> ExtractedLog {
    let store = as_arr(raw.get("store"));
    let raw_log = as_arr(raw.get("log"));
    let meta_raw = raw.get("m").cloned().unwrap_or(Value::Null);
    let players_meta: Vec<PlayerMeta> = as_arr(meta_raw.get("players")).iter().map(|p| PlayerMeta {
        who: as_i64(p.get("who")).unwrap_or(0),
        id: p.get("id").map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default(),
        name: p.get("name").and_then(|v| v.as_str()).unwrap_or("Player").to_string(),
    }).collect();
    let started_at = meta_raw.get("startedAt").and_then(|v| v.as_str()).map(|s| s.to_string());
    let ended_at = meta_raw.get("endedAt").and_then(|v| v.as_str()).map(|s| s.to_string());
    let duration_seconds = match (&started_at, &ended_at) {
        (Some(a), Some(b)) => match (iso_to_epoch(a), iso_to_epoch(b)) { (Some(x), Some(y)) => Some((y - x).max(0)), _ => None },
        _ => None,
    };
    let mut meta = LogMeta {
        room_id: as_i64(meta_raw.get("roomId")),
        started_at, ended_at, duration_seconds,
        version: raw.get("v").and_then(|v| v.as_str()).map(|s| s.to_string()),
        game_version: raw.get("gv").and_then(|v| v.as_str()).map(|s| s.to_string()),
        players: players_meta,
        winner: None, last_phase: None, last_round: None, log_entries: 0,
    };

    let mut steps: Vec<ReplayStep> = vec![];
    let mut prev_raw: Option<[RawPlayer; 2]> = None;
    let mut prev_round: Option<i64> = None;
    let mut initial_decks: Option<[DeckInfo; 2]> = None;

    for (li, entry) in raw_log.iter().enumerate() {
        let Some(si) = entry.get("s").and_then(|s| s.get("$")).and_then(|x| x.as_u64()).map(|x| x as usize) else { continue; };
        let Some(raw_state) = store.get(si) else { continue; };
        let round = as_i64(raw_state.get("roundNumber")).unwrap_or(0);
        let turn = as_i64(raw_state.get("currentTurn"));
        let phase = raw_state.get("phase").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
        let winner = raw_state.get("winner").and_then(|v| v.as_i64());
        if winner.is_some() { meta.winner = winner; }
        let players_val = resolve(raw_state.get("players").unwrap_or(&Value::Null), store);
        let raw_players = as_arr(Some(&players_val));
        if raw_players.len() < 2 { continue; }
        let rp: [RawPlayer; 2] = [parse_player(&raw_players[0]), parse_player(&raw_players[1])];
        if initial_decks.is_none() && round >= 1 {
            if rp.iter().all(|p| p.view.hand.len() + p.pile_names.len() >= 30) {
                let build = |p: &RawPlayer, who: i64| {
                    let mut all = p.pile_names.clone();
                    all.extend(p.view.hand.clone());
                    let counts = count_by(&all);
                    let cards = counts.into_iter().map(|(name, count)| CardCount { name, count }).collect();
                    DeckInfo { who, name: player_name(&meta, who), characters: p.view.characters.iter().map(|c| c.name.clone()).collect(), cards }
                };
                initial_decks = Some([build(&rp[0], 0), build(&rp[1], 1)]);
            }
        }
        let mut diff: [DiffPlayer; 2] = [DiffPlayer::default(), DiffPlayer::default()];
        let mut changes = vec![];
        let event;
        if let Some(prev) = &prev_raw {
            let round_changed = prev_round != Some(round);
            diff[0] = diff_player(&prev[0], &rp[0], round_changed);
            diff[1] = diff_player(&prev[1], &rp[1], round_changed);
            changes = describe_changes(&meta, &diff);
            event = infer_event(&meta, round, &phase, turn, winner, &diff, [rp[0].view.declared_end, rp[1].view.declared_end]);
        } else {
            event = if round >= 1 { format!("Inizio Round {round}") } else { format!("Stato iniziale ({phase})") };
        }
        steps.push(ReplayStep {
            index: li,
            round,
            turn,
            phase,
            event,
            changes,
            players: vec![rp[0].view.clone(), rp[1].view.clone()],
            winner,
            coach: None,
        });
        prev_raw = Some(rp);
        prev_round = Some(round);
    }
    if let Some(last) = steps.last() {
        meta.last_phase = Some(last.phase.clone());
        meta.last_round = Some(last.round);
    }
    meta.log_entries = steps.len();
    ExtractedLog {
        meta,
        decks: initial_decks.map(|d| d.to_vec()).unwrap_or_default(),
        steps,
        coach_summary: None,
        round_comments: HashMap::new(),
        mistakes: vec![],
        good_plays: vec![],
    }
}

pub fn parse_annotations(src: &str) -> Result<Annotations, String> {
    serde_json::from_str(src).map_err(|e| format!("annotations JSON non valido: {e}"))
}

pub fn apply_annotations(data: &mut ExtractedLog, ann: &Annotations) {
    data.coach_summary = ann.summary.clone();
    data.round_comments = ann.round_comments.clone();
    for step in &mut data.steps {
        step.coach = ann.steps.get(&step.index.to_string()).cloned();
    }
    data.mistakes = data.steps.iter().filter_map(|s| {
        let c = s.coach.as_ref()?;
        let kind = c.kind.as_deref().unwrap_or("");
        let sev = c.severity.unwrap_or(0);
        if kind == "mistake" || sev > 0 {
            Some(Mistake {
                index: s.index, round: s.round, turn: s.turn, phase: s.phase.clone(), event: s.event.clone(),
                severity: if sev <= 0 { 1 } else { sev },
                title: c.title.clone().unwrap_or_else(|| "Errore".into()),
                text: c.text.clone().unwrap_or_default(),
                tags: c.tags.clone(),
            })
        } else { None }
    }).collect();
    data.mistakes.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.index.cmp(&b.index)));
    data.good_plays = data.steps.iter().filter(|s| s.coach.as_ref().and_then(|c| c.kind.as_deref()) == Some("good")).map(|s| s.index).collect();
}

pub fn default_annotations_for(data: &ExtractedLog) -> Option<Annotations> {
    for src in [DEFAULT_ANNOTATIONS_JSON, GAME7_ANNOTATIONS_JSON, GAME8_ANNOTATIONS_JSON, GAME9_ANNOTATIONS_JSON, GAME10_ANNOTATIONS_JSON, GAME11_ANNOTATIONS_JSON, GAME12_ANNOTATIONS_JSON, GAME14_ANNOTATIONS_JSON, GAME15_ANNOTATIONS_JSON, GAME16_ANNOTATIONS_JSON, GAME17_ANNOTATIONS_JSON] {
        let Ok(ann) = parse_annotations(src) else { continue; };
        let started_ok = ann.started_at.as_deref().map(|a| Some(a) == data.meta.started_at.as_deref()).unwrap_or(false);
        let room_ok = ann.room_id.map(|r| Some(r) == data.meta.room_id).unwrap_or(false);
        if started_ok && room_ok { return Some(ann); }
    }
    None
}

pub fn extract_file(path: &str, annotations_path: Option<&str>) -> Result<ExtractedLog, String> {
    let raw_src = std::fs::read_to_string(path).map_err(|e| format!("lettura {path}: {e}"))?;
    let raw: Value = serde_json::from_str(&raw_src).map_err(|e| format!("JSON non valido: {e}"))?;
    let mut data = extract_game_log(&raw);
    if let Some(ap) = annotations_path {
        let asrc = std::fs::read_to_string(ap).map_err(|e| format!("lettura annotazioni {ap}: {e}"))?;
        let ann = parse_annotations(&asrc)?;
        apply_annotations(&mut data, &ann);
    } else if let Some(ann) = default_annotations_for(&data) {
        apply_annotations(&mut data, &ann);
    }
    Ok(data)
}

pub fn match_key(data: &ExtractedLog) -> String {
    format!("{}|{}", data.meta.started_at.clone().unwrap_or_default(), data.meta.room_id.map(|x| x.to_string()).unwrap_or_default())
}

fn fmt_duration(sec: Option<i64>) -> String {
    match sec {
        Some(s) => format!("{}m {:02}s", s / 60, s % 60),
        None => "—".into(),
    }
}

pub fn to_markdown(data: &ExtractedLog) -> String {
    let mut out = String::new();
    let p0 = data.meta.players.iter().find(|p| p.who == 0).map(|p| p.name.clone()).unwrap_or_else(|| "Player 0".into());
    let p1 = data.meta.players.iter().find(|p| p.who == 1).map(|p| p.name.clone()).unwrap_or_else(|| "Player 1".into());
    out.push_str(&format!("# Game Review — {p0} vs {p1}\n\n"));
    out.push_str(&format!("- **Data**: {} → {} ({})\n", data.meta.started_at.as_deref().unwrap_or("—"), data.meta.ended_at.as_deref().unwrap_or("—"), fmt_duration(data.meta.duration_seconds)));
    out.push_str(&format!("- **Versione**: {} (log v{})\n", data.meta.game_version.as_deref().unwrap_or("—"), data.meta.version.as_deref().unwrap_or("—")));
    out.push_str(&format!("- **Room**: {} · step: {} · ultima fase: {} (R{})\n", data.meta.room_id.map(|x| x.to_string()).unwrap_or_else(|| "—".into()), data.meta.log_entries, data.meta.last_phase.as_deref().unwrap_or("—"), data.meta.last_round.map(|x| x.to_string()).unwrap_or_else(|| "—".into())));
    if let Some(w) = data.meta.winner {
        out.push_str(&format!("- **Vincitore**: {}\n", data.meta.players.iter().find(|p| p.who == w).map(|p| p.name.clone()).unwrap_or(w.to_string())));
    }
    out.push('\n');
    if let Some(sum) = &data.coach_summary {
        if !sum.is_empty() { out.push_str(&format!("## Sintesi\n\n{sum}\n\n")); }
    }
    if !data.mistakes.is_empty() {
        out.push_str("## Errori principali (ordinati per gravità)\n\n");
        for m in &data.mistakes {
            out.push_str(&format!("- **R{} · step {} · gravità {}/3 — {}**: {}\n", m.round, m.index, m.severity, m.title, m.text));
        }
        out.push('\n');
    }
    for deck in &data.decks {
        out.push_str(&format!("## Deck P{} — {}\n\n", deck.who, deck.name));
        out.push_str(&format!("**Personaggi**: {}\n\n**Carte**:\n", deck.characters.join(", ")));
        for c in &deck.cards { out.push_str(&format!("- {}× {}\n", c.count, c.name)); }
        out.push('\n');
    }
    out.push_str("## Timeline\n\n");
    let mut current_round: Option<i64> = None;
    for s in &data.steps {
        if current_round != Some(s.round) {
            current_round = Some(s.round);
            out.push_str(&format!("\n### Round {}\n\n", s.round));
            if let Some(rc) = data.round_comments.get(&s.round.to_string()) {
                out.push_str(&format!("> {rc}\n\n"));
            }
        }
        if s.round == 0 && s.phase != "action" { continue; }
        let tag = match s.phase.as_str() { "roll" => "Roll".into(), "end" => "End".into(), "gameEnd" => "GameEnd".into(), _ => format!("T{}", s.turn.unwrap_or(0)) };
        out.push_str(&format!("- **step {}** [{}] {}\n", s.index, tag, s.event));
        for c in &s.changes { out.push_str(&format!("  - {c}\n")); }
        if let Some(c) = &s.coach {
            let mark = match c.kind.as_deref() { Some("mistake") => "❌", Some("good") => "✅", _ => "💬" };
            out.push_str(&format!("  - {mark} **{}**: {}\n", c.title.as_deref().unwrap_or(c.kind.as_deref().unwrap_or("Commento")), c.text.as_deref().unwrap_or("")));
        }
    }
    out.push('\n');
    out
}

/// Latest gameLog*.json in ~/Downloads (fallback: current dir), for GUI convenience.
pub fn find_latest_game_log() -> Option<String> {
    let mut dirs: Vec<std::path::PathBuf> = vec![];
    if let Ok(home) = std::env::var("HOME") { dirs.push(std::path::PathBuf::from(home).join("Downloads")); }
    dirs.push(std::env::current_dir().ok()?);
    let mut best: Option<(std::time::SystemTime, String)> = None;
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue; };
        for ent in rd.flatten() {
            let p = ent.path();
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if !(fname.starts_with("gameLog") && fname.ends_with(".json")) { continue; }
            if let Ok(md) = ent.metadata() {
                if let Ok(t) = md.modified() {
                    let ps = p.to_string_lossy().to_string();
                    if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) { best = Some((t, ps)); }
                }
            }
        }
        if best.is_some() { break; }
    }
    best.map(|(_, s)| s)
}
