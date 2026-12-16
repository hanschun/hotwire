//! Hotwire's hostless tests: scenarios that walk, steal a car, drive and get out, by key and
//! by touch, and the drive `game prove` runs natively and as wasm32 (`examples/drive.rs`).
use exact_game_core::math::Vec2;
use exact_game_core::{Player, PointerPhase, Read, Sim};
use exact_game_scenario::{
    Condition, ConditionValue, Expect, Pin, PlayerStart, Scenario, Start, Step, ViewStart,
};
use exact_game_tiles::Layer;
use hotwire::car::Car;
use hotwire::{Args, Player as Person, TheGame, IDENTITY, ON_FOOT, SEED};

const MOVE: &str = "move";

fn start() -> Start {
    Start::new(&Args::default(), SEED, IDENTITY)
        .player(PlayerStart::new(
            Player(0),
            &["move", "act", "handbrake", "horn"],
        ))
        .view(ViewStart::new(0, 640.0, 360.0, 1.0))
}

fn person(read: &Read) -> Person {
    let mut people = read.query::<&Person>();
    let found = people.iter().next().map(|(_, person)| *person);
    found.expect("the person")
}

fn car(read: &Read, id: u8) -> Car {
    let mut cars = read.query::<&Car>();
    let found = cars
        .iter()
        .find(|(_, car)| car.id == id)
        .map(|(_, car)| *car);
    found.expect("the car")
}

/// The car the player drives, or the coupe.
fn driven(read: &Read) -> Car {
    let id = person(read).car;
    car(read, if id == ON_FOOT { 0 } else { id })
}

fn when(name: &'static str, check: fn(&Read) -> ConditionValue) -> Expect {
    Expect::world(Condition::new(name, check))
}

fn blocked(read: &Read) -> ConditionValue {
    let p = person(read);
    ConditionValue::new(
        p.pos.x > 20.25 && p.pos.x < 20.6 && p.car == ON_FOOT,
        format!("at {:?}", p.pos),
    )
}

fn walked(read: &Read) -> ConditionValue {
    let p = person(read);
    ConditionValue::new(
        p.pos.y > 15.0 && p.pos.x > 20.4 && p.pos.x < 20.6,
        format!("at {:?}", p.pos),
    )
}

fn entered(read: &Read) -> ConditionValue {
    let p = person(read);
    ConditionValue::new(p.car == 0, format!("car {}", p.car))
}

fn accelerated(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(
        c.pos.y > 20.0 && c.speed() > 12.0 && c.slip() < 0.5,
        format!("{:?} speed {}", c.pos, c.speed()),
    )
}

fn steered(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(c.heading < -0.3, format!("heading {}", c.heading))
}

fn braked(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(
        c.speed() < 4.0 && c.pos.y > 20.0,
        format!("speed {}", c.speed()),
    )
}

fn gripping(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(
        c.slip() < 2.0 && c.speed() > 8.0,
        format!("slip {} speed {}", c.slip(), c.speed()),
    )
}

fn drifting(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(c.slip() > 3.0, format!("slip {}", c.slip()))
}

fn turned_left(read: &Read) -> ConditionValue {
    let c = driven(read);
    ConditionValue::new(c.heading > 1.2, format!("heading {}", c.heading))
}

/// Left at the building and straight on: the car stops against it, outside it.
fn wall(read: &Read) -> ConditionValue {
    let c = driven(read);
    let layer = read.resource::<Layer>();
    let inside = [-0.5f32, 0.0, 0.5].into_iter().any(|along| {
        let at = c.pos + hotwire::car::forward(c.heading) * along;
        layer.overlap(at, Vec2::splat(0.45))
    });
    ConditionValue::new(
        !inside && c.pos.x > 20.3 && c.pos.x < 21.6,
        format!("{:?} speed {}", c.pos, c.speed()),
    )
}

