//! Street traffic: a driver that keeps its right-hand lane, turns at intersections by a roll,
#![allow(clippy::manual_clamp)] // `f32::clamp` trips the engine's float guard; max/min is the same rule.
//! and slows for whatever is ahead. It drives the same [`Car`] the player drives, by making
//! the same [`Intent`].

use crate::car::{forward, right, Car};
use crate::city::{road_centre, ROADS};
use crate::intent::Intent;
use exact_game_core::math::{atan2, sqrt, Vec2};
use exact_game_core::*;
use exact_game_tiles::Layer;

/// Lane centre's distance right of the road's middle line.
pub const LANE: f32 = 0.5;
const LOOK: f32 = 2.5;
const TURN_SPEED: f32 = 3.5;
const SENSE: f32 = 5.0;
const TAU: f32 = core::f32::consts::TAU;
const PI: f32 = core::f32::consts::PI;
/// Marks [`Ai::plan_at`] as the intersection the car has just turned out of.
const DONE: u8 = 0x80;

/// Who drives a car that is not the player's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Role {
    #[default]
    Traffic,
    Cop,
}

/// A computer driver: its role, the way it is going (0 north, 1 east, 2 south, 3 west), the
/// way it will leave the next intersection and which intersection that plan is for.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Ai {
    pub role: Role,
    pub dir: u8,
    pub turn: u8,
    pub plan_at: u8,
    pub turns: u8,
    pub stuck: u16,
    pub reverse: u8,
    pub ghost: u8,
}

impl Ai {
    pub fn new(role: Role, dir: u8) -> Ai {
        Ai {
            role,
            dir,
            turn: dir,
            plan_at: u8::MAX,
            turns: 0,
            stuck: 0,
            reverse: 0,
            ghost: 0,
        }
    }
}

/// The unit step of a direction.
pub fn unit(dir: u8) -> Vec2 {
    match dir % 4 {
        0 => Vec2::new(0.0, 1.0),
        1 => Vec2::new(1.0, 0.0),
        2 => Vec2::new(0.0, -1.0),
        _ => Vec2::new(-1.0, 0.0),
    }
}

/// The heading a car pointing along `dir` has.
pub fn heading(dir: u8) -> f32 {
    match dir % 4 {
        0 => 0.0,
        1 => -PI * 0.5,
        2 => PI,
        _ => PI * 0.5,
    }
}

fn vertical(dir: u8) -> bool {
    dir.is_multiple_of(2)
}

/// The angle from `from` to `to`, wrapped into -pi..pi.
pub fn wrap(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= TAU;
    }
    while angle < -PI {
        angle += TAU;
    }
    angle
}

/// The road whose middle line is nearest `v`.
pub fn road_at(v: f32) -> u8 {
    let k = ((v - road_centre(0)) / (road_centre(1) - road_centre(0)) + 0.5) as i32;
    k.max(0).min(ROADS - 1) as u8
}

fn on_road(v: f32) -> bool {
    (v - road_centre(road_at(v))).abs() < 2.0
}

/// The lane line's cross coordinate for a car going `dir` on road `k`.
pub fn lane(dir: u8, k: u8) -> f32 {
    let side = unit((dir + 1) % 4);
    road_centre(k) + LANE * (side.x + side.y)
}

fn across(pos: Vec2, dir: u8) -> f32 {
    if vertical(dir) {
        pos.x
    } else {
        pos.y
    }
}

fn along(pos: Vec2, dir: u8) -> f32 {
    if vertical(dir) {
        pos.y
    } else {
        pos.x
    }
}

/// The next crossing road whose middle line is still ahead of `pos` going `dir`.
fn next_crossing(pos: Vec2, dir: u8) -> Option<u8> {
    let a = along(pos, dir);
    let ahead = dir == 0 || dir == 1;
    let mut found = None;
    for k in 0..ROADS as u8 {
        let c = road_centre(k);
        let past = if ahead { c > a } else { c < a };
        if past {
            match found {
                None => found = Some(k),
                Some(f) => {
                    let closer = if ahead {
                        c < road_centre(f)
                    } else {
                        c > road_centre(f)
                    };
                    if closer {
                        found = Some(k);
                    }
                }
            }
        }
    }
    found
}

