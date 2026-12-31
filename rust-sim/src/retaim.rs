// Local stdio bridge to the Retaim v7 bot (unmodified external binary).
// The Python sidecar (`~/retaim-v7/pybridge/retaim_bridge.py`) speaks piovium protobuf
// to `retaim-ai bot`; this module exposes the our-engine side: state JSON, legal action list,
// and translation back to our Client actions.
use crate::client::{Client, PlayOutcome};
use crate::engine::{CardInst, Phase};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::ops::{Deref, DerefMut};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};

const SKILL_IDS_JSON: &str = include_str!("../data/retaim_skill_ids.json");

pub struct RetaimBridge {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    broken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BridgeKey {
    who: usize,
    deck_code: Option<String>,
    v9: bool,
}

fn bridge_pool() -> &'static Mutex<HashMap<BridgeKey, Vec<RetaimBridge>>> {
    static POOL: OnceLock<Mutex<HashMap<BridgeKey, Vec<RetaimBridge>>>> = OnceLock::new();
    POOL.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pool_push(key: BridgeKey, bridge: RetaimBridge) {
    let mut pool = bridge_pool().lock().unwrap_or_else(|e| e.into_inner());
    let list = pool.entry(key).or_default();
    if list.len() < 64 { list.push(bridge); }
    // If the idle cap is exceeded, `bridge` is dropped here (clean shutdown).
}

/// Stop and reap all idle persistent bridge workers (active game sessions keep their leases).
pub fn shutdown_pool() {
    let drained: Vec<RetaimBridge> = {
        let mut pool = bridge_pool().lock().unwrap_or_else(|e| e.into_inner());
        let mut all = Vec::new();
        for (_, mut list) in pool.drain() { all.append(&mut list); }
        all
    };
    drop(drained); // RetaimBridge::drop sends quit and waits for Python + Retaim bot cleanup
}

/// Number of idle bridge workers currently kept in the reuse pool.
pub fn idle_pool_size() -> usize {
    let pool = bridge_pool().lock().unwrap_or_else(|e| e.into_inner());
    pool.values().map(|v| v.len()).sum()
}

impl RetaimBridge {
    pub fn spawn() -> Result<Self, String> { Self::spawn_who(1) }

    pub fn spawn_who(who: usize) -> Result<Self, String> { Self::spawn_who_with_deck(who, None) }

    pub fn spawn_who_with_deck(who: usize, deck_code: Option<&str>) -> Result<Self, String> {
        Self::spawn_inner(who, deck_code, false)
    }

    fn spawn_inner(who: usize, deck_code: Option<&str>, v9: bool) -> Result<Self, String> {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let script = std::env::var("RETAIM_BRIDGE_SCRIPT")
            .unwrap_or_else(|_| format!("{home}/retaim-v7/pybridge/retaim_bridge.py"));
        let mut cmd = Command::new("python3");
        cmd.arg(&script).env("RETAIM_BOT_WHO", who.to_string());
        if let Some(dc) = deck_code { cmd.env("RETAIM_DECK_CODE", dc); }
        if v9 {
            let root_fallback = format!("{home}/retaim-v9");
            if std::env::var_os("RETAIM_ROOT").is_none() && std::path::Path::new(&root_fallback).exists() {
                cmd.env("RETAIM_ROOT", &root_fallback);
            }
            let ckpt_fallback = format!("{root_fallback}/pt_bw_v9_deep_l8_final.ema.safetensors");
            if std::env::var_os("RETAIM_CKPT").is_none() && std::path::Path::new(&ckpt_fallback).exists() {
                cmd.env("RETAIM_CKPT", &ckpt_fallback);
            }
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("spawn retaim bridge: {e}"))?;
        let stdin = child.stdin.take().ok_or("bridge stdin")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("bridge stdout")?);
        Ok(Self { child, stdin, stdout, broken: false })
    }

