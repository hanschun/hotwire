//! Payphones, the jobs they hand out, and the score multiplier finished jobs build.
//!
//! A ringing payphone is answered by walking onto it on foot: the same on a keyboard and
//! on a phone, with no button to find. One job runs at a time; when it ends the phones go
//! quiet for a while, then ring again. A finished job pays at the multiplier and raises it
//! by one, to ×5; a failed job or a bust drops it back to ×1.

use crate::city::road_centre;
use crate::police::Heat;
use crate::sound;
use exact_game_audio::SoundId;
use exact_game_core::math::{sqrt, Vec2};
use exact_game_core::*;

/// Where the payphones stand, each on a sidewalk.
pub const PHONES: [Vec2; 5] = [
    Vec2::new(13.5, 20.5),
    Vec2::new(54.0, 20.5),
    Vec2::new(20.5, 34.0),
    Vec2::new(40.5, 54.0),
    Vec2::new(60.5, 34.0),
];
/// How near a phone the player must stand to answer it.
pub const ANSWER: f32 = 0.75;
/// Quiet ticks after a job ends before the phones ring again.
pub const COOLDOWN_TICKS: u16 = 480;
/// Ticks the result banner shows.
pub const BANNER_TICKS: u16 = 180;
pub const MAX_MULTIPLIER: u8 = 5;
/// Hard rams that wreck a marked car.
pub const WRECK_HITS: u8 = 3;
/// How fast, squared, two cars must close for a ram on the mark to count.
pub const WRECK_CLOSING: f32 = 9.0;
/// How near the drop a car must be to deliver.
pub const DROP_RANGE: f32 = 2.5;
/// Seconds to lose the heat, and to wreck the mark.
pub const DARK_SECONDS: u16 = 45;
pub const WRECK_SECONDS: u16 = 60;
const HIT_CALM: u16 = 30;
const RING_EVERY: u64 = 90;
const RING_HEARD: f32 = 26.0;
const DROP_SPOTS: u64 = 24;
const DROP_FAR: f32 = 18.0;

/// A payphone on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Data)]
pub struct Phone {
    pub index: u8,
}

/// The jobs a payphone hands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Kind {
    /// "Rush Drop": get any car to the drop before the clock runs out.
    #[default]
    Delivery,
    /// "Scrap Job": ram the marked car until it is wrecked.
    Wreck,
    /// "Go Dark": two stars on you; shake them before the clock runs out.
    LoseHeat,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Delivery, Kind::Wreck, Kind::LoseHeat];

    /// What the job pays at ×1.
    pub fn payout(self) -> u32 {
        match self {
            Kind::Delivery => 1000,
            Kind::Wreck => 1500,
            Kind::LoseHeat => 1200,
        }
    }

    /// The readout's number for the job: 1, 2 or 3.
    pub fn number(self) -> u8 {
        self as u8 + 1
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Phase {
    /// The phones ring, waiting to be answered.
    #[default]
    Ringing,
    Active,
    /// A job just ended; the phones are quiet.
    Cooldown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum Outcome {
    /// No result yet: no job has ended, or one is running.
    #[default]
    Unscored,
    Passed,
    Failed,
}

/// The job board: the phase, the job running and its clock, the last result, and the
/// multiplier every score gain is scaled by.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Mission {
    pub phase: Phase,
    pub kind: Kind,
    /// Ticks left on the job, or of quiet in the cooldown.
    pub timer: u16,
    /// The drop, or where the mark is now.
    pub goal: Vec2,
    /// The marked car's id.
    pub target: u8,
    pub hits: u8,
    pub calm: u16,
    pub outcome: Outcome,
    pub banner: u16,
    /// What the last job paid.
    pub paid: u32,
    /// Jobs answered.
    pub jobs: u16,
    pub multiplier: u8,
}

impl Default for Mission {
    fn default() -> Self {
        Mission {
            phase: Phase::Ringing,
            kind: Kind::Delivery,
            timer: 0,
            goal: Vec2::ZERO,
            target: 0,
            hits: 0,
            calm: 0,
            outcome: Outcome::Unscored,
            banner: 0,
            paid: 0,
            jobs: 0,
            multiplier: 1,
        }
    }
}

/// What a job sees of the street this tick.
pub struct Sight<'a> {
    pub tick: u64,
    pub player: Vec2,
    pub on_foot: bool,
    pub driving: bool,
    /// Where the marked car is now; `None` once it is gone.
    pub target: Option<Vec2>,
    /// The player's car hit the marked car hard this tick.
    pub rammed: bool,
    pub busted: bool,
    /// Each computer-driven traffic car: id and position.
    pub traffic: &'a [(u8, Vec2)],
    /// This tick's roll, used when a phone is answered.
    pub roll: u64,
}

fn distance(a: Vec2, b: Vec2) -> f32 {
    sqrt((a - b).length_squared())
}

/// Mid-block road spot `n` of the drops.
pub fn drop_spot(n: u64) -> Vec2 {
    let n = n % DROP_SPOTS;
    let (road, segment) = ((n % 4) as u8, ((n / 4) % 3) as u8);
    let mid = (road_centre(segment) + road_centre(segment + 1)) * 0.5;
    let line = road_centre(road);
    if n / 12 == 1 {
        Vec2::new(mid, line)
    } else {
        Vec2::new(line, mid)
    }
}

