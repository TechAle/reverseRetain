use crate::engine::*;
use crate::model::{capitalize, CardDef, CostPart, SkillDef, BASIC_ELEMENTS};
use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashSet;

impl Game {
    // ---------- helpers ----------
    pub fn skill_block_reason(&self, active: usize, card: &CardDef, skill: &SkillDef) -> Option<String> {
        if skill.name == "Incineration Drive" && self.state.characters[active].statuses.get("incineration_drive").copied().unwrap_or(0) <= 0 {
            return Some("Incineration Drive non preparata".into());
        }
        if skill.name == "Four Winds' Ascension" && self.state.characters[active].statuses.get("varka_prep_four_winds").copied().unwrap_or(0) <= 0 {
            return Some("Four Winds' Ascension non preparata".into());
        }
        if skill.name == "Azure Devour" && self.state.characters[active].statuses.get("varka_prep_azure").copied().unwrap_or(0) <= 0 {
            return Some("Azure Devour non preparato".into());
        }
        if card.name == "Kachina" && skill.name == "Go, Go Turbo Twirly!" {
            if self.state.characters[active].statuses.get("nightsoul_blessing").copied().unwrap_or(0) > 0 {
                return Some("Kachina è già in Nightsoul's Blessing (skill non utilizzabile)".into());
            }
        }
        if card.name == "Mualani" && skill.name == "Surfshark Wavebreaker" && self.state.characters[active].statuses.get("mualani_nightsoul").copied().unwrap_or(0) > 0 {
            return Some("Mualani è già in Nightsoul's Blessing".into());
        }
        if skill.kind == "Technique" {
            let ch = &self.state.characters[active];
            let has_tt = ch.equipment.technique.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Turbo Twirly").unwrap_or(false);
            if !has_tt { return Some("Nessuna Turbo Twirly equipaggiata".into()); }
            if ch.nightsoul <= 0 { return Some("Servono Nightsoul points per usare la Technique".into()); }
        }
        None
    }
    pub fn passive_nightsoul_discard(&mut self, idx: usize) {
        if self.state.characters[idx].nightsoul <= 0 {
            let has_tt = self.state.characters[idx].equipment.technique.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Turbo Twirly").unwrap_or(false);
            if has_tt { self.state.characters[idx].equipment.technique = None; }
            if self.state.characters[idx].statuses.remove("nightsoul_blessing").is_some() {
                logf!(self, "{}: Nightsoul's Blessing terminata / Turbo Twirly scartata", self.state.characters[idx].name);
            }
        }
    }
    pub fn on_active_character_left(&mut self, old_active: usize) {
        let has_tt = self.state.characters[old_active].equipment.technique.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Turbo Twirly").unwrap_or(false);
        if has_tt && self.state.characters[old_active].nightsoul > 0 {
            self.state.characters[old_active].nightsoul -= 1;
            logf!(self, "Turbo Twirly: switch dal lato attivo → Nightsoul -1 ({})", self.state.characters[old_active].name);
            self.add_summon("turbo_twirly", "Turbo Twirly: Let It Rip", 1);
            self.passive_nightsoul_discard(old_active);
            let mut res = vec![];
            self.emit_turbo_twirly_triggered(&mut res);
            for r in res { logf!(self, "{}", r); }
        }
    }
    pub fn emit_turbo_twirly_triggered(&mut self, out: &mut Vec<String>) {
        if self.state.flags.heart_of_unity_used_round { return; }
        let has_talent = self.state.characters.iter().any(|c| {
            c.name == "Kachina" && c.equipment.talent.iter().any(|id| self.data.card(id).map(|x| x.name == "Night Realm's Gift: Heart of Unity").unwrap_or(false))
        });
        if has_talent {
            self.state.flags.heart_of_unity_used_round = true;
            let d = self.draw_entries(1, None);
            out.push(format!("Night Realm's Gift: Heart of Unity → pesca 1 ({})", d.join(", ")));
        }
    }
    pub fn heal_character_amount(&mut self, idx: usize, amount: i32, from_artifact: bool, out: &mut Vec<String>) {
        if idx >= self.state.characters.len() || amount <= 0 { return; }
        if self.state.characters[idx].hp <= 0 { return; }
        let before = self.state.characters[idx].hp;
        self.state.characters[idx].hp = (before + amount).min(self.state.characters[idx].max_hp);
        let healed = self.state.characters[idx].hp - before;
        // gts emits a Heal event even when the target is already at full HP (value 0): Universal Revelry still triggers.
        if idx == self.state.active && self.state.flags.revelry_duration > 0 {
            self.state.flags.revelry_stacks = (self.state.flags.revelry_stacks + 1).min(99);
            out.push("Universal Revelry: +1 stack (cura attivo)".into());
        }
        if healed > 0 {
            out.push(format!("{} cura {healed} HP (HP {})", self.state.characters[idx].name, self.state.characters[idx].hp));
            if !from_artifact {
                for c in self.state.characters.iter_mut() {
                    let has_song = c.equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Song of Days Past").unwrap_or(false);
                    if has_song {
                        let cur = c.statuses.get("song_longing").copied().unwrap_or(0);
                        c.statuses.insert("song_longing".into(), (cur + 1).min(4));
                    }
                }
                let has_maiden = self.state.characters[idx].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Maiden's Fading Beauty").unwrap_or(false);
                if has_maiden {
                    let used = self.state.characters[idx].statuses.get("maiden_used").copied().unwrap_or(0);
                    if used < 2 {
                        self.state.characters[idx].statuses.insert("maiden_used".into(), used + 1);
                        self.heal_most_injured(1, true, out);
                        out.push("Maiden's Fading Beauty: cura 1 al più ferito".into());
                    }
                }
            }
        }
    }
    pub fn most_injured_alive_idx(&self) -> Option<usize> {
        let mut best: Option<(usize, i32)> = None;
        for (i, c) in self.state.characters.iter().enumerate() {
            if c.hp <= 0 { continue; }
            let missing = c.max_hp - c.hp;
            if best.map(|(_, bm)| missing > bm).unwrap_or(true) { best = Some((i, missing)); }
        }
        best.map(|(i, _)| i)
    }
    pub fn least_injured_alive_idx(&self) -> Option<usize> {
        let mut best: Option<(usize, i32)> = None;
        for (i, c) in self.state.characters.iter().enumerate() {
            if c.hp <= 0 { continue; }
            let missing = c.max_hp - c.hp;
            if best.map(|(_, bm)| missing < bm).unwrap_or(true) { best = Some((i, missing)); }
        }
        best.map(|(i, _)| i)
    }
    pub fn get_max_hp_alive_idx(&self) -> Option<usize> {
        let mut best: Option<(usize, i32)> = None;
        for (i, c) in self.state.characters.iter().enumerate() {
            if c.hp <= 0 { continue; }
            if best.map(|(_, bh)| c.hp > bh).unwrap_or(true) { best = Some((i, c.hp)); }
        }
        best.map(|(i, _)| i)
    }
    pub fn heal_most_injured(&mut self, amount: i32, from_artifact: bool, out: &mut Vec<String>) {
        if let Some(i) = self.most_injured_alive_idx() {
            self.heal_character_amount(i, amount, from_artifact, out);
        }
    }
    pub fn cleanup_defeated_character(&mut self, idx: usize) {
        if idx >= self.state.characters.len() { return; }
        if self.state.characters[idx].hp > 0 { return; }
        let nm = self.state.characters[idx].name.clone();
        let mut equip_count = 0i32;
        if self.state.characters[idx].equipment.weapon.is_some() { equip_count += 1; }
        if self.state.characters[idx].equipment.artifact.is_some() { equip_count += 1; }
        equip_count += self.state.characters[idx].equipment.talent.len() as i32;
        if self.state.characters[idx].equipment.technique.is_some() { equip_count += 1; }
        self.state.characters[idx].equipment = Default::default();
        self.state.characters[idx].statuses.clear();
        self.state.characters[idx].energy = 0;
        self.state.characters[idx].nightsoul = 0;
        self.state.characters[idx].fighting_spirit = 0;
        self.state.characters[idx].carapace = 0;
        if self.state.flags.boar_princess_round {
            for _ in 0..equip_count { self.on_equipment_discard(); }
        }
        logf!(self, "{} sconfitto (equipaggiamenti/status rimossi)", nm);
    }
    pub fn on_character_defeated(&mut self, idx: usize) {
        if idx >= self.state.characters.len() || self.state.characters[idx].hp > 0 { return; }
        self.cleanup_defeated_character(idx);
        if idx == self.state.active {
            if let Some(next) = self.state.characters.iter().enumerate()
                .filter(|(j, c)| *j != idx && c.hp > 0)
                .max_by_key(|(_, c)| c.hp).map(|(j, _)| j) {
                self.on_active_character_left(idx);
                self.state.active = next;
                logf!(self, "Switch dopo KO → {}", self.state.characters[next].name);
            }
        }
    }
    pub fn notify_external_summon_entered(&mut self, own: bool) {
        self.on_summon_entered(own);
    }
    pub fn on_external_active_damaged(&mut self, amount: i32) {
        if amount > 0 && self.state.flags.revelry_duration > 0 {
            self.state.flags.revelry_stacks = (self.state.flags.revelry_stacks + 1).min(99);
        }
    }
    pub fn on_external_active_healed(&mut self, healed: i32) {
        if healed > 0 && self.state.flags.revelry_duration > 0 {
            self.state.flags.revelry_stacks = (self.state.flags.revelry_stacks + 1).min(99);
        }
    }
    pub fn damage_friendly_character(&mut self, idx: usize, mut dmg: i32, out: &mut Vec<String>) {
        if idx >= self.state.characters.len() || self.state.characters[idx].hp <= 0 { return; }
        let name = self.state.characters[idx].name.clone();
        // Dehya Fiery Sanctum protection: active non-Dehya takes -1 DMG once/round while field exists
        if dmg > 0 && idx == self.state.active && name != "Dehya" && !self.state.flags.fiery_protection_used_round && self.state.player_summons.iter().any(|s| s.kind == "fiery_sanctum") {
            dmg -= 1;
            self.state.flags.fiery_protection_used_round = true;
            out.push("Fiery Sanctum Field: -1 DMG all'attivo".into());
            if let Some(di) = self.char_idx_by_name("Dehya") {
                if self.state.characters[di].hp >= 7 {
                    self.state.characters[di].hp -= 1;
                    out.push("Dehya subisce 1 Piercing (protezione)".into());
                }
            }
        }
        // Lotus Flower Crisp: next instance of DMG taken reduced by 3
        if dmg > 0 && self.state.characters[idx].statuses.get("lotus_crisp").copied().unwrap_or(0) > 0 {
            let red = dmg.min(3);
            dmg -= red;
            self.state.characters[idx].statuses.remove("lotus_crisp");
            out.push(format!("Lotus Flower Crisp: -{red} DMG a {name}"));
        }
        // Arlecchino talent: consume 1 Bond of Life to negate 1 DMG
        if dmg > 0 && name == "Arlecchino" {
            let has_talent = self.state.characters[idx].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "All Reprisals and Arrears, Mine to Bear").unwrap_or(false));
            let bond = self.state.characters[idx].statuses.get("bond_of_life").copied().unwrap_or(0);
            if has_talent && bond > 0 {
                dmg -= 1;
                if bond > 1 { self.state.characters[idx].statuses.insert("bond_of_life".into(), bond - 1); } else { self.state.characters[idx].statuses.remove("bond_of_life"); }
                out.push(format!("All Reprisals: Bond -1, negato 1 DMG a {name}"));
            }
        }
        let actual = dmg.max(0);
        if idx == self.state.active && self.state.flags.revelry_duration > 0 {
            self.state.flags.revelry_stacks = (self.state.flags.revelry_stacks + 1).min(99);
            out.push("Universal Revelry: +1 stack (danno attivo)".into());
        }
        if actual > 0 {
            self.state.characters[idx].hp = (self.state.characters[idx].hp - actual).max(0);
            out.push(format!("{name} subisce {actual} DMG (HP {})", self.state.characters[idx].hp));
        }
        // Rainbow Macarons: heal 1 after next 3 DMG instances
        if actual > 0 && self.state.characters[idx].statuses.get("heal_on_dmg").copied().unwrap_or(0) > 0 {
            let v = self.state.characters[idx].statuses.get("heal_on_dmg").copied().unwrap_or(0);
            if v > 1 { self.state.characters[idx].statuses.insert("heal_on_dmg".into(), v - 1); } else { self.state.characters[idx].statuses.remove("heal_on_dmg"); }
            self.heal_character_amount(idx, 1, false, out);
        }
        self.on_character_took_damage(idx, actual, out);
        if self.state.characters[idx].hp <= 0 { self.on_character_defeated(idx); }
    }
    pub fn damage_friendly_piercing(&mut self, idx: usize, mut dmg: i32, out: &mut Vec<String>) {
        if idx >= self.state.characters.len() || dmg <= 0 || self.state.characters[idx].hp <= 0 { return; }
        let name = self.state.characters[idx].name.clone();
        // Piercing DMG skips the whole damage-modification stage (no Lotus reduction and no Lotus consumption).
        if idx == self.state.active && self.state.flags.revelry_duration > 0 {
            self.state.flags.revelry_stacks = (self.state.flags.revelry_stacks + 1).min(99);
            out.push("Universal Revelry: +1 stack (danno attivo)".into());
        }
        if dmg <= 0 {
            self.on_character_took_damage(idx, 0, out);
            return;
        }
        self.state.characters[idx].hp = (self.state.characters[idx].hp - dmg).max(0);
        out.push(format!("{name} subisce {dmg} Piercing (HP {})", self.state.characters[idx].hp));
        self.on_character_took_damage(idx, dmg, out);
        if self.state.characters[idx].hp <= 0 { self.on_character_defeated(idx); }
    }
    pub fn on_cryo_related_reaction(&mut self) {
        let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "All-Spectrum Multi-Use Cooking Mek" && s.usage.unwrap_or(0) > 0) else { return; };
        let usage = self.state.player_supports[pos].usage.unwrap_or(0) - 1;
        self.state.player_supports[pos].usage = Some(usage);
        let cards = ["token_gilded_hall", "token_autumn_frost", "token_wavekissed_sands", "token_verdant_gift"];
        let id = cards[rand::thread_rng().gen_range(0..cards.len())].to_string();
        let name = self.data.card(&id).map(|c| c.name.clone()).unwrap_or(id.clone());
        self.add_hand_id_generated(&id, 0);
        if self.log_enabled { self.add_log(format!("All-Spectrum Multi-Use Cooking Mek: creato {name} in mano (usage {usage})")); }
        if usage <= 0 {
            self.state.player_supports.remove(pos);
            self.on_support_discard();
        }
    }
    pub fn on_character_took_damage(&mut self, idx: usize, amount: i32, out: &mut Vec<String>) {
        let heart = self.state.characters.get(idx).and_then(|c| c.equipment.artifact.as_ref()).and_then(|id| self.data.card(id)).map(|c| c.name == "Heart of Khvarena's Brilliance").unwrap_or(false);
        if heart && idx == self.state.active {
            let used = self.state.characters[idx].statuses.get("heart_draw_used").copied().unwrap_or(0) > 0;
            if !used {
                self.state.characters[idx].statuses.insert("heart_draw_used".into(), 1);
                let d = self.draw_entries(1, None);
                out.push(format!("Heart of Khvarena's Brilliance: pesca 1 ({})", d.join(", ")));
            }
        }
        // Tenacity of the Millelith: after equipped active takes DMG, create 1 die of its element (once/round)
        if amount > 0 && idx == self.state.active {
            let has_ten = self.state.characters[idx].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Tenacity of the Millelith").unwrap_or(false);
            if has_ten && !self.state.flags.tenacity_used_round {
                self.state.flags.tenacity_used_round = true;
                let el = self.state.characters[idx].element.clone();
                self.add_dice_action(&el);
                out.push(format!("Tenacity of the Millelith: creato 1 dado {}", el));
            }
        }
    }
    pub fn turbo_field_active(&self) -> bool {
        self.state.player_effects.iter().any(|e| e.kind == "turbo_drill_field" && e.usage > 0)
    }
    pub fn consume_turbo_field_usage(&mut self) {
        for e in self.state.player_effects.iter_mut() {
            if e.kind == "turbo_drill_field" && e.usage > 0 { e.usage -= 1; break; }
        }
        self.state.player_effects.retain(|e| !(e.kind == "turbo_drill_field" && e.usage <= 0));
    }

    pub fn add_summon(&mut self, kind: &str, name: &str, usage: i32) -> u64 {
        // Same-definition summons merge variables on re-creation (gts v3.5+):
        // default = takeMax; `append` definitions add usage (Salon/Singer cap 4, Thundercloud uncapped).
        if let Some(s) = self.state.player_summons.iter_mut().find(|s| s.kind == kind || (!kind.starts_with("half_tulpa") && s.name == name)) {
            match kind {
                "salon" | "singer" => s.usage = (s.usage + usage).min(4),
                "thundercloud" => s.usage = (s.usage + usage).min(99),
                "grin_malkin_hat" => s.usage = (s.usage + usage).min(2),
                _ => s.usage = s.usage.max(usage),
            }
            let u = s.usage;
            let uid = s.uid;
            crate::engine::logf!(self, "{name}: summon già presente, usage aggiornati (ora {u})");
            return uid;
        }
        if self.state.player_summons.len() >= 4 {
            crate::engine::logf!(self, "Summon zone piena: {name} non evocato");
            return 0u64;
        }
        let uid = self.next_uid();
        self.state.player_summons.push(Summon { uid, kind: kind.to_string(), name: name.to_string(), usage, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        crate::engine::logf!(self, "Evocato: {name} (usage {usage})");
        // People of the Springs: friendly summon entering gets +1 usage (support usage 3)
        let springs_inc = self.state.player_supports.iter().filter(|s| s.name == "\"People of the Springs\"" && s.usage.unwrap_or(0) > 0).count() as i32;
        if springs_inc > 0 {
            if let Some(sm) = self.state.player_summons.iter_mut().find(|s| s.uid == uid) { sm.usage += springs_inc; }
            let mut expired = 0usize;
            for sup in self.state.player_supports.iter_mut() {
                if sup.name == "\"People of the Springs\"" && sup.usage.unwrap_or(0) > 0 {
                    sup.usage = Some(sup.usage.unwrap_or(0) - 1);
                    if sup.usage == Some(0) { expired += 1; }
                }
            }
            if expired > 0 {
                self.state.player_supports.retain(|s| !(s.name == "\"People of the Springs\"" && s.usage == Some(0)));
                for _ in 0..expired { self.on_support_discard(); }
            }
            crate::engine::logf!(self, "People of the Springs: {name} usage +{springs_inc}");
        }
        self.on_summon_entered(true);
        uid
    }    pub fn spawn_half_tulpa(&mut self) -> Option<u64> {
        if self.state.player_summons.len() >= 4 {
            if self.log_enabled { self.add_log("Branching Flow/Flow Convergence: summon zone piena, Half-Tulpa non evocato"); }
            return None;
        }
        for i in 1..=4 {
            let k = format!("half_tulpa_{i}");
            if !self.state.player_summons.iter().any(|s| s.kind == k) {
                let u = self.add_summon(&k, "Half-Tulpa", 2);
                return Some(u);
            }
        }
        None
    }
    pub fn add_enemy_summon(&mut self, kind: &str, name: &str, usage: i32) -> u64 {
        let mut refreshed = None;
        if let Some(s) = self.state.enemy_summons.iter_mut().find(|s| s.kind == kind || s.name == name) {
            s.usage = s.usage.max(usage);
            refreshed = Some(s.usage);
        }
        if let Some(u) = refreshed {
            crate::engine::logf!(self, "{name} (nemico): summon già presente, usage aggiornati a {u}");
            return self.state.enemy_summons.iter().find(|s| s.kind == kind || s.name == name).map(|s| s.uid).unwrap_or(0);
        }
        if self.state.enemy_summons.len() >= 4 { crate::engine::logf!(self, "Summon nemico zone piena: {name}"); return 0; }
        let uid = self.next_uid();
        self.state.enemy_summons.push(Summon { uid, kind: kind.to_string(), name: name.to_string(), usage, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        crate::engine::logf!(self, "Summon nemico: {name} (usage {usage})");
        self.on_summon_entered(false);
        uid
    }
    pub fn add_effect(&mut self, kind: &str, name: &str, usage: i32) -> u64 {
        if let Some(e) = self.state.player_effects.iter_mut().find(|e| e.kind == kind) {
            match kind {
                "gravity" | "lunar_domain" | "robots" => e.usage = e.usage.max(usage),
                "nightingale" => e.usage = (e.usage + usage).min(99),
                "turbo_drill_field" => e.usage = e.usage.max(usage),
                _ => e.usage = e.usage.max(usage),
            }
            let u = e.usage;
            let uid = e.uid;
            crate::engine::logf!(self, "{name}: usage aggiornati a {u}");
            return uid;
        }
        let uid = self.next_uid();
        self.state.player_effects.push(EffectStatus { uid, kind: kind.to_string(), name: name.to_string(), usage });
        crate::engine::logf!(self, "Creato effetto: {name} (usage {usage})");
        uid
    }
    pub fn on_summon_entered(&mut self, own: bool) {
        if self.alive_in_team("Linnea") && !self.state.summon_inc_triggered {
            self.state.summon_inc_triggered = true;
            self.state.summon_inc_stacks += 1;
            if self.log_enabled { self.add_log("Summon DMG Increase: +1 al prossimo danno di summon"); };
        }
        if own {
            for e in self.state.player_effects.iter_mut() {
                if e.kind == "nightingale" { e.usage += 1; }
            }
        }
    }
    pub fn trigger_summon_uid(&mut self, uid: u64, results: &mut Vec<String>) {
        let Some(pos) = self.state.player_summons.iter().position(|s| s.uid == uid) else { return; };
        if self.state.player_summons[pos].usage <= 0 { return; }
        let kind = self.state.player_summons[pos].kind.clone();
        let name = self.state.player_summons[pos].name.clone();
        let ferocity = self.state.player_summons[pos].ferocity;
        let extra_dmg = self.state.player_summons[pos].extra_dmg;
        let dmg_stacks = self.state.player_summons[pos].dmg_stacks;
        self.state.player_summons[pos].usage -= 1;
        let usage_left = self.state.player_summons[pos].usage;
        // Effects of end phase
        match kind.as_str() {
            "silver" => {
                // heal most injured ally 1
                self.heal_most_injured(1, false, results);
                if usage_left <= 0 {
                    let uid_pop = self.remove_summon_uid(uid);
                    if uid_pop {
                        if ferocity > 0 {
                            self.damage_enemy(ferocity, "Physical", DmgSource::Summon(uid), DamageOpts::summon());
                            results.push(format!("{name}: {} Physical (Ferocity)", ferocity));
                        }
                        self.on_summon_leave("silver");
                    }
                }
                return;
            }
            "toyguard" | "toy_guard" => {
                let d = 1 + extra_dmg;
                self.damage_enemy(d, "Physical", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {d} Physical"));
            }
            "origami_squirrel" => {
                let stacks = 1 + extra_dmg;
                self.state.efficient_switch += stacks;
                results.push(format!("{name}: +{stacks} Efficient Switch"));
            }
            "paper_frog" => {
                let n = (1 + extra_dmg) as usize;
                let d = self.draw_entries(n, None);
                results.push(format!("{name}: pesca {n} ({})", d.join(", ")));
            }
            "origami_hamster" => {
                let n = 2 + extra_dmg;
                self.heal_most_injured(n, false, results);
                results.push(format!("{name}: cura {n} al più ferito"));
            }
            "rifthound_skull" => {
                let dmg = self.damage_enemy(1, "Geo", DmgSource::Summon(uid), DamageOpts::summon());
                self.add_golden_corrosion(1);
                results.push(format!("{name}: {dmg} Geo + Golden Corrosion +1 (ora {})", self.state.flags.golden_corrosion));
            }
            "salon" => {
                self.damage_enemy(1, "Hydro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: 1 Hydro"));
                if self.state.characters.iter().any(|c| c.hp > 0 && c.hp >= 6) {
                    if let Some(t) = self.least_injured_alive_idx() {
                        let mut po = vec![];
                        self.damage_friendly_piercing(t, 1, &mut po);
                        results.extend(po);
                    }
                    self.damage_enemy(1, "Hydro", DmgSource::Summon(uid), DamageOpts::summon());
                    results.push(format!("{name}: 1 Hydro extra"));
                }
            }
            "singer" => {
                for i in 0..self.state.characters.len() {
                    if self.state.characters[i].hp > 0 {
                        self.heal_character_amount(i, 1, false, results);
                    }
                }
                results.push(format!("{name}: cura tutti 1"));
                if self.state.characters.iter().any(|c| c.hp > 0 && c.hp <= 5) {
                    self.heal_most_injured(1, false, results);
                    results.push(format!("{name}: cura extra 1"));
                }
            }
            "thundercloud" => {
                let d = if extra_dmg > 0 { extra_dmg } else { 2 };
                self.damage_enemy(d, "Electro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {d} Electro"));
            }
            "lumi_super" => { self.damage_enemy(2, "Geo", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: 2 Geo")); }
            "lumi_standard" => { self.damage_enemy(1, "Geo", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: 1 Geo")); }
            "moondrift" => { self.damage_enemy(1 + extra_dmg, "Geo", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: {} Geo", 1 + extra_dmg)); }
            "guoba" => { self.damage_enemy(2, "Pyro", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: 2 Pyro")); }
            "oz" => { self.damage_enemy(1, "Electro", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: 1 Electro")); }
            "solar" => { self.damage_enemy(1, "Geo", DmgSource::Summon(uid), DamageOpts::summon()); results.push(format!("{name}: 1 Geo")); }
            k if k.starts_with("half_tulpa") => {
                self.damage_enemy(1, "Hydro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: 1 Hydro"));
            }
            "piercing_iceridge" => {
                self.damage_enemy(1, "Cryo", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: 1 Cryo"));
            }
            "tide_lord" => {
                self.damage_enemy(2, "Piercing", DmgSource::Summon(uid), DamageOpts::piercing_summon());
                results.push(format!("{name}: 2 Piercing"));
            }
            "fiery_sanctum" => {
                let dmg = self.damage_enemy(1, "Pyro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {dmg} Pyro DMG"));
            }
            "grin_malkin_hat" => {
                let dmg = self.damage_enemy(1, "Pyro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {dmg} Pyro DMG"));
            }
            "cooking_mek_cold" => {
                let dmg = self.damage_enemy(1, "Cryo", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {dmg} Cryo DMG"));
            }
            "turbo_twirly" => {
                let has_field = self.turbo_field_active();
                let geo = if has_field { 2 } else { 1 };
                let pierce = if has_field { 2 } else { 1 };
                let dmg = self.damage_enemy(geo, "Geo", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {dmg} Geo DMG (+{pierce} Piercing standby ignorato dal dummy)"));
                if has_field { self.consume_turbo_field_usage(); results.push("Turbo Drill Field usage -1".into()); }
                self.emit_turbo_twirly_triggered(results);
            }
            "shark_missile" => {
                let d = self.damage_enemy(2, "Hydro", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {d} Hydro DMG"));
            }
            "fell" => {
                self.damage_enemy(1 + dmg_stacks, "Piercing", DmgSource::Summon(uid), DamageOpts::piercing_summon());
                results.push(format!("{name}: {} Piercing", 1 + dmg_stacks));
            }
            "lightfall" => {
                self.damage_enemy(4 + dmg_stacks, "Physical", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: {} Physical", 4 + dmg_stacks));
                self.remove_summon_uid(uid);
                self.on_summon_leave("lightfall");
                return;
            }
            "fierce" => {
                self.damage_enemy(2, "Physical", DmgSource::Summon(uid), DamageOpts::summon());
                results.push(format!("{name}: 2 Physical + retrigger"));
                // Trigger all other friendly summons in entry order
                let others: Vec<u64> = self.state.player_summons.iter().filter(|s| s.uid != uid && s.usage > 0).map(|s| s.uid).collect();
                for ouid in others {
                    if self.state.player_summons.iter().any(|s| s.uid == ouid && s.usage > 0) {
                        self.trigger_summon_uid(ouid, results);
                    }
                }
            }
            _ => {}
        }
        if usage_left <= 0 {
            self.remove_summon_uid(uid);
            self.on_summon_leave(&kind);
        }
    }
    fn remove_summon_uid(&mut self, uid: u64) -> bool {
        if let Some(pos) = self.state.player_summons.iter().position(|s| s.uid == uid) {
            let s = self.state.player_summons.remove(pos);
            crate::engine::logf!(self, "{} scaduto", s.name);
            true
        } else { false }
    }
    pub fn discard_player_summons_by_kind(&mut self, kind: &str) -> bool {
        if let Some(pos) = self.state.player_summons.iter().position(|s| s.kind == kind) {
            let s = self.state.player_summons.remove(pos);
            let k = s.kind.clone();
            crate::engine::logf!(self, "Scartato summon: {}", s.name);
            self.on_summon_leave(&k);
            true
        } else { false }
    }

    // ---------- play card ----------
    pub fn equip_targets(&self, card: &CardDef) -> Vec<(usize, bool, String)> {
        let mut out = vec![];
        let owner = self.talent_owner(card);
        let wtype = card.weapon_type();
        for (i, ch) in self.state.characters.iter().enumerate() {
            let mut valid = true;
            let mut reason = String::new();
            if card.is_weapon() {
                if let Some(w) = &wtype { if !ch.weapon.eq_ignore_ascii_case(w) { valid = false; reason = format!("Richiede arma {w} ({}: {})", ch.name, ch.weapon); } }
            }
            if card.is_talent() {
                if let Some(o) = &owner {
                    if &ch.name != o { valid = false; reason = format!("Talent di {o}"); }
                }
                if !valid || (i != self.state.active && card.name != "Flow Convergence") { valid = false; reason = "Deve essere il personaggio attivo".into(); }
            }
            out.push((i, valid, reason));
        }
        out
    }
    pub fn talent_owner(&self, card: &CardDef) -> Option<String> {
        let owners = ["Linnea","Furina","Jahoda","Albedo","Columbina","Varka","Sethos","Fischl","Eula","Freminet","Hydro Tulpa","Cryo Hypostasis","Mavuika","Emperor of Fire and Iron","Xiangling","Amber","Illuga","Klee","Lyney","Escoffier","Kachina","Arlecchino","Golden Wolflord","Mualani"];
        let e = &card.effect;
        for o in owners { if e.contains(o) { return Some(o.to_string()); } }
        None
    }

    pub fn card_static_legality(&self, card: &CardDef, _entry: &CardInst, target: Option<usize>) -> Result<(), String> {
        let name = card.name.as_str();
        let is_food_target = matches!(name, "Minty Meat Rolls" | "Northern Smoked Chicken" | "Lotus Flower Crisp");
        if is_food_target {
            match target {
                Some(ti) => {
                    if ti >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
                    if self.state.characters[ti].hp <= 0 { return Err("Personaggio sconfitto".into()); }
                    if self.state.characters[ti].statuses.get("satiated").copied().unwrap_or(0) > 0 {
                        return Err("Satiated: questo personaggio ha già consumato cibo in questo round".into());
                    }
                }
                None => {
                    if !self.state.characters.iter().any(|c| c.hp > 0 && c.statuses.get("satiated").copied().unwrap_or(0) <= 0) {
                        return Err("Satiated: nessun personaggio può consumare altro cibo in questo round".into());
                    }
                }
            }
        }
        match name {
            "\"A Blessing From 'M'\"" => {
                if self.state.player_summons.is_empty() { return Err("A Blessing From 'M' richiede un summon da scartare".into()); }
            }
            "Lyresong" => {
                if !self.state.characters.iter().any(|c| c.equipment.artifact.is_some()) { return Err("Lyresong richiede un Artefatto equipaggiato".into()); }
            }
            "Lumi Unleashes an Impressive Strike!" | "Lumi Unleashes a Super-duper Impressive Strike!" => {
                if self.state.player_summons.iter().any(|s| s.kind == "lumi_super" || s.kind == "lumi_standard") {
                    return Err("Lumi è già sul campo".into());
                }
            }
            "Friendly Companion" => {
                if !self.state.player_summons.iter().any(|s| s.usage > 0) { return Err("Friendly Companion richiede un summon con usage".into()); }
            }
            "Seats Sacred and Secular" => {
                if !self.state.characters.iter().any(|c| c.name == "Furina" && c.hp > 0) { return Err("Seats Sacred and Secular richiede Furina in campo".into()); }
            }
            "Covenant of Rock" => {
                if !self.state.dice.is_empty() { return Err("Covenant of Rock si può giocare solo con 0 dadi".into()); }
            }
            "Windbound Execution" => {
                if !self.state.characters.iter().any(|c| c.name == "Varka" && c.hp > 0) { return Err("Windbound Execution richiede Varka in campo".into()); }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn play_card(&mut self, hand_index: usize, target_index: Option<usize>) -> GResult {
        self.ablessing_choice = None;
        self.card_option_choice = None;
        self.support_replace_choice = None;
        let r = self.play_card_inner(hand_index, target_index);
        self.support_replace_choice = None;
        r
    }

    pub fn play_card_replacing_support(&mut self, hand_index: usize, target_index: Option<usize>, support_index: usize) -> GResult {
        self.ablessing_choice = None;
        self.card_option_choice = None;
        self.support_replace_choice = Some(support_index);
        let r = self.play_card_inner(hand_index, target_index);
        self.support_replace_choice = None;
        r
    }

    pub fn play_card_with_ablessing(&mut self, hand_index: usize, target_index: Option<usize>, summon_index: usize) -> GResult {
        self.ablessing_choice = Some(summon_index);
        self.card_option_choice = None;
        let r = self.play_card_inner(hand_index, target_index);
        self.ablessing_choice = None;
        r
    }

    pub fn play_card_with_option(&mut self, hand_index: usize, target_index: Option<usize>, option: usize) -> GResult {
        self.ablessing_choice = None;
        self.card_option_choice = Some(option);
        let r = self.play_card_inner(hand_index, target_index);
        self.card_option_choice = None;
        r
    }

    fn play_card_inner(&mut self, hand_index: usize, target_index: Option<usize>) -> GResult {
        if self.state.phase != Phase::Action { return Err("Prima completa mulligan e inizio partita".into()); }
        if let Some(lock) = self.prepared_skill_name() { return Err(format!("Preparazione in corso: devi usare {lock}")); }
        if hand_index >= self.state.hand.len() { return Err("Carta non valida".into()); }
        self.state.flags.last_action_was_skill = false;
        let entry = self.state.hand[hand_index].clone();
        let card = self.data.card(&entry.id).cloned().ok_or("Carta sconosciuta")?;
        let is_equip = card.is_equip_any();
        let is_support = card.is_support();
        let owner = self.talent_owner(&card);
        if card.is_arcane() && self.state.arcane_used { return Err("Hai già giocato una Arcane Legend in questa partita".into()); }
        if card.name == "Covenant of Rock" && !self.state.dice.is_empty() { return Err("Covenant of Rock si può giocare solo con 0 dadi".into()); }
        if card.name == "Streaming Song" && self.team_elements().len() < 3 { return Err("Streaming Song richiede 3 tipi elementali diversi".into()); }
        if card.name == "Sing Your Heart Out" && self.state.flags.sing_used_round { return Err("Satiated: Sing Your Heart Out già usata questo round".into()); }
        if card.name == "Ultimate Surfing Buddy!" && self.state.player_summons.len() + self.state.enemy_summons.len() < 2 { return Err("Ultimate Surfing Buddy! richiede almeno 2 summon sul campo (tuoi + nemici)".into()); }
        let mut equip_owner_idx = None;
        let is_char_target_event = matches!(card.name.as_str(), "Minty Meat Rolls" | "Northern Smoked Chicken" | "Lotus Flower Crisp" | "Flickering Four-Leaf Sigil");
        if is_char_target_event {
            let ti = target_index.unwrap_or(self.state.active);
            if ti >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
            if matches!(card.name.as_str(), "Minty Meat Rolls" | "Northern Smoked Chicken" | "Lotus Flower Crisp")
                && self.state.characters[ti].statuses.get("satiated").copied().unwrap_or(0) > 0 {
                return Err("Satiated: questo personaggio ha già consumato cibo in questo round".into());
            }
        }
        if card.name == "Sing Your Heart Out" && self.state.characters.iter().any(|c| c.statuses.get("satiated").copied().unwrap_or(0) > 0) {
            return Err("Satiated: un personaggio ha già consumato cibo in questo round".into());
        }
        self.card_static_legality(&card, &entry, if is_char_target_event { Some(target_index.unwrap_or(self.state.active)) } else { None })?;
        if is_equip {
            let Some(ti) = target_index else {
                let targets = self.equip_targets(&card);
                let msg = format!("Scegli il personaggio su cui equipaggiare {}: {}", card.name,
                    targets.iter().map(|(i, v, r)| format!("{}{}", self.state.characters[*i].name, if *v { String::new() } else { format!(" (non valido: {r})") })).collect::<Vec<_>>().join(", "));
                return Err(msg);
            };
            if ti >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
            let targets = self.equip_targets(&card);
            if !targets[ti].1 { return Err(targets[ti].2.clone()); }
            equip_owner_idx = Some(ti);
        }


        let mut cost = self.effective_cost(&card, &entry);
        let mut consume_lair = None;
        let mut consume_rhythm = false;
        let mut consume_seed: Vec<usize> = vec![];
        let mut consume_memento: Vec<usize> = vec![];
        if card.is_weapon() && self.state.flags.unseen_razor_discount > 0 {
            Game::reduce_one_die(&mut cost);
            Game::reduce_one_die(&mut cost);
            self.state.flags.unseen_razor_discount -= 1;
        }
        if (card.is_weapon() || card.is_artifact()) && self.state.flags.next_weapon_artifact_discount > 0 {
            if Game::reduce_one_die(&mut cost) { consume_rhythm = true; }
        }
        if card.is_talent() {
            if let Some(si) = self.lair_available() {
                if Game::reduce_one_die(&mut cost) { consume_lair = Some(si); }
            }
        }
        // Seed Dispensary: Support Card with current dice cost >= 2 costs 1 fewer die (once/round per copy, total uses 2).
        if card.is_support() && Self::cost_dice_total(&cost) >= 2 {
            let seeds: Vec<usize> = self.state.player_supports.iter().enumerate()
                .filter(|(_, s)| s.name == "Seed Dispensary" && s.discount_available && s.usage.unwrap_or(0) > 0)
                .map(|(i, _)| i).collect();
            for si in seeds {
                if Game::reduce_one_die(&mut cost) { consume_seed.push(si); }
            }
        }
        // Memento Lens: Weapon/Artifact/Location/Companion card whose definition id was played earlier this match costs 2 fewer dice.
        let memento_eligible = card.is_weapon() || card.is_artifact()
            || card.tags.iter().any(|t| matches!(t.as_str(), "Location" | "Companion" | "place" | "ally"))
            || card.category == "Location" || card.category == "Companion";
        if memento_eligible && self.state.played_card_ids.iter().any(|id| id == &card.id) {
            let lenses: Vec<usize> = self.state.player_supports.iter().enumerate()
                .filter(|(_, s)| s.name == "Memento Lens" && s.discount_available && s.usage.unwrap_or(0) > 0)
                .map(|(i, _)| i).collect();
            for si in lenses {
                let mut reduced = false;
                for _ in 0..2 { if Game::reduce_one_die(&mut cost) { reduced = true; } }
                if reduced { consume_memento.push(si); }
            }
        }
        let _check = self.check_pay(&cost, self.state.active)?;
        self.push_history();
        let (paid, _energy) = self.pay_cost(&cost, self.state.active)?;
        if let Some(si) = consume_lair {
            if si < self.state.player_supports.len() {
                self.state.player_supports[si].discount_available = false;
                if let Some(u) = self.state.player_supports[si].usage.as_mut() { *u -= 1; }
                if self.state.player_supports[si].usage == Some(0) {
                    let s = self.state.player_supports.remove(si);
                    crate::engine::logf!(self, "Supporto scaduto: {}", s.name);
                    self.on_support_discard();
                }
            }
        }
        if consume_rhythm { self.state.flags.next_weapon_artifact_discount -= 1; }
        self.consume_support_uses(&consume_seed);
        self.consume_support_uses(&consume_memento);
        if card.is_artifact() && self.state.flags.lyresong_discount > 0 { self.state.flags.lyresong_discount = 0; }
        if card.is_support() && self.state.flags.sunyata_support_discount > 0 { self.state.flags.sunyata_support_discount = 0; }
        if card.is_arcane() { self.state.arcane_used = true; }
        if card.is_talent() && self.state.flags.king_squire_discount > 0 { self.state.flags.king_squire_discount = 0; }
        if self.state.flags.sleepy_discount > 0 && !self.state.starting_deck_names.contains(&card.name) { self.state.flags.sleepy_discount = 0; }
        // Moon and Homeland: copy next played card for next round
        if self.state.moon_homeland_pending && card.name != "Moon and Homeland" {
            self.state.moon_homeland_copy = Some(card.id.clone());
            self.state.moon_homeland_pending = false;
            crate::engine::logf!(self, "Moon and Homeland: {} sarà copiata il prossimo round", card.name);
        }
        // remove from hand
        self.state.hand.remove(hand_index);
        let mut equip_msg = String::new();
        let mut support_msg = String::new();
        let mut replaced_equip = false;
        let mut new_support_idx: Option<usize> = None;
        if is_equip {
            let ti = equip_owner_idx.unwrap();
            let ch = &mut self.state.characters[ti];
            if card.is_weapon() {
                if let Some(old) = ch.equipment.weapon.replace(card.id.clone()) { self.state.discard.push(CardInst { id: old, cr: 0, emp: 0, cond: 0 }); replaced_equip = true; }
            } else if card.is_artifact() {
                if let Some(old) = ch.equipment.artifact.replace(card.id.clone()) { self.state.discard.push(CardInst { id: old, cr: 0, emp: 0, cond: 0 }); replaced_equip = true; }
                ch.statuses.remove("flowing_used");
                ch.statuses.remove("shadow_draw_used");
                ch.statuses.remove("heart_draw_used");
                ch.statuses.remove("gladiator_used");
                ch.statuses.remove("maiden_used");
                ch.statuses.remove("monocle_used");
                ch.statuses.remove("nymph_used");
            } else if card.is_talent() {
                // gts: same equipment definition id overrides the existing entity on the character.
                // Duplicate talent copy refreshes it (and disposes the old equipment entity, feeding Boar Princess).
                let duplicate = ch.equipment.talent.iter().any(|id| id == &card.id);
                if duplicate {
                    ch.equipment.talent.retain(|id| id != &card.id);
                    replaced_equip = true;
                }
                ch.equipment.talent.push(card.id.clone());
                if card.name.contains("Master Adventurer") {
                    self.state.ma_equip_events += 1;
                    if duplicate { self.state.ma_discount_used = false; }
                }
                if duplicate {
                    if card.name.contains("For None May Take") { self.state.flags.varka_talent_round = false; }
                }
            }
            equip_msg = format!(" equipaggiato su {}", self.state.characters[ti].name);
        } else if is_support {
            if self.state.player_supports.len() >= 4 {
                let len = self.state.player_supports.len();
                let chosen = self.support_replace_choice.take().filter(|&i| i < len).unwrap_or_else(|| {
                    let mut best = 0usize;
                    let mut best_score = i32::MAX;
                    for (i, sup) in self.state.player_supports.iter().enumerate() {
                        let score = match sup.name.as_str() {
                            "Chang the Ninth" => 100 + sup.clues,
                            "Treasure-Seeking Seelie" => 100 + sup.clues,
                            "Hall of a Thousand Pillars" => 40 + sup.clues,
                            "Chenyu Vale" | "Tower of Ipsissimus" | "Tonatiuh" | "The Chasm" => 50 + sup.clues,
                            _ => 10 + sup.clues + sup.usage.unwrap_or(0),
                        };
                        if score < best_score { best_score = score; best = i; }
                    }
                    best
                });
                let old = self.state.player_supports.remove(chosen);
                crate::engine::logf!(self, "Support Zone piena: scartato {}", old.name);
                self.on_support_discard();
            }
            let usage = parse_usage(&card.effect);
            let clues = if card.name == "\"Scions of the Canopy\"" { 1 } else { 0 };
            self.state.player_supports.push(Support { id: card.id.clone(), name: card.name.clone(), usage, max_usage: usage, discount_available: true, clues });
            new_support_idx = Some(self.state.player_supports.len() - 1);
            support_msg = if let Some(u) = usage { format!(" supporto in campo (usage {u})") } else { " supporto in campo".into() };
        } else {
            self.state.discard.push(CardInst { id: card.id.clone(), cr: 0, emp: 0, cond: 0 });
        }
        if replaced_equip { self.on_equipment_discard(); }
        self.state.flags.cards_played_round += 1;
        // End of the Line: playing an action card whose name is not in initial deck gains 1 Catch point (max 2, 2/round)
        if card.is_action() && !self.state.starting_deck_names.contains(&card.name) {
            for i in 0..self.state.characters.len() {
                let has_eol = self.state.characters[i].equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "End of the Line").unwrap_or(false);
                if has_eol {
                    let fish = self.state.characters[i].statuses.get("fishing").copied().unwrap_or(0);
                    let gained = self.state.characters[i].statuses.get("fishing_gained").copied().unwrap_or(0);
                    if fish < 2 && gained < 2 {
                        self.state.characters[i].statuses.insert("fishing".into(), fish + 1);
                        self.state.characters[i].statuses.insert("fishing_gained".into(), gained + 1);
                    }
                }
            }
            // Scions of the Canopy: non-initial card with original cost >= Daredevil count -> random basic die, count+1
            let orig_cost = Game::cost_dice_total(&card.cost);
            let scions: Vec<usize> = self.state.player_supports.iter().enumerate().filter(|(_, s)| s.name == "\"Scions of the Canopy\"").map(|(i, _)| i).collect();
            for si in scions {
                let need = self.state.player_supports[si].clues.max(1);
                if orig_cost >= need {
                    self.state.player_supports[si].clues = need + 1;
                    let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
                    self.add_dice_action(d);
                    crate::engine::logf!(self, "Scions of the Canopy: {} (costo {}) >= {} → dado {} (Daredevil {})", card.name, orig_cost, need, d, need + 1);
                }
            }
            // Seymour: Adventure once/round up to twice
            if self.state.player_supports.iter().any(|s| s.name == "Seymour") && !self.state.flags.seymour_adventure_used_round && self.state.flags.seymour_adventures < 2 {
                self.state.flags.seymour_adventure_used_round = true;
                self.state.flags.seymour_adventures += 1;
                let av = self.adventure();
                for l in av { if self.log_enabled { self.add_log(format!("Seymour Adventure: {l}")); } }
            }
            // The Chasm in Effect: 2 non-initial-deck cards in a round -> 3 Omni, dispose The Chasm
            if self.state.flags.chasm_in_effect {
                self.state.flags.chasm_noninitial_cards_round += 1;
                if self.state.flags.chasm_noninitial_cards_round >= 2 {
                    self.state.flags.chasm_in_effect = false;
                    self.state.flags.chasm_noninitial_cards_round = 0;
                    for _ in 0..3 { self.add_dice_action("Omni"); }
                    if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "The Chasm") {
                        self.state.player_supports.remove(pos);
                        self.on_support_discard();
                    }
                    crate::engine::logf!(self, "The Chasm in Effect: 2 carte non iniziali → 3 Omni, The Chasm scartato");
                }
            }
        }
        let event_target_idx = if is_char_target_event { Some(target_index.unwrap_or(self.state.active)) } else { None };
        let mut applied = self.apply_card_effect(&card, &entry, equip_owner_idx.or(event_target_idx));
        // on playCard triggers (NRE / Lumenstone) and per-match played card history for Memento Lens.
        self.on_action_card_played(&card, new_support_idx);
        if !self.state.played_card_ids.iter().any(|id| id == &card.id) { self.state.played_card_ids.push(card.id.clone()); }
        // The Power of Research: next 3 cards with original dice cost >= 3 create a random basic die
        if self.state.flags.power_of_research_uses > 0 && Game::cost_dice_total(&card.cost) >= 3 {
            self.state.flags.power_of_research_uses -= 1;
            let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
            self.add_dice_action(d);
            applied.push(format!("The Power of Research: creato dado {d} (usi rimasti {})", self.state.flags.power_of_research_uses));
        }
        let paid_s = if paid.is_empty() { String::new() } else { format!(" (pagati: {})", paid.join(", ")) };
        let msg = format!("{}{}{}{}{}", card.name, equip_msg, support_msg, paid_s,
            if applied.is_empty() { String::new() } else { format!(" — {}", applied.join(", ")) });
        crate::engine::logf!(self, "Giocata carta: {msg}");
        Ok(msg)
    }

    pub fn apply_card_effect(&mut self, card: &CardDef, _entry: &CardInst, equip_idx: Option<usize>) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let name = card.name.as_str();
        let lower = name.to_lowercase();
        let mut draw_n = |g: &mut Game, n: usize, out: &mut Vec<String>| {
            let d = g.draw_entries(n, None);
            if !d.is_empty() { out.push(format!("pesca {} ({})", d.len(), d.join(", "))); }
        };
        match lower.as_str() {
            "the narzissenkreuz adventure" => {
                let elems: Vec<&str> = self.state.characters.iter().map(|c| c.element.as_str()).collect();
                let weapons: Vec<&str> = self.state.characters.iter().map(|c| c.weapon.as_str()).collect();
                let factions: Vec<String> = self.state.characters.iter().map(|c| self.data.card(&c.id).and_then(|cd| cd.faction.first().cloned()).unwrap_or_default()).collect();
                let factions: Vec<&str> = factions.iter().map(|x| x.as_str()).collect();
                let dup_elem = elems.iter().enumerate().any(|(i, e)| elems.iter().skip(i + 1).any(|x| x == e));
                let dup_weapon = weapons.iter().enumerate().any(|(i, w)| weapons.iter().skip(i + 1).any(|x| x == w));
                let dup_faction = factions.iter().enumerate().any(|(i, f)| !f.is_empty() && factions.iter().skip(i + 1).any(|x| x == f));
                if dup_elem {
                    if let Some(ch) = self.state.characters.iter_mut().min_by_key(|c| c.hp) { ch.hp = (ch.hp + 1).min(ch.max_hp); }
                    out.push("Narzissenkreuz: cura 1 al più ferito".into());
                }
                if dup_weapon { let d = self.draw_entries(1, None); out.push(format!("Narzissenkreuz: pesca 1 ({})", d.join(", "))); }
                if dup_faction {
                    out.extend(self.adventure());
                }
            }
            "adventurers' guild" => { out.push("Adventurers' Guild: End Phase Adventure (usage 3)".into()); }
            "bona and cocouik" => { out.extend(self.adventure()); out.push("Bona and Cocouik: Adventure all'entrata".into()); }
            "fell dragon's monocle" => { out.push("Fell Dragon's Monocle equipaggiato: dopo Elemental Skill Adventure 1/round".into()); }
            "nymph's dream" => { out.push("Nymph's Dream equipaggiato: dopo Skill Adventure 2/round; +1 DMG se Adventure completata".into()); }
            "an ancient sacrifice of sacred brocade" => {
                let exp = self.state.player_supports.iter().find(|s| crate::engine::Game::is_adventure_spot_name(&s.name)).map(|s| s.clues).unwrap_or(0);
                if exp >= 4 {
                    let a = self.state.active;
                    let mut po = vec![];
                    self.damage_friendly_character(a, 1, &mut po);
                    out.extend(po);
                    for _ in 0..2 { out.extend(self.adventure()); }
                    out.push("Ancient Sacrifice: 1 Physical all'attivo + Adventure x2".into());
                } else {
                    out.extend(self.adventure());
                    out.push("Ancient Sacrifice: Adventure x1".into());
                }
            }
            "wooden toy sword" => {
                for _ in 0..2 {
                    let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
                    self.add_dice_action(d);
                }
                out.push("Wooden Toy Sword: +2 dadi base casuali".into());
            }
            "reforge the holy blade" => {
                let a = self.state.active;
                self.state.characters[a].statuses.insert("reforge_blade".into(), 1);
                out.push("Reforge the Holy Blade: status arma potenziata".into());
            }
            "collectible: ruin grader" => {
                let exp = self.state.player_supports.iter().find(|s| s.name == "Hall of a Thousand Pillars").map(|s| s.clues).unwrap_or(0);
                let target = (2 + (exp / 6).min(2)) as usize;
                let deficit = target.saturating_sub(self.state.dice.len());
                let mut gained = 0;
                for _ in 0..deficit { if self.add_dice_action("Omni") { gained += 1; } else { break; } }
                out.push(format!("Ruin Grader: +{gained} dadi Omni (target {target})"));
            }
            "collectible: floating dendro fungus" => {
                let exp = self.state.player_supports.iter().find(|s| s.name == "Hall of a Thousand Pillars").map(|s| s.clues).unwrap_or(0);
                let count = (2 + (exp / 4).min(3)) as usize;
                let names = self.add_random_event_cards_to_deck(count);
                let d = self.draw_entries(count, None);
                out.push(format!("Floating Dendro Fungus: {} eventi nel deck, pesca {} ({})", names.len(), d.len(), d.join(", ")));
            }
            "collectible: blubberbeast" => {
                let exp = self.state.player_supports.iter().find(|s| s.name == "Hall of a Thousand Pillars").map(|s| s.clues).unwrap_or(0);
                let heal_amount = 2 + (exp / 4).min(3);
                self.heal_most_injured(heal_amount, false, &mut out);
                out.push(format!("Blubberbeast: cura {heal_amount} al più ferito"));
            }
            "netochka" => { out.push("Netochka in campo: dopo reazione Lunar, Battle Plan all'attivo (1/round)".into()); }
            "\"scions of the canopy\"" => { out.push("Scions of the Canopy in campo (Daredevil 1)".into()); }
            "\"for none may take from us our freedom of song\"" => {
                let v = equip_idx.unwrap_or(self.state.active);
                self.state.flags.last_action_was_skill = true;
                self.state.flags.last_skill_physical_or_piercing = false;
                self.state.flags.last_skill_reaction = false;
                self.state.flags.last_skill_electro_reaction = false;
                self.state.flags.last_skill_elemental_damage = false;
                let mut r = self.varka_windbound_execution(v);
                self.state.characters[v].energy = (self.state.characters[v].energy + 1).min(self.state.characters[v].max_energy);
                out.append(&mut r);
                if let Some(vc) = self.data.cards.values().find(|c| c.name == "Varka").cloned() {
                    if let Some(sk) = vc.skills.iter().find(|sk| sk.name == "Windbound Execution").cloned() {
                        self.after_skill_used(&vc, &sk);
                    }
                }
                out.push("For None May Take...: Windbound Execution immediata".into());
            }
            "\"i'd rather lose money myself...\"" => {
                // Same combat status recreated: gts default takeMax => refreshed to max(existing, 3), capped at 3.
                self.state.flags.rather_lose_uses = self.state.flags.rather_lose_uses.max(3);
                out.push(format!("I'd Rather Lose Money Myself...: usage {} (questo round, dado Omni quando l'avversario guadagna dadi)", self.state.flags.rather_lose_uses));
            }
            "zeitlind" => {
                out.push("Zeitlind in campo: quando l'avversario gioca carte non iniziali cura 1 (2/round per copia)".into());
            }
            "minty meat rolls" => {
                let ti = equip_idx.unwrap_or(self.state.active);
                self.state.characters[ti].statuses.insert("minty_meat_rolls".into(), 3);
                self.state.characters[ti].statuses.insert("satiated".into(), 1);
                out.push(format!("Minty Meat Rolls su {}: prossimi 3 Normal Attack -1 Unaligned", self.state.characters[ti].name));
            }
            "northern smoked chicken" => {
                let ti = equip_idx.unwrap_or(self.state.active);
                self.state.characters[ti].statuses.insert("northern_smoked_chicken".into(), 1);
                self.state.characters[ti].statuses.insert("satiated".into(), 1);
                out.push(format!("Northern Smoked Chicken su {}: prossimo Normal Attack -1 Unaligned", self.state.characters[ti].name));
            }
            "flickering four-leaf sigil" => {
                let ti = equip_idx.unwrap_or(self.state.active);
                self.state.characters[ti].statuses.insert("four_leaf_sigil".into(), 1);
                out.push(format!("Flickering Four-Leaf Sigil su {}: switch automatico a fine round", self.state.characters[ti].name));
            }
            "beastly corrosion" => {
                let ti = equip_idx.unwrap_or(self.state.active);
                out.push("Beastly Corrosion equipaggiato: Golden Corrosion stack max5 e attiva anche sull'attivo".into());
                let res = self.wolflord_howling_riftcall(ti, 0);
                out.extend(res);
            }
            "sing your heart out" => {
                self.state.flags.sing_used_round = true;
                for ch in self.state.characters.iter_mut() { ch.statuses.insert("satiated".into(), 1); }
                let d = self.draw_entries(2, None);
                self.state.efficient_switch += 2;
                out.push(format!("Sing Your Heart Out: pesca 2 ({}) + prossimi 2 cambi gratuiti", d.join(", ")));
            }
            "jade chamber" => { out.push("Jade Chamber in campo: al prossimo Roll Phase 2 dadi del personaggio attivo; ad Action Phase start se mano<=3 scarta e crea 1 Omni".into()); }
            "vanarana" => { out.push("Vanarana in campo: a fine round raccoglie fino a 2 dadi inutilizzati, reclamati al prossimo Action Phase".into()); }
            "the power of research" => {
                self.state.flags.power_of_research_uses += 3;
                out.push("The Power of Research: prossime 3 carte costo>=3 generano 1 dado base".into());
            }
            "calligraphy tavern" => {
                let ids = ["301034", "301035", "301036"];
                let id = ids[rand::thread_rng().gen_range(0..ids.len())];
                let nm = self.data.card(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());
                self.add_hand_id_generated(id, 0);
                out.push(format!("Calligraphy Tavern: creato {nm} in mano"));
            }
            "origami flying squirrel" => {
                self.add_summon("origami_squirrel", "Origami Flying Squirrel", 2);
                out.push("Origami Flying Squirrel evocato".into());
            }
            "pop-up paper frog" => {
                self.add_summon("paper_frog", "Pop-Up Paper Frog", 2);
                out.push("Pop-Up Paper Frog evocato".into());
            }
            "origami hamster" => {
                self.add_summon("origami_hamster", "Origami Hamster", 1);
                out.push("Origami Hamster evocato".into());
            }
            "broken sea" => {
                if self.state.player_supports.is_empty() {
                    out.push("Broken Sea: nessun supporto da scartare".into());
                } else {
                    // Auto-target: prefer a support with least remaining usage / lowest future value
                    let mut idx = 0usize;
                    let mut best = i32::MAX;
                    for (i, s) in self.state.player_supports.iter().enumerate() {
                        let score = match s.name.as_str() {
                            "Stormterror's Lair" => 80 + s.usage.unwrap_or(3) * 2,
                            "Opera Epiclese" => 70,
                            "Chang the Ninth" => 40,
                            "Treasure-Seeking Seelie" => 40,
                            _ => 10 + s.usage.unwrap_or(0) * 2,
                        };
                        if score < best { best = score; idx = i; }
                    }
                    let removed = self.state.player_supports.remove(idx);
                    out.push(format!("Broken Sea: scartato supporto {}", removed.name));
                    self.on_support_discard();
                    let sim = ["toyguard", "toy_guard", "origami_squirrel", "paper_frog", "origami_hamster"];
                    for sm in self.state.player_summons.iter_mut() {
                        if sim.contains(&sm.kind.as_str()) {
                            sm.usage += 1;
                            sm.extra_dmg += 1;
                        }
                    }
                    out.push("Broken Sea: Simulanka summons +1 usage/+1 effect".into());
                }
            }
            "sunyata flower" => {
                if self.state.player_supports.is_empty() {
                    out.push("Sunyata: nessun supporto da scartare".into());
                } else {
                    let idx = self.state.player_supports.iter().position(|s| s.name == "Tonatiuh" || s.name == "Hall of a Thousand Pillars").unwrap_or(0);
                    let s = self.state.player_supports.remove(idx);
                    out.push(format!("Sunyata: scartato {}", s.name));
                    self.on_support_discard();
                    let pool: Vec<String> = self.data.cards.values().filter(|c| c.kind == "action" && c.type_line.contains("Support Card") && !c.tags.iter().any(|t| t == "Undiscoverable")).map(|c| c.id.clone()).collect();
                    if !pool.is_empty() {
                        for _ in 0..2 {
                            if self.state.hand.len() < 10 {
                                let id = pool[rand::thread_rng().gen_range(0..pool.len())].clone();
                                let nm = self.data.card(&id).map(|c| c.name.clone()).unwrap_or_default();
                                self.state.hand.push(CardInst { id, cr: 0, emp: 0, cond: 0 });
                                out.push(format!("creata Support: {nm}"));
                            }
                        }
                    }
                    self.state.flags.sunyata_support_discount = 1;
                }
            }
            "the boar princess" => {
                // The 2-Omni cap is shared by all copies in the same round.
                self.state.flags.boar_princess_round = true;
                out.push("The Boar Princess attiva: +1 Omni quando un equipaggiamento viene sostituito (max 2)".into());
            }
            "lyresong" => {
                let mut target: Option<usize> = None;
                let mut best_cost = -1i32;
                for (i, c) in self.state.characters.iter().enumerate() {
                    if let Some(aid) = c.equipment.artifact.as_ref() {
                        let cost = self.data.card(aid).map(|cd| Game::cost_dice_total(&cd.cost)).unwrap_or(0);
                        if cost > best_cost || (cost == best_cost && i == self.state.active) { best_cost = cost; target = Some(i); }
                    }
                }
                if let Some(ti) = target {
                    if let Some(old_id) = self.state.characters[ti].equipment.artifact.take() {
                        for k in ["flowing_used","shadow_draw_used","heart_draw_used","gladiator_used","maiden_used","monocle_used","nymph_used"] {
                            self.state.characters[ti].statuses.remove(k);
                        }
                        let old_name = self.data.card(&old_id).map(|c| c.name.clone()).unwrap_or(old_id.clone());
                        if self.state.hand.len() < 10 { self.state.hand.push(CardInst { id: old_id, cr: 0, emp: 0, cond: 0 }); }
                        let disc = if self.state.flags.cards_played_round == 1 { 2 } else { 1 };
                        self.state.flags.lyresong_discount += disc;
                        out.push(format!("{old_name} riportato in mano; prossimo Artefatto costa {disc} in meno"));
                    } else { out.push("Nessun Artefatto da riprendere".into()); }
                } else { out.push("Nessun Artefatto equipaggiato".into()); }
            }
            "sternfrost prism" => {
                if let Some(ti) = equip_idx {
                    self.state.characters[ti].statuses.insert("cryo_crystal_core".into(), 1);
                    out.push("Sternfrost Prism: Cryo Crystal Core equipaggiato".into());
                }
            }
            "flow convergence" => {
                if let Some(ti) = equip_idx {
                    self.state.characters[ti].statuses.insert("elemental_lifeform_hydro".into(), 1);
                    out.push("Flow Convergence: a fine round 2 Piercing a Hydro Tulpa + Half-Tulpa".into());
                }
            }
            "maiden's fading beauty" => {
                out.push("Maiden's Fading Beauty: dopo cura non-artefatto cura il più ferito 1 (2/round)".into());
            }
            "\"people of the springs\"" => {
                out.push("People of the Springs in campo: summon entranti +1 usage (3 usi)".into());
            }
            "mystique soup" => {
                use rand::seq::SliceRandom;
                let mut options = vec![0,1,2,3,4,5];
                options.shuffle(&mut rand::thread_rng());
                let picks = &options[..3];
                let a = self.state.active;
                let hp_lt_max = self.state.characters[a].hp < self.state.characters[a].max_hp;
                // Is there an immediately castable damaging skill (or a pending MA) to use Fury?
                let mut skill_ready = false;
                if let Some(cd) = self.data.card(&self.state.characters[a].id).cloned() {
                    for sk in cd.skills.iter().filter(|s| !s.kind.contains("Passive")) {
                        let ctx = self.compute_skill_cost(sk, &cd);
                        if self.check_pay(&ctx.cost, a).is_ok() { skill_ready = true; break; }
                    }
                }
                let ma_ready = self.data.card_id_by_name("Master Adventurer").map(|id| self.state.hand.iter().any(|e| e.id == id)).unwrap_or(false) && self.state.dice.len() >= 2;
                let fury_useful = skill_ready || (self.state.characters[a].name == "Linnea" && ma_ready);
                let choice = if picks.contains(&2) && fury_useful { 2 }
                    else if picks.contains(&1) { 1 }
                    else if picks.contains(&2) { 2 }
                    else if picks.contains(&0) && hp_lt_max { 0 }
                    else if picks.contains(&5) { 5 }
                    else { *picks.first().unwrap_or(&3) };
                match choice {
                    2 => { self.state.characters[a].statuses.insert("mystique_fury".into(), 2); out.push("Mystique Soup: Fury (+1 ai prossimi 2 DMG del personaggio)".into()); }
                    1 => { self.state.characters[a].statuses.insert("mystique_providence".into(), 1); out.push("Mystique Soup: Providence (prossima Skill -2 dadi)".into()); }
                    0 => { let mut o = vec![]; self.heal_character_amount(a, 2, false, &mut o); out.push("Mystique Soup: Healing".into()); out.extend(o); }
                    5 => { let ch = &mut self.state.characters[a]; ch.max_hp += 1; out.push("Mystique Soup: Inspiration (+1 Max HP)".into()); }
                    _ => { out.push("Mystique Soup: effetto difensivo (inutile vs dummy)".into()); }
                }
            }
            "master adventurer" => {
                self.add_enemy_summon("rare", "Rare-Colored Capybara", 2);
                out.push("Rare-Colored Capybara evocato sul lato nemico".into());
                // immediately use Capture Protocol once for free (does not consume MA discount)
                let dmg_res = self.capture_protocol_effect();
                out.extend(dmg_res);
            }
            "moonsign: ascendant gleam" => {
                // CR to 1 random hand card and top deck card with at least 1 elemental die cost
                let eligible: Vec<usize> = self.state.hand.iter().enumerate().filter_map(|(i, e)| {
                    let c = self.card_inst(e)?;
                    let cost = self.effective_cost(c, e);
                    let dice: i32 = cost.iter().filter(|p| p.count > 0 && p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count).sum();
                    if dice >= 1 { Some(i) } else { None }
                }).collect();
                if !eligible.is_empty() {
                    let i = eligible[rand::thread_rng().gen_range(0..eligible.len())];
                    self.state.hand[i].cr += 1;
                    let n = self.card_name(&self.state.hand[i].clone());
                    out.push(format!("Cost Reduction +1 su {n}"));
                }
                // top of deck = end of deck Vec; choose the topmost card whose current dice cost is > 0.
                let top_idx = (0..self.state.deck.len()).rev().find(|&i| {
                    self.card_inst(&self.state.deck[i]).map(|c| {
                        let cost = self.effective_cost(c, &self.state.deck[i]);
                        cost.iter().filter(|p| p.count > 0 && p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count).sum::<i32>() >= 1
                    }).unwrap_or(false)
                });
                if let Some(ti) = top_idx {
                    self.state.deck[ti].cr += 1;
                    let nm = self.card_name(&self.state.deck[ti].clone());
                    out.push(format!("Cost Reduction +1 sulla cima del deck ({nm})"));
                }
            }
            "\"a blessing from 'm'\"" => {
                if self.state.player_summons.is_empty() {
                    out.push("Nessun summon da scartare".into());
                } else {
                    // Heuristic: prefer toy guard / low usage non-silver; avoid silver if possible
                    let mut best = 0usize;
                    let mut best_score = i32::MAX;
                    for (i, s) in self.state.player_summons.iter().enumerate() {
                        let mut score = s.usage * 10;
                        if s.kind == "silver" { score += 100; }
                        if s.kind == "toyguard" { score -= 15; }
                        if s.kind == "half_tulpa_1" || s.kind == "half_tulpa_2" || s.kind == "half_tulpa_3" || s.kind == "half_tulpa_4" { score -= 5; }
                        if s.kind == "fell" { score += 1000; }
                        if s.kind == "fierce" { score += 800; }
                        if s.kind == "moondrift" { score += 200; }
                        if s.kind == "lumi_super" || s.kind == "lumi_standard" || s.kind == "piercing_iceridge" { score += 100; }
                        if score < best_score { best_score = score; best = i; }
                    }
                    let chosen = self.ablessing_choice.take();
                    let best = match chosen {
                        Some(i) if i < self.state.player_summons.len() => i,
                        _ => best,
                    };
                    let s = self.state.player_summons.remove(best);
                    let n = s.usage.min(2).max(0) as usize;
                    out.push(format!("scartato {} (usage {})", s.name, s.usage));
                    self.on_summon_leave(&s.kind);
                    let mut pool: Vec<&str> = BASIC_ELEMENTS.to_vec();
                    pool.shuffle(&mut rand::thread_rng());
                    let gained: Vec<String> = pool.into_iter().take(n).map(|x| x.to_string()).collect();
                    for d in &gained { self.add_dice_action(d); }
                    if !gained.is_empty() { out.push(format!("creati dadi: {}", gained.join(", "))); }
                    if s.usage >= 3 {
                        self.heal_most_injured(2, false, &mut out);
                        out.push("cura 2 HP al più ferito".into());
                    }
                }
            }
            "narration footnotes" => {
                self.add_summon("toyguard", "Toy Guard", 2);
                self.add_enemy_summon("enemy_toy", "Toy Guard", 2);
                out.push("Toy Guard evocato su entrambi i lati".into());
            }
            "fell dragon's awakening" => {
                let extra_sup = self.state.flags.fell_support_discards.min(4);
                let extra_sum = self.state.flags.fell_summon_discards.min(4);
                self.add_summon("fell", "Fell Dragon", 1 + extra_sup);
                if let Some(s) = self.state.player_summons.iter_mut().find(|s| s.kind == "fell") {
                    if s.dmg_stacks < extra_sum { s.dmg_stacks = extra_sum; }
                }
                out.push(format!("Fell Dragon evocato ({} Piercing, usage {})", 1 + extra_sum, 1 + extra_sup));
            }
            "the legend of vennessa" => {
                let mut pool: Vec<&str> = BASIC_ELEMENTS.to_vec();
                pool.shuffle(&mut rand::thread_rng());
                let picked: Vec<String> = pool.into_iter().take(4).map(|x| x.to_string()).collect();
                for d in &picked { self.add_dice_action(d); }
                out.push(format!("creati 4 dadi diversi: {}", picked.join(", ")));
            }
            "countdown to the show: 3" | "countdown to the show: 2" | "countdown to the show: 1" => {
                for d in self.state.dice.iter_mut() { *d = "Omni".into(); }
                draw_n(self, 4, &mut out);
                out.push("tutti i dadi → Omni".into());
            }
            "strategize" => { draw_n(self, 2, &mut out); }
            "\"an adventure through the morning mist\"" => {
                // Bottom at most 2 cards among those with the lowest current cost,
                // preferring genuine surplus/fodder cards over combo pieces.
                let silver_in_hand = self.state.hand.iter().filter(|e| self.card_inst(e).map(|c| c.name == "Silver Capybara").unwrap_or(false)).count();
                let silver_on_field = self.state.player_summons.iter().any(|s| s.kind == "silver");
                let linnea_rings = self.char_idx_by_name("Linnea").map(|i| self.state.characters[i].equipment.artifact.as_deref().and_then(|id| self.data.card(id)).map(|c| c.name == "Flowing Rings").unwrap_or(false)).unwrap_or(false);
                let has_arcane = self.in_team("Linnea"); // placeholder to keep borrow simple
                let _ = has_arcane;
                let mut scored: Vec<(usize, i32, i32)> = self.state.hand.iter().enumerate().map(|(i, e)| {
                    let cost = self.card_inst(e).map(|c| Game::cost_dice_total(&self.effective_cost(c, e))).unwrap_or(0);
                    let name = self.card_inst(e).map(|c| c.name.as_str()).unwrap_or("");
                    // lower priority = safer to bottom
                    let priority = match name {
                        "Silver Capybara" => if silver_on_field || silver_in_hand >= 2 { 1 } else { 9 },
                        "Flowing Rings" => if linnea_rings { 1 } else { 8 },
                        "Seats Sacred and Secular" => 8,
                        "Master Adventurer" | "Narration Footnotes" | "Fierce Companion" | "Elemental Resonance: Woven Waters"
                        | "Changing Shifts" | "Moon and Homeland" | "Stormterror's Lair" | "To the Moon"
                        | "Strategize" | "Witch's Homework" | "Countdown to the Show: 3" | "Moonsign: Ascendant Gleam"
                        | "A Blessing From 'M'" => 9,
                        "Lost Legacies in the Sand" => if self.state.arcane_used { 1 } else { 9 },
                        _ => 5,
                    };
                    (i, cost, priority)
                }).collect();
                let min_cost = scored.iter().map(|x| x.1).min().unwrap_or(0);
                let mut cands: Vec<(usize, i32)> = scored.drain(..).filter(|x| x.1 == min_cost).map(|x| (x.0, x.2)).collect();
                cands.sort_by_key(|x| x.1);
                let choose: Vec<usize> = cands.into_iter().filter(|x| x.1 <= 2).take(2).map(|x| x.0).collect();
                let mut moved = vec![];
                for &i in choose.iter().rev() {
                    if i < self.state.hand.len() { moved.push(self.state.hand.remove(i)); }
                }
                let n = moved.len();
                for e in moved { self.state.deck.insert(0, e); }
                let d = self.draw_entries(n, None);
                out.push(format!("in fondo {n} carte, pesca {}", d.len()));
            }
            "to the moon" => {
                let bonus = self.state.player_supports.len() as i32;
                if let Some(nm) = self.draw_location_discounted(bonus) {
                    out.push(format!("pesca Location ({nm}){}", if bonus > 0 { format!(" · Cost Reduction +{bonus}") } else { String::new() }));
                } else { out.push("nessuna Location trovata".into()); }
            }
            "witch's homework" => {
                let d = self.draw_talent(1);
                if !d.is_empty() { out.push(format!("pesca Talent ({})", d.join(", "))); }
                if self.state.starting_talent_count >= 3 {
                    let mut best: Option<(usize, i32)> = None;
                    for (i, e) in self.state.hand.iter().enumerate() {
                        if let Some(c) = self.card_inst(e) {
                            if c.tags.iter().any(|t| t == "Talent") {
                                let cost = Game::cost_dice_total(&self.effective_cost(c, e));
                                if best.map(|(_, bc)| cost > bc).unwrap_or(true) { best = Some((i, cost)); }
                            }
                        }
                    }
                    if let Some((i, _)) = best { self.state.hand[i].cr += 1; out.push("Cost Reduction su Talent in mano".into()); }
                }
            }
            "stormterror's lair" => {
                let d = self.draw_talent(1);
                if !d.is_empty() { out.push(format!("pesca Talent ({})", d.join(", "))); }
            }
            "shadow of the sand king" => { draw_n(self, 1, &mut out); }
            "flowing rings" => { out.push("Flowing Rings equipaggiato: pesca 1 dopo Normal Attack (1/round)".into()); }
            "crossfire" => {
                out.push("Crossfire equipaggiato su Xiangling".into());
                let r = self.guoba_attack_effect(true);
                out.extend(r);
            }
            "bunny triggered" => {
                out.push("Bunny Triggered equipaggiato su Amber".into());
                self.add_summon("baron_bunny", "Baron Bunny", 1);
                out.push("Baron Bunny evocato".into());
            }
            "radiance over blossoms and peaks" => {
                out.push("Radiance equipaggiato su Columbina".into());
                let r = self.eternal_tides_effect();
                out.extend(r);
            }
            "book of blinding light" => {
                out.push("Book of Blinding Light equipaggiato su Albedo".into());
                self.add_summon("solar", "Solar Isotoma", 3);
                self.add_summon("solar", "Solar Isotoma", 0); // no-op secondary? keep simple
                let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
                self.add_dice_action(d);
                out.push(format!("Solar Isotoma evocato, creato 1 dado {}", d));
            }
            "pounding surprise" => {
                out.push("Pounding Surprise equipaggiato su Klee".into());
                let r = self.jumpy_dumpty_effect(0);
                out.extend(r);
            }
            "sparkborne magic" => {
                if let Some(ki) = self.char_idx_by_name("Klee") {
                    let extra = if self.state.characters[ki].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Pounding Surprise").unwrap_or(false)) { 1 } else { 0 };
                    *self.state.characters[ki].statuses.entry("explosive_spark".into()).or_insert(0) += 1 + extra;
                    out.push("Sparkborne Magic equipaggiato su Klee + Explosive Spark".into());
                }
            }
            "elk with fanged antlers" => {
                out.push("Elk equipaggiato su Illuga".into());
                self.add_effect("nightingale", "Nightingale's Song", 1);
            }
            "\"humanity's name\" unfettered" => {
                out.push("Equipaggiato su Mavuika".into());
                if let Some(id) = self.data.card_id_by_name("Flamestrider: Full Throttle") {
                    self.add_hand_id_generated(&id, 0);
                    out.push("Aggiunta Flamestrider: Full Throttle in mano".into());
                }
            }
            "aqua simulacra" => {
                if let Some(ti) = equip_idx {
                    self.state.characters[ti].max_hp += 1;
                    out.push("Max HP +1".into());
                }
            }
            "white iron greatsword" => { out.push("+1 DMG con Claymore".into()); }
            "elementary transfiguration: lava blessing" => { out.push("Lava Blessing in campo".into()); }
            "lava blessing: turnfire" => { out.push("Turnfire attivo: 2 Pyro + 2 Geo al Roll Phase; +1 Pyro/Geo con Shield (3/round)".into()); }
            "lava blessing: remelting" => { out.push("Remelting attivo".into()); }
            "elemental resonance: woven flames" => { self.add_dice_raw_one("Pyro"); out.push("creato 1 dado Pyro".into()); }
            "elemental resonance: woven waters" => { self.add_dice_raw_one("Hydro"); out.push("creato 1 dado Hydro".into()); }
            "elemental resonance: woven ice" => { self.add_dice_raw_one("Cryo"); out.push("creato 1 dado Cryo".into()); }
            "elemental resonance: woven stone" => { self.add_dice_raw_one("Geo"); out.push("creato 1 dado Geo".into()); }
            "elemental resonance: woven winds" => { self.add_dice_raw_one("Anemo"); out.push("creato 1 dado Anemo".into()); }
            "elemental resonance: woven thunder" => { self.add_dice_raw_one("Electro"); out.push("creato 1 dado Electro".into()); }
            "elemental resonance: woven weeds" => { self.add_dice_raw_one("Dendro"); out.push("creato 1 dado Dendro".into()); }
            "elemental resonance: fervent flames" => {
                let a = self.state.active;
                *self.state.characters[a].statuses.entry("fervent".into()).or_insert(0) += 1;
                out.push("Prossima reazione Pyro-related dell'attivo: +3 danno".into());
            }
            "elemental resonance: shattering ice" => {
                let a = self.state.active;
                *self.state.characters[a].statuses.entry("shattering_ice".into()).or_insert(0) += 1;
                out.push("Prossima istanza di danno dell'attivo: +2".into());
            }
            "elemental resonance: enduring rock" => { self.add_shield(3); out.push("+3 Shield all'attivo".into()); }
            "changing shifts" => { self.state.free_switch += 1; out.push("Prossimo cambio costa 1 dado in meno".into()); }
            "leave it to me!" => { self.state.agile_switch += 1; out.push("Prossimo cambio Fast Action".into()); }
            "heavy strike" => {
                let v = if self.state.dice.len() % 2 == 0 { 2 } else { 1 };
                self.state.next_na_bonus += v;
                out.push(format!("Prossimo Normal Attack +{v} danno"));
            }
            "the bestest travel companion!" => {
                self.add_dice_raw_one("Omni"); self.add_dice_raw_one("Omni");
                out.push("creati 2 dadi Omni".into());
            }
            "revelrous beats" => {
                draw_n(self, 2, &mut out);
                let mut omni = 0;
                let weapons = self.state.hand.iter().filter(|e| self.card_inst(e).map(|c| c.tags.iter().any(|t| t == "Weapon")).unwrap_or(false)).count();
                if weapons > 1 { omni += 1; }
                let artifacts = self.state.hand.iter().filter(|e| self.card_inst(e).map(|c| c.tags.iter().any(|t| t == "Artifact")).unwrap_or(false)).count();
                if artifacts > 1 { omni += 1; }
                for _ in 0..omni { self.add_dice_raw_one("Omni"); }
                out.push(format!("Revelrous Beats: +{omni} Omni (armi {weapons}, artefatti {artifacts})"));
            }
            "quick knit" => {
                // chosen target if supplied, otherwise auto-target highest-value summon
                let chosen = self.card_option_choice.take().filter(|&i| i < self.state.player_summons.len() && self.state.player_summons[i].usage > 0);
                let mut best: Option<(usize, i32)> = chosen.map(|i| (i, i32::MAX));
                for (i, su) in self.state.player_summons.iter().enumerate() {
                    if best.is_some() { break; }
                    if su.usage <= 0 { continue; }
                    let base = match su.kind.as_str() {
                        "fierce" => 100,
                        "fell" => 95,
                        "turbo_twirly" => 65,
                        "lumi_super" => 90,
                        "fell_other" => 85,
                        "guoba" => 80,
                        "pyronado" => 78,
                        "lumi_standard" => 70,
                        "salon" => 60,
                        "moondrift" => 55,
                        "solar" => 50,
                        "oz" => 45,
                        "toyguard" | "toy_guard" => 40,
                        k if k.starts_with("half_tulpa") => 35,
                        "silver" => 0,
                        _ => 30,
                    };
                    let bonus = if su.kind == "silver" { 0 } else { (su.extra_dmg + su.dmg_stacks + su.ferocity) * 5 };
                    let score = base + bonus - su.usage * 2;
                    if best.map(|(_, bs)| score > bs).unwrap_or(true) { best = Some((i, score)); }
                }
                if let Some((i, _)) = best {
                    self.state.player_summons[i].usage += 1;
                    let nm = self.state.player_summons[i].name.clone();
                    let us = self.state.player_summons[i].usage;
                    out.push(format!("Quick Knit: {nm} usage +1 (ora {us})"));
                } else { out.push("Quick Knit: nessun summon".into()); }
            }
            "the other side of the frostmoon" => {
                self.state.flags.frostmoon_active = true;
                if !self.state.hand.is_empty() {
                    let i = rand::thread_rng().gen_range(0..self.state.hand.len());
                    self.state.hand[i].cr += 1;
                    let n = self.card_name(&self.state.hand[i].clone());
                    out.push(format!("The Other Side of the Frostmoon attiva: CR +1 su {n} (e a ogni inizio Action Phase)"));
                } else { out.push("The Other Side of the Frostmoon attiva".into()); }
            }
            "conclusive ovation" => {
                out.push("Conclusive Ovation equipaggiato su Lyney: uso immediato Prop Arrow".into());
                let extra = self.lyney_prop_arrow_effect(0, true);
                out.extend(extra);
            }
            "gladiator's triumphus" => {
                out.push("Gladiator's Triumphus equipaggiato: Normal Attack costa 1 dado in meno con ≤2 carte in mano (1/round)".into());
            }
            "end of the line" => { out.push("End of the Line equipaggiato: pesca 1/2 carte e +1 DMG alla prossima Skill dopo carte generate".into()); }
            "song of days past" => { out.push("Song of Days Past equipaggiato: accumula Yearning quando curi (max 4); cura e +1 DMG a 4 stack".into()); }
            "rainbow macarons" => {
                let a = self.state.active;
                self.heal_character_amount(a, 1, false, &mut out);
                *self.state.characters[a].statuses.entry("heal_on_dmg".into()).or_insert(0) += 3;
                out.push("Rainbow Macarons: cura 1 + cura 1 dopo i prossimi 3 DMG subiti".into());
            }
            "puff pops" => {
                let a = self.state.active;
                *self.state.characters[a].statuses.entry("puff_pops".into()).or_insert(0) += 3;
                out.push("Puff Pops: cura 1 per le prossime 3 carte generate aggiunte in mano".into());
            }
            "seymour" => {
                let pool: Vec<String> = self.data.cards.values().filter(|c| c.is_action() && !c.tags.iter().any(|t| t == "Undiscoverable") && c.category != "Token" && !self.state.starting_deck_names.contains(&c.name)).map(|c| c.id.clone()).collect();
                if !pool.is_empty() {
                    let id = pool[rand::thread_rng().gen_range(0..pool.len())].clone();
                    let nm = self.data.card(&id).map(|c| c.name.clone()).unwrap_or_default();
                    self.add_hand_id_generated(&id, 0);
                    out.push(format!("Seymour: copiata {nm} in mano"));
                } else { out.push("Seymour: nessuna carta copiata".into()); }
            }
            "the eye of ibni-belum" => {
                self.grant_random_hand_cr(4);
                out.push("The Eye of Ibni-Belum: CR a 4 carte in mano".into());
            }
            "streaming song" => {
                let mut converted = 0;
                for d in self.state.dice.iter_mut() {
                    if converted < 3 && d != "Omni" { *d = "Omni".into(); converted += 1; }
                }
                self.state.flags.streaming_song = true;
                out.push(format!("Streaming Song attiva: {converted} dadi → Omni; 3 Omni al roll; reazioni +1 danno e cura 1 (3/round)"));
            }
            "silver and melus" => {
                out.push("Silver and Melus in campo: registra i tipi di danno elementale (max 4); a fine round se ≥3 scarta e pesca pari ai punti".into());
            }
            "hot spring o'clock" => {
                let n = self.state.player_summons.len() as i32;
                let a = self.state.active;
                self.state.characters[a].hp = (self.state.characters[a].hp + n).min(self.state.characters[a].max_hp);
                out.push(format!("Hot Spring O'Clock: cura {n} HP all'attivo"));
            }
            "gilded hall" => {
                let a = self.state.active;
                *self.state.characters[a].statuses.entry("next_dmg_bonus".into()).or_insert(0) += 2;
                out.push("Gilded Hall: prossimo danno dell'attivo +2".into());
            }
            "autumn frost" => {
                let a = self.state.active;
                self.state.characters[a].hp = (self.state.characters[a].hp + 1).min(self.state.characters[a].max_hp + 1);
                self.state.characters[a].max_hp += 1;
                out.push("Autumn Frost: cura 1 e +1 Max HP".into());
            }
            "wavekissed sands" => {
                for ch in self.state.characters.iter_mut() { ch.statuses.insert("wavekissed".into(), 1); }
                out.push("Wavekissed Sands: prossima Skill di ogni personaggio costa 1 dado in meno".into());
            }
            "verdant gift" => {
                for ch in self.state.characters.iter_mut() { *ch.statuses.entry("next_dmg_bonus".into()).or_insert(0) += 1; }
                out.push("Verdant Gift: prossimo danno di ogni personaggio +1".into());
            }
            "heart of khvarena's brilliance" => {
                out.push("Heart of Khvarena's Brilliance equipaggiato: dopo danno all'attivo pesca 1 (1/round)".into());
            }
            "gambler's earrings" => {
                out.push("Gambler's Earrings equipaggiato: alla sconfitta di un avversario +2 Omni (max 3 per match)".into());
            }
            "king's squire" => {
                let nm = equip_idx.map(|i| self.state.characters[i].name.clone()).unwrap_or_default();
                out.push(format!("King's Squire equipaggiato su {nm}: +1 DMG; prossimo Talent/Elemental Skill costa 2 dadi in meno"));
                self.state.flags.king_squire_discount = 2;
            }
            "skyward harp" => {
                let nm = equip_idx.map(|i| self.state.characters[i].name.clone()).unwrap_or_default();
                out.push(format!("Skyward Harp equipaggiato su {nm}: +1 DMG; Normal Attack +1 DMG (1/round)"));
            }
            "night realm's gift: crests and troughs" => {
                out.push("Night Realm's Gift: Crests and Troughs equipaggiato su Mualani (switch-in: trigger End Phase di un summon, 1/round)".into());
            }
            "night realm's gift: heart of unity" => {
                out.push("Night Realm's Gift: Heart of Unity equipaggiato su Kachina (dopo Turbo Twirly/Let It Rip pesca 1, 1/round)".into());
            }
            "genius's upgrade technique" => {
                let items: Vec<&CardDef> = self.data.cards.values().filter(|c| c.category == "Item").collect();
                if !items.is_empty() {
                    let item = items[rand::thread_rng().gen_range(0..items.len())].clone();
                    self.add_hand_id_generated(&item.id, 0);
                    out.push(format!("creato Item: {}", item.name));
                }
                // Empowerment to the 2 highest current dice-cost hand cards that are not already Empowered
                let mut scored: Vec<(usize, i32)> = self.state.hand.iter().enumerate().filter(|(_, e)| e.emp == 0).map(|(i, e)| {
                    let cost = self.card_inst(e).map(|c| Game::cost_dice_total(&self.effective_cost(c, e))).unwrap_or(0);
                    (i, cost)
                }).collect();
                scored.sort_by(|a, b| b.1.cmp(&a.1));
                for (i, _) in scored.into_iter().take(2) { self.state.hand[i].emp += 1; }
                out.push("Empowerment su 2 carte in mano".into());
            }
            "cleaning time" => {
                let has_cr = self.state.hand.iter().any(|e| e.cr > 0);
                let has_emp = self.state.hand.iter().any(|e| e.emp > 0);
                let has_cond = self.state.hand.iter().any(|e| e.cond > 0);
                let types = ((if has_cr { 1 } else { 0 }) + (if has_emp { 1 } else { 0 }) + (if has_cond { 1 } else { 0 })).min(2);
                let mut pool: Vec<&str> = BASIC_ELEMENTS.to_vec();
                pool.shuffle(&mut rand::thread_rng());
                for d in pool.into_iter().take(types) { self.add_dice_action(d); }
                out.push(format!("creati {types} dadi (status in mano: CR={}, Emp={}, Conductive={})", has_cr, has_emp, has_cond));
            }
            "toast" | "feasting in a shared toast" => { self.state.pending_feast += 1; out.push("Prossimo round: +2 dadi, +2 carte".into()); }
            "moon and homeland" => {
                self.state.moon_homeland_pending = true;
                out.push("La prossima carta giocata sarà copiata il prossimo round".into());
            }
            "moon and homeland (copy)" => {}
            "tada!" => {
                let a = self.state.active;
                let mut res = vec![];
                self.damage_friendly_character(a, 1, &mut res);
                out.extend(res);
                self.state.flags.tada_extra_draws += 1;
                out.push("Tada!: 1 Physical all'attivo; a fine round pesca 1".into());
            }
            "all reprisals and arrears, mine to bear" => {
                let ti = equip_idx.unwrap_or(self.char_idx_by_name("Arlecchino").unwrap_or(self.state.active));
                let cur = self.state.characters[ti].statuses.get("bond_of_life").copied().unwrap_or(0);
                self.state.characters[ti].statuses.insert("bond_of_life".into(), cur + 3);
                out.push(format!("All Reprisals and Arrears: Bond of Life +3 (ora {}) su {}", cur + 3, self.state.characters[ti].name));
            }
            "vortex vanquisher" => { out.push("Vortex Vanquisher equipaggiato: +1 DMG; con Shield attivo +1 DMG; dopo Elemental Skill +1 Shield (1/round)".into()); }
            "tenacity of the millelith" => { out.push("Tenacity of the Millelith equipaggiato: 2 Shield a inizio Action Phase; dopo danno dell'attivo crea 1 dado del suo elemento (1/round)".into()); }
            "opera epiclese" => {
                self.trigger_opera_epiclese();
                out.push("Opera Epiclese in campo (usage 3): 1 dado dell'attivo prima dell'azione (1/round)".into());
            }
            "art of sleepy meditation" => {
                let techs: Vec<String> = self.data.cards.values().filter(|c| c.is_action() && (c.type_line.contains("Technique") || c.tags.iter().any(|t| t == "Technique"))).map(|c| c.id.clone()).collect();
                if !techs.is_empty() {
                    let id = techs[rand::thread_rng().gen_range(0..techs.len())].clone();
                    let nm = self.data.card(&id).map(|c| c.name.clone()).unwrap_or_default();
                    if self.state.hand.len() < 10 { self.state.hand.push(CardInst { id, cr: 0, emp: 0, cond: 0 }); }
                    out.push(format!("Art of Sleepy Meditation: creato {nm} (prossima carta non iniziale -2 dadi)"));
                }
                self.state.flags.sleepy_discount = 2;
            }
            "lotus flower crisp" => {
                let a = equip_idx.unwrap_or(self.state.active);
                self.state.characters[a].statuses.insert("lotus_crisp".into(), 1);
                self.state.characters[a].statuses.insert("satiated".into(), 1);
                out.push(format!("Lotus Flower Crisp su {}: prossimo danno ricevuto -3", self.state.characters[a].name));
            }
            "rhythm of the great dream" => {
                self.state.flags.next_weapon_artifact_discount += 1;
                out.push("Prossima Weapon/Artifact costa 1 in meno".into());
            }
            "katheryne" => { out.push("Katheryne in campo: cambio Fast Action (effetto solo azione)".into()); }
            "knights of favonius library" => { out.push("Libreria in campo: reroll extra (usa il tasto dado per modificare)".into()); }
            "tideseal stone" => { out.push("Tideseal Stone in campo".into()); }
            "treasure-seeking seelie" => { out.push("Treasure-Seeking Seelie in campo: +1 Clue dopo ogni skill (3 → pesca 3 e scartala)".into()); }
            "parametric transformer" => { out.push("Parametric Transformer in campo: +1 progresso quando una skill infligge danno elementale (3 → 3 dadi base diversi e scartala)".into()); }
            "nre" => {
                let d = self.draw_food_event(1);
                out.push(format!("NRE: pesca Food Event ({})", if d.is_empty() { "nessuno".into() } else { d.join(", ") }));
            }
            "red feather fan" => { out.push("Red Feather Fan in campo: dopo un cambio, +1 Efficient Switch e +1 Agile Switch (1/round)".into()); }
            "seed dispensary" => { out.push("Seed Dispensary in campo: supporto costo>=2 costa 1 dado in meno (1/round, usi 2)".into()); }
            "memento lens" => { out.push("Memento Lens in campo: carta Weapon/Artifact/Location/Companion già giocata costa 2 in meno (1/round, usi 2)".into()); }
            "lumenstone adjuvant" => { out.push("Lumenstone Adjuvant in campo: alla 3ª Action Card nel round pesca 1 + 1 Omni (1/round, usi 3)".into()); }
            "kusava" => { out.push("Kusava in campo: Action Phase inizio scarta fino a 2 carte costo più alto → Memorie; skill senza carte giocate nel round costa 1 in meno".into()); }
            "chang the ninth" => { out.push("Chang in campo".into()); }
            "in every house a stove" => {
                if self.state.round <= 1 {
                    let n = if self.state.starting_talent_distinct >= 4 { 2 } else if self.state.starting_talent_distinct >= 2 { 1 } else { 0 };
                    let d = self.draw_talent(n as usize);
                    out.push(format!("pesca {} Talent ({})", d.len(), d.join(", ")));
                } else {
                    let n = (self.state.round - 1).min(4) as usize;
                    draw_n(self, n, &mut out);
                }
            }
            "fruit of fulfillment" => {
                let d = self.draw_entries(2, None);
                out.push(format!("Fruit of Fulfillment: pesca 2 ({})", d.join(", ")));
            }
            "where is the unseen razor?" => {
                let mut returned = None;
                for ti in 0..self.state.characters.len() {
                    if let Some(wid) = self.state.characters[ti].equipment.weapon.take() {
                        returned = Some(wid);
                        break;
                    }
                }
                if let Some(wid) = returned {
                    let wname = self.data.card(&wid).map(|c| c.name.clone()).unwrap_or_default();
                    self.state.hand.push(CardInst { id: wid, cr: 0, emp: 0, cond: 0 });
                    self.state.flags.unseen_razor_discount += 1;
                    out.push(format!("Where Is the Unseen Razor?: {} in mano, prossima arma -2 dadi", wname));
                } else {
                    out.push("Where Is the Unseen Razor?: nessuna arma equipaggiata".into());
                }
            }
            "lost legacies in the sand" => {
                let option = self.card_option_choice.take().unwrap_or(1);
                if option == 0 {
                    if self.state.duel_mode {
                        self.state.pending_enemy_hand_bottom += 1;
                        out.push("Opzione A: carta avversaria di costo più alto in fondo al mazzo".into());
                    } else {
                        out.push("Opzione A: nessuna mano avversaria disponibile in questa modalità".into());
                    }
                } else {
                    // Option B: bottom all hand, draw hand_count + 1
                    let n = self.state.hand.len();
                    let taken = std::mem::take(&mut self.state.hand);
                    for e in taken.into_iter().rev() { self.state.deck.insert(0, e); }
                    let d = self.draw_entries(n + 1, None);
                    out.push(format!("Opzione B: rimesse {n} carte in fondo, pesca {}", d.len()));
                }
            }
            "covenant of rock" => {
                let mut pool: Vec<&str> = BASIC_ELEMENTS.to_vec();
                pool.shuffle(&mut rand::thread_rng());
                let picked: Vec<String> = pool.into_iter().take(2).map(|x| x.to_string()).collect();
                for d in &picked { self.add_dice_action(d); }
                out.push(format!("creati 2 dadi diversi: {}", picked.join(", ")));
            }
            "calx's arts" => {
                let mut moved = 0;
                for i in 0..self.state.characters.len() {
                    if i != self.state.active && self.state.characters[i].energy > 0 && moved < 2 {
                        self.state.characters[i].energy -= 1;
                        self.state.characters[self.state.active].energy = (self.state.characters[self.state.active].energy + 1).min(self.state.characters[self.state.active].max_energy);
                        moved += 1;
                    }
                }
                out.push(format!("trasferita {moved} Energy all'attivo"));
            }
            "ultimate surfing buddy!" => {
                if self.state.player_summons.len() + self.state.enemy_summons.len() < 2 {
                    out.push("Servono almeno 2 summon sul campo".into());
                } else {
                    let mut rng = rand::thread_rng();
                    let mut results = vec![];
                    if !self.state.player_summons.is_empty() {
                        let i = rng.gen_range(0..self.state.player_summons.len());
                        let uid = self.state.player_summons[i].uid;
                        self.trigger_summon_uid(uid, &mut results);
                    }
                    if !self.state.enemy_summons.is_empty() {
                        let i = rng.gen_range(0..self.state.enemy_summons.len());
                        if self.state.enemy_summons[i].kind == "enemy_toy" || self.state.enemy_summons[i].kind == "toyguard" {
                            let a = self.state.active;
                            let mut po = vec![];
                            self.damage_friendly_character(a, 1, &mut po);
                            results.push(format!("Toy Guard nemico colpisce {}: {}", self.state.characters[a].name, po.join("; ")));
                            self.state.enemy_summons[i].usage -= 1;
                            if self.state.enemy_summons[i].usage <= 0 { self.state.enemy_summons.remove(i); }
                        } else {
                            self.state.enemy_summons[i].usage -= 1;
                            if self.state.enemy_summons[i].usage <= 0 { self.state.enemy_summons.remove(i); }
                        }
                    }
                    out.push(format!("Surfing Buddy: {}", results.join("; ")));
                }
            }
            "silver capybara" => { self.add_summon("silver", "Silver Capybara", 2); out.push("Silver Capybara evocato".into()); }
            "lumi unleashes an impressive strike!" => {
                if self.state.player_summons.iter().any(|s| s.kind == "lumi_super" || s.kind == "lumi_standard") {
                    out.push("Lumi è già sul campo".into());
                } else { self.add_summon("lumi_super", "Lumi: Super Power Form", 1); out.push("Lumi Super evocato".into()); }
            }
            "lumi unleashes a super-duper impressive strike!" => {
                self.damage_enemy(3, "Geo", DmgSource::Effect, DamageOpts::effect());
                self.add_summon("lumi_standard", "Lumi: Standard Power Form", 1);
                out.push("3 Geo DMG + Lumi Standard evocato".into());
            }
            "friendly companion" => {
                let chosen = self.card_option_choice.take();
                let best = chosen.filter(|&i| i < self.state.player_summons.len() && self.state.player_summons[i].usage > 0).or_else(|| (0..self.state.player_summons.len()).filter(|&i| self.state.player_summons[i].usage > 0).max_by_key(|&i| {
                    let s = &self.state.player_summons[i];
                    match s.kind.as_str() {
                        "fierce" => 1000,
                        "fell" => 900 + s.dmg_stacks * 80,
                        "salon" => 700,
                        "moondrift" => 600 + s.extra_dmg * 80,
                        "lumi_super" => 650,
                        "lumi_standard" => 600,
                        "piercing_iceridge" => 550,
                        k if k.starts_with("half_tulpa") => 500,
                        "toyguard" | "toy_guard" => 450,
                        "silver" => 10,
                        _ => 300,
                    }
                }));
                if let Some(pos) = best {
                    let uid = self.state.player_summons[pos].uid;
                    let nm = self.state.player_summons[pos].name.clone();
                    self.state.player_summons[pos].usage += 1;
                    let mut results = vec![];
                    self.trigger_summon_uid(uid, &mut results);
                    out.push(format!("Friendly Companion su {nm}: {}", results.join("; ")));
                } else { out.push("Nessun summon da estendere".into()); }
            }
            "fierce companion" => { self.add_summon("fierce", "Fierce Companion", 1); out.push("Fierce Companion evocato".into()); }
            "moondrift harmony" => {
                if let Some(pos) = self.state.player_summons.iter().position(|s| s.kind == "moondrift") {
                    self.state.player_summons[pos].extra_dmg += 1;
                    let eff = 1 + self.state.player_summons[pos].extra_dmg;
                    if eff >= 3 {
                        let uid = self.state.player_summons[pos].uid;
                        self.state.player_summons[pos].extra_dmg = 0;
                        let d = self.damage_enemy(3, "Geo", DmgSource::Summon(uid), DamageOpts::summon());
                        out.push(format!("Moondrift effetto 3 → {d} Geo immediati, effetto reset a 1"));
                    } else {
                        out.push(format!("Moondrift potenziato (effetto {eff})"));
                    }
                } else { self.add_summon("moondrift", "Moondrift", 2); out.push("Moondrift evocato".into()); }
            }
            "aedon" => { self.damage_enemy(1, "Geo", DmgSource::Effect, DamageOpts::effect()); out.push("1 Geo DMG".into()); }
            "purr-loined treasure flask" => {
                self.damage_enemy(2, "Anemo", DmgSource::Effect, DamageOpts::effect());
                self.damage_enemy(1, "Anemo", DmgSource::Effect, DamageOpts::effect());
                out.push("2 Anemo + 1 Anemo".into());
            }
            "seats sacred and secular" => {
                if let Some(fi) = self.char_idx_by_name("Furina") {
                    let cur = self.state.characters[fi].statuses.get("pneuma").copied().unwrap_or(0);
                    let now = if cur > 0 { 0 } else { 1 };
                    self.state.characters[fi].statuses.insert("pneuma".into(), now);
                    // Also switch the form of an existing Salon Members / Singer of Many Waters summon.
                    for su in self.state.player_summons.iter_mut() {
                        if now > 0 && su.kind == "salon" {
                            su.kind = "singer".into(); su.name = "Singer of Many Waters".into();
                        } else if now == 0 && su.kind == "singer" {
                            su.kind = "salon".into(); su.name = "Salon Members".into();
                        }
                    }
                    out.push(if now > 0 { "Furina → Pneuma (salon → singer)".into() } else { "Furina → Ousia (singer → salon)".into() });
                }
            }
            "flamestrider: full throttle" => {
                self.state.flags.next_round_omni += 2;
                out.push("Prossimo Action Phase: +2 dadi Omni".into());
            }
            "toy guard" => { self.add_summon("toyguard", "Toy Guard", 2); out.push("Toy Guard evocato".into()); }
            "windbound execution" => {
                let option = self.card_option_choice.take();
                if let Some(vi) = self.char_idx_by_name("Varka") {
                    if self.state.characters[vi].hp > 0 {
                        let azure = match option {
                            Some(0) => false,
                            Some(1) => true,
                            _ => self.in_team("Columbina") && self.state.enemy.aura.as_deref().map(|a| a.contains("Electro")).unwrap_or(false),
                        };
                        out.extend(self.apply_windbound_execution_choice(vi, azure));
                    }
                }
            }
            _ => {
                // Generic fallback parser
                let eff = card.effect.replace('\n', " ");
                if let Some(dmg) = parse_first_number_after(&eff, "Deals ").or_else(|| parse_first_number_after(&eff, "Deal ")) {
                    if let Some(el) = detect_element(&eff) {
                        if eff.to_lowercase().contains("dmg") {
                            self.damage_enemy(dmg, &el, DmgSource::Effect, DamageOpts::effect());
                            out.push(format!("{dmg} {el} DMG"));
                        }
                    }
                }
                if let Some(n) = parse_first_number_after(&eff, "Draw ") {
                    draw_n(self, n as usize, &mut out);
                }
                if let Some(n) = parse_first_number_after(&eff, "heal") {
                    if eff.to_lowercase().contains("hp") {
                        for ch in self.state.characters.iter_mut() { ch.hp = (ch.hp + n).min(ch.max_hp); }
                        out.push(format!("cura {n} HP"));
                    }
                }
                if out.is_empty() { out.push(format!("effetto non automatizzato: {}", card.effect)); }
            }
        }
        out
    }

    fn add_dice_raw_one(&mut self, el: &str) {
        self.add_dice_action(el);
    }

    pub fn guoba_attack_effect(&mut self, from_crossfire: bool) -> Vec<String> {
        let mut out = vec![];
        self.add_summon("guoba", "Guoba", 2);
        out.push("Guoba evocato (End Phase 2 Pyro, usage 2)".into());
        let has_crossfire = self.char_idx_by_name("Xiangling").map(|i| {
            self.state.characters[i].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Crossfire").unwrap_or(false))
        }).unwrap_or(false);
        if has_crossfire && !from_crossfire {
            self.damage_enemy(1, "Pyro", DmgSource::Effect, DamageOpts::effect());
            out.push("Crossfire: +1 Pyro DMG".into());
        }
        out
    }
    pub fn varka_infused_element(&self, idx: usize) -> Option<String> {
        let st = &self.state.characters.get(idx)?.statuses;
        for el in ["Pyro","Hydro","Electro","Cryo"] {
            if st.get(&format!("varka_infusion_{}", el.to_lowercase())).copied().unwrap_or(0) > 0 { return Some(el.to_string()); }
        }
        None
    }
    pub fn varka_windbound_execution(&mut self, active: usize) -> Vec<String> {
        let mut out = vec![];
        let d = self.damage_enemy(1, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
        self.state.characters[active].statuses.insert("sturm_und_drang".into(), 2);
        if !self.state.characters[active].statuses.contains_key("sturm_na_count") {
            self.state.characters[active].statuses.insert("sturm_na_count".into(), 0);
        }
        let chosen = self.varka_apply_infusion_from_team(active);
        if let Some(el) = chosen {
            out.push(format!("{d} Anemo DMG · Sturm und Drang · Infusione {el}"));
        } else {
            out.push(format!("{d} Anemo DMG · Sturm und Drang"));
        }
        out
    }

    pub fn eternal_tides_effect(&mut self) -> Vec<String> {
        let mut out = vec![];
        self.damage_enemy(1, "Hydro", DmgSource::Effect, DamageOpts::effect());
        self.add_effect("gravity", "Gravity Ripple", 2);
        out.push("1 Hydro DMG + Gravity Ripple (effetto, 1 Hydro End Phase, usage 2)".into());
        out
    }
    pub fn jumpy_dumpty_effect(&mut self, bonus: i32) -> Vec<String> {
        self.damage_enemy(3 + bonus, "Pyro", DmgSource::Effect, DamageOpts::effect());
        if let Some(ki) = self.char_idx_by_name("Klee") {
            let extra = if self.state.characters[ki].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Pounding Surprise").unwrap_or(false)) { 1 } else { 0 };
            *self.state.characters[ki].statuses.entry("explosive_spark".into()).or_insert(0) += 1 + extra;
        }
        vec![format!("{} Pyro DMG + Explosive Spark", 3 + bonus)]
    }

    pub fn after_capture_token(&mut self) -> Vec<String> {
        let mut out = vec![];
        if self.state.enemy_summons.is_empty() { return out; }
        let i = rand::thread_rng().gen_range(0..self.state.enemy_summons.len());
        let kind = self.state.enemy_summons[i].kind.clone();
        let is_rare = kind == "rare" || self.state.enemy_summons[i].name == "Rare-Colored Capybara";
        let ename = self.state.enemy_summons[i].name.clone();
        let old_usage = self.state.enemy_summons[i].usage;
        self.state.enemy_summons[i].usage -= 1;
        let new_usage = self.state.enemy_summons[i].usage;
        if new_usage <= 0 { self.state.enemy_summons.remove(i); }
        let token_name = if is_rare { "Silver Capybara" } else if old_usage >= 2 { "Friendly Companion" } else { "Fierce Companion" };
        if let Some(tid) = self.data.card_id_by_name(token_name) {
            self.add_hand_id_generated(&tid, 0);
            out.push(format!("Capture su {ename} → {token_name} in mano"));
        }
        out
    }

    pub fn capture_protocol_effect(&mut self) -> Vec<String> {
        let mut out = vec![];
        self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: self.char_idx_by_name("Linnea").unwrap_or(self.state.active), normal: true }, DamageOpts::character(true));
        out.push("2 Physical DMG (Capture Protocol)".into());
        // energy gain for free immediate use
        if let Some(li) = self.char_idx_by_name("Linnea") {
            let ch = &mut self.state.characters[li];
            if ch.energy < ch.max_energy { ch.energy += 1; }
        }
        if self.ma_equipped_on_linnea() {
            out.extend(self.after_capture_token());
        }
        // Flowing rings? after normal attack triggers only via normal skill use; free immediate use counts as skill use? trigger simple draw if rings
        let li = self.char_idx_by_name("Linnea");
        if let Some(li) = li {
            let rings = self.state.characters[li].equipment.artifact.as_deref().and_then(|id| self.data.card(id)).map(|c| c.name == "Flowing Rings").unwrap_or(false);
            let used = self.state.characters[li].statuses.get("flowing_used").copied().unwrap_or(0) > 0;
            if rings && !used {
                self.state.characters[li].statuses.insert("flowing_used".into(), 1);
                let d = self.draw_entries(1, None);
                out.push(format!("Flowing Rings pesca 1 ({})", d.join(", ")));
            }
        }
        out
    }

    pub fn lyney_prop_arrow_effect(&mut self, bonus: i32, gain_energy: bool) -> Vec<String> {
        let mut out = vec![];
        let Some(active) = self.char_idx_by_name("Lyney") else { return out; };
        let dmg = self.damage_enemy(2 + bonus, "Pyro", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
        out.push(format!("{dmg} Pyro DMG"));
        self.add_summon("grin_malkin_hat", "Grin-Malkin Hat", 1);
        let cur = self.state.characters[active].statuses.get("prop_surplus").copied().unwrap_or(0);
        self.state.characters[active].statuses.insert("prop_surplus".into(), (cur + 1).min(3));
        out.push(format!("Grin-Malkin Hat evocato; Prop Surplus {} -> {}", cur, (cur + 1).min(3)));
        if self.state.characters[active].hp >= 6 {
            self.state.characters[active].hp = (self.state.characters[active].hp - 1).max(0);
            out.push("1 Piercing a Lyney".into());
            let mut extra = vec![];
            self.on_character_took_damage(active, 1, &mut extra);
            out.extend(extra);
        }
        if gain_energy && self.state.characters[active].energy < self.state.characters[active].max_energy {
            self.state.characters[active].energy += 1;
        }
        out
    }

    pub fn apply_windbound_execution_choice(&mut self, varka_idx: usize, azure: bool) -> Vec<String> {
        let mut out = vec![];
        if azure {
            self.state.characters[varka_idx].statuses.insert("azure_devour_effect".into(), 1);
            out.push("Windbound Execution: scelto Azure Devour (prossimo round: -1 dado, switch Varka, infusione, 2x Azure Devour)".into());
        } else {
            self.state.characters[varka_idx].statuses.insert("four_winds_effect".into(), 1);
            out.push("Windbound Execution: scelto Four Winds' Ascension (prossimo round: -1 dado, switch Varka, 6 Anemo)".into());
        }
        out
    }

    // ---------- skill effects ----------
    pub fn apply_skill_effect(&mut self, card: &CardDef, skill: &SkillDef, bonus_damage: i32) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let name = card.name.as_str();
        let sk = skill.name.as_str();
        let active = self.state.active;
        match name {
            "Linnea" => match sk {
                "Capture Protocol" => {
                    self.damage_enemy(2 + bonus_damage, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{} Physical DMG", 2 + bonus_damage));
                    if self.ma_equipped_on_linnea() {
                        out.extend(self.after_capture_token());
                    }
                }
                "Countermeasure: Lumi's Battle Cry!" => {
                    let imp = self.data.card_id_by_name("Lumi Unleashes an Impressive Strike!");
                    let sup = self.data.card_id_by_name("Lumi Unleashes a Super-duper Impressive Strike!");
                    if let (Some(imp_id), Some(sup_id)) = (imp, sup) {
                        let imps: Vec<usize> = self.state.hand.iter().enumerate().filter(|(_, e)| e.id == imp_id).map(|(i, _)| i).collect();
                        if !imps.is_empty() {
                            let pos = imps[rand::thread_rng().gen_range(0..imps.len())];
                            self.state.hand[pos].id = sup_id;
                            out.push("Impressive Strike convertita in Super-duper".into());
                        } else {
                            self.add_hand_id_generated(&imp_id, 0);
                            out.push("Creata Lumi Unleashes an Impressive Strike! in mano".into());
                        }
                    }
                }
                "Memo: Survival Guide in Extreme Conditions" => {
                    self.damage_enemy(3 + bonus_damage, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    for i in 0..self.state.characters.len() {
                        if self.state.characters[i].hp > 0 {
                            self.heal_character_amount(i, 1, false, &mut out);
                        }
                    }
                    if let Some(imp_id) = self.data.card_id_by_name("Lumi Unleashes an Impressive Strike!") {
                        self.add_hand_id_generated(&imp_id, 0);
                    }
                    out.push("3 Geo DMG · cura tutti 1 · +Impressive Strike in mano".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Furina" => match sk {
                "Soloist's Solicitation" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                    if !self.state.flags.furina_seats_round {
                        let has_seats = self.state.hand.iter().any(|e| self.card_inst(e).map(|c| c.name == "Seats Sacred and Secular").unwrap_or(false));
                        if !has_seats {
                            if let Some(id) = self.data.card_id_by_name("Seats Sacred and Secular") {
                                self.add_hand_id_generated(&id, 0);
                                out.push("creata Seats Sacred and Secular in mano".into());
                                self.state.flags.furina_seats_round = true;
                            }
                        }
                    }
                }
                "Salon Solitaire" => {
                    let pneuma = self.state.characters[active].statuses.get("pneuma").copied().unwrap_or(0) > 0;
                    if pneuma {
                        self.add_summon("singer", "Singer of Many Waters", 2);
                        out.push("Singer of Many Waters evocato".into());
                    } else {
                        self.add_summon("salon", "Salon Members", 2);
                        out.push("Salon Members evocato (End Phase: 1 Hydro, extra with HP>=6 ally; usage 2/4)".into());
                    }
                }
                "Let the People Rejoice" => {
                    self.damage_enemy(2, "Hydro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.flags.revelry_duration = 2;
                    out.push("2 Hydro DMG + Universal Revelry (2 round, stacks on active damage/heal)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Jahoda" => match sk {
                "Strike While the Arrow's Hot" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                }
                "Savvy Strategy: Splitting the Spoils" => {
                    self.damage_enemy(2, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.agile_switch += 1;
                    let flask_ids: Vec<usize> = self.state.hand.iter().enumerate().filter(|(_, e)| self.card_inst(e).map(|c| c.name == "Purr-loined Treasure Flask").unwrap_or(false)).map(|(i, _)| i).collect();
                    let has_flask = !flask_ids.is_empty();
                    if !has_flask {
                        if let Some(fid) = self.data.card_id_by_name("Purr-loined Treasure Flask") {
                            self.add_hand_id_generated(&fid, 0);
                            out.push("2 Anemo DMG · creato Purr-loined Treasure Flask".into());
                        }
                    } else {
                        for i in flask_ids { self.state.hand[i].cr += 1; }
                        out.push("2 Anemo DMG · CR su tutti i Flask in mano".into());
                    }
                    // switch to next character (the skill's embedded switch is not a Switch action;
                    // the granted Agile Switch remains for the player's next manual switch)
                    let next = (self.state.active + 1) % self.state.characters.len();
                    self.state.active = next;
                    out.push(format!("Switch automatico → {}", self.state.characters[next].name));
                }
                "Hidden Aces: Seven Tools of the Hunter" => {
                    self.damage_enemy(3, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_effect("robots", "Purrsonal Coordinated Assistance Robots", 2);
                    out.push("3 Anemo DMG + Robots (End Phase 1 danno, cura 2, usage 2)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Albedo" => match sk {
                "Favonius Bladework - Weiss" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                }
                "Abiogenesis: Solar Isotoma" => {
                    self.add_summon("solar", "Solar Isotoma", 3);
                    out.push("Solar Isotoma evocato (1 Geo End Phase, usage 3)".into());
                }
                "Rite of Progeniture: Tectonic Tide" => {
                    let bonus = if self.state.player_summons.iter().any(|s| s.kind == "solar") { 2 } else { 0 };
                    self.damage_enemy(4 + bonus, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{} Geo DMG", 4 + bonus));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Mualani" => match sk {
                "Cooling Treatment" => {
                    self.damage_enemy(1 + bonus_damage, "Hydro", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{} Hydro DMG", 1 + bonus_damage));
                }
                "Surfshark Wavebreaker" => {
                    self.state.characters[active].nightsoul += 2;
                    self.state.characters[active].statuses.insert("mualani_nightsoul".into(), 1);
                    out.push("Mualani entra in Nightsoul (+2 Nightsoul)".into());
                }
                "Boomsharka-laka" => {
                    self.damage_enemy(2 + bonus_damage, "Hydro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("shark_missile", "Shark Missile", 2);
                    out.push(format!("{} Hydro DMG + Shark Missile (2 Hydro End Phase, usage 2)", 2 + bonus_damage));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Columbina" => match sk {
                "Moondew Cascade" => {
                    self.damage_enemy(1, "Hydro", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("1 Hydro DMG".into());
                    if self.state.flags.lunar_reactions >= 4 && !self.state.flags.columbina_normal_round {
                        let cr_idxs: Vec<usize> = self.state.hand.iter().enumerate().filter(|(_, e)| e.cr > 0).map(|(i, _)| i).collect();
                        if !cr_idxs.is_empty() {
                            let pos = cr_idxs[rand::thread_rng().gen_range(0..cr_idxs.len())];
                            let e = self.state.hand.remove(pos);
                            // Top of the Draw Pile is the end of the deck Vec (draw_entries pops from the end).
                            self.state.deck.push(e);
                            self.state.flags.columbina_normal_round = true;
                            self.damage_enemy(1, "Dendro", DmgSource::Effect, DamageOpts::effect());
                            out.push("Moondew: CR card top deck + 1 Dendro".into());
                        }
                    }
                }
                "Eternal Tides" => {
                    out.push("1 Hydro DMG".into());
                    out.extend(self.eternal_tides_effect());
                }
                "Moonlit Melancholy" => {
                    // Official order (gts columbina 12173): create Lunar Domain first, then deal 3 Hydro DMG,
                    // so its +2 applies to a Lunar-Charged triggered by this same hit.
                    self.add_effect("lunar_domain", "Lunar Domain", 3);
                    self.damage_enemy(3, "Hydro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push("Lunar Domain + 3 Hydro DMG".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Sethos" => match sk {
                "Royal Reed Archery" => {
                    let tw = self.state.characters[active].statuses.get("twilight_meditation").copied().unwrap_or(0) > 0;
                    let (dmg, el) = if tw { (3 + bonus_damage, "Electro") } else { (2 + bonus_damage, "Physical") };
                    let d = self.damage_enemy(dmg, el, DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{d} {el} DMG{}", if tw { " (Twilight Meditation)" } else { "" }));
                }
                "Ancient Rite: The Thundering Sands" => {
                    // Apply Electro to the opposing active character (non-damage application can trigger reactions).
                    let reacted = self.apply_element_no_damage("Electro");
                    let old = active;
                    self.state.characters[old].statuses.insert("thunder_convergence".into(), 1);
                    let n = self.state.characters.len();
                    let mut next = (old + 1) % n;
                    for off in 1..=n { let idx = (old + off) % n; if idx != old && self.state.characters[idx].hp > 0 { next = idx; break; } }
                    self.on_active_character_left(old);
                    if self.state.characters.get(old).map(|c| c.name == "Varka").unwrap_or(false) {
                        self.state.characters[old].statuses.remove("varka_prep_four_winds");
                        self.state.characters[old].statuses.remove("varka_prep_azure");
                    }
                    self.state.active = next;
                    out.push(format!("Applica Electro all'avversario{} · switch automatico → {} · Thunder Convergence",
                        reacted.map(|r| format!(" (reazione {r})")).unwrap_or_default(), self.state.characters[next].name));
                }
                "Secret Rite: Twilight Shadowpiercer" => {
                    let d = self.damage_enemy(3 + bonus_damage, "Electro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.characters[active].statuses.insert("twilight_meditation".into(), 2);
                    out.push(format!("{d} Electro DMG + Twilight Meditation (2 round)"));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Varka" => match sk {
                "Favonius Bladework: Dancing Radiance" => {
                    let infusion = self.varka_infused_element(active).unwrap_or_else(|| "Physical".into());
                    let d = self.damage_enemy(2 + bonus_damage, &infusion, DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{d} {infusion} DMG{}", if infusion != "Physical" { format!(" (Infusione {infusion})") } else { String::new() }));
                }
                "Windbound Execution" => {
                    out.extend(self.varka_windbound_execution(active));
                }
                "Four Winds' Ascension" => {
                    let d = self.damage_enemy(6, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{d} Anemo DMG (Four Winds' Ascension)"));
                }
                "Azure Devour" => {
                    let infusion = self.varka_infused_element(active).unwrap_or_else(|| "Physical".into());
                    let d = self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{d} {} DMG (Azure Devour)", infusion));
                }
                "Northwind Avatar" => {
                    let team_els: Vec<String> = self.state.characters.iter().map(|c| c.element.clone()).collect();
                    let mut chosen = "Anemo".to_string();
                    for p in ["Pyro","Hydro","Electro","Cryo"] { if team_els.iter().any(|e| e.eq_ignore_ascii_case(p)) { chosen = p.to_string(); break; } }
                    let d1 = self.damage_enemy(3 + bonus_damage, &chosen, DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    let d2 = self.damage_enemy(2, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{d1} {chosen} DMG + {d2} Anemo DMG"));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Fischl" => match sk {
                "Bolts of Downfall" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push("2 Physical DMG".into()); }
                "Nightrider" => { self.damage_enemy(1, "Electro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false)); self.add_summon("oz", "Oz", 2); out.push("1 Electro DMG + Oz (1 Electro End Phase, usage 2)".into()); }
                "Midnight Phantasmagoria" => { self.damage_enemy(4, "Electro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false)); out.push("4 Electro DMG".into()); }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Eula" => match sk {
                "Favonius Bladework - Edel" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push("2 Physical DMG".into()); }
                "Icetide Vortex" => {
                    let has_grim = self.state.characters[active].statuses.get("grimheart").copied().unwrap_or(0) > 0;
                    let mut bonus = bonus_damage;
                    if has_grim { bonus += 2; self.state.characters[active].statuses.insert("grimheart".into(), 0); }
                    self.damage_enemy(3 + bonus, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    if !has_grim { self.state.characters[active].statuses.insert("grimheart".into(), 1); }
                    out.push(format!("{} Cryo DMG{}", 3 + bonus, if has_grim { " (Grimheart +2)" } else { " + Grimheart" }));
                }
                "Glacial Illumination" => {
                    self.damage_enemy(2, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("lightfall", "Lightfall Sword", 1);
                    out.push("2 Cryo DMG + Lightfall Sword".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Freminet" => match sk {
                "Flowing Eddies" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push("2 Physical DMG".into()); }
                "Pressurized Floe" => { self.damage_enemy(2, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false)); self.state.characters[active].statuses.insert("pers_timer".into(), 1); out.push("2 Cryo DMG + Pers Timer".into()); }
                "Shadowhunter's Ambush" => { self.damage_enemy(4, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false)); self.state.characters[active].statuses.insert("subnautical".into(), 1); out.push("4 Cryo DMG + Subnautical Hunter Mode".into()); }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Dehya" => match sk {
                "Sandstorm Assault" => {
                    self.damage_enemy(2 + bonus_damage, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{} Physical DMG", 2 + bonus_damage));
                }
                "Molten Inferno" => {
                    let exists = self.state.player_summons.iter().any(|s| s.kind == "fiery_sanctum");
                    if exists {
                        self.damage_enemy(1 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                        out.push(format!("{} Pyro DMG (campo già presente)", 1 + bonus_damage));
                    }
                    self.add_summon("fiery_sanctum", "Fiery Sanctum Field", 3);
                    out.push("Fiery Sanctum Field evocato (usage 3, EP 1 Pyro)".into());
                }
                "Leonine Bite" => {
                    let dmg = self.damage_enemy(3 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.characters[active].statuses.insert("incineration_drive".into(), 1);
                    out.push(format!("{dmg} Pyro DMG + Incineration Drive preparata"));
                }
                "Incineration Drive" => {
                    self.state.characters[active].statuses.remove("incineration_drive");
                    let dmg = self.damage_enemy(3 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("Incineration Drive: {dmg} Pyro DMG"));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Arlecchino" => match sk {
                "Invitation to a Beheading" => {
                    let bond = self.state.characters[active].statuses.get("bond_of_life").copied().unwrap_or(0);
                    let elem = if bond > 0 { "Pyro" } else { "Physical" };
                    let enemy_bond = self.state.enemy_bond_of_life.min(3).max(0);
                    if enemy_bond > 0 { self.state.enemy_bond_of_life -= enemy_bond; }
                    let dmg = self.damage_enemy(2 + bonus_damage + enemy_bond, elem, DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{dmg} {elem} DMG{}{}", if bond > 0 { " (Bond of Life: Physical → Pyro)" } else { "" }, if enemy_bond > 0 { format!(" (+{enemy_bond} Bond of Life bersaglio)") } else { String::new() }));
                }
                "All Is Ash" => {
                    if let Some(pos) = self.state.enemy_effects.iter().position(|e| e.kind == "blooddebt_directive") {
                        self.state.enemy_effects[pos].usage = 3;
                    } else {
                        let uid = self.next_uid();
                        self.state.enemy_effects.push(EffectStatus { uid, kind: "blooddebt_directive".into(), name: "Blood-Debt Directive".into(), usage: 3 });
                    }
                    let dmg = self.damage_enemy(2 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{dmg} Pyro DMG + Blood-Debt Directive (3 usi)"));
                }
                "Balemoon Rising" => {
                    let dmg = self.damage_enemy(4 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    let stacks = self.state.characters[active].statuses.remove("bond_of_life").unwrap_or(0);
                    let ch = &mut self.state.characters[active];
                    ch.hp = (ch.hp + stacks).min(ch.max_hp);
                    out.push(format!("{dmg} Pyro DMG; rimossi {stacks} Bond of Life, cura {stacks} HP"));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Lyney" => match sk {
                "Card Force Translocation" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                }
                "Prop Arrow" => {
                    out.extend(self.lyney_prop_arrow_effect(bonus_damage, false));
                }
                "Bewildering Lights" => {
                    let stacks = self.state.characters[active].statuses.get("prop_surplus").copied().unwrap_or(0);
                    let dmg = self.damage_enemy(3 + bonus_damage + stacks, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    if stacks > 0 {
                        let ch = &mut self.state.characters[active];
                        ch.hp = (ch.hp + stacks).min(ch.max_hp);
                        ch.statuses.remove("prop_surplus");
                    }
                    out.push(format!("{dmg} Pyro DMG (+{stacks} Prop Surplus); cura {stacks} HP"));
                }
                "Wondrous Trick: Miracle Parade" => {
                    let dmg = self.damage_enemy(3 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("grin_malkin_hat", "Grin-Malkin Hat", 1);
                    let cur = self.state.characters[active].statuses.get("prop_surplus").copied().unwrap_or(0);
                    self.state.characters[active].statuses.insert("prop_surplus".into(), (cur + 1).min(3));
                    out.push(format!("{dmg} Pyro DMG + Grin-Malkin Hat + Prop Surplus {}", (cur + 1).min(3)));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Escoffier" => match sk {
                "Kitchen Skills" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                }
                "Low-Temperature Cooking" => {
                    let dmg = self.damage_enemy(1, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("cooking_mek_cold", "Cooking Mek: Cold Storage Mode", 2);
                    out.push(format!("{dmg} Cryo DMG + Cooking Mek: Cold Storage Mode (2 usage, EP 1 Cryo)"));
                }
                "Scoring Cuts" => {
                    let dmg = self.damage_enemy(1, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    for ch in self.state.characters.iter_mut() { ch.hp = (ch.hp + 2).min(ch.max_hp); }
                    out.push(format!("{dmg} Cryo DMG + cura tutti 2 HP"));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Cryo Hypostasis" => match sk {
                "Icespike Shot" => {
                    self.damage_enemy(1 + bonus_damage, "Cryo", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{} Cryo DMG", 1 + bonus_damage));
                }
                "Ice Ring Waltz" => {
                    self.damage_enemy(3 + bonus_damage, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.characters[active].statuses.insert("overwhelming_ice".into(), 1);
                    out.push(format!("{} Cryo DMG + Overwhelming Ice", 3 + bonus_damage));
                }
                "Plunging Ice Shards" => {
                    self.damage_enemy(2 + bonus_damage, "Cryo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("piercing_iceridge", "Piercing Iceridge", 2);
                    out.push(format!("{} Cryo DMG + Piercing Iceridge (2 Cryo End Phase)", 2 + bonus_damage));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Hydro Tulpa" => match sk {
                "Savage Swell" => { self.damage_enemy(1 + bonus_damage, "Hydro", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push(format!("{} Hydro DMG", 1 + bonus_damage)); }
                "Storm Surge" => {
                    self.damage_enemy(2 + bonus_damage, "Hydro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{} Hydro DMG + 1 Piercing a se stesso", 2 + bonus_damage));
                    if self.state.characters[active].hp >= 2 {
                        let mut po = vec![];
                        self.damage_friendly_piercing(active, 1, &mut po);
                        out.extend(po);
                    }
                    let mut results = vec![];
                    let uids: Vec<u64> = self.state.player_summons.iter().map(|s| s.uid).collect();
                    if !uids.is_empty() {
                        let uid = uids[rand::thread_rng().gen_range(0..uids.len())];
                        if self.state.player_summons.iter().any(|s| s.uid == uid && s.usage > 0) { self.trigger_summon_uid(uid, &mut results); }
                    }
                    if !results.is_empty() { out.push(format!("trigger summon: {}", results.join("; "))); }
                }
                "Thundering Tide" => {
                    self.damage_enemy(4 + bonus_damage, "Hydro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("{} Hydro DMG + trigger tutti i summon", 4 + bonus_damage));
                    let mut results = vec![];
                    let uids: Vec<u64> = self.state.player_summons.iter().map(|s| s.uid).collect();
                    for uid in uids { if self.state.player_summons.iter().any(|s| s.uid == uid && s.usage > 0) { self.trigger_summon_uid(uid, &mut results); } }
                    if !results.is_empty() { out.push(format!("trigger tutti i summon: {}", results.join("; "))); }
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Mavuika" => match sk {
                "Flames Weave Life" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); self.state.characters[active].fighting_spirit += 1; out.push("2 Physical DMG (+1 Fighting Spirit)".into()); }
                "The Named Moment" => {
                    self.state.characters[active].nightsoul += 2;
                    if let Some(id) = self.data.card_id_by_name("Flamestrider: Full Throttle") { self.add_hand_id_generated(&id, 0); }
                    out.push("Enters Nightsoul's Blessing (+2 Nightsoul) + Flamestrider: Full Throttle in mano".into());
                }
                "Hour of Burning Skies" => {
                    let fs = self.state.characters[active].fighting_spirit;
                    if fs < 3 { out.push(format!("Fighting Spirit insufficiente ({fs}/3)")); }
                    else {
                        let dmg = fs.max(1);
                        self.damage_enemy(dmg, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                        self.state.characters[active].fighting_spirit = 0;
                        self.state.characters[active].nightsoul += 1;
                        if fs >= 6 { self.state.characters[active].statuses.insert("crucible".into(), 1); }
                        out.push(format!("{dmg} Pyro DMG (Fighting Spirit consumato)"));
                    }
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Emperor of Fire and Iron" => match sk {
                "Shatterclamp Strike" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push("2 Physical DMG".into()); }
                "Buster Blaze" => {
                    let carapace = self.state.characters[active].carapace;
                    let bonus = if carapace >= 7 { 1 } else { 0 };
                    self.damage_enemy(1 + bonus, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.state.characters[active].carapace += 2;
                    out.push(format!("{} Pyro DMG; +2 Carapace (ora {})", 1 + bonus, self.state.characters[active].carapace));
                }
                "Battle-Line Detonation" => {
                    // Prepare Searing Blast for next round (resolved at start of next Action Phase if Emperor active)
                    self.state.characters[active].statuses.insert("searing_prepared".into(), 1);
                    out.push("Prepara Searing Blast (si risolve al prossimo Action Phase)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Amber" => match sk {
                "Sharpshooter" => {
                    self.damage_enemy(2 + bonus_damage, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{} Physical DMG", 2 + bonus_damage));
                    let has_talent = self.state.characters[active].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Bunny Triggered").unwrap_or(false));
                    if has_talent {
                        if let Some(pos) = self.state.player_summons.iter().position(|s| s.kind == "baron_bunny") {
                            self.state.player_summons.remove(pos);
                            let d = self.damage_enemy(4, "Pyro", DmgSource::Effect, DamageOpts::effect());
                            out.push(format!("Bunny Triggered: Baron Bunny esplode ({d} Pyro DMG)"));
                        }
                    }
                }
                "Explosive Puppet" => {
                    self.add_summon("baron_bunny", "Baron Bunny", 1);
                    out.push("Baron Bunny evocato".into());
                }
                "Fiery Rain" => {
                    self.damage_enemy(2 + bonus_damage, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push("2 Pyro DMG (+2 Piercing ai standby non rilevante sul dummy)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Xiangling" => match sk {
                "Dough-Fu" => { self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push("2 Physical DMG".into()); }
                "Guoba Attack" => {
                    out.extend(self.guoba_attack_effect(false));
                }
                "Pyronado" => {
                    self.damage_enemy(3, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_summon("pyronado", "Pyronado", 2);
                    out.push("3 Pyro DMG + Pyronado (2 Pyro after Skill, usage 2)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Illuga" => match sk {
                "Oathkeeper's Spear" => { self.damage_enemy(2 + bonus_damage, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true)); out.push(format!("{} Physical DMG", 2 + bonus_damage)); }
                "Dawnbearing Songbird" => {
                    self.damage_enemy(3 + bonus_damage, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    if let Some(id) = self.data.card_id_by_name("Aedon") { self.add_hand_id_generated(&id, 0); }
                    out.push("3 Geo DMG + Aedon in mano".into());
                }
                "Shadowless Reflection" => {
                    self.damage_enemy(3 + bonus_damage, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_effect("nightingale", "Nightingale's Song", 3);
                    out.push("3 Geo DMG + Nightingale's Song (usage 3)".into());
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Kachina" => match sk {
                "Cragbiter" => {
                    self.damage_enemy(2, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push("2 Physical DMG".into());
                }
                "Go, Go Turbo Twirly!" => {
                    self.state.characters[active].equipment.technique = Some("token_turbo_twirly".into());
                    self.state.characters[active].statuses.insert("nightsoul_blessing".into(), 1);
                    self.state.characters[active].nightsoul = 2;
                    out.push("Turbo Twirly equipaggiata · Nightsoul's Blessing +2 Nightsoul points".into());
                }
                "Time to Get Serious!" => {
                    let dmg = self.damage_enemy(3, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_effect("turbo_drill_field", "Turbo Drill Field", 3);
                    out.push(format!("{dmg} Geo DMG + Turbo Drill Field (usage 3)"));
                }
                "Twirly Twirly Bam Bam" => {
                    if self.state.characters[active].nightsoul > 0 { self.state.characters[active].nightsoul -= 1; }
                    let has_field = self.turbo_field_active();
                    let (geo_base, pierce) = if has_field { (3, 2) } else { (2, 1) };
                    let dmg = self.damage_enemy(geo_base, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    out.push(format!("Twirly Twirly Bam Bam: {dmg} Geo DMG (+{pierce} Piercing standby ignorato dal dummy)"));
                    if has_field { self.consume_turbo_field_usage(); out.push("Turbo Drill Field usage -1".into()); }
                    out.push(format!("Nightsoul points rimasti: {}", self.state.characters[active].nightsoul));
                    self.passive_nightsoul_discard(active);
                    self.emit_turbo_twirly_triggered(&mut out);
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Golden Wolflord" => match sk {
                "Wolflord's Strike" => {
                    let dmg = self.damage_enemy(2 + bonus_damage, "Physical", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true));
                    out.push(format!("{dmg} Physical DMG"));
                }
                "Howling Riftcall" => { out.extend(self.wolflord_howling_riftcall(active, bonus_damage)); }
                "Golden Cankerbind" => {
                    let dmg = self.damage_enemy(3 + bonus_damage, "Geo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                    self.add_golden_corrosion(1);
                    out.push(format!("{dmg} Geo DMG + Golden Corrosion +1 (ora {}) [piercing standby ignorato dal dummy]", self.state.flags.golden_corrosion));
                }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            "Klee" => match sk {
                "Kaboom!" => { let dmg = 1 + bonus_damage; self.damage_enemy(dmg, "Pyro", DmgSource::Character { char_idx: active, normal: true }, DamageOpts::character(true) ); out.push(format!("{dmg} Pyro DMG")); }
                "Jumpy Dumpty" => { out.extend(self.jumpy_dumpty_effect(bonus_damage)); }
                "Sparks 'n' Splash" => { self.damage_enemy(3, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false)); out.push("3 Pyro DMG + Sparks 'n' Splash".into()); }
                _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
            },
            _ => { out.extend(self.generic_skill_effect(skill, bonus_damage)); }
        }
        out
    }

    pub fn wolflord_howling_riftcall(&mut self, char_idx: usize, bonus_damage: i32) -> Vec<String> {
        let mut out = vec![];
        let dmg = self.damage_enemy(2 + bonus_damage, "Geo", DmgSource::Character { char_idx, normal: false }, DamageOpts::character(false));
        self.add_golden_corrosion(2);
        self.add_summon("rifthound_skull", "Rifthound Skull", 2);
        out.push(format!("Howling Riftcall: {dmg} Geo DMG + Golden Corrosion +2 (ora {}) + Rifthound Skull", self.state.flags.golden_corrosion));
        out
    }
    pub fn generic_skill_effect(&mut self, skill: &SkillDef, bonus_damage: i32) -> Vec<String> {
        let mut out = vec![];
        let eff = skill.effect.replace('\n', " ");
        if let Some(dmg) = parse_first_number_after(&eff, "Deals ").or_else(|| parse_first_number_after(&eff, "Deal ")) {
            if let Some(el) = detect_element(&eff) {
                if eff.to_lowercase().contains("dmg") {
                    let normal = skill.kind.contains("Normal Attack");
                    let a = self.state.active;
                    self.damage_enemy(dmg + bonus_damage, &el, DmgSource::Character { char_idx: a, normal }, DamageOpts::character(normal));
                    out.push(format!("{} {} DMG", dmg + bonus_damage, el));
                }
            }
        } else if let Some(dmg) = parse_first_number_after(&eff, "Deal ") {
            let a = self.state.active;
            self.damage_enemy(dmg + bonus_damage, "Physical", DmgSource::Character { char_idx: a, normal: skill.kind.contains("Normal Attack") }, DamageOpts::character(skill.kind.contains("Normal Attack")));
            out.push(format!("{dmg} DMG"));
        } else {
            out.push(format!("skill non automatizzata: {}", skill.effect));
        }
        out
    }
}

fn parse_usage(effect: &str) -> Option<i32> {
    let lower = effect.to_lowercase();
    let idx = lower.find("usage(s):").or_else(|| lower.find("usage:"))?;
    parse_first_number_after(&effect[idx..], ":").or_else(|| parse_first_number_after(&effect[idx..], ")"))
}
fn parse_first_number_after(text: &str, kw: &str) -> Option<i32> {
    let idx = text.to_lowercase().find(&kw.to_lowercase())?;
    let rest = &text[idx + kw.len()..];
    let mut num = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() { num.push(ch); }
        else if !num.is_empty() { break; }
        else if ch == ' ' || ch == '\t' { continue; }
        else { break; }
    }
    num.parse().ok()
}
fn detect_element(text: &str) -> Option<String> {
    for el in ["Cryo","Hydro","Pyro","Electro","Anemo","Geo","Dendro"] {
        if text.contains(&format!("{el} DMG")) || text.contains(&format!("{} DMG", el.to_lowercase())) { return Some(el.to_string()); }
    }
    if text.contains("Physical DMG") { return Some("Physical".into()); }
    None
}