    fn send_req(&mut self, req: &Value) -> Result<usize, String> {
        let res = self.send_req_inner(req);
        if res.is_err() { self.broken = true; }
        res
    }

    fn send_raw(&mut self, req: &Value) -> Result<Value, String> {
        writeln!(self.stdin, "{}", req).map_err(|e| format!("bridge write: {e}"))?;
        self.stdin.flush().ok();
        let mut line = String::new();
        self.stdout.read_line(&mut line).map_err(|e| format!("bridge read: {e}"))?;
        let v: Value = serde_json::from_str(&line).map_err(|e| format!("bridge json: {e} ({line})"))?;
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(format!("retaim bridge error: {}", v.get("error").and_then(Value::as_str).unwrap_or("?")));
        }
        Ok(v)
    }

    fn send_req_inner(&mut self, req: &Value) -> Result<usize, String> {
        let v = self.send_raw(req)?;
        v.get("index").and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| format!("retaim bridge: missing index ({v})"))
    }

    pub fn decide_mulligan(&mut self, state: &Value) -> Result<Vec<usize>, String> {
        let res = self.send_raw(&json!({ "mode": "mulligan", "state": state }));
        if res.is_err() { self.broken = true; }
        let v = res?;
        let mut out = Vec::new();
        if let Some(arr) = v.get("indices").and_then(Value::as_array) {
            for x in arr { if let Some(i) = x.as_u64() { out.push(i as usize); } }
        }
        Ok(out)
    }

    pub fn decide_active(&mut self, state: &Value) -> Result<usize, String> {
        let res = self.send_raw(&json!({ "mode": "choose_active", "state": state }));
        if res.is_err() { self.broken = true; }
        let v = res?;
        v.get("index").and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| format!("retaim bridge: missing active index ({v})"))
    }

    fn is_usable(&mut self) -> bool {
        if self.broken { return false; }
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn observe(&mut self, state: &Value) -> Result<(), String> {
        let res = self.send_raw(&json!({ "op": "observe", "state": state }));
        if res.is_err() { self.broken = true; }
        res.map(|_| ())
    }

    pub fn decide(&mut self, state: &Value, actions: &[Value]) -> Result<usize, String> {
        let req = json!({ "state": state, "actions": actions });
        self.send_req(&req)
    }

    pub fn decide_choice(&mut self, state: &Value, options: &[String]) -> Result<usize, String> {
        self.decide_choice_prompt(state, "", options)
    }

    pub fn decide_choice_prompt(&mut self, state: &Value, prompt: &str, options: &[String]) -> Result<usize, String> {
        let req = json!({ "state": state, "actions": [], "choice": { "kind": "option", "prompt": prompt, "options": options } });
        self.send_req(&req)
    }
}

/// A checked-out persistent Retaim bridge worker, returned to the process-wide pool on drop.
pub struct RetaimLease {
    bridge: Option<RetaimBridge>,
    key: BridgeKey,
    reuse: bool,
}

impl RetaimLease {
    pub fn acquire(who: usize) -> Result<Self, String> {
        Self::acquire_key(BridgeKey { who, deck_code: None, v9: false })
    }

    /// Rent a worker configured with an explicit deck share code (useful for dual-bridge sessions).
    pub fn acquire_with_deck(who: usize, deck_code: Option<&str>) -> Result<Self, String> {
        Self::acquire_key(BridgeKey { who, deck_code: deck_code.map(|s| s.to_string()), v9: false })
    }

    /// Rent a Retaim v9 worker bound to the given deck share code (spectator v9 vs v9 mode).
    pub fn acquire_v9(who: usize, deck_code: &str) -> Result<Self, String> {
        Self::acquire_key(BridgeKey {
            who,
            deck_code: Some(deck_code.to_string()),
            v9: true,
        })
    }