/// The nearest payphone's distance.
pub fn nearest_phone(at: Vec2) -> f32 {
    PHONES
        .iter()
        .map(|phone| distance(*phone, at))
        .fold(f32::MAX, f32::min)
}

impl Mission {
    /// `points` scaled by the multiplier.
    pub fn pay(&self, points: u32) -> u32 {
        points * u32::from(self.multiplier)
    }

    /// Whether the phones are ringing now.
    pub fn ringing(&self) -> bool {
        self.phase == Phase::Ringing
    }

    /// The waypoint: the drop, the mark, or none.
    pub fn waypoint(&self) -> Option<Vec2> {
        match (self.phase, self.kind) {
            (Phase::Active, Kind::Delivery | Kind::Wreck) => Some(self.goal),
            _ => None,
        }
    }

    /// One tick of the board. Sounds to play go to `heard`.
    pub fn step(&mut self, heat: &mut Heat, sight: &Sight, heard: &mut Vec<SoundId>) {
        self.banner = self.banner.saturating_sub(1);
        self.calm = self.calm.saturating_sub(1);
        if sight.busted {
            if self.phase == Phase::Active {
                self.end(false, heat, heard);
            }
            self.multiplier = 1;
            return;
        }
        match self.phase {
            Phase::Cooldown => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.phase = Phase::Ringing;
                }
            }
            Phase::Ringing => {
                let near = nearest_phone(sight.player);
                if sight.on_foot && near < ANSWER {
                    self.answer(heat, sight);
                    heard.push(sound::PICKUP);
                } else if near < RING_HEARD && sight.tick.is_multiple_of(RING_EVERY) {
                    heard.push(sound::RING);
                }
            }
            Phase::Active => {
                if self.kind == Kind::Wreck {
                    match sight.target {
                        Some(at) => self.goal = at,
                        None => return self.end(false, heat, heard),
                    }
                    if sight.rammed && self.calm == 0 {
                        self.hits += 1;
                        self.calm = HIT_CALM;
                    }
                }
                let done = match self.kind {
                    Kind::Delivery => {
                        sight.driving && distance(sight.player, self.goal) < DROP_RANGE
                    }
                    Kind::Wreck => self.hits >= WRECK_HITS,
                    Kind::LoseHeat => heat.wanted == 0,
                };
                if done {
                    self.end(true, heat, heard);
                } else {
                    self.timer = self.timer.saturating_sub(1);
                    if self.timer == 0 {
                        self.end(false, heat, heard);
                    }
                }
            }
        }
    }

    /// Picks up. The first call is always a Rush Drop, which shows the waypoint and the
    /// clock; after that the roll chooses the job. The roll also picks where it leads.
    pub fn answer(&mut self, heat: &mut Heat, sight: &Sight) {
        let kind = if self.jobs == 0 {
            Kind::Delivery
        } else {
            Kind::ALL[(sight.roll % 3) as usize]
        };
        self.start(kind, sight.roll / 3, heat, sight);
    }

    /// Starts job `kind`; `pick` chooses its drop or its mark.
    pub fn start(&mut self, kind: Kind, pick: u64, heat: &mut Heat, sight: &Sight) {
        self.kind = kind;
        self.phase = Phase::Active;
        self.jobs = self.jobs.wrapping_add(1);
        self.outcome = Outcome::Unscored;
        self.banner = 0;
        self.hits = 0;
        self.calm = 0;
        match kind {
            Kind::Delivery => {
                let mut goal = drop_spot(pick);
                for k in 0..DROP_SPOTS {
                    goal = drop_spot(pick + k);
                    if distance(goal, sight.player) >= DROP_FAR {
                        break;
                    }
                }
                self.goal = goal;
                let seconds = 20.0 + distance(goal, sight.player) * 0.6;
                self.timer = (seconds * 60.0) as u16;
            }
            Kind::Wreck => {
                let count = sight.traffic.len().max(1) as u64;
                let Some(&(id, at)) = sight.traffic.get((pick % count) as usize) else {
                    return self.start(Kind::Delivery, pick, heat, sight);
                };
                self.target = id;
                self.goal = at;
                self.timer = WRECK_SECONDS * 60;
            }
            Kind::LoseHeat => {
                heat.wanted = heat.wanted.max(2);
                heat.cool = 0;
                self.timer = DARK_SECONDS * 60;
            }
        }
    }

    fn end(&mut self, passed: bool, heat: &mut Heat, heard: &mut Vec<SoundId>) {
        self.phase = Phase::Cooldown;
        self.timer = COOLDOWN_TICKS;
        self.banner = BANNER_TICKS;
        if passed {
            self.outcome = Outcome::Passed;
            self.paid = self.pay(self.kind.payout());
            heat.score += self.paid;
            heard.push(sound::PASS);
            if self.multiplier < MAX_MULTIPLIER {
                self.multiplier += 1;
                heard.push(sound::BONUS);
            }
        } else {
            self.outcome = Outcome::Failed;
            self.paid = 0;
            self.multiplier = 1;
            heard.push(sound::FAIL);
        }
    }
}
