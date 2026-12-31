//! Port of `packages/core/src/runtime/reactive/attachment.ts`.
#![allow(dead_code)]

use super::base::{ReactiveKind, ReactiveStateBase};
use super::index::RxEntityState;
use crate::port::attachment::AttachmentDefinition;
use crate::port::draft::engine::contracts::{get_entity_by_id, EngineError};
use crate::port::draft::query::utils::{Expression, IQuery, IUnorderedQuery};
use crate::port::draft::runtime::skill_context::SkillContext;
use crate::port::entity::EntityArea;
use crate::port::state::AttachmentState;

/// `ReadonlyAttachment<Meta, Vars>` / `Attachment<Meta, Vars>`.
#[derive(Clone)]
pub struct Attachment {
    pub base: ReactiveStateBase,
}

impl Attachment {
    pub fn new(cx: &SkillContext, id: i64) -> Self {
        Self {
            base: ReactiveStateBase::new(cx.clone(), id, ReactiveKind::Attachment),
        }
    }

    pub fn from_base(base: ReactiveStateBase) -> Self {
        Self { base }
    }

    pub fn id(&self) -> i64 {
        self.base.id
    }

    pub fn skill_context(&self) -> &SkillContext {
        self.base.skill_context()
    }

    fn cx(&self) -> &SkillContext {
        self.base.skill_context()
    }

    pub fn latest(&self) -> Option<AttachmentState> {
        match get_entity_by_id(&self.cx().raw_state(), self.base.id).ok()? {
            crate::port::state::AnyState::Attachment(a) => Some(a),
            _ => None,
        }
    }

    pub fn definition(&self) -> Option<AttachmentDefinition> {
        self.latest().map(|a| a.definition)
    }

    pub fn area(&self) -> Result<EntityArea, EngineError> {
        self.base.area()
    }

    pub fn who(&self) -> Option<u8> {
        self.base.who()
    }

    pub fn is_mine(&self) -> bool {
        self.who() == Some(self.cx().self_who())
    }

    pub fn get_variable(&self, name: &str) -> Option<i32> {
        self.cx().get_variable_of(self.base.id, name)
    }

    pub fn set_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        self.cx().set_variable_of(self.base.id, name, value)
    }

    pub fn add_variable(&self, name: &str, delta: i32) -> Result<(), EngineError> {
        self.cx().add_variable_of(self.base.id, name, delta)
    }

    pub fn reset_usage_per_round(&self) -> Result<(), EngineError> {
        self.cx().reset_usage_per_round_of(self.base.id)
    }

    /// `master`: attachment host in `hands` / `pile`.
    pub fn master(&self) -> Option<RxEntityState> {
        match self.area().ok()? {
            EntityArea::Hands { card_id, .. } | EntityArea::Pile { card_id, .. } => Some(
                RxEntityState::Entity(super::entity::Entity::new(self.cx(), card_id as i64)),
            ),
            _ => None,
        }
    }

    /// `Attachment.dispose()` always throws in TS:
    /// "Attachment can not be disposed directly, for now".
    pub fn dispose(&self) -> Result<(), EngineError> {
        Err(EngineError::data(
            "Attachment can not be disposed directly, for now",
        ))
    }

    pub fn variables(&self) -> super::variable::ReactiveVariables {
        self.base.variables()
    }

    pub fn to_expression_unordered(&self) -> Expression {
        self.base.to_expression_unordered()
    }
}

impl IUnorderedQuery for Attachment {
    fn toExpressionUnordered(&self) -> Expression {
        self.to_expression_unordered()
    }
}

impl IQuery for Attachment {
    fn toExpression(&self) -> Expression {
        self.to_expression_unordered()
    }
}

pub type ReadonlyAttachment = Attachment;
pub type TypedAttachment = Attachment;
