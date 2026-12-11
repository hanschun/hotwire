//! Hotwire: a top-down city sandbox. Walk, steal a car, drive it. One simulation, fed by an
//! [`Intent`] that the keyboard and a single finger both make.
#![forbid(unsafe_code)]

pub mod car;
pub mod city;
pub mod intent;
pub mod look;

use car::Car;
use exact_game_core::math::{atan2, Pose, Quat, Vec2, Vec3};
use exact_game_core::*;
use exact_game_tiles::Layer;
use exact_game_web::{Renderer, WebGame};
pub use intent::{bindings, Intent, Touch, Zone};

/// The game's identity, which a save carries and a load checks: change `logic` when a change
/// to the rules makes an older save mean something else.
pub const IDENTITY: Identity = Identity {
    logic: 0x686f_7477_6972_0001,
    content: 0,
};

/// The seed the page, the window and the tests start a world from.
pub const SEED: u64 = 1;

/// Marks a player on foot in [`Player::car`].
pub const ON_FOOT: u8 = u8::MAX;
/// Tiles per second on foot at full stick.
const WALK: f32 = 3.6;
const REACH: f32 = 1.4;
const BODY: f32 = 0.28;
const DT: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Args {
    pub paused: bool,
}

/// The actions the page's controls can press.
pub const ACTIONS: [&str; 2] = ["act", "handbrake"];

/// The player: where, which way they face, the car they drive and how fast it goes.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Player {
    pub pos: Vec2,
    pub facing: f32,
    pub car: u8,
    pub speed: f32,
}

/// What the page's readout shows: speed in tenths of a tile a second, and what the
/// player is in: 0 on foot, else 1 coupe, 2 sedan, 3 taxi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Readout {
    pub speed: u32,
    pub mode: u8,
}

components! {
    saved: [Player, Car],
    resources: [Touch],
}

pub fn pose(pos: Vec2, heading: f32) -> Pose {
    Pose {
        translation: Vec3::new(pos.x, pos.y, 0.0),
        rotation: Quat::from_axis_angle(Vec3::Z, heading),
        ..Pose::IDENTITY
    }
}

/// Where the player starts, on a sidewalk beside the first parked cars.
pub const SPAWN: Vec2 = Vec2::new(20.5, 14.0);
/// Model, position and heading of each parked car: coupe, sedan, taxi.
const PARKED: [(u8, Vec2, f32); 3] = [
    (0, Vec2::new(22.5, 12.0), 0.0),
    (1, Vec2::new(22.5, 7.0), 0.0),
    (2, Vec2::new(24.5, 10.0), core::f32::consts::PI),
];

pub struct TheGame;

impl Game for TheGame {
    type Args = Args;

    fn registration() -> Registration {
        Registration::new()
            .hz(60)
            .pause("paused")
            .list(list())
            .list(exact_game_2d::list())
            .list(exact_game_render_core::list())
            .list(exact_game_tiles::list())
            .list(publish::list())
            .paged::<Layer>()
    }

    fn setup(world: &mut World, _: &Args) {
        world.insert_resource(city::layer());
        world.insert_resource(Touch::default());
        let player = Player {
            pos: SPAWN,
            facing: 0.0,
            car: ON_FOOT,
            speed: 0.0,
        };
        world.spawn((player, Transform(pose(SPAWN, 0.0))));
        for (id, (model, pos, heading)) in PARKED.into_iter().enumerate() {
            let car = Car::new(model, id as u8, pos, heading);
            world.spawn((car, Transform(pose(pos, heading))));
        }
    }

    fn tick(world: &mut World, input: &Input, _: &Args) {
        let mut touch = *world.resource::<Touch>();
        let intent = intent::read(&mut touch, input);
        if touch != *world.resource::<Touch>() {
            *world.resource_mut::<Touch>() = touch;
        }
        play(world, intent);
    }

    fn present(read: &Read, present: &mut Present, _: &Settings) {
        look::present(read, present);
    }

    fn view(read: &Read, view: &mut ViewTick) {
        look::view(read, view);
    }
}