    /// Spawn a brand-new Retaim v9 worker, never pooled/reused across games.
    pub fn acquire_fresh_v9(who: usize, deck_code: &str) -> Result<Self, String> {
        let key = BridgeKey { who, deck_code: Some(deck_code.to_string()), v9: true };
        let b = RetaimBridge::spawn_inner(key.who, key.deck_code.as_deref(), key.v9)?;
        Ok(Self { bridge: Some(b), key, reuse: false })
    }

    fn acquire_key(key: BridgeKey) -> Result<Self, String> {
        if std::env::var("RETAIM_BRIDGE_REUSE").ok().as_deref() != Some("1") {
            let b = RetaimBridge::spawn_inner(key.who, key.deck_code.as_deref(), key.v9)?;
            return Ok(Self { bridge: Some(b), key, reuse: false });
        }
        loop {
            let reused = {
                let mut pool = bridge_pool().lock().unwrap_or_else(|e| e.into_inner());
                pool.get_mut(&key).and_then(|v| v.pop())
            };
            if let Some(mut b) = reused {
                if b.is_usable() {
                    return Ok(Self { bridge: Some(b), key, reuse: true });
                }
                drop(b); // dead/broken worker: RetaimBridge::drop cleans it up
                continue;
            }
            let b = RetaimBridge::spawn_inner(key.who, key.deck_code.as_deref(), key.v9)?;
            return Ok(Self { bridge: Some(b), key, reuse: true });
        }
    }
}

impl Deref for RetaimLease {
    type Target = RetaimBridge;
    fn deref(&self) -> &Self::Target { self.bridge.as_ref().expect("bridge lease") }
}
impl DerefMut for RetaimLease {
    fn deref_mut(&mut self) -> &mut Self::Target { self.bridge.as_mut().expect("bridge lease") }
}
impl Drop for RetaimLease {
    fn drop(&mut self) {
        if let Some(mut bridge) = self.bridge.take() {
            if self.reuse && bridge.is_usable() {
                pool_push(self.key.clone(), bridge);
            } else {
                drop(bridge);
            }
        }
    }
}

impl Drop for RetaimBridge {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "{{\"op\":\"quit\"}}");
        let _ = self.stdin.flush();
        // Give the Python bridge time to stop its Retaim bot child cleanly.
        for _ in 0..40 {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Debug)]
pub enum PlayTarget {
    MyChar(usize),
    OppChar(usize),
    MySummon(usize),
    MySupport(usize),
}

impl PlayTarget {
    fn kind_index(&self) -> (&'static str, usize) {
        match self {
            PlayTarget::MyChar(i) => ("my_char", *i),
            PlayTarget::OppChar(i) => ("opp_char", *i),
            PlayTarget::MySummon(i) => ("my_summon", *i),
            PlayTarget::MySupport(i) => ("my_support", *i),
        }
    }
}

#[derive(Clone, Debug)]
pub enum RetaimAction {
    Play { hand_index: usize, card_id: String, name: String, card_def: u32, target: Option<PlayTarget> },
    Skill { skill_index: usize, skill_def: u32, name: String },
    Switch { char_index: usize, char_def: u32 },
    Tune { hand_index: usize, target_dice: i32 },
    End,
}