fn exited(read: &Read) -> ConditionValue {
    let p = person(read);
    let layer = read.resource::<Layer>();
    let c = car(read, 0);
    let free = !layer.overlap(p.pos, Vec2::splat(0.28)) && c.clearance(p.pos) >= 0.28;
    ConditionValue::new(
        p.car == ON_FOOT && free && c.clearance(p.pos) < 2.5,
        format!("{:?} car {}", p.pos, p.car),
    )
}

fn touch_walked(read: &Read) -> ConditionValue {
    let p = person(read);
    ConditionValue::new(
        p.pos.y > 15.0 && p.car == ON_FOOT,
        format!("at {:?}", p.pos),
    )
}

fn touch_drove(read: &Read) -> ConditionValue {
    let c = car(read, 0);
    ConditionValue::new(
        c.pos.y > 20.0 && c.speed() > 8.0,
        format!("{:?} speed {}", c.pos, c.speed()),
    )
}

fn pin(world: u64, emitted: u64) -> Expect {
    Expect::pin(Pin {
        world: Some(world),
        emitted: Some(emitted),
        state: None,
    })
}

/// Walks east to the coupe and gets in.
fn to_the_coupe(scenario: Scenario) -> Scenario {
    scenario
        .step(Step::axis(Player(0), MOVE, [1.0, -0.5]))
        .step(Step::advance(25))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
        .step(Step::press(Player(0), "act"))
        .expect(when("entered", entered))
}

fn tap(player: Player, view: u32, at: [f32; 2]) -> [Step; 2] {
    [
        Step::pointer(player, view, PointerPhase::Down, at),
        Step::pointer(player, view, PointerPhase::Up, at),
    ]
}

#[test]
fn walking_into_a_building_stops_at_its_wall() {
    Scenario::new("blocked by a building", start())
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(30))
        .expect(when("walked", walked))
        .step(Step::axis(Player(0), MOVE, [-1.0, 0.0]))
        .step(Step::advance(120))
        .expect(when("blocked", blocked))
        .run::<TheGame>()
        .assert();
}

#[test]
fn walking_to_a_car_and_getting_in() {
    to_the_coupe(Scenario::new("enter the coupe", start()))
        .run::<TheGame>()
        .assert();
}

#[test]
fn driving_steering_and_braking() {
    let scenario = to_the_coupe(Scenario::new("drive", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(120))
        .expect(when("accelerated", accelerated))
        .expect(when("gripping", gripping))
        .step(Step::axis(Player(0), MOVE, [1.0, 1.0]))
        .step(Step::advance(30))
        .expect(when("steered", steered))
        .step(Step::axis(Player(0), MOVE, [0.0, -1.0]))
        .step(Step::advance(90));
    scenario.run::<TheGame>().assert();
}

#[test]
fn braking_stops_the_car() {
    to_the_coupe(Scenario::new("brake", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(120))
        .step(Step::axis(Player(0), MOVE, [0.0, -1.0]))
        .step(Step::advance(70))
        .expect(when("braked", braked))
        .run::<TheGame>()
        .assert();
}

#[test]
fn the_handbrake_slides_the_car() {
    to_the_coupe(Scenario::new("drift", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(120))
        .step(Step::axis(Player(0), MOVE, [1.0, 1.0]))
        .step(Step::hold(Player(0), "handbrake", 20))
        .expect(when("drifting", drifting))
        .run::<TheGame>()
        .assert();
}

#[test]
fn hitting_a_building_stops_the_car_outside_it() {
    to_the_coupe(Scenario::new("wall", start()))
        .step(Step::axis(Player(0), MOVE, [-1.0, 1.0]))
        .step(Step::wait(Condition::new("turned left", turned_left), 120))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(60))
        .expect(when("wall", wall))
        .run::<TheGame>()
        .assert();
}

#[test]
fn getting_out_lands_on_a_free_spot() {
    to_the_coupe(Scenario::new("exit", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
        .step(Step::press(Player(0), "act"))
        .expect(when("exited", exited))
        .run::<TheGame>()
        .assert();
}

#[test]
fn one_finger_walks_gets_in_and_drives() {
    // Left half: drag up from the anchor walks north. Top right: tap. Bottom right: hold.
    let mut scenario = Scenario::new("touch", start())
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Down,
            [100.0, 250.0],
        ))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Move,
            [100.0, 190.0],
        ))
        .step(Step::advance(30))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Up,
            [100.0, 190.0],
        ))
        .expect(when("touch walked", touch_walked));
    // Back to the coupe by keys, then enter with a tap at the top right.
    scenario = scenario
        .step(Step::axis(Player(0), MOVE, [1.0, -1.0]))
        .step(Step::advance(45))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]));
    for step in tap(Player(0), 0, [500.0, 50.0]) {
        scenario = scenario.step(step);
    }
    scenario = scenario
        .expect(when("entered", entered))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Down,
            [100.0, 250.0],
        ))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Move,
            [100.0, 160.0],
        ))
        .step(Step::advance(150))
        .expect(when("touch drove", touch_drove))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Up,
            [100.0, 160.0],
        ))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Down,
            [500.0, 300.0],
        ))
        .step(Step::advance(30))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Up,
            [500.0, 300.0],
        ));
    scenario.run::<TheGame>().assert();
}