fn play(world: &mut World, intent: Intent) {
    let layer = world.resource::<Layer>().clone();
    let (player_entity, mut player) = {
        let mut players = world.query::<&Player>();
        let (entity, player) = players.iter().next().expect("the player");
        (entity, *player)
    };
    let mut cars: Vec<(Entity, Car)> = world
        .query::<&Car>()
        .iter()
        .map(|(entity, car)| (entity, *car))
        .collect();

    if intent.act {
        toggle(&mut player, &cars, &layer);
    }
    for (_, car) in cars.iter_mut() {
        let driver = (car.id == player.car).then_some(intent);
        car::step(car, driver, &layer);
    }
    for i in 0..cars.len() {
        let (before, after) = cars.split_at_mut(i + 1);
        for (_, other) in after.iter_mut() {
            car::bump(&mut before[i].1, other, &layer);
        }
    }
    match cars.iter().find(|(_, car)| car.id == player.car) {
        Some((_, car)) => {
            player.pos = car.pos;
            player.facing = car.heading;
            player.speed = car.speed();
        }
        None => {
            player.speed = 0.0;
            walk(&mut player, intent.stick, &cars, &layer);
        }
    }

    for (entity, car) in cars {
        if *world.require::<Car>(entity) != car {
            *world.require_mut::<Car>(entity) = car;
            world.require_mut::<Transform>(entity).0 = pose(car.pos, car.heading);
        }
    }
    if *world.require::<Player>(player_entity) != player {
        *world.require_mut::<Player>(player_entity) = player;
        world.require_mut::<Transform>(player_entity).0 = pose(player.pos, player.facing);
    }
}

/// Whether a person's body fits at `at`: clear of buildings, trees, water and cars.
fn fits(at: Vec2, cars: &[(Entity, Car)], layer: &Layer) -> bool {
    !layer.overlap(at, Vec2::splat(BODY))
        && cars.iter().all(|(_, car)| car.clearance(at) >= BODY + 0.02)
}

fn walk(player: &mut Player, stick: Vec2, cars: &[(Entity, Car)], layer: &Layer) {
    let step = stick * (WALK * DT);
    for axis in [Vec2::X, Vec2::Y] {
        let moved = player.pos + axis * step.dot(axis);
        if fits(moved, cars, layer) {
            player.pos = moved;
        }
    }
    if stick.length_squared() > 0.01 {
        player.facing = atan2(-stick.x, stick.y);
    }
}

/// Gets into the nearest car in reach, or out of the one being driven onto the first free spot.
fn toggle(player: &mut Player, cars: &[(Entity, Car)], layer: &Layer) {
    if player.car == ON_FOOT {
        let mut nearest: Option<(f32, u8)> = None;
        for (_, car) in cars {
            let gap = car.clearance(player.pos);
            if gap <= REACH && nearest.is_none_or(|(best, _)| gap < best) {
                nearest = Some((gap, car.id));
            }
        }
        if let Some((_, id)) = nearest {
            player.car = id;
        }
        return;
    }
    let Some((_, car)) = cars.iter().find(|(_, car)| car.id == player.car) else {
        return;
    };
    let (side, ahead) = (car::right(car.heading), car::forward(car.heading));
    let spots = [-side, side, -ahead * 1.7, ahead * 1.7]
        .into_iter()
        .flat_map(|offset| [offset * 1.0, offset * 1.5])
        .map(|offset| car.pos + offset);
    let others: Vec<(Entity, Car)> = cars
        .iter()
        .copied()
        .filter(|(_, c)| c.id != car.id)
        .collect();
    for spot in spots {
        let clear = !layer.overlap(spot, Vec2::splat(BODY)) && car.clearance(spot) >= BODY + 0.02;
        if clear && fits(spot, &others, layer) {
            player.pos = spot;
            player.car = ON_FOOT;
            return;
        }
    }
}

impl WebGame for TheGame {
    fn producers(renderer: &mut Renderer) {
        look::producers(renderer);
    }

    fn identity() -> Identity {
        IDENTITY
    }
}

#[cfg(target_arch = "wasm32")]
exact_game_web::export!(TheGame);
#[cfg(target_arch = "wasm32")]
exact_game_web::export_bridge!();
#[cfg(target_arch = "wasm32")]
exact_game_web::export_devices!(bindings());