impl RetaimAction {
    pub fn to_json(&self) -> Value {
        match self {
            RetaimAction::Play { hand_index, name, card_def, target, .. } => {
                let mut v = json!({
                    "kind": "play", "index": hand_index, "card_def": card_def, "name": name
                });
                if let Some(t) = target {
                    let (k, i) = t.kind_index();
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert("target_kind".into(), json!(k));
                        obj.insert("target_index".into(), json!(i));
                    }
                }
                v
            },
            RetaimAction::Skill { skill_index, skill_def, name } => json!({
                "kind": "skill", "index": skill_index, "skill_def": skill_def, "name": name
            }),
            RetaimAction::Switch { char_index, char_def } => json!({
                "kind": "switch", "char": char_index, "char_def": char_def
            }),
            RetaimAction::Tune { hand_index, target_dice } => json!({
                "kind": "tune", "hand": hand_index, "target_dice": target_dice
            }),
            RetaimAction::End => json!({ "kind": "end" }),
        }
    }
    pub fn human_label(&self) -> String {
        match self {
            RetaimAction::Play { name, .. } => format!("Gioca {name}"),
            RetaimAction::Skill { name, .. } => format!("Usa {name}"),
            RetaimAction::Switch { char_index, .. } => format!("Switch personaggio {}", char_index + 1),
            RetaimAction::Tune { hand_index, .. } => format!("Tuning carta {}", hand_index + 1),
            RetaimAction::End => "Dichiara fine turno".into(),
        }
    }
    pub fn desc(&self) -> String {
        match self {
            RetaimAction::Play { name, .. } => format!("Retaim: gioca {name}"),
            RetaimAction::Skill { name, .. } => format!("Retaim: skill {name}"),
            RetaimAction::Switch { char_index, .. } => format!("Retaim: switch {char_index}"),
            RetaimAction::Tune { hand_index, .. } => format!("Retaim: tuning mano {hand_index}"),
            RetaimAction::End => "Retaim: dichiara fine turno".into(),
        }
    }
}

pub fn parse_def_id(id: &str, name: &str) -> u32 {
    if let Ok(n) = id.parse::<u32>() { return n; }
    match name {
        "Silver Capybara" => 116149,
        "Fierce Companion" => 116147,
        "Friendly Companion" => 116146,
        "Lumi Unleashes an Impressive Strike!" => 116143,
        "Lumi Unleashes a Super-duper Impressive Strike!" => 116144,
        "Purr-loined Treasure Flask" => 115161,
        "Seats Sacred and Secular" => 112113,
        "Toy Guard" => 301028,
        "Flow Convergence" => 222061,
        "Countdown to the Show: 2" => 332033,
        "Countdown to the Show: 1" => 332034,
        "The Show Begins!" => 332035,
        "Aedon" => 116121,
        "Moondrift Harmony" => 211,
        "Talisman of the Stars" => 0,
        _ => 0,
    }
}

fn hand_def_id(client: &Client, e: &CardInst) -> u32 {
    let name = client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone());
    parse_def_id(&e.id, &name)
}

fn card_play_declared(client: &Client, e: &CardInst) -> (u32, String) {
    let name = client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone());
    (hand_def_id(client, e), name)
}

fn elem_to_dice(el: &str) -> i32 {
    match el {
        "Cryo" => 1, "Hydro" => 2, "Pyro" => 3, "Electro" => 4,
        "Anemo" => 5, "Geo" => 6, "Dendro" => 7, "Omni" => 8, _ => 8,
    }
}

fn skill_ids_for(char_id: &str) -> Vec<u32> {
    let m: Value = serde_json::from_str(SKILL_IDS_JSON).unwrap_or(Value::Null);
    m.get(char_id).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default()
}

pub fn skill_ids_for_pub(char_id: &str) -> Vec<u32> { skill_ids_for(char_id) }

pub fn official_skill_def_for_index(client: &Client, si: usize) -> u32 {
    let st = client.state();
    let Some(ch) = st.characters.get(st.active) else { return 0; };
    let Some(card) = client.data().card(&ch.id) else { return 0; };
    let mut ids = skill_ids_for(&ch.id);
    if ch.id == "1211" {
        let ousia = ch.statuses.get("pneuma").copied().unwrap_or(0) > 0;
        ids = if ousia { vec![12121, 12122, 12113] } else { vec![12111, 12112, 12113] };
    }
    let mut ni = 0usize;
    for (i, sk) in card.skills.iter().enumerate() {
        if sk.kind.contains("Passive") { continue; }
        if i == si { return ids.get(ni).copied().unwrap_or(0); }
        ni += 1;
    }
    0
}