/// What `game prove` runs: fixed steps and pins, keys and touch both.
pub fn drive() -> Scenario {
    let mut scenario = Scenario::new("a walk, a carjack, a drift and a touch", start())
        .step(Step::axis(Player(0), MOVE, [1.0, -0.5]))
        .step(Step::advance(25))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
        .step(Step::press(Player(0), "act"))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(100))
        .expect(pin(0xcf4ef1cb59455033, 0xa21fd150a1f42253))
        .step(Step::axis(Player(0), MOVE, [1.0, 1.0]))
        .step(Step::hold(Player(0), "handbrake", 25))
        .step(Step::advance(40))
        .expect(pin(0xd86c185cab00832b, 0xed59572a9e10508d))
        .step(Step::axis(Player(0), MOVE, [0.0, -1.0]))
        .step(Step::advance(80))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
        .step(Step::press(Player(0), "act"))
        .expect(pin(0x1cb6b0cf0236376c, 0xf05ed1a156c9269d));
    for step in tap(Player(0), 0, [500.0, 50.0]) {
        scenario = scenario.step(step);
    }
    scenario
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Down,
            [100.0, 250.0],
        ))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Move,
            [160.0, 200.0],
        ))
        .step(Step::advance(60))
        .step(Step::pointer(
            Player(0),
            0,
            PointerPhase::Up,
            [160.0, 200.0],
        ))
        .expect(pin(0x4cdd6e34ad7ad38c, 0xf05ed1a156c9269d))
}

#[test]
fn the_drive_plays_to_its_pins() {
    drive().run::<TheGame>().assert();
}

