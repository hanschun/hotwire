//! The law: a wanted level that crimes raise and distance cools, cruisers that chase while it
//! is up, and a bust when one pins a slow player down.

use exact_game_core::*;

/// The most stars.
pub const MAX_WANTED: u8 = 3;
/// How far the nearest cruiser must stay for the wanted level to cool.
pub const EVADE_RANGE: f32 = 14.0;
/// Ticks out of reach that drop one star.
pub const EVADE_TICKS: u16 = 420;
/// How close a cruiser must be, and how slow the player, for the hold toward a bust.
pub const BUST_RANGE: f32 = 1.4;
pub const BUST_SPEED: f32 = 2.0;
/// Ticks of hold that bust the player: a little under two seconds.
pub const BUST_TICKS: u16 = 100;
/// Ticks the BUSTED banner shows.
pub const FLASH_TICKS: u16 = 150;
/// Ticks after a ram before another ram counts.
const CALM_TICKS: u16 = 60;

/// The wanted level, its cooling and bust timers, the banner and the score.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Heat {
    pub wanted: u8,
    pub cool: u16,
    pub hold: u16,
    pub flash: u16,
    pub calm: u16,
    pub score: u32,
}

impl Heat {
    /// A crime: one more star, and the cooling starts over.
    pub fn crime(&mut self) {
        self.wanted = (self.wanted + 1).min(MAX_WANTED);
        self.cool = 0;
    }

    /// A ram on a cruiser, counted once a second.
    pub fn ram(&mut self) {
        if self.calm == 0 {
            self.crime();
            self.calm = CALM_TICKS;
        }
    }

    /// One tick of the law: `nearest` is the nearest cruiser's distance, `pinned` whether
    /// one is close enough to a slow enough player. True when the player is busted.
    pub fn step(&mut self, nearest: f32, pinned: bool) -> bool {
        self.flash = self.flash.saturating_sub(1);
        self.calm = self.calm.saturating_sub(1);
        if self.wanted == 0 {
            self.cool = 0;
            self.hold = 0;
            return false;
        }
        if nearest > EVADE_RANGE {
            self.cool += 1;
            if self.cool >= EVADE_TICKS {
                self.wanted -= 1;
                self.cool = 0;
            }
        } else {
            self.cool = self.cool.saturating_sub(2);
        }
        if pinned {
            self.hold += 1;
        } else {
            self.hold = self.hold.saturating_sub(2);
        }
        if self.hold >= BUST_TICKS {
            self.wanted = 0;
            self.cool = 0;
            self.hold = 0;
            self.flash = FLASH_TICKS;
            return true;
        }
        false
    }

    /// The lightbar's frame: 0 dark, else 1 or 2 alternating while wanted.
    pub fn siren(&self, tick: u64) -> u16 {
        if self.wanted == 0 {
            0
        } else {
            1 + ((tick / 8) % 2) as u16
        }
    }
}
