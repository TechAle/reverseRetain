//! Draft port of `packages/core/src/game/player.ts`
//! (piovium/genius-invokation).
#![allow(dead_code)]

use std::rc::Rc;

use super::super::io::{DefaultPlayerIO, PlayerIO, PlayerStatus};

/// `PlayerConfig` from `player.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerConfig {
    pub always_omni: bool,
    pub allow_tuning_any_dice: bool,
}

pub fn default_player_config() -> PlayerConfig {
    PlayerConfig {
        always_omni: false,
        allow_tuning_any_dice: false,
    }
}

/// `Player` class from `player.ts`.
pub struct Player {
    pub io: Rc<dyn PlayerIO>,
    pub config: PlayerConfig,
    status: PlayerStatus,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub fn new() -> Self {
        Self {
            io: Rc::new(DefaultPlayerIO),
            config: default_player_config(),
            status: PlayerStatus::Unspecified,
        }
    }

    pub fn with_io(io: Rc<dyn PlayerIO>) -> Self {
        Self {
            io,
            config: default_player_config(),
            status: PlayerStatus::Unspecified,
        }
    }

    /// `get status()` from `player.ts`.
    pub fn status(&self) -> PlayerStatus {
        self.status
    }

    /// Internal setter mirroring TS `_status` writes from `game.ts`.
    pub fn set_status(&mut self, status: PlayerStatus) {
        self.status = status;
    }

    pub(crate) fn set_status_internal(&mut self, status: PlayerStatus) {
        self.status = status;
    }
}