#[test]
fn a_save_loads_back_and_replays_to_an_equal_world() {
    to_the_coupe(Scenario::new("save and replay", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(60))
        .step(Step::save_load())
        .step(Step::advance(30))
        .step(Step::rollback(10))
        .step(Step::record_replay())
        .run::<TheGame>()
        .assert();
}

#[test]
fn a_save_loads_back_to_an_equal_hash() {
    let mut sim = Sim::new::<TheGame>(Args::default(), SEED, IDENTITY).unwrap();
    sim.step(30);
    let loaded = Sim::load::<TheGame>(&sim.save()).unwrap();
    assert_eq!(loaded.hash(), sim.hash());
}

#[test]
fn the_same_start_hashes_the_same() {
    let hash = || {
        let mut sim = Sim::new::<TheGame>(Args::default(), SEED, IDENTITY).unwrap();
        sim.step(120);
        sim.hash()
    };
    assert_eq!(hash(), hash());
}

/// The check is seen to fail: a pin one bit off is refused.
#[test]
fn seeded_moved_pin_is_refused() {
    let moved = Scenario::new("moved pin", start())
        .step(Step::advance(5))
        .expect(pin(1, 1));
    assert!(!moved.run::<TheGame>().passed(), "a moved pin passed");
}

/// The check is seen to fail: a player who never moves is not where the walk puts them.
#[test]
fn seeded_standing_still_is_refused() {
    let still = Scenario::new("still", start())
        .step(Step::advance(30))
        .expect(when("walked", walked));
    assert!(!still.run::<TheGame>().passed(), "standing still walked");
}

// ---- Milestone 2: traffic, pedestrians and the law ----

fn heat(read: &Read) -> hotwire::police::Heat {
    *read.resource::<hotwire::police::Heat>()
}

fn drivers(read: &Read) -> Vec<(Car, hotwire::traffic::Ai)> {
    let mut cars = read.query::<(&Car, Option<&hotwire::traffic::Ai>)>();
    let found = cars
        .iter()
        .filter_map(|(_, (car, ai))| ai.map(|ai| (*car, *ai)))
        .collect();
    found
}

fn peds(read: &Read) -> Vec<hotwire::ped::Ped> {
    let mut peds = read.query::<&hotwire::ped::Ped>();
    let found = peds.iter().map(|(_, ped)| *ped).collect();
    found
}

fn on_road(at: Vec2) -> bool {
    use hotwire::city::road_centre;
    use hotwire::traffic::road_at;
    let near = |v: f32| (v - road_centre(road_at(v))).abs() < 2.0;
    near(at.x) || near(at.y)
}

fn traffic_flows(read: &Read) -> ConditionValue {
    let layer = read.resource::<Layer>();
    let cars = drivers(read);
    let walled = cars
        .iter()
        .filter(|(c, _)| hotwire::car::hits_wall(&layer, c.pos, c.heading))
        .count();
    let off_road = cars.iter().filter(|(c, _)| !on_road(c.pos)).count();
    let turns: u32 = cars.iter().map(|(_, ai)| u32::from(ai.turns)).sum();
    let speed: f32 = cars.iter().map(|(c, _)| c.speed()).sum::<f32>() / cars.len() as f32;
    ConditionValue::new(
        cars.len() >= 12 && walled == 0 && off_road == 0 && turns >= 4 && speed > 2.0,
        format!(
            "{} drivers, {walled} in walls, {off_road} off road, {turns} turns, mean speed {speed} {:?}",
            cars.len(), cars.iter().take(5).map(|(c, a)| (c.pos, c.heading, c.speed(), a.dir, a.turn, a.stuck, a.reverse, a.ghost)).collect::<Vec<_>>()
        ),
    )
}

/// Cars between intersections keep to the right-hand lane of their road.
fn in_lane(read: &Read) -> ConditionValue {
    use hotwire::traffic::{lane, road_at};
    let cars = drivers(read);
    let mut checked = 0;
    let mut out = 0;
    for (c, ai) in &cars {
        let vertical = ai.dir % 2 == 0;
        let (across, along) = if vertical {
            (c.pos.x, c.pos.y)
        } else {
            (c.pos.y, c.pos.x)
        };
        let mid_block = !on_road(if vertical {
            Vec2::new(99.0, along)
        } else {
            Vec2::new(along, 99.0)
        });
        if mid_block && c.speed() > 2.0 {
            checked += 1;
            if (across - lane(ai.dir, road_at(across))).abs() > 0.45 {
                out += 1;
            }
        }
    }
    ConditionValue::new(
        checked >= 3 && out == 0,
        format!("{out} of {checked} out of lane"),
    )
}

fn stopped_beside(read: &Read) -> ConditionValue {
    let p = person(read);
    let near = drivers(read)
        .into_iter()
        .find(|(c, _)| c.clearance(p.pos) < 1.3 && c.speed() < 0.5);
    let closest = drivers(read)
        .into_iter()
        .map(|(c, _)| (c.clearance(p.pos), c.speed(), c.pos))
        .fold(
            (f32::MAX, 0.0, Vec2::ZERO),
            |a, b| if b.0 < a.0 { b } else { a },
        );
    ConditionValue::new(
        near.is_some(),
        format!("player at {:?}, closest driver {closest:?}", p.pos),
    )
}

fn jacked(read: &Read) -> ConditionValue {
    let p = person(read);
    let h = heat(read);
    let thrown = peds(read).iter().filter(|ped| ped.temp).count();
    let still_driven = drivers(read).iter().any(|(c, _)| c.id == p.car);
    ConditionValue::new(
        p.car != ON_FOOT && !still_driven && h.wanted >= 1 && h.score >= 50 && thrown == 1,
        format!(
            "car {} wanted {} score {} thrown {thrown}",
            p.car, h.wanted, h.score
        ),
    )
}

fn thrown_flees(read: &Read) -> ConditionValue {
    let p = person(read);
    let ped = peds(read).into_iter().find(|ped| ped.temp);
    ConditionValue::new(
        ped.is_some_and(|ped| (ped.pos - p.pos).length() > 1.8),
        format!("{:?} from {:?}", ped.map(|ped| ped.pos), p.pos),
    )
}

fn pursued(read: &Read) -> ConditionValue {
    let p = person(read);
    let cops: Vec<f32> = drivers(read)
        .iter()
        .filter(|(_, ai)| ai.role == hotwire::traffic::Role::Cop)
        .map(|(c, _)| (c.pos - p.pos).length())
        .collect();
    let nearest = cops.iter().copied().fold(f32::MAX, f32::min);
    ConditionValue::new(
        heat(read).wanted > 0 && nearest < 6.0,
        format!("nearest cop {nearest}"),
    )
}

fn busted(read: &Read) -> ConditionValue {
    let p = person(read);
    let h = heat(read);
    ConditionValue::new(
        h.flash > 0
            && h.wanted == 0
            && p.car == ON_FOOT
            && (p.pos - hotwire::PRECINCT).length() < 0.01,
        format!("flash {} wanted {} at {:?}", h.flash, h.wanted, p.pos),
    )
}

fn walkers_on_sidewalks(read: &Read) -> ConditionValue {
    let layer = read.resource::<Layer>();
    let all = peds(read);
    let stuck = all
        .iter()
        .filter(|ped| layer.overlap(ped.pos, Vec2::splat(0.2)))
        .count();
    ConditionValue::new(
        all.len() == 16 && stuck == 0,
        format!("{} peds, {stuck} in walls", all.len()),
    )
}

fn someone_crossing(read: &Read) -> ConditionValue {
    let crossing = peds(read)
        .iter()
        .filter(|ped| !ped.down() && on_road(ped.pos))
        .count();
    ConditionValue::new(crossing > 0, format!("{crossing} on a crossing"))
}

/// Walks east off the curb into the northbound lane beside the start.
fn into_the_lane(scenario: Scenario) -> Scenario {
    scenario
        .step(Step::axis(Player(0), MOVE, [1.0, 0.0]))
        .step(Step::advance(67))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
}

/// A car of traffic stops for the player standing in its lane, who pulls its driver out.
fn jack_traffic(scenario: Scenario) -> Scenario {
    into_the_lane(scenario)
        .step(Step::wait(
            Condition::new("traffic stopped beside", stopped_beside),
            3000,
        ))
        .step(Step::press(Player(0), "act"))
        .expect(when("jacked", jacked))
}

#[test]
fn traffic_keeps_its_lanes_and_turns_at_intersections() {
    Scenario::new("traffic", start())
        .step(Step::advance(300))
        .expect(when("in lane", in_lane))
        .step(Step::advance(600))
        .expect(when("traffic flows", traffic_flows))
        .expect(when("in lane", in_lane))
        .run::<TheGame>()
        .assert();
}

#[test]
fn traffic_stops_for_the_player_and_its_driver_is_thrown_out() {
    jack_traffic(Scenario::new("carjack traffic", start()))
        .step(Step::advance(40))
        .expect(when("thrown driver flees", thrown_flees))
        .run::<TheGame>()
        .assert();
}

#[test]
fn pedestrians_walk_the_sidewalks_and_cross_at_the_zebras() {
    Scenario::new("pedestrians", start())
        .step(Step::advance(120))
        .expect(when("on sidewalks", walkers_on_sidewalks))
        .step(Step::wait(
            Condition::new("someone crossing", someone_crossing),
            1800,
        ))
        .step(Step::advance(300))
        .expect(when("on sidewalks", walkers_on_sidewalks))
        .run::<TheGame>()
        .assert();
}

#[test]
fn a_pedestrian_dodges_a_fast_car() {
    use hotwire::ped::{self, Gait, Ped};
    let layer = hotwire::city::layer();
    let mut walker = Ped::at_node(0, 0);
    let mut car = Car::new(0, 9, walker.pos - Vec2::new(0.0, 2.5), 0.0);
    car.vel = Vec2::new(0.0, 9.0);
    let start = walker.pos;
    assert!(ped::step(&mut walker, &[car], &layer, 0));
    assert_eq!(walker.gait, Gait::Flee);
    for _ in 0..20 {
        ped::step(&mut walker, &[car], &layer, 0);
    }
    let sideways = (walker.pos - start)
        .dot(hotwire::car::right(car.heading))
        .abs();
    assert!(sideways > 0.8, "dodged only {sideways}");
}

#[test]
fn a_wanted_player_left_standing_is_chased_down_and_busted() {
    jack_traffic(Scenario::new("busted", start()))
        .step(Step::press(Player(0), "act"))
        .step(Step::wait(Condition::new("pursued", pursued), 2400))
        .step(Step::wait(Condition::new("busted", busted), 900))
        .run::<TheGame>()
        .assert();
}

#[test]
fn distance_from_the_cruisers_cools_the_wanted_level_and_closeness_does_not() {
    use hotwire::police::{Heat, EVADE_TICKS};
    let mut heat = Heat::default();
    heat.crime();
    heat.crime();
    assert_eq!(heat.wanted, 2);
    for _ in 0..EVADE_TICKS * 3 {
        assert!(!heat.step(5.0, false));
    }
    assert_eq!(heat.wanted, 2, "a cruiser in range let the stars drop");
    for _ in 0..EVADE_TICKS {
        heat.step(30.0, false);
    }
    assert_eq!(heat.wanted, 1);
    for _ in 0..EVADE_TICKS {
        heat.step(30.0, false);
    }
    assert_eq!(heat.wanted, 0);
}

#[test]
fn a_save_mid_chase_loads_back_and_replays_to_an_equal_world() {
    jack_traffic(Scenario::new("save mid chase", start()))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::advance(90))
        .step(Step::save_load())
        .step(Step::advance(120))
        .step(Step::rollback(20))
        .step(Step::record_replay())
        .run::<TheGame>()
        .assert();
}