pub fn retaim_action_observe_json(actor: usize, act: &RetaimAction) -> Value {
    match act {
        RetaimAction::Play { hand_index, name, card_def, .. } => json!({
            "actor": actor, "kind": "play", "index": hand_index, "card_def": card_def, "name": name
        }),
        RetaimAction::Skill { skill_index, skill_def, name } => json!({
            "actor": actor, "kind": "skill", "index": skill_index, "skill_def": skill_def, "name": name
        }),
        RetaimAction::Switch { char_index, char_def } => json!({
            "actor": actor, "kind": "switch", "index": char_index, "char_def": char_def
        }),
        RetaimAction::Tune { hand_index, .. } => json!({
            "actor": actor, "kind": "tune", "index": hand_index
        }),
        RetaimAction::End => json!({ "actor": actor, "kind": "end" }),
    }
}

pub fn legal_actions(client: &Client) -> Vec<RetaimAction> {
    let st = client.state();
    let mut out = Vec::new();
    if st.phase != Phase::Action { return out; }
    // Skills (visible/non-passive in the active character card order).
    if let Some(ch) = st.characters.get(st.active) {
        if let Some(card) = client.data().card(&ch.id) {
            let mut ids = skill_ids_for(&ch.id);
            if ch.id == "1211" {
                // Engine pneuma flag: 0 = Furina Pneuma (1211, Salon Members skill set),
                // 1 = Furina Ousia (1212, Singer of Many Waters skill set).
                let ousia = ch.statuses.get("pneuma").copied().unwrap_or(0) > 0;
                ids = if ousia { vec![12121, 12122, 12113] } else { vec![12111, 12112, 12113] };
            }
            let mut ni = 0usize;
            for (si, sk) in card.skills.iter().enumerate() {
                if sk.kind.contains("Passive") { continue; }
                if client.can_use_skill_index(si) {
                    let sid = ids.get(ni).copied().unwrap_or(0);
                    out.push(RetaimAction::Skill { skill_index: si, skill_def: sid, name: sk.name.clone() });
                }
                ni += 1;
            }
        }
    }
    // Play cards.
    let active_satiated = st.characters.get(st.active).map(|c| c.statuses.get("satiated").copied().unwrap_or(0) > 0).unwrap_or(false);
    for (hi, e) in st.hand.iter().enumerate() {
        if client.can_play_hand_index(hi) {
            let (def, name) = card_play_declared(client, e);
            // Food cards play on the active character by default; do not expose them when satiated.
            if active_satiated && matches!(name.as_str(), "Minty Meat Rolls" | "Northern Smoked Chicken" | "Lotus Flower Crisp") { continue; }
            let card_def = client.data().card(&e.id).cloned();
            if name == "\"A Blessing From 'M'\"" && !st.player_summons.is_empty() {
                for si in 0..st.player_summons.len() {
                    out.push(RetaimAction::Play { hand_index: hi, card_id: e.id.clone(), name: name.clone(), card_def: def, target: Some(PlayTarget::MySummon(si)) });
                }
                continue;
            }
            if name == "Friendly Companion" {
                let elig: Vec<usize> = st.player_summons.iter().enumerate().filter(|(_, s)| s.usage > 0).map(|(i, _)| i).collect();
                if !elig.is_empty() {
                    for si in elig {
                        out.push(RetaimAction::Play { hand_index: hi, card_id: e.id.clone(), name: name.clone(), card_def: def, target: Some(PlayTarget::MySummon(si)) });
                    }
                    continue;
                }
            }
            if let Some(cd) = card_def.as_ref() {
                if cd.is_support() && st.player_supports.len() >= 4 {
                    for si in 0..st.player_supports.len() {
                        out.push(RetaimAction::Play { hand_index: hi, card_id: e.id.clone(), name: name.clone(), card_def: def, target: Some(PlayTarget::MySupport(si)) });
                    }
                    continue;
                }
                if cd.is_equip_any() {
                    let targets = client.game().equip_targets(cd);
                    let valid: Vec<usize> = targets.iter().filter(|(_, v, _)| *v).map(|(i, _, _)| *i).collect();
                    if !valid.is_empty() {
                        for ti in valid {
                            out.push(RetaimAction::Play { hand_index: hi, card_id: e.id.clone(), name: name.clone(), card_def: def, target: Some(PlayTarget::MyChar(ti)) });
                        }
                        continue;
                    }
                }
            }
            out.push(RetaimAction::Play { hand_index: hi, card_id: e.id.clone(), name, card_def: def, target: None });
        }
    }
    // Switches (non-active alive; engine will validate payment/free switch).
    let can_pay_switch = st.free_switch > 0 || st.efficient_switch > 0 || !st.dice.is_empty()
        || st.characters.iter().any(|c| c.equipment.artifact.as_deref().and_then(|id| client.data().card(id)).map(|c| c.name == "Solar Isotoma").unwrap_or(false));
    if can_pay_switch && client.prepared_skill_name().is_none() {
        for (i, ch) in st.characters.iter().enumerate() {
            if i == st.active || ch.hp <= 0 { continue; }
            let def = ch.id.parse::<u32>().unwrap_or(0);
            out.push(RetaimAction::Switch { char_index: i, char_def: def });
        }
    }
    // Tunings (if any useful die and hand).
    if client.prepared_skill_name().is_none() && !st.hand.is_empty() && !st.dice.is_empty() {
        let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
        let target = elem_to_dice(&active_el);
        let useful = st.dice.iter().any(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el));
        if useful {
            for hi in 0..st.hand.len() {
                out.push(RetaimAction::Tune { hand_index: hi, target_dice: target });
            }
        }
    }
    out.push(RetaimAction::End);
    out
}

