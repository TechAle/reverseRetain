//! Draft port of `packages/core/src/game/*` (piovium/genius-invokation).
#![allow(dead_code)]

pub mod action;
pub mod game;
pub mod player;
pub mod preview;

pub use action::{ActionInfo, ActionInfoBase};
pub use game::{
    create_initial_state, merge_game_config_with_default, CreateInitialStateConfig, DeckConfig,
    ErrorLevel, Game, GameOption, PartialGameConfig,
};
pub use player::{Player, PlayerConfig};
pub use preview::{modify_and_preview, ModifiedActionInfo, PreviewOptions};
