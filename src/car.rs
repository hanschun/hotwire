//! Cars: top-down arcade handling, collision with buildings and with each other.
//!
//! A car is a box of [`HALF`] around its position, pointing along its heading; the heading
//! turns counter-clockwise, so zero points north (+y). Walls are tested with three small
//! boxes along its length, one axis at a time, so a car slides along a wall it meets.

use crate::intent::Intent;
use exact_game_core::math::{sin_cos, sqrt, Vec2};
use exact_game_core::*;
use exact_game_tiles::Layer;

/// Half the car's width and half its length.
pub const HALF: Vec2 = Vec2::new(0.5, 0.95);
/// Half the side of each wall-test box, and how far apart they sit along the car.
const WALL_BOX: f32 = 0.45;
const WALL_SPREAD: f32 = 0.5;
/// How close two cars' test points come before they bump.
const BUMP: f32 = 0.8;
const DT: f32 = 1.0 / 60.0;

/// How a model of car drives, in tiles and seconds.
#[derive(Clone, Copy, Debug)]
pub struct Model {
    pub top: f32,
    pub accel: f32,
    pub turn: f32,
    pub grip: f32,
}

/// The police cruiser's model.
pub const POLICE: u8 = 3;

/// Sports coupe, family sedan, taxi, police cruiser: the model's number is its atlas cell's
/// offset.
pub const MODELS: [Model; 4] = [
    Model {
        top: 15.0,
        accel: 12.0,
        turn: 2.8,
        grip: 7.0,
    },
    Model {
        top: 10.0,
        accel: 7.0,
        turn: 2.2,
        grip: 10.0,
    },
    Model {
        top: 12.0,
        accel: 9.0,
        turn: 2.4,
        grip: 8.5,
    },
    Model {
        top: 14.0,
        accel: 11.0,
        turn: 2.9,
        grip: 9.0,
    },
];

const BRAKE: f32 = 22.0;
const ROLLING: f32 = 0.6;
const HANDBRAKE_GRIP: f32 = 1.1;
const REVERSE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Car {
    pub model: u8,
    pub id: u8,
    pub pos: Vec2,
    pub vel: Vec2,
    pub heading: f32,
}

pub fn forward(heading: f32) -> Vec2 {
    let (s, c) = sin_cos(heading);
    Vec2::new(-s, c)
}

pub fn right(heading: f32) -> Vec2 {
    let (s, c) = sin_cos(heading);
    Vec2::new(c, s)
}

impl Car {
    pub fn new(model: u8, id: u8, pos: Vec2, heading: f32) -> Car {
        Car {
            model,
            id,
            pos,
            vel: Vec2::ZERO,
            heading,
        }
    }

    pub fn speed(&self) -> f32 {
        sqrt(self.vel.length_squared())
    }

    /// How fast the car moves sideways to where it points.
    pub fn slip(&self) -> f32 {
        self.vel.dot(right(self.heading)).abs()
    }

    /// The distance from `point` to the car's box: zero inside it.
    pub fn clearance(&self, point: Vec2) -> f32 {
        let d = point - self.pos;
        let (across, along) = (d.dot(right(self.heading)), d.dot(forward(self.heading)));
        let out = Vec2::new(
            (across.abs() - HALF.x).max(0.0),
            (along.abs() - HALF.y).max(0.0),
        );
        sqrt(out.length_squared())
    }

    fn points(pos: Vec2, heading: f32) -> [Vec2; 3] {
        let ahead = forward(heading) * WALL_SPREAD;
        [pos - ahead, pos, pos + ahead]
    }
}

/// Whether a car at `pos` pointing `heading` would be inside a building or the water.
pub fn hits_wall(layer: &Layer, pos: Vec2, heading: f32) -> bool {
    Car::points(pos, heading)
        .into_iter()
        .any(|at| layer.overlap(at, Vec2::splat(WALL_BOX)))
}

fn toward_zero(v: f32, by: f32) -> f32 {
    v - v.max(-by).min(by)
}

/// Advances one car one tick; `driver` is what the player asks of it, if anyone drives it.
pub fn step(car: &mut Car, driver: Option<Intent>, layer: &Layer) {
    let model = MODELS[usize::from(car.model)];
    let (ahead, side) = (forward(car.heading), right(car.heading));
    let mut along = car.vel.dot(ahead);
    let mut across = car.vel.dot(side);
    let mut grip = model.grip;
    let mut turn = 0.0;
    match driver {
        Some(intent) => {
            let throttle = intent.stick.y;
            if throttle > 0.0 {
                let push = if along < -0.5 { BRAKE } else { model.accel };
                along += push * throttle * DT;
            } else if throttle < 0.0 {
                along += if along > 0.5 {
                    BRAKE
                } else {
                    model.accel * REVERSE
                } * throttle
                    * DT;
            }
            along -= along * ROLLING * DT;
            if intent.handbrake {
                grip = HANDBRAKE_GRIP;
                along -= along * 1.5 * DT;
            }
            let authority =
                (along.abs() / 3.0).min(1.0) * along.signum() / (1.0 + along.abs() / 24.0);
            let boost = if intent.handbrake { 1.5 } else { 1.0 };
            turn = -intent.stick.x * model.turn * authority * boost;
        }
        None => along = toward_zero(along, 7.0 * DT),
    }
    along = along.max(-model.top * 0.4).min(model.top);
    across -= across * (grip * DT).min(1.0);
    car.vel = ahead * along + side * across;

    let mut pos = car.pos;
    for axis in [Vec2::X, Vec2::Y] {
        let moved = pos + axis * (car.vel.dot(axis) * DT);
        if hits_wall(layer, moved, car.heading) {
            car.vel -= axis * (car.vel.dot(axis) * 1.2);
        } else {
            pos = moved;
        }
    }
    car.pos = pos;
    let heading = car.heading + turn * DT;
    if !hits_wall(layer, car.pos, heading) {
        car.heading = heading;
    }
}

/// Bumps two cars apart if their test points touch; true when they did.
pub fn bump(a: &mut Car, b: &mut Car, layer: &Layer) -> bool {
    for pa in Car::points(a.pos, a.heading) {
        for pb in Car::points(b.pos, b.heading) {
            let d = pa - pb;
            let distance = sqrt(d.length_squared());
            if distance >= BUMP || distance < 1e-4 {
                continue;
            }
            let normal = d / distance;
            let closing = (a.vel - b.vel).dot(normal);
            if closing < 0.0 {
                a.vel -= normal * (closing * 0.6);
                b.vel += normal * (closing * 0.6);
            }
            let push = normal * ((BUMP - distance) * 0.5);
            if !hits_wall(layer, a.pos + push, a.heading) {
                a.pos += push;
            }
            if !hits_wall(layer, b.pos - push, b.heading) {
                b.pos -= push;
            }
            return true;
        }
    }
    false
}
