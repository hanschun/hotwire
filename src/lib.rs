//! Hotwire: a top-down city sandbox. Walk, steal a car, drive it. One simulation, fed by an
//! [`Intent`] that the keyboard and a single finger both make.
#![forbid(unsafe_code)]

pub mod car;
pub mod city;
pub mod intent;
pub mod look;
pub mod mission;
pub mod ped;
pub mod police;
pub mod sound;
pub mod traffic;

use car::Car;
use exact_game_audio::{self as audio, SoundId};
use exact_game_core::math::{atan2, Pose, Quat, Vec2, Vec3};
use exact_game_core::*;
use exact_game_tiles::Layer;
use exact_game_web::{Renderer, WebGame};
pub use intent::{bindings, Intent, Touch, Zone};
use mission::{Mission, Phase, Phone, Sight};
use ped::{Gait, Ped};
use police::Heat;
use traffic::{Ai, Chase, Role, Sense};

/// The game's identity, which a save carries and a load checks: change `logic` when a change
/// to the rules makes an older save mean something else.
pub const IDENTITY: Identity = Identity {
    logic: 0x686f_7477_6972_0003,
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
pub const ACTIONS: [&str; 3] = ["act", "handbrake", "horn"];

/// The player: where, which way they face, the car they drive and how fast it goes.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Player {
    pub pos: Vec2,
    pub facing: f32,
    pub car: u8,
    pub speed: f32,
}

/// What the page's readout shows: speed in tenths of a tile a second; what the player is
/// in: 0 on foot, else 1 coupe, 2 sedan, 3 taxi, 4 police cruiser; the stars, the score,
/// whether the BUSTED banner is up; the multiplier; the job (0 none, 1 Rush Drop, 2 Scrap
/// Job, 3 Go Dark), its seconds left and rams landed; whether the phones ring; the last
/// job's result while its banner shows (0 none, 1 done, 2 failed) and what it paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Readout {
    pub speed: u32,
    pub mode: u8,
    pub wanted: u8,
    pub score: u32,
    pub busted: bool,
    pub multiplier: u8,
    pub job: u8,
    pub left: u16,
    pub hits: u8,
    pub ringing: bool,
    pub result: u8,
    pub paid: u32,
}

