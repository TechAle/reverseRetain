use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const ELEMENTS: [&str; 8] = [
    "Cryo", "Hydro", "Pyro", "Electro", "Anemo", "Geo", "Dendro", "Omni",
];
pub const BASIC_ELEMENTS: [&str; 7] = [
    "Cryo", "Hydro", "Pyro", "Electro", "Anemo", "Geo", "Dendro",
];

pub fn elem_icon(e: &str) -> &'static str {
    match e {
        "Cryo" => "❄",
        "Hydro" => "💧",
        "Pyro" => "🔥",
        "Electro" => "⚡",
        "Anemo" => "🌪",
        "Geo" => "🪨",
        "Dendro" => "🌿",
        "Omni" => "✳",
        "Physical" => "⚔",
        _ => "•",
    }
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CostPart {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub count: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillDef {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "costText", default)]
    pub cost_text: String,
    #[serde(default)]
    pub cost: Vec<CostPart>,
    #[serde(default)]
    pub effect: String,
}


fn de_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where D: Deserializer<'de> {
    let v = serde_json::Value::deserialize(deserializer)?;
    Ok(match v {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardDef {
    #[serde(deserialize_with = "de_string")]
    pub id: String,
    #[serde(default)]
    pub slug: String,
    #[serde(rename = "shareId", default)]
    pub share_id: Option<i64>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(rename = "typeLine", default)]
    pub type_line: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub element: Option<String>,
    #[serde(default)]
    pub weapon: Option<String>,
    #[serde(default)]
    pub faction: Vec<String>,
    #[serde(default)]
    pub hp: Option<i32>,
    #[serde(default)]
    pub energy: Option<i32>,
    #[serde(rename = "costText", default)]
    pub cost_text: String,
    #[serde(default)]
    pub cost: Vec<CostPart>,
    #[serde(default)]
    pub effect: String,
    #[serde(default)]
    pub skills: Vec<SkillDef>,
    #[serde(default)]
    pub image: String,
}

impl CardDef {
    pub fn is_action(&self) -> bool {
        self.kind == "action"
    }
    pub fn is_equipment(&self) -> bool {
        self.is_action() && self.type_line.to_lowercase().contains("equipment card")
    }
    pub fn is_support(&self) -> bool {
        self.is_action() && self.type_line.to_lowercase().contains("support card") && !self.is_equipment()
    }
    pub fn is_weapon(&self) -> bool {
        self.is_equipment() && (self.type_line.to_lowercase().contains("weapon") || self.tags.iter().any(|t| t == "Weapon"))
    }
    pub fn is_artifact(&self) -> bool {
        self.is_equipment() && (self.type_line.to_lowercase().contains("artifact") || self.tags.iter().any(|t| t == "Artifact"))
    }
    pub fn is_talent(&self) -> bool {
        self.is_equipment() && (self.type_line.to_lowercase().contains("talent") || self.tags.iter().any(|t| t == "Talent"))
    }
    pub fn is_arcane(&self) -> bool {
        self.tags.iter().any(|t| t == "Arcane Legend")
    }
    pub fn is_equipment_slot_talent(&self) -> bool { self.is_talent() }
    pub fn weapon_type(&self) -> Option<String> {
        let names = ["Bow", "Sword", "Claymore", "Polearm", "Catalyst"];
        self.tags.iter().find(|t| names.contains(&t.as_str())).cloned()
    }
    pub fn is_equip_any(&self) -> bool { self.is_weapon() || self.is_artifact() || self.is_talent() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeckDef {
    pub name: String,
    pub characters: Vec<String>,
    pub cards: Vec<String>,
}

#[derive(Deserialize)]
struct CardsFile {
    cards: HashMap<String, CardDef>,
    #[serde(rename = "shareMap", default)]
    share_map: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct Data {
    pub cards: HashMap<String, CardDef>,
    pub share_map: HashMap<String, String>,
    pub decks: Vec<DeckDef>,
    pub by_name: HashMap<String, String>,
}

impl Data {
    pub fn load() -> Result<Data, String> {
        let cards_raw = include_str!("../data/cards.json");
        let decks_raw = include_str!("../data/decks.json");
        let mut cf: CardsFile = serde_json::from_str(cards_raw)
            .map_err(|e| format!("parse cards.json: {e}"))?;
        let decks_val: serde_json::Value = serde_json::from_str(decks_raw)
            .map_err(|e| format!("parse decks.json: {e}"))?;
        let deck_arr = if decks_val.is_array() {
            decks_val.as_array().unwrap().clone()
        } else {
            decks_val.get("decks").and_then(|v| v.as_array()).cloned().unwrap_or_default()
        };
        let decks: Vec<DeckDef> = deck_arr
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect();

        // Synthetic / token cards not present as standalone entries in the compact dataset.
        add_token(&mut cf.cards, "token_lava_turnfire", "Lava Blessing: Turnfire", vec![], "Token Card", "Roll Phase: Always roll 2 Pyro Dice and 2 Geo Dice. If you have a Shield status on the field, deal +1 Pyro and +1 Geo DMG (3 times per Round).", vec![]);
        add_token(&mut cf.cards, "token_lava_remelting", "Lava Blessing: Remelting", vec![], "Token Card", "Roll Phase: Always roll 2 Pyro Dice and 2 Geo Dice. After the opponent is affected by Pyro or Geo DMG: generate 2 Shield stacks (Once per Round).", vec![]);
        add_token(&mut cf.cards, "token_flamestrider_full_throttle", "Flamestrider: Full Throttle", vec![], "Token Card", "At the start of the Action Phase: Create 2 Omni Dice.", vec!["Technique".to_string()]);
        add_token(&mut cf.cards, "token_cd2", "Countdown to the Show: 2", vec![CostPart { kind: "same".into(), count: 2 }], "Token Card", "Convert all your Elemental Dice to Omni Element and draw 4 cards. After you Discard this card from your Hand or deck: Place 1 Countdown to the Show: 1 on top of your deck.", vec![]);
        add_token(&mut cf.cards, "token_cd1", "Countdown to the Show: 1", vec![CostPart { kind: "same".into(), count: 1 }], "Token Card", "Convert all your Elemental Dice to Omni Element and draw 4 cards.", vec![]);
        add_token(&mut cf.cards, "token_turbo_twirly", "Turbo Twirly", vec![], "Token Card", "Technique equipped by Kachina: while Nightsoul points > 0, can use Twirly Twirly Bam Bam; switching out consumes 1 Nightsoul point and summons Turbo Twirly: Let It Rip; discarded at 0 Nightsoul points.", vec!["Technique".to_string()]);
        if let Some(tok) = cf.cards.get_mut("token_turbo_twirly") { tok.slug = String::new(); tok.image = String::new(); }
        add_token(&mut cf.cards, "token_grin_malkin_hat", "Grin-Malkin Hat", vec![], "Token Card", "Summon: End Phase: Deals 1 Pyro DMG; Usage(s): 1 (stack up to 2).", vec![]);
        add_token(&mut cf.cards, "token_cooking_mek_cold", "Cooking Mek: Cold Storage Mode", vec![], "Token Card", "Summon: End Phase: Deals 1 Cryo DMG; Usage(s): 2.", vec![]);
        add_token(&mut cf.cards, "token_allspectrum_mek", "All-Spectrum Multi-Use Cooking Mek", vec![], "Token Card", "After either side triggers a Cryo-related reaction: create 1 random food card from Gilded Hall, Autumn Frost, Wavekissed Sands, Verdant Gift in your Hand. Usage(s): 2.", vec![]);
        add_token(&mut cf.cards, "token_gilded_hall", "Gilded Hall", vec![], "Token Card", "Food: During this Round, target character's next DMG dealt +2.", vec!["Food".into()]);
        add_token(&mut cf.cards, "token_autumn_frost", "Autumn Frost", vec![], "Token Card", "Food: Heal target character for 1 HP and increase their Max HP by 1.", vec!["Food".into()]);
        add_token(&mut cf.cards, "token_wavekissed_sands", "Wavekissed Sands", vec![CostPart { kind: "unaligned".into(), count: 2 }], "Token Card", "Food: All your characters' next Skill costs 1 fewer Elemental Die.", vec!["Food".into()]);
        add_token(&mut cf.cards, "token_verdant_gift", "Verdant Gift", vec![CostPart { kind: "same".into(), count: 1 }], "Token Card", "Food: All your characters' next DMG dealt +1.", vec!["Food".into()]);
        for tid in ["token_grin_malkin_hat", "token_cooking_mek_cold", "token_allspectrum_mek", "token_gilded_hall", "token_autumn_frost", "token_wavekissed_sands", "token_verdant_gift"] {
            if let Some(tok) = cf.cards.get_mut(tid) { tok.slug = String::new(); tok.image = String::new(); }
        }
        // Correct token costs/tags from gts-data (build-data.mjs hand-authored tokens predate gts v7.3).
        if let Some(t) = cf.cards.get_mut("token_aedon") {
            t.cost = vec![CostPart { kind: "same".into(), count: 2 }];
            t.cost_text = "2 Matching Element".into();
            if !t.tags.iter().any(|x| x == "Combat Action") { t.tags.push("Combat Action".into()); }
            t.effect = "Combat Action: Deal 1 Geo DMG to a chosen opposing character.".into();
        }
        if let Some(t) = cf.cards.get_mut("token_moondrift_harmony") {
            t.cost = vec![CostPart { kind: "geo".into(), count: 2 }];
            t.cost_text = "2 Geo".into();
            t.effect = "Summon 1 Moondrift. If already present, increase its effect by 1 instead. (Moondrift: 2 Usages; End Phase: deal 1 Geo DMG; effect +1 per extra Harmony. When effect reaches 3: deal 3 Geo DMG immediately and reset effect to 1.)".into();
        }
        for tid in ["token_friendly_companion", "token_fierce_companion"] {
            if let Some(t) = cf.cards.get_mut(tid) {
                t.cost = vec![CostPart { kind: "same".into(), count: 1 }];
                t.cost_text = "1 Matching Element".into();
            }
        }
        // Varka's Windbound Execution event card and prepared skills (not in compact cards.json).
        add_token(&mut cf.cards, "token_windbound_execution", "Windbound Execution",
            vec![CostPart { kind: "same".into(), count: 2 }],
            "Event Card · Token",
            "Choose: At the start of the next Round, remove 1 of your Dice, switch to Varka, and prepare Four Winds' Ascension (6 Anemo DMG), OR grant the corresponding Elemental Infusion and prepare 2 uses of Azure Devour (2 Physical DMG each, converted by infusion).",
            vec![]);
        if let Some(v) = cf.cards.get_mut("1517") {
            if !v.skills.iter().any(|sk| sk.name == "Four Winds' Ascension") {
                v.skills.push(SkillDef {
                    name: "Four Winds' Ascension".into(),
                    kind: "Prepared".into(),
                    cost_text: "0".into(),
                    cost: vec![],
                    effect: "Deals 6 Anemo DMG. (Prepared skill: no Energy gain, does not emit use-skill events.)".into(),
                });
            }
            if !v.skills.iter().any(|sk| sk.name == "Azure Devour") {
                v.skills.push(SkillDef {
                    name: "Azure Devour".into(),
                    kind: "Prepared".into(),
                    cost_text: "0".into(),
                    cost: vec![],
                    effect: "Deals 2 Physical DMG (converted by Varka's Elemental Infusion). (Prepared skill: no Energy gain, does not emit use-skill events.)".into(),
                });
            }
        }
        if let Some(tok) = cf.cards.get_mut("token_windbound_execution") { tok.slug = String::new(); tok.image = String::new(); }
        // Dehya's prepared burst follow-up skill (not in cards.json)
        if let Some(d) = cf.cards.get_mut("1309") {
            if !d.skills.iter().any(|sk| sk.name == "Incineration Drive") {
                d.skills.push(SkillDef {
                    name: "Incineration Drive".into(),
                    kind: "Prepared".into(),
                    cost_text: "0".into(),
                    cost: vec![],
                    effect: "Deals 3 Pyro DMG (only after Leonine Bite prepares it).".into(),
                });
            }
        }
        // Kachina's attached Technique skill (not printed on the character card in cards.json)
        if let Some(k) = cf.cards.get_mut("1610") {
            if !k.skills.iter().any(|sk| sk.name == "Twirly Twirly Bam Bam") {
                k.skills.push(SkillDef {
                    name: "Twirly Twirly Bam Bam".into(),
                    kind: "Technique".into(),
                    cost_text: "1 Geo".into(),
                    cost: vec![CostPart { kind: "geo".into(), count: 1 }],
                    effect: "Consumes 1 Nightsoul point: deals 2 Geo DMG + 1 Piercing DMG to the next opposing standby character; if Turbo Drill Field is active, deals 3 Geo DMG + 2 Piercing DMG instead and consumes 1 usage of Turbo Drill Field.".into(),
                });
            }
        }

        for (k, c) in cf.cards.iter_mut() { c.id = k.clone(); }
        let mut by_name = HashMap::new();
        for c in cf.cards.values() {
            by_name.insert(c.name.to_lowercase(), c.id.clone());
        }
        Ok(Data { cards: cf.cards, share_map: cf.share_map, decks, by_name })
    }

    pub fn card(&self, id: &str) -> Option<&CardDef> {
        self.cards.get(id)
    }
    pub fn card_by_name(&self, name: &str) -> Option<&CardDef> {
        let key = name.to_lowercase();
        if let Some(id) = self.by_name.get(&key) {
            return self.cards.get(id);
        }
        self.cards.values().find(|c| c.name.eq_ignore_ascii_case(name))
    }
    pub fn card_id_by_name(&self, name: &str) -> Option<String> {
        self.card_by_name(name).map(|c| c.id.clone())
    }
    pub fn deck_by_share_code(&self, code: &str, name: &str) -> Result<DeckDef, String> {
        let ids = decode_share_code(code)?;
        let mut card_ids = Vec::new();
        for sid in ids {
            let id = self.share_map.get(&sid.to_string())
                .ok_or_else(|| format!("shareId {sid} non presente nel dataset locale"))?;
            card_ids.push(id.clone());
        }
        if card_ids.len() < 33 { return Err("codice decodificato troppo corto".into()); }
        let characters = card_ids[..3].to_vec();
        let cards = card_ids[3..].iter().filter(|id| self.cards.contains_key(*id)).cloned().collect::<Vec<_>>();
        if cards.len() < 30 { return Err("alcune carte del codice non sono nel dataset locale".into()); }
        Ok(DeckDef { name: name.to_string(), characters, cards: cards[..30].to_vec() })
    }
}

static DATA_CACHE: OnceLock<Arc<Data>> = OnceLock::new();

pub fn load_cached_data() -> Arc<Data> {
    DATA_CACHE.get_or_init(|| Arc::new(Data::load().expect("data"))).clone()
}

fn add_token(cards: &mut HashMap<String, CardDef>, id: &str, name: &str, cost: Vec<CostPart>, type_line: &str, effect: &str, tags: Vec<String>) {
    if cards.values().any(|c| c.name == name) { return; }
    cards.insert(id.to_string(), CardDef {
        id: id.to_string(), slug: id.to_string(), share_id: None, name: name.to_string(),
        kind: "action".into(), type_line: format!("Type: {type_line}"), category: "Token".into(),
        tags: { let mut t = vec!["Undiscoverable".to_string()]; t.extend(tags); t },
        element: None, weapon: None, faction: vec![], hp: None, energy: None,
        cost_text: cost_text(&cost), cost, effect: effect.to_string(), skills: vec![], image: String::new(),
    });
}

pub fn cost_text(cost: &[CostPart]) -> String {
    let parts: Vec<String> = cost.iter().filter(|c| c.count > 0).map(|c| {
        let label = match c.kind.as_str() {
            "unaligned" => "Unaligned".to_string(),
            "same" => "Matching".to_string(),
            "arcane" => "Arcane Edict".to_string(),
            "energy" => "Energy".to_string(),
            _ => capitalize(&c.kind),
        };
        format!("{} {}", c.count, label)
    }).collect();
    if parts.is_empty() { "0".into() } else { parts.join(" + ") }
}

// Share code codec (port of GI-Code-Converter / gicc) without big integers.
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn decode_share_code(code: &str) -> Result<Vec<u16>, String> {
    let code = code.trim();
    if code.chars().count() != 68 {
        return Err(format!("Il codice deve essere di 68 caratteri (ora {})", code.chars().count()));
    }
    let mut bits = Vec::with_capacity(408);
    for ch in code.bytes() {
        let v = B64.iter().position(|&b| b == ch).ok_or_else(|| format!("Carattere non valido nel codice: {}", ch as char))? as u8;
        for k in (0..6).rev() { bits.push((v >> k) & 1); }
    }
    let mut bytes = Vec::with_capacity(51);
    for i in 0..51 {
        let mut b: u8 = 0;
        for j in 0..8 { b = (b << 1) | bits[i * 8 + j]; }
        bytes.push(b);
    }
    let last = bytes.pop().unwrap_or(0);
    let mut reordered = Vec::with_capacity(51);
    for i in 0..25 { reordered.push(bytes[2 * i].wrapping_sub(last)); }
    for i in 0..25 { reordered.push(bytes[2 * i + 1].wrapping_sub(last)); }
    reordered.push(0);
    let mut ids = Vec::with_capacity(33);
    for i in 0..17 {
        ids.push(((reordered[i * 3] as u16) << 4) | (reordered[i * 3 + 1] as u16 >> 4));
        ids.push((((reordered[i * 3 + 1] & 0x0f) as u16) << 8) | reordered[i * 3 + 2] as u16);
    }
    ids.pop();
    Ok(ids)
}

pub fn encode_share_code(share_ids: &[u16]) -> Result<String, String> {
    if share_ids.len() != 33 { return Err("Servono 33 share ID".into()); }
    let mut padded: Vec<u16> = share_ids.to_vec();
    padded.push(0);
    let mut reordered = Vec::with_capacity(51);
    for i in 0..17 {
        reordered.push((padded[i * 2] >> 4) as u8);
        reordered.push((((padded[i * 2] & 0x0f) << 4) | (padded[i * 2 + 1] >> 8)) as u8);
        reordered.push((padded[i * 2 + 1] & 0xff) as u8);
    }
    let mut bytes = Vec::with_capacity(51);
    for i in 0..25 {
        bytes.push(reordered[i]);
        bytes.push(reordered[i + 25]);
    }
    bytes.push(0);
    let mut out = String::with_capacity(68);
    for i in 0..68 {
        let mut v = 0usize;
        for j in 0..6 {
            let bit_idx = i * 6 + j;
            let b = bytes[bit_idx / 8];
            let bit = (b >> (7 - (bit_idx % 8))) & 1;
            v = (v << 1) | bit as usize;
        }
        out.push(B64[v] as char);
    }
    Ok(out)
}