/// The check is seen to fail: nobody gets busted while still free to walk away unwanted.
#[test]
fn seeded_unwanted_bust_is_refused() {
    let free = Scenario::new("never wanted", start())
        .step(Step::advance(200))
        .expect(when("busted", busted));
    assert!(
        !free.run::<TheGame>().passed(),
        "an unwanted player was busted"
    );
}

// ---- Milestone 3: payphones, jobs and the multiplier ----

use hotwire::mission::{self, Kind, Mission, Outcome, Phase, Sight};
use hotwire::police::Heat;

fn board(read: &Read) -> Mission {
    *read.resource::<Mission>()
}

fn up_the_sidewalk(read: &Read) -> ConditionValue {
    let p = person(read);
    ConditionValue::new(p.pos.y > 20.3, format!("at {:?}", p.pos))
}

fn answered(read: &Read) -> ConditionValue {
    let m = board(read);
    ConditionValue::new(
        m.phase == Phase::Active && m.jobs == 1 && m.kind == Kind::Delivery && m.timer > 0,
        format!("{:?} {:?} at {:?}", m.phase, m.kind, person(read).pos),
    )
}

fn phones(read: &Read) -> ConditionValue {
    let mut phones = read.query::<&mission::Phone>();
    let count = phones.iter().count();
    let m = board(read);
    ConditionValue::new(
        count == mission::PHONES.len() && m.ringing() && m.multiplier == 1,
        format!("{count} phones, {:?}", m.phase),
    )
}

