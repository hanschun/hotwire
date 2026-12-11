//! Pedestrians: they walk the sidewalk ring around each block, cross at the zebras, dodge
//! fast cars, and go down when one hits them.

use crate::car::{right, Car};
use crate::city::corner;
use exact_game_core::math::{atan2, sqrt, Vec2};
use exact_game_core::*;
use exact_game_tiles::Layer;

const WALK: f32 = 1.6;
const FLEE: f32 = 4.5;
const BODY: f32 = 0.24;
const DANGER: f32 = 3.5;
const DT: f32 = 1.0 / 60.0;
/// Ticks a pedestrian stays down before getting back up somewhere else.
pub const DOWN_TICKS: u16 = 240;
/// Corners of the nine blocks' sidewalk rings.
pub const NODES: u8 = 36;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Gait {
    #[default]
    Walk,
    Flee,
    Down,
}

/// A pedestrian: where, which way they face, their jacket, what they are doing and for how
/// long, the ring corner they came from and the one they head for. `temp` marks a driver
/// thrown out of a car, who leaves once out of sight.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Ped {
    pub pos: Vec2,
    pub facing: f32,
    pub jacket: u8,
    pub gait: Gait,
    pub timer: u16,
    pub from: u8,
    pub to: u8,
    pub away: Vec2,
    pub temp: bool,
}

/// Where ring corner `n` is: block `n / 4`, corner `n % 4` counter-clockwise from south-west.
pub fn node_pos(n: u8) -> Vec2 {
    let block = n / 4;
    let (bx, by) = (i32::from(block % 3), i32::from(block / 3));
    let c = n % 4;
    corner(bx, by, c == 1 || c == 2, c >= 2)
}

/// The corners a pedestrian at `n` can walk to: round the block, or over a zebra.
pub fn neighbours(n: u8) -> Vec<u8> {
    let block = n / 4;
    let (bx, by, c) = (block % 3, block / 3, n % 4);
    let at = |bx: u8, by: u8, c: u8| (by * 3 + bx) * 4 + c;
    let mut out = vec![at(bx, by, (c + 1) % 4), at(bx, by, (c + 3) % 4)];
    let east = c == 1 || c == 2;
    let north = c >= 2;
    if east && bx < 2 {
        out.push(at(bx + 1, by, if north { 3 } else { 0 }));
    }
    if !east && bx > 0 {
        out.push(at(bx - 1, by, if north { 2 } else { 1 }));
    }
    if north && by < 2 {
        out.push(at(bx, by + 1, if east { 1 } else { 0 }));
    }
    if !north && by > 0 {
        out.push(at(bx, by - 1, if east { 2 } else { 3 }));
    }
    out
}

/// The ring corner nearest `pos`.
pub fn nearest_node(pos: Vec2) -> u8 {
    (0..NODES)
        .min_by(|&a, &b| {
            let (da, db) = (
                (node_pos(a) - pos).length_squared(),
                (node_pos(b) - pos).length_squared(),
            );
            da.partial_cmp(&db).unwrap_or(core::cmp::Ordering::Equal)
        })
        .unwrap_or(0)
}

impl Ped {
    /// A walker at ring corner `n`, headed for its first neighbour.
    pub fn at_node(n: u8, jacket: u8) -> Ped {
        Ped {
            pos: node_pos(n),
            facing: 0.0,
            jacket,
            gait: Gait::Walk,
            timer: 0,
            from: n,
            to: neighbours(n)[0],
            away: Vec2::ZERO,
            temp: false,
        }
    }

    /// A driver pulled out at `pos`, running off along `away`.
    pub fn thrown(pos: Vec2, away: Vec2, jacket: u8) -> Ped {
        let n = nearest_node(pos);
        Ped {
            pos,
            facing: atan2(-away.x, away.y),
            jacket,
            gait: Gait::Flee,
            timer: 90,
            from: n,
            to: n,
            away,
            temp: true,
        }
    }

    pub fn down(&self) -> bool {
        self.gait == Gait::Down
    }
}

fn slide(ped: &mut Ped, step: Vec2, layer: &Layer) {
    for axis in [Vec2::X, Vec2::Y] {
        let moved = ped.pos + axis * step.dot(axis);
        if !layer.overlap(moved, Vec2::splat(BODY)) {
            ped.pos = moved;
        }
    }
    if step.length_squared() > 1e-6 {
        ped.facing = atan2(-step.x, step.y);
    }
}

/// Advances one pedestrian one tick; `roll` picks the next corner or where to get up.
/// Returns false when a thrown driver has gone and should be removed.
pub fn step(ped: &mut Ped, cars: &[Car], layer: &Layer, roll: u64) -> bool {
    if ped.gait == Gait::Down {
        ped.timer = ped.timer.saturating_sub(1);
        if ped.timer == 0 {
            if ped.temp {
                return false;
            }
            *ped = Ped::at_node((roll % u64::from(NODES)) as u8, ped.jacket);
        }
        return true;
    }
    for car in cars {
        let d = ped.pos - car.pos;
        let near = d.length_squared() < DANGER * DANGER;
        if near && car.speed() > 4.0 && car.vel.dot(d) > 0.0 {
            let side = right(car.heading);
            let sign = if d.dot(side) < 0.0 { -1.0 } else { 1.0 };
            ped.gait = Gait::Flee;
            ped.timer = ped.timer.max(40);
            ped.away = side * sign;
        }
    }
    if ped.gait == Gait::Flee {
        slide(ped, ped.away * (FLEE * DT), layer);
        ped.timer = ped.timer.saturating_sub(1);
        if ped.timer == 0 {
            ped.gait = Gait::Walk;
            if ped.temp {
                return false;
            }
        }
        return true;
    }
    let d = node_pos(ped.to) - ped.pos;
    let distance = sqrt(d.length_squared());
    if distance < 0.08 {
        let ways: Vec<u8> = neighbours(ped.to)
            .into_iter()
            .filter(|&w| w != ped.from)
            .collect();
        let next = ways[(roll % ways.len() as u64) as usize];
        ped.from = ped.to;
        ped.to = next;
        return true;
    }
    let step = d * ((WALK * DT).min(distance) / distance);
    slide(ped, step, layer);
    true
}
