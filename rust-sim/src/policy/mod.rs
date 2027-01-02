//! Headless policy engine: textual DSL -> compiled compact IR -> runner over Client.
pub mod parser;
pub mod runner;
pub use parser::compile_policy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp { Lt, Le, Gt, Ge, Eq, Ne }

#[derive(Clone, Debug)]
pub enum Metric {
    Round, HandSize, DeckSize, DiscardSize, TotalDice, DiceElement(String),
    SummonCount, EnemySummonCount, SupportCount, EnemySupportCount,
    SummonUsage(String),
    HandCount(String),
    LinneaTalentsFound,
    ActiveEnergy, ActiveHp, EnemyHp, FightingSpirit, BoarOmni, ActiveDice, CharHp(String), CharEnergy(String),
    AllyTotalHp, AllyLowestHp, AllyAlive, EnemyTotalHp, EnemyLowestHp, EnemyAlive,
}

#[derive(Clone, Debug)]
pub enum Pred {
    HandHas(String),
    CanPlay(String),
    CanPlayKeepSwitch(String),
    CanSkill(String),
    CanSkillKeepSwitch(String),
    CanSkillFor(String, String),
    CanSwitchCastTuned(String, String),
    ActiveIs(String),
    MaEquipped,
    MaDiscountAvailable,
    HasSummon(Option<String>),
    EnemyHasSummon(Option<String>),
    HasSupport(String),
    CanTune,
    CanTuneUseful,
    ArcaneUsed,
    LinneaHasRings,
    LinneaHasArtifact,
    AnyArtifactEquipped,
    AnyWeaponEquipped,
    ShadowEquipped,
    HasArtifact(String),
    ActiveStatus(String),
    HpGe(String, String),
    HpGeActive(String),
    HandHasCr,
    HandHasEmp,
    HandHasCostly,
    LyneyHasGladiator,
    DiceSameOffColor,
    CanSwitch,
    FreeSwitch,
    LyresongDiscount,
    EnemyAura(String),
    FellSummonLethal,
    FellDamageGe4,
    FellFriendlyLethal,
    FierceSummonLethal,
    FierceFriendlyLethal,
    NormalAttackLethal,
    Flag(usize),
}

#[derive(Clone, Debug)]
pub enum Expr {
    Const(i32),
    Metric(Metric),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum Cond {
    True,
    False,
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
    Cmp(Metric, CmpOp, Expr),
    Pred(Pred),
    StateEq(String),
}

#[derive(Clone, Debug)]
pub enum TargetSel { Best, Active, Name(String), Index(usize) }

#[derive(Clone, Debug)]
pub enum DieSel { Worst, Any, Element(String), Index(usize) }

#[derive(Clone, Debug)]
pub enum PolicyAction {
    Play { card_id: String, card_query: String, target: TargetSel },
    PlayCardTune { card_id: String, card_query: String, target: TargetSel, avoid: Vec<String> },
    Skill { query: String, index: Option<usize> },
    Switch { target: TargetSel },
    Tune { card: Option<String>, die: DieSel },
    TryPlay { card_id: String, card_query: String, safe: bool },
    EndRound,
    Goto(usize),
    SetFlag(usize, bool),
    SetState(String),
    Stop,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub cond: Cond,
    pub action: PolicyAction,
    pub goto: Option<usize>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub name: String,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug)]
pub struct PolicyProgram {
    pub name: String,
    pub deck_query: Option<String>,
    pub max_rounds: u32,
    pub max_actions_per_turn: usize,
    pub reset_flags_each_round: bool,
    pub initial_state: String,
    pub mulligan_keep_ids: Option<Vec<String>>,
    pub mulligan_keep_rules: Vec<(String, Cond)>,
    pub start_active: TargetSel,
    pub flag_names: Vec<String>,
    pub stages: Vec<Stage>,
    pub start_stage: usize,
}

impl PolicyProgram {
    pub fn stage_index(&self, name: &str) -> Option<usize> {
        self.stages.iter().position(|s| s.name.eq_ignore_ascii_case(name))
    }
    pub fn flag_index(&self, name: &str) -> Option<usize> {
        self.flag_names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }
}