/// Walks north up the sidewalk from the start, then west to the first payphone.
fn to_the_phone(scenario: Scenario) -> Scenario {
    scenario
        .expect(when("phones ring", phones))
        .step(Step::axis(Player(0), MOVE, [0.0, 1.0]))
        .step(Step::wait(
            Condition::new("up the sidewalk", up_the_sidewalk),
            200,
        ))
        .step(Step::axis(Player(0), MOVE, [-1.0, 0.0]))
        .step(Step::wait(Condition::new("answered", answered), 240))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
}

#[test]
fn walking_onto_a_ringing_payphone_answers_it() {
    to_the_phone(Scenario::new("answer the payphone", start()))
        .step(Step::advance(30))
        .expect(when("answered", answered))
        .run::<TheGame>()
        .assert();
}

/// The check is seen to fail: a player who never walks to a phone never answers it.
#[test]
fn seeded_unanswered_phone_is_refused() {
    let still = Scenario::new("never answered", start())
        .step(Step::advance(240))
        .expect(when("answered", answered));
    assert!(!still.run::<TheGame>().passed(), "a phone answered itself");
}

const FAR: Vec2 = Vec2::new(30.0, 30.0);

fn sight(player: Vec2, traffic: &[(u8, Vec2)]) -> Sight<'_> {
    Sight {
        tick: 1,
        player,
        on_foot: false,
        driving: true,
        target: traffic.first().map(|(_, at)| *at),
        rammed: false,
        busted: false,
        traffic,
        roll: 0,
    }
}