/// Build the JSON snapshot needed by the Python bridge for one engine decision.
/// `sides` are [P0 client, P1 client], `auras[who][char_idx]` are auras on each side's characters.
pub fn state_json(
    sides: [&Client; 2],
    auras: [&[Option<String>]; 2],
    declared: [bool; 2],
    round: u32,
    current_turn: usize,
    winner: Option<usize>,
    bot_who: usize,
) -> Value {
    let mut players = Vec::new();
    for who in 0..2 {
        let c = sides[who];
        let st = c.state();
        let mut chars = Vec::new();
        for (i, ch) in st.characters.iter().enumerate() {
            let eq = &ch.equipment;
            let mut eq_json = serde_json::Map::new();
            if let Some(w) = &eq.weapon { eq_json.insert("weapon".into(), json!(w)); }
            if let Some(a) = &eq.artifact { eq_json.insert("artifact".into(), json!(a)); }
            eq_json.insert("talent".into(), json!(eq.talent));
            if let Some(t) = &eq.technique { eq_json.insert("technique".into(), json!(t)); }
            let statuses: serde_json::Map<String, Value> = ch.statuses.iter().map(|(k,v)| (k.clone(), json!(v))).collect();
            chars.push(json!({
                "id": ch.id, "name": ch.name, "hp": ch.hp, "max_hp": ch.max_hp,
                "energy": ch.energy, "max_energy": ch.max_energy,
                "element": ch.element, "equipment": Value::Object(eq_json),
                "statuses": Value::Object(statuses),
                "aura": auras[who].get(i).and_then(|a| a.clone()),
            }));
        }
        let hand: Vec<Value> = st.hand.iter().map(|e| json!({
            "id": e.id, "name": c.data().card(&e.id).map(|x| x.name.clone()).unwrap_or_else(|| e.id.clone()), "cr": e.cr, "emp": e.emp
        })).collect();
        let deck: Vec<Value> = st.deck.iter().map(|e| json!({"id": e.id, "name": c.data().card(&e.id).map(|x| x.name.clone()).unwrap_or_else(|| e.id.clone())})).collect();
        let summons: Vec<Value> = st.player_summons.iter().map(|s| json!({
            "uid": s.uid, "kind": s.kind, "name": s.name, "usage": s.usage, "ferocity": s.ferocity,
            "extra_dmg": s.extra_dmg, "dmg_stacks": s.dmg_stacks
        })).collect();
        let supports: Vec<Value> = st.player_supports.iter().map(|s| json!({
            "id": s.id, "name": s.name, "usage": s.usage, "clues": s.clues
        })).collect();
        let mut effects: Vec<Value> = st.player_effects.iter().map(|e| json!({
            "uid": e.uid, "kind": e.kind, "name": e.name, "usage": e.usage
        })).collect();
        if st.flags.revelry_duration > 0 {
            effects.push(json!({"kind": "revelry", "name": "Universal Revelry", "usage": st.flags.revelry_duration}));
        }
        if st.flags.revelry_stacks > 0 {
            effects.push(json!({"kind": "revelry_stack", "name": "Revelry", "usage": st.flags.revelry_stacks}));
        }
        if st.agile_switch > 0 {
            effects.push(json!({"kind": "agile_switch", "name": "Agile Switch", "usage": st.agile_switch}));
        }
        if st.efficient_switch > 0 {
            effects.push(json!({"kind": "efficient_switch", "name": "Efficient Switch", "usage": st.efficient_switch}));
        }
        if st.summon_inc_stacks > 0 {
            effects.push(json!({"kind": "summon_inc", "name": "Summon DMG Increase", "usage": st.summon_inc_stacks}));
        }
        players.push(json!({
            "who": who, "active": st.active, "characters": chars,
            "dice": st.dice, "hand": hand, "deck": deck,
            "summons": summons, "supports": supports, "effects": effects,
            "declared_end": declared[who],
            "legend_used": st.arcane_used,
            "player_shield": st.player_shield,
            "ma_discount_used": st.ma_discount_used,
        }));
    }
    json!({
        "bot_who": bot_who, "round": round, "current_turn": current_turn, "winner": winner,
        "players": players
    })
}

