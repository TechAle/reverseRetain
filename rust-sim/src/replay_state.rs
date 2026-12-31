// Stato del Replay integrato nel simulatore Rust (nessuna UI separata).
use crate::replay::{self, ExtractedLog, Mistake};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct BrowserEntry { pub name: String, pub is_dir: bool, pub path: PathBuf }

pub struct ReplayState {
    pub data: Option<Arc<ExtractedLog>>,
    pub match_key: String,
    pub step_pos: usize,
    pub reveal_opponent: bool,
    pub notes: HashMap<String, String>,
    pub notes_dirty: bool,
    pub path_input: String,
    pub error: Option<String>,
    pub show_browser: bool,
    pub browser_dir: PathBuf,
    pub browser_entries: Vec<BrowserEntry>,
    pub auto_play: bool,
    pub auto_next: f64,
    booted: bool,
}

fn notes_file_path() -> PathBuf {
    if let Ok(h) = std::env::var("HOME") { PathBuf::from(h).join(".gi-tcg-replay-notes.json") }
    else { PathBuf::from("gi-tcg-replay-notes.json") }
}
fn expand_tilde(p: &str) -> String {
    let p = p.trim().trim_matches('"').trim_matches('\'');
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(h) = std::env::var("HOME") { return PathBuf::from(h).join(rest).to_string_lossy().to_string(); }
    }
    p.to_string()
}
pub fn default_browser_dir() -> PathBuf {
    if let Ok(h) = std::env::var("HOME") {
        let d = PathBuf::from(&h).join("Downloads");
        if d.is_dir() { return d; }
        return PathBuf::from(h);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

impl ReplayState {
    pub fn new(initial: Option<String>) -> Self {
        let mut st = ReplayState {
            data: None, match_key: String::new(), step_pos: 0, reveal_opponent: false,
            notes: HashMap::new(), notes_dirty: false, path_input: String::new(), error: None,
            show_browser: false, browser_dir: default_browser_dir(), browser_entries: vec![],
            auto_play: false, auto_next: 0.0, booted: false,
        };
        if let Some(p) = initial {
            st.open_path(&p);
        }
        st
    }
    pub fn open_path(&mut self, path: &str) -> bool {
        self.booted = true;
        self.load_notes();
        self.load_path(path)
    }
    pub fn boot(&mut self) {
        if self.booted { return; }
        self.booted = true;
        self.load_notes();
        if let Some(path) = replay::find_latest_game_log() { self.load_path(&path); }
    }
    fn load_notes(&mut self) {
        if let Ok(s) = std::fs::read_to_string(notes_file_path()) {
            if let Ok(m) = serde_json::from_str::<HashMap<String, String>>(&s) { self.notes = m; }
        }
    }
    pub fn save_notes(&mut self) {
        if !self.notes_dirty { return; }
        if let Ok(s) = serde_json::to_string_pretty(&self.notes) { let _ = std::fs::write(notes_file_path(), s); }
        self.notes_dirty = false;
    }
    pub fn load_path(&mut self, path: &str) -> bool {
        let path = expand_tilde(path);
        if path.is_empty() { self.error = Some("Percorso vuoto".into()); return false; }
        match replay::extract_file(&path, None) {
            Ok(data) => {
                self.match_key = replay::match_key(&data);
                self.path_input = path;
                self.step_pos = data.steps.iter().position(|s| s.round >= 1 && s.phase == "action").unwrap_or(0);
                self.error = None;
                self.auto_play = false;
                self.data = Some(Arc::new(data));
                true
            }
            Err(e) => { self.error = Some(e); false }
        }
    }
    pub fn go_delta(&mut self, d: i64) {
        let len = self.data.as_ref().map(|d| d.steps.len()).unwrap_or(0);
        if len == 0 { return; }
        self.step_pos = (self.step_pos as i64 + d).clamp(0, len as i64 - 1) as usize;
    }
    pub fn go_step_index(&mut self, raw_idx: usize) {
        if let Some(data) = &self.data {
            if let Some(pos) = data.steps.iter().position(|s| s.index == raw_idx) { self.step_pos = pos; }
        }
    }
    pub fn jump_worst(&mut self) {
        if let Some(m) = self.data.as_ref().and_then(|d| d.mistakes.first()).cloned() { self.go_step_index(m.index); }
    }
    pub fn next_mistake(&mut self) {
        let Some(data) = &self.data else { return; };
        let Some(step) = data.steps.get(self.step_pos) else { return; };
        let mut list: Vec<&Mistake> = data.mistakes.iter().collect();
        list.sort_by_key(|m| m.index);
        if list.is_empty() { return; }
        let next = list.iter().find(|m| m.index > step.index).copied().unwrap_or(list[0]);
        self.go_step_index(next.index);
    }
    pub fn step_index(&self) -> Option<usize> {
        self.data.as_ref()?.steps.get(self.step_pos).map(|s| s.index)
    }
    pub fn note_key(&self) -> String {
        format!("{}|{}", self.match_key, self.step_index().unwrap_or(0))
    }
    pub fn browser_entries(&mut self, dir: &std::path::Path) {
        self.browser_dir = dir.to_path_buf();
        self.browser_entries.clear();
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut entries: Vec<BrowserEntry> = rd.flatten().filter_map(|e| {
                let p = e.path();
                let name = p.file_name()?.to_string_lossy().to_string();
                let is_dir = p.is_dir();
                let is_json = !is_dir && name.to_lowercase().ends_with(".json");
                if is_dir || is_json { Some(BrowserEntry { name, is_dir, path: p }) } else { None }
            }).collect();
            entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            self.browser_entries = entries;
        }
    }
}