/// Ticks a job with the same sight until it ends, at most `limit` ticks.
fn run_out(board: &mut Mission, heat: &mut Heat, sight: &Sight, limit: u32) {
    let mut heard = Vec::new();
    for _ in 0..limit {
        if board.phase != Phase::Active {
            return;
        }
        board.step(heat, sight, &mut heard);
    }
}

#[test]
fn a_rush_drop_pays_when_a_car_reaches_the_drop_and_fails_when_the_clock_runs_out() {
    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::Delivery, 5, &mut heat, &sight(hotwire::SPAWN, &[]));
    let goal = board.waypoint().expect("a drop");
    assert!(
        (goal - hotwire::SPAWN).length() >= 18.0,
        "the drop {goal:?} is next door"
    );
    let mut walking = sight(goal, &[]);
    (walking.on_foot, walking.driving) = (true, false);
    run_out(&mut board, &mut heat, &walking, 30);
    assert_eq!(
        board.phase,
        Phase::Active,
        "walking onto the drop delivered"
    );
    run_out(&mut board, &mut heat, &sight(goal, &[]), 2);
    assert_eq!(
        (board.outcome, heat.score, board.multiplier),
        (Outcome::Passed, 1000, 2)
    );

    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::Delivery, 5, &mut heat, &sight(hotwire::SPAWN, &[]));
    let timer = u32::from(board.timer);
    run_out(&mut board, &mut heat, &sight(FAR, &[]), timer + 1);
    assert_eq!(
        (board.outcome, heat.score, board.phase),
        (Outcome::Failed, 0, Phase::Cooldown)
    );
}