pub fn tune_worst_die_index(client: &Client) -> usize {
    let st = client.state();
    let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
    st.dice.iter().position(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el))
        .or_else(|| st.dice.iter().position(|d| d != "Omni"))
        .unwrap_or(0)
}

fn execute_play_outcome(
    client: &mut Client,
    name: &str,
    pass: bool,
    outcome: PlayOutcome,
    preferred_my_char: Option<usize>,
    option_pick: Option<usize>,
) -> Result<(String, String, Option<String>, bool), String> {
    match outcome {
        PlayOutcome::Done(m) => Ok((format!("Gioca {name}"), m, Some(name.to_string()), pass)),
        PlayOutcome::ChooseEquip { targets, card_name, .. } => {
            let chosen = preferred_my_char.and_then(|ti| targets.iter().find(|t| t.valid && t.index == ti))
                .or_else(|| targets.iter().find(|t| t.valid && t.index == client.state().active))
                .or_else(|| targets.iter().find(|t| t.valid)).cloned();
            if let Some(t) = chosen {
                let m = client.confirm_equip(t.index)?;
                Ok((format!("Gioca {card_name} (equip su {})", t.name), m, Some(card_name), pass))
            } else { client.cancel_choice(); Err("nessun target equip".into()) }
        }
        PlayOutcome::ChooseSummon { summons, card_name, .. } => {
            let chosen = preferred_my_char
                .filter(|si| summons.iter().any(|s| s.index == *si))
                .or_else(|| summons.iter().max_by_key(|s| s.usage).map(|s| s.index))
                .unwrap_or(0);
            let m = client.confirm_ablessing(chosen)?;
            let sname = summons.iter().find(|s| s.index == chosen).map(|s| s.name.clone()).unwrap_or_default();
            Ok((format!("Gioca {card_name} (scarta {sname} [{chosen}])"), m, Some(card_name), pass))
        }
        PlayOutcome::ChooseOption { options, card_name, .. } => {
            let pending = client.pending_option();
            let pick = if let Some(op) = option_pick {
                op
            } else if let Some(si) = preferred_my_char {
                pending.as_ref().and_then(|p| p.options.iter().position(|o| o.value == si)).unwrap_or(0)
            } else {
                pending.as_ref().map(|p| p.default_index).unwrap_or(0)
            }.min(options.len().saturating_sub(1));
            let label = options.get(pick).map(|o| o.label.clone()).unwrap_or_default();
            let m = client.confirm_option(pick)?;
            Ok((format!("Gioca {card_name} ({label})"), m, Some(card_name), pass))
        }
        other => Err(format!("esito play non gestito: {other:?}")),
    }
}