/// Whether a road leaves intersection `(i, j)` going `dir`.
fn leaves(dir: u8, i: u8, j: u8) -> bool {
    let last = ROADS as u8 - 1;
    match dir % 4 {
        0 => j < last,
        1 => i < last,
        2 => j > 0,
        _ => i > 0,
    }
}

/// The ways out of `(i, j)` for a car arriving going `dir`: on, right, left.
pub fn options(dir: u8, i: u8, j: u8) -> Vec<u8> {
    [dir, (dir + 1) % 4, (dir + 3) % 4]
        .into_iter()
        .filter(|&d| leaves(d, i, j))
        .collect()
}

/// Where a car arriving going `dir` leaves its lane for the lane going `out`.
fn corner(dir: u8, out: u8, i: u8, j: u8) -> Vec2 {
    if vertical(dir) {
        let y = if vertical(out) {
            road_centre(j)
        } else {
            lane(out, j)
        };
        Vec2::new(lane(dir, i), y)
    } else {
        let x = if vertical(out) {
            lane(out, i)
        } else {
            road_centre(i)
        };
        Vec2::new(x, lane(dir, j))
    }
}

/// The direction a car at `pos` pointing `heading` should keep: along the road it is on.
pub fn snap(pos: Vec2, heading_now: f32) -> u8 {
    let (col, row) = (on_road(pos.x), on_road(pos.y));
    let dirs: &[u8] = match (col, row) {
        (true, false) => &[0, 2],
        (false, true) => &[1, 3],
        _ => &[0, 1, 2, 3],
    };
    let ahead = forward(heading_now);
    let mut best = dirs[0];
    for &d in dirs {
        if unit(d).dot(ahead) > unit(best).dot(ahead) {
            best = d;
        }
    }
    best
}

/// What a driver sees: obstacles to brake for, and the map.
pub struct Sense<'a> {
    pub cars: &'a [Car],
    pub people: &'a [Vec2],
    pub layer: &'a Layer,
}

/// Where a pursuing driver is headed, and whether it may drive straight at it.
#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub target: Vec2,
    pub direct: bool,
}

/// Whether nothing solid stands on the straight line from `a` to `b`.
pub fn clear_line(layer: &Layer, a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    let length = sqrt(d.length_squared());
    let steps = (length / 0.5) as i32 + 1;
    (0..=steps).all(|s| {
        let at = a + d * (s as f32 / steps as f32);
        !layer.overlap(at, Vec2::splat(0.4))
    })
}

fn steer_to(car: &Car, target: Vec2, want: f32) -> Intent {
    let d = target - car.pos;
    let diff = wrap(atan2(-d.x, d.y) - car.heading);
    let going = car.vel.dot(forward(car.heading));
    let err = want - going;
    let throttle = if err < 0.0 && going < 0.3 {
        0.0
    } else {
        (err * 0.8).max(-1.0).min(1.0)
    };
    Intent {
        stick: Vec2::new(-(diff * 2.5).max(-1.0).min(1.0), throttle),
        act: false,
        handbrake: false,
        horn: false,
    }
}

/// The nearest car and the nearest person straight ahead of `car` in its lane, as distances
/// along it.
fn gap(car: &Car, id: u8, sense: &Sense, ghost: bool) -> (f32, f32) {
    let (ahead, side) = (forward(car.heading), right(car.heading));
    let look = |at: Vec2| {
        let d = at - car.pos;
        let (a, c) = (d.dot(ahead), d.dot(side).abs());
        if a > 0.0 && c < 0.7 {
            a
        } else {
            SENSE
        }
    };
    let cars = sense
        .cars
        .iter()
        .filter(|other| other.id != id && !ghost)
        .map(|other| look(other.pos))
        .fold(SENSE, f32::min);
    let people = sense.people.iter().map(|&p| look(p)).fold(SENSE, f32::min);
    (cars, people)
}