#[test]
fn a_scrap_job_pays_after_three_rams_and_fails_when_the_mark_gets_away() {
    let mark = [(7u8, Vec2::new(22.0, 40.0))];
    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::Wreck, 0, &mut heat, &sight(FAR, &mark));
    assert_eq!((board.target, board.waypoint()), (7, Some(mark[0].1)));
    let mut ram = sight(FAR, &mark);
    ram.rammed = true;
    let mut heard = Vec::new();
    for hit in 1..=mission::WRECK_HITS {
        board.step(&mut heat, &ram, &mut heard);
        board.step(&mut heat, &ram, &mut heard);
        assert_eq!(
            board.hits,
            hit.min(mission::WRECK_HITS),
            "one ram counted twice"
        );
        run_out(&mut board, &mut heat, &sight(FAR, &mark), 40);
    }
    assert_eq!((board.outcome, heat.score), (Outcome::Passed, 1500));
    assert!(heard.contains(&hotwire::sound::PASS) && heard.contains(&hotwire::sound::BONUS));

    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::Wreck, 0, &mut heat, &sight(FAR, &mark));
    run_out(
        &mut board,
        &mut heat,
        &sight(FAR, &mark),
        u32::from(mission::WRECK_SECONDS) * 60 + 1,
    );
    assert_eq!(board.outcome, Outcome::Failed, "the clock ran out");

    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::Wreck, 0, &mut heat, &sight(FAR, &mark));
    let mut gone = sight(FAR, &mark);
    gone.target = None;
    run_out(&mut board, &mut heat, &gone, 2);
    assert_eq!(
        board.outcome,
        Outcome::Failed,
        "the mark left and the job ran on"
    );
}

#[test]
fn go_dark_starts_at_two_stars_pays_at_none_and_fails_on_the_clock_or_a_bust() {
    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::LoseHeat, 0, &mut heat, &sight(FAR, &[]));
    assert_eq!((heat.wanted, board.waypoint()), (2, None));
    run_out(&mut board, &mut heat, &sight(FAR, &[]), 60);
    assert_eq!(board.phase, Phase::Active, "it paid while still wanted");
    heat.wanted = 0;
    run_out(&mut board, &mut heat, &sight(FAR, &[]), 2);
    assert_eq!((board.outcome, heat.score), (Outcome::Passed, 1200));

    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::LoseHeat, 0, &mut heat, &sight(FAR, &[]));
    run_out(
        &mut board,
        &mut heat,
        &sight(FAR, &[]),
        u32::from(mission::DARK_SECONDS) * 60 + 1,
    );
    assert_eq!(board.outcome, Outcome::Failed);

    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.multiplier = 4;
    board.start(Kind::LoseHeat, 0, &mut heat, &sight(FAR, &[]));
    let mut bust = sight(FAR, &[]);
    bust.busted = true;
    run_out(&mut board, &mut heat, &bust, 1);
    assert_eq!((board.outcome, board.multiplier), (Outcome::Failed, 1));
}

#[test]
fn the_multiplier_climbs_per_job_to_five_scales_the_pay_and_resets_on_a_bust() {
    let (mut board, mut heat) = (Mission::default(), Heat::default());
    assert_eq!((board.multiplier, board.pay(100)), (1, 100));
    let mut paid = Vec::new();
    for _ in 0..6 {
        board.start(Kind::LoseHeat, 0, &mut heat, &sight(FAR, &[]));
        heat.wanted = 0;
        run_out(&mut board, &mut heat, &sight(FAR, &[]), 2);
        paid.push(board.paid);
    }
    assert_eq!(paid, [1200, 2400, 3600, 4800, 6000, 6000]);
    assert_eq!(
        (board.multiplier, board.pay(100)),
        (mission::MAX_MULTIPLIER, 500)
    );
    assert_eq!(heat.score, paid.iter().sum::<u32>());
    // A bust between jobs drops it back too.
    let mut bust = sight(FAR, &[]);
    bust.busted = true;
    board.step(&mut heat, &bust, &mut Vec::new());
    assert_eq!(board.multiplier, 1);
}

#[test]
fn the_phones_ring_again_after_the_cooldown() {
    let (mut board, mut heat) = (Mission::default(), Heat::default());
    board.start(Kind::LoseHeat, 0, &mut heat, &sight(FAR, &[]));
    heat.wanted = 0;
    run_out(&mut board, &mut heat, &sight(FAR, &[]), 2);
    assert_eq!(board.phase, Phase::Cooldown);
    let mut heard = Vec::new();
    for _ in 0..mission::COOLDOWN_TICKS {
        board.step(&mut heat, &sight(FAR, &[]), &mut heard);
    }
    assert!(board.ringing(), "still quiet: {:?}", board.phase);
}
