//! What the player wants this tick, from the keyboard or from one finger. The simulation
//! reads an [`Intent`] and never asks which device made it.

use exact_game_core::math::{sqrt, Vec2};
use exact_game_core::*;
use exact_game_input::{AxisConfig, Bindings};

/// One point in a pointer's sixty-fourths.
const POINT: i32 = 64;
/// How far a finger moves from where it went down before the stick leaves rest.
const DEAD: i32 = 10 * POINT;
/// The offset that pushes the stick to its edge.
const REACH: i32 = 70 * POINT;

/// Right and ahead on the stick; `act` and `horn` are true for the one tick of a press or tap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub stick: Vec2,
    pub act: bool,
    pub handbrake: bool,
    pub horn: bool,
}

/// A tap on the handbrake zone shorter than this many ticks sounds the horn.
pub const TAP_TICKS: u16 = 12;

/// Where a finger went down decides what it does for as long as it stays down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Zone {
    #[default]
    Idle,
    /// Left half: a floating stick anchored where the finger went down.
    Stick,
    /// Top right: a tap enters or leaves a car.
    Act,
    /// Bottom right: held, the handbrake; a quick tap, the horn.
    Handbrake,
}

/// The finger now down, saved so a held stick survives a tick with no pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Touch {
    pub zone: Zone,
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub x: i32,
    pub y: i32,
    /// Ticks this finger has been down.
    pub held: u16,
}

impl Touch {
    /// The stick this finger holds: its offset over the reach, right and up positive,
    /// inside the unit disk.
    pub fn stick(&self) -> Vec2 {
        if self.zone != Zone::Stick {
            return Vec2::ZERO;
        }
        let (dx, dy) = (self.x - self.anchor_x, self.anchor_y - self.y);
        let far = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
        if far <= i64::from(DEAD) * i64::from(DEAD) {
            return Vec2::ZERO;
        }
        clamp_unit(Vec2::new(
            dx as f32 / REACH as f32,
            dy as f32 / REACH as f32,
        ))
    }
}

fn clamp_unit(v: Vec2) -> Vec2 {
    let length = sqrt(v.x * v.x + v.y * v.y);
    if length > 1.0 {
        v / length
    } else {
        v
    }
}

/// Desktop: WASD and the arrows move, Space brakes hard, E or Enter acts, H sounds the horn.
pub fn bindings() -> Bindings {
    let mut bindings = Bindings::new();
    let axis = AxisConfig::new(0.0, 1.0).unwrap_or_else(|_| panic!("the unit axis is valid"));
    for keys in [
        ["KeyW", "KeyS", "KeyA", "KeyD"],
        ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"],
    ] {
        bindings
            .bind_composite(Player(0), "move", keys, axis)
            .unwrap_or_else(|_| panic!("the move keys are distinct"));
    }
    for (action, key) in [
        ("handbrake", "Space"),
        ("act", "KeyE"),
        ("act", "Enter"),
        ("horn", "KeyH"),
    ] {
        bindings
            .bind_action(Player(0), action, key)
            .unwrap_or_else(|_| panic!("the action keys are distinct"));
    }
    bindings
        .validate()
        .unwrap_or_else(|_| panic!("valid bindings"));
    bindings
}

/// The tick's intent, folding this tick's pointer events into the saved finger.
pub fn read(touch: &mut Touch, input: &Input) -> Intent {
    let player = input.player(Player(0));
    let mut act = player.pressed("act");
    let mut horn = player.pressed("horn");
    for pointer in player.pointers() {
        let [x, y] = pointer.position;
        let [width, height] = pointer.view_size.map(|v| v as i32);
        match pointer.phase {
            PointerPhase::Down => {
                let zone = if x < width / 2 {
                    Zone::Stick
                } else if y < height / 2 {
                    Zone::Act
                } else {
                    Zone::Handbrake
                };
                *touch = Touch {
                    zone,
                    anchor_x: x,
                    anchor_y: y,
                    x,
                    y,
                    held: 0,
                };
            }
            PointerPhase::Move => {
                touch.x = x;
                touch.y = y;
            }
            PointerPhase::Up => {
                act |= touch.zone == Zone::Act;
                horn |= touch.zone == Zone::Handbrake && touch.held < TAP_TICKS;
                *touch = Touch::default();
            }
            PointerPhase::Cancel => *touch = Touch::default(),
        }
    }
    if touch.zone != Zone::Idle {
        touch.held = touch.held.saturating_add(1);
    }
    let [x, y] = player.axis("move");
    Intent {
        stick: clamp_unit(Vec2::new(x, y) + touch.stick()),
        act,
        handbrake: player.held("handbrake") || touch.zone == Zone::Handbrake,
        horn,
    }
}