/// Execute a chosen Retaim action on our Client. Returns (description, result, played_card, pass_turn).
pub fn execute_action(client: &mut Client, action: &RetaimAction) -> Result<(String, String, Option<String>, bool), String> {
    execute_action_with_option(client, action, None)
}

pub fn execute_action_with_option(client: &mut Client, action: &RetaimAction, option_pick: Option<usize>) -> Result<(String, String, Option<String>, bool), String> {
    match action {
        RetaimAction::Play { hand_index, card_id, name, target, .. } => {
            let entry = client.state().hand.get(*hand_index).cloned().ok_or("play: mano non valida")?;
            if entry.id != *card_id {
                // retry find by id
                let hi = client.state().hand.iter().position(|e| e.id == *card_id).ok_or("play: carta non più in mano")?;
                return execute_action_with_option(client, &RetaimAction::Play { hand_index: hi, card_id: card_id.clone(), name: name.clone(), card_def: 0, target: target.clone() }, option_pick);
            }
            let pass = client.data().card(card_id).map(|c| c.tags.iter().any(|t| t == "Combat Action")).unwrap_or(false);
            if let Some(PlayTarget::MySupport(si)) = target {
                match client.play_hand_replacing_support(*hand_index, *si) {
                    Ok(PlayOutcome::Done(m)) => {
                        let sname = client.state().player_supports.last().map(|s| s.name.clone()).unwrap_or_default();
                        return Ok((format!("Gioca {name} (sostituisce supporto {si} -> {sname})"), m, Some(name.clone()), pass));
                    }
                    Ok(other) => return execute_play_outcome(client, name, pass, other, None, None),
                    Err(e) => return Err(e),
                }
            }
            if let Some(PlayTarget::MyChar(ti)) = target {
                match client.play_hand_on(*hand_index, Some(*ti)) {
                    Ok(PlayOutcome::Done(m)) => {
                        let tname = client.state().characters.get(*ti).map(|c| c.name.clone()).unwrap_or_default();
                        return Ok((format!("Gioca {name} (equip su {tname})"), m, Some(name.clone()), pass));
                    }
                    Ok(other) => return execute_play_outcome(client, name, pass, other, Some(*ti), option_pick),
                    Err(e) => return Err(e),
                }
            }
            let outcome = client.play_hand_interactive(*hand_index)?;
            execute_play_outcome(client, name, pass, outcome, None, option_pick)
        }
        RetaimAction::Skill { skill_index, name, .. } => {
            let m = client.use_skill(*skill_index)?;
            Ok((format!("Usa {name}"), m, None, true))
        }
        RetaimAction::Switch { char_index, .. } => {
            let pass = client.state().agile_switch <= 0 && !client.state().player_supports.iter().any(|s| s.name == "Katheryne");
            let m = client.switch_now(*char_index)?;
            Ok((format!("Switch → {}", client.state().characters.get(*char_index).map(|c| c.name.clone()).unwrap_or_default()), m, None, pass))
        }
        RetaimAction::Tune { hand_index, .. } => {
            let di = tune_worst_die_index(client);
            let m = client.tune_now(*hand_index, di)?;
            Ok(("Tuning".into(), m, None, false))
        }
        RetaimAction::End => {
            let _ = client.end_round();
            Ok(("Retaim dichiara fine turno".into(), String::new(), None, false))
        }
    }
}