/// This tick's intent for a computer driver; `roll` decides a fresh turn plan.
pub fn drive(
    ai: &mut Ai,
    car: &Car,
    sense: &Sense,
    cruise: f32,
    chase: Option<Chase>,
    roll: u64,
) -> Intent {
    if ai.ghost > 0 {
        ai.ghost -= 1;
    }
    if ai.reverse > 0 {
        ai.reverse -= 1;
        return Intent {
            stick: Vec2::new(0.6, -0.8),
            act: false,
            handbrake: false,
            horn: false,
        };
    }
    let mut want = cruise;
    let target = match chase {
        Some(chase) if chase.direct => {
            ai.dir = snap(car.pos, car.heading);
            ai.plan_at = u8::MAX;
            let d = chase.target - car.pos;
            want = ((sqrt(d.length_squared()) - 2.2) * 2.5)
                .max(0.0)
                .min(cruise);
            chase.target
        }
        _ => lane_target(ai, car, chase, roll, &mut want),
    };
    let (cars, people) = gap(car, car.id, sense, ai.ghost > 0);
    let free = want;
    want = want.min(cruise * ((cars.min(people) - 1.8) / 2.5).max(0.0).min(1.0));
    let intent = steer_to(car, target, want);
    // Waiting on a person is patience; stuck on a car or a wall for long, it backs off.
    let for_person = people < cars && people < SENSE;
    if free > 1.0 && !for_person && car.speed() < 0.5 {
        ai.stuck += 1;
        if ai.stuck > 100 {
            ai.stuck = 0;
            ai.reverse = 36;
            ai.ghost = 90;
        }
    } else {
        ai.stuck = 0;
    }
    intent
}

fn lane_target(ai: &mut Ai, car: &Car, chase: Option<Chase>, roll: u64, want: &mut f32) -> Vec2 {
    let mut dir = ai.dir;
    let road = road_at(across(car.pos, dir));
    if let Some(next) = next_crossing(car.pos, dir) {
        let (i, j) = if vertical(dir) {
            (road, next)
        } else {
            (next, road)
        };
        let at = i * 4 + j;
        // The intersection just turned out of is behind the car, whatever its new way says.
        let left_here = ai.plan_at == at | DONE;
        if !left_here && ai.plan_at != at {
            let ways = options(dir, i, j);
            ai.turn = match chase {
                Some(chase) => {
                    let mut best = ways[0];
                    let from = corner(dir, dir, i, j);
                    for &w in &ways {
                        if unit(w).dot(chase.target - from) > unit(best).dot(chase.target - from) {
                            best = w;
                        }
                    }
                    best
                }
                None => ways[(roll % ways.len() as u64) as usize],
            };
            ai.plan_at = at;
        }
        if !left_here && ai.turn != dir {
            let point = corner(dir, ai.turn, i, j);
            let to_go = (point - car.pos).dot(unit(dir));
            let radius = if ai.turn == (dir + 1) % 4 { 1.0 } else { 2.0 };
            if to_go < 5.0 {
                *want = want.min(TURN_SPEED);
            }
            if to_go < radius {
                dir = ai.turn;
                ai.dir = dir;
                ai.plan_at = at | DONE;
                ai.turns = ai.turns.wrapping_add(1);
            }
        }
    }
    let road = road_at(across(car.pos, dir));
    let line = lane(dir, road);
    let on = if vertical(dir) {
        Vec2::new(line, car.pos.y)
    } else {
        Vec2::new(car.pos.x, line)
    };
    let target = on + unit(dir) * LOOK;
    let d = target - car.pos;
    if wrap(atan2(-d.x, d.y) - car.heading).abs() > 0.35 {
        *want = want.min(TURN_SPEED);
    }
    target
}