components! {
    saved: [Player, Car, Ai, Ped, Phone],
    resources: [Touch, Heat, Mission],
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
/// Model, position and heading of each parked car: coupe, sedan, taxi, all at the curb.
const PARKED: [(u8, Vec2, f32); 3] = [
    (0, Vec2::new(22.5, 12.0), 0.0),
    (1, Vec2::new(22.5, 7.0), 0.0),
    (2, Vec2::new(25.5, 10.0), 0.0),
];
/// Where a busted player is let go: the precinct's sidewalk corner.
pub const PRECINCT: Vec2 = Vec2::new(47.0, 7.0);
/// How many cars of traffic and how many cruisers the streets keep.
pub const TRAFFIC: usize = 10;
pub const COPS: usize = 3;
/// How many pedestrians walk the sidewalks.
pub const PEDS: u8 = 16;
/// Lane speeds, tiles a second: traffic, a cruiser on patrol, a cruiser in pursuit.
const CRUISE: f32 = 5.5;
const PATROL: f32 = 6.0;
const PURSUIT: f32 = 11.0;
/// How fast a car must go to knock a pedestrian down.
const KNOCK: f32 = 3.0;
/// How near a cruiser must be to chase straight at the player rather than by the roads.
const DIRECT: f32 = 9.0;
/// A new car never appears nearer the player than this, and a left car vanishes past `FAR`.
const APPEAR: f32 = 22.0;
const FAR: f32 = 32.0;

/// Mid-block lane spot `n` of the 48: road, segment, axis and way.
fn lane_spot(n: u64) -> (Vec2, u8) {
    let n = (n % 48) as u8;
    let (road, segment) = (n % 4, (n / 4) % 3);
    let (horizontal, back) = ((n / 12) % 2 == 1, n / 24 == 1);
    let dir = match (horizontal, back) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    let mid = (city::road_centre(segment) + city::road_centre(segment + 1)) * 0.5;
    let line = traffic::lane(dir, road);
    let pos = if horizontal {
        Vec2::new(mid, line)
    } else {
        Vec2::new(line, mid)
    };
    (pos, dir)
}

/// The lowest car id not in use.
fn free_id(cars: &[(Entity, Car, Option<Ai>)]) -> u8 {
    (0..ON_FOOT)
        .find(|id| cars.iter().all(|(_, car, _)| car.id != *id))
        .unwrap_or(ON_FOOT - 1)
}

pub struct TheGame;

impl Game for TheGame {
    type Args = Args;

    fn registration() -> Registration {
        Registration::new()
            .hz(60)
            .pause("paused")
            .list(list())
            .list(exact_game_2d::list())
            .list(exact_game_audio::list())
            .list(exact_game_render_core::list())
            .list(exact_game_tiles::list())
            .list(publish::list())
            .paged::<Layer>()
    }

    fn setup(world: &mut World, _: &Args) {
        world.insert_resource(city::layer());
        world.insert_resource(Touch::default());
        world.insert_resource(Heat::default());
        world.insert_resource(Mission::default());
        for (index, at) in mission::PHONES.into_iter().enumerate() {
            world.spawn((Phone { index: index as u8 }, Transform(pose(at, 0.0))));
        }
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
        let mut id = PARKED.len() as u8;
        let mut n = 0u64;
        while usize::from(id) < PARKED.len() + TRAFFIC + COPS {
            let (pos, dir) = lane_spot(n * 7 + 3);
            n += 1;
            if (pos - SPAWN).length_squared() < 26.0 * 26.0 {
                continue;
            }
            let traffic = usize::from(id) < PARKED.len() + TRAFFIC;
            let (model, role) = if traffic {
                (id % 3, Role::Traffic)
            } else {
                (car::POLICE, Role::Cop)
            };
            let heading = traffic::heading(dir);
            let car = Car::new(model, id, pos, heading);
            world.spawn((car, Ai::new(role, dir), Transform(pose(pos, heading))));
            id += 1;
        }
        for i in 0..PEDS {
            let ped = Ped::at_node((u16::from(i) * 7 % 36) as u8, i % 3);
            world.spawn((ped, Transform(pose(ped.pos, 0.0))));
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
    let mut heat = *world.resource::<Heat>();
    let mut mission = *world.resource::<Mission>();
    let mut heard: Vec<SoundId> = Vec::new();
    let (player_entity, mut player) = {
        let mut players = world.query::<&Player>();
        let (entity, player) = players.iter().next().expect("the player");
        (entity, *player)
    };
    let mut cars: Vec<(Entity, Car, Option<Ai>)> = world
        .query::<(&Car, Option<&Ai>)>()
        .iter()
        .map(|(entity, (car, ai))| (entity, *car, ai.copied()))
        .collect();
    let before = cars.clone();
    let mut peds: Vec<(Entity, Ped)> = world
        .query::<&Ped>()
        .iter()
        .map(|(entity, ped)| (entity, *ped))
        .collect();
    let mut thrown: Vec<Ped> = Vec::new();

    if intent.act {
        if let Some(ped) = toggle(&mut player, &mut cars, &layer, &mut heat, &mission) {
            thrown.push(ped);
        }
    }
    if intent.horn && player.car != ON_FOOT {
        heard.push(sound::HORN);
    }

    // Every computer driver decides from the same snapshot of the street.
    let snapshot: Vec<Car> = cars.iter().map(|(_, car, _)| *car).collect();
    let mut people: Vec<Vec2> = peds
        .iter()
        .filter(|(_, ped)| !ped.down())
        .map(|(_, ped)| ped.pos)
        .collect();
    if player.car == ON_FOOT {
        people.push(player.pos);
    }
    let sense = Sense {
        cars: &snapshot,
        people: &people,
        layer: &layer,
    };
    let mut intents: Vec<Option<Intent>> = Vec::with_capacity(cars.len());
    for (_, car, ai) in cars.iter_mut() {
        let driver = match ai {
            None => (car.id == player.car).then_some(intent),
            Some(ai) => {
                let pursuing = ai.role == Role::Cop && heat.wanted > 0;
                let chase = pursuing.then(|| {
                    let gap = player.pos - car.pos;
                    let near = gap.length_squared() < DIRECT * DIRECT;
                    Chase {
                        target: player.pos,
                        direct: near && traffic::clear_line(&layer, car.pos, player.pos),
                    }
                });
                let cruise = match (ai.role, pursuing) {
                    (Role::Traffic, _) => CRUISE,
                    (Role::Cop, false) => PATROL,
                    (Role::Cop, true) => PURSUIT,
                };
                let roll = world.roll(u64::from(car.id), "turn");
                Some(traffic::drive(ai, car, &sense, cruise, chase, roll))
            }
        };
        intents.push(driver);
    }
    let pace = cars
        .iter()
        .find(|(_, car, _)| car.id == player.car)
        .map(|(_, car, _)| car.speed());
    let (mut crashed, mut struck) = (false, false);
    let hunting = mission.phase == Phase::Active && mission.kind == mission::Kind::Wreck;
    for ((_, car, _), driver) in cars.iter_mut().zip(intents) {
        car::step(car, driver, &layer);
    }
    for i in 0..cars.len() {
        let (first, rest) = cars.split_at_mut(i + 1);
        let a = &mut first[i];
        for b in rest.iter_mut() {
            let closing = (a.1.vel - b.1.vel).length_squared();
            let touched = car::bump(&mut a.1, &mut b.1, &layer);
            let cop = |ai: &Option<Ai>| ai.is_some_and(|ai| ai.role == Role::Cop);
            let rammed = (a.1.id == player.car && cop(&b.2)) || (b.1.id == player.car && cop(&a.2));
            if touched && rammed && closing > 16.0 {
                heat.ram();
            }
            let mine = a.1.id == player.car || b.1.id == player.car;
            crashed |= touched && mine && closing > 16.0;
            let marked = (a.1.id == player.car && b.1.id == mission.target)
                || (b.1.id == player.car && a.1.id == mission.target);
            struck |= touched && hunting && marked && closing > mission::WRECK_CLOSING;
        }
    }
    match cars.iter().find(|(_, car, _)| car.id == player.car) {
        Some((_, car, _)) => {
            player.pos = car.pos;
            player.facing = car.heading;
            player.speed = car.speed();
            crashed |= pace.is_some_and(|pace| pace - car.speed() > 3.5);
        }
        None => {
            player.speed = 0.0;
            walk(&mut player, intent.stick, &cars, &layer);
        }
    }

    if crashed {
        heard.push(sound::CRASH);
    }

    // Pedestrians walk, dodge, and go down under a fast car.
    let moved: Vec<Car> = cars.iter().map(|(_, car, _)| *car).collect();
    let mut gone: Vec<Entity> = Vec::new();
    for (entity, ped) in peds.iter_mut() {
        let roll = world.roll(*entity, "ped");
        if !ped::step(ped, &moved, &layer, roll) {
            gone.push(*entity);
            continue;
        }
        if ped.down() {
            continue;
        }
        for car in &moved {
            if car.clearance(ped.pos) < 0.2 && car.speed() > KNOCK {
                ped.gait = Gait::Down;
                ped.timer = ped::DOWN_TICKS;
                if car.id == player.car {
                    heat.score += mission.pay(100);
                    heat.crime();
                    heard.push(sound::THUD);
                }
                break;
            }
        }
    }

    // The law.
    let mut nearest = f32::MAX;
    let mut pinned = false;
    for (_, car, ai) in &cars {
        if ai.is_some_and(|ai| ai.role == Role::Cop) {
            nearest = nearest.min((car.pos - player.pos).length_squared());
            pinned |=
                car.clearance(player.pos) < police::BUST_RANGE && player.speed < police::BUST_SPEED;
        }
    }
    let nearest = if nearest == f32::MAX {
        nearest
    } else {
        exact_game_core::math::sqrt(nearest)
    };
    let busted = heat.step(nearest, pinned);
    if busted {
        player.car = ON_FOOT;
        player.pos = PRECINCT;
        player.speed = 0.0;
    }

    // The payphones and the job running.
    let traffic: Vec<(u8, Vec2)> = cars
        .iter()
        .filter(|(_, _, ai)| ai.is_some_and(|ai| ai.role == Role::Traffic))
        .map(|(_, car, _)| (car.id, car.pos))
        .collect();
    let sight = Sight {
        tick: world.tick().0,
        player: player.pos,
        on_foot: player.car == ON_FOOT,
        driving: player.car != ON_FOOT,
        target: cars
            .iter()
            .find(|(_, car, _)| car.id == mission.target)
            .map(|(_, car, _)| car.pos),
        rammed: struck,
        busted,
        traffic: &traffic,
        roll: world.roll(u64::from(mission.jobs), "job"),
    };
    mission.step(&mut heat, &sight, &mut heard);

    // Keep the streets stocked: a car appears out of sight; a left car out of sight goes.
    let mut leaving: Vec<Entity> = Vec::new();
    let mut fresh: Vec<(Car, Ai)> = Vec::new();
    if world.tick().0 % 60 == 30 {
        let far = |pos: Vec2, range: f32| (pos - player.pos).length_squared() > range * range;
        for (entity, car, ai) in &cars {
            let left = ai.is_none() && car.id != player.car && usize::from(car.id) >= PARKED.len();
            if left && far(car.pos, FAR) {
                leaving.push(*entity);
            }
        }
        let count = |role: Role| {
            cars.iter()
                .filter(|(_, _, ai)| ai.is_some_and(|ai| ai.role == role))
                .count()
        };
        let role = if count(Role::Cop) < COPS {
            Some(Role::Cop)
        } else if count(Role::Traffic) < TRAFFIC {
            Some(Role::Traffic)
        } else {
            None
        };
        if let Some(role) = role {
            let (pos, dir) = lane_spot(world.roll(0u64, "appear"));
            let clear = cars.iter().all(|(_, car, _)| car.clearance(pos) > 2.5);
            if clear && far(pos, APPEAR) {
                let id = free_id(&cars);
                let model = match role {
                    Role::Cop => car::POLICE,
                    Role::Traffic => id % 3,
                };
                fresh.push((
                    Car::new(model, id, pos, traffic::heading(dir)),
                    Ai::new(role, dir),
                ));
            }
        }
    }

    if *world.resource::<Heat>() != heat {
        *world.resource_mut::<Heat>() = heat;
    }
    if *world.resource::<Mission>() != mission {
        *world.resource_mut::<Mission>() = mission;
    }
    for ((entity, car, ai), (_, was, had)) in cars.iter().zip(before.iter()) {
        if *car != *was {
            *world.require_mut::<Car>(*entity) = *car;
            world.require_mut::<Transform>(*entity).0 = pose(car.pos, car.heading);
        }
        match (ai, had) {
            (Some(ai), Some(had)) if ai != had => *world.require_mut::<Ai>(*entity) = *ai,
            (None, Some(_)) => {
                world.remove::<Ai>(*entity);
            }
            _ => {}
        }
    }
    for (entity, ped) in &peds {
        if *world.require::<Ped>(*entity) != *ped {
            *world.require_mut::<Ped>(*entity) = *ped;
            world.require_mut::<Transform>(*entity).0 = pose(ped.pos, ped.facing);
        }
    }
    for entity in gone.into_iter().chain(leaving) {
        world.despawn(entity);
    }
    for ped in thrown {
        world.spawn((ped, Transform(pose(ped.pos, ped.facing))));
    }
    for (car, ai) in fresh {
        world.spawn((car, ai, Transform(pose(car.pos, car.heading))));
    }
    if *world.require::<Player>(player_entity) != player {
        *world.require_mut::<Player>(player_entity) = player;
        world.require_mut::<Transform>(player_entity).0 = pose(player.pos, player.facing);
    }
    for sound in heard {
        audio::play(world, sound);
    }
}

/// Whether a person's body fits at `at`: clear of buildings, trees, water and cars.
fn fits(at: Vec2, cars: &[(Entity, Car, Option<Ai>)], layer: &Layer) -> bool {
    !layer.overlap(at, Vec2::splat(BODY))
        && cars
            .iter()
            .all(|(_, car, _)| car.clearance(at) >= BODY + 0.02)
}

fn walk(player: &mut Player, stick: Vec2, cars: &[(Entity, Car, Option<Ai>)], layer: &Layer) {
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

/// How slow a driven car must be to be jacked.
const JACK_SPEED: f32 = 6.0;

/// Gets into the nearest car in reach, pulling out its driver if it has one (a crime), or
/// out of the one being driven onto the first free spot. Returns the thrown-out driver.
fn toggle(
    player: &mut Player,
    cars: &mut [(Entity, Car, Option<Ai>)],
    layer: &Layer,
    heat: &mut Heat,
    mission: &Mission,
) -> Option<Ped> {
    if player.car == ON_FOOT {
        let mut nearest: Option<(f32, usize)> = None;
        for (i, (_, car, _)) in cars.iter().enumerate() {
            let gap = car.clearance(player.pos);
            let slow = car.speed() < JACK_SPEED;
            if gap <= REACH && slow && nearest.is_none_or(|(best, _)| gap < best) {
                nearest = Some((gap, i));
            }
        }
        let (_, i) = nearest?;
        let (_, car, ai) = &mut cars[i];
        player.car = car.id;
        let driver = ai.take()?;
        heat.crime();
        heat.score += mission.pay(50);
        if driver.role == Role::Cop {
            heat.crime();
        }
        let side = car::right(car.heading);
        let away = if (player.pos - car.pos).dot(side) > 0.0 {
            -side
        } else {
            side
        };
        return Some(Ped::thrown(car.pos + away * 0.9, away, car.id % 3));
    }
    let (_, car, _) = *cars.iter().find(|(_, car, _)| car.id == player.car)?;
    let (side, ahead) = (car::right(car.heading), car::forward(car.heading));
    let spots = [-side, side, -ahead * 1.7, ahead * 1.7]
        .into_iter()
        .flat_map(|offset| [offset * 1.0, offset * 1.5])
        .map(|offset| car.pos + offset);
    let others: Vec<(Entity, Car, Option<Ai>)> = cars
        .iter()
        .copied()
        .filter(|(_, c, _)| c.id != car.id)
        .collect();
    for spot in spots {
        let clear = !layer.overlap(spot, Vec2::splat(BODY)) && car.clearance(spot) >= BODY + 0.02;
        if clear && fits(spot, &others, layer) {
            player.pos = spot;
            player.car = ON_FOOT;
            return None;
        }
    }
    None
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
#[cfg(target_arch = "wasm32")]
exact_game_web_sound::export!(sound::bank());
