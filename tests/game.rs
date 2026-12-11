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
        .player(PlayerStart::new(Player(0), &["move", "act", "handbrake"]))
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
        .expect(pin(0xf6ad91dd7eee4688, 0x0000000000000000))
        .step(Step::axis(Player(0), MOVE, [1.0, 1.0]))
        .step(Step::hold(Player(0), "handbrake", 25))
        .step(Step::advance(40))
        .expect(pin(0xed42062b21e6dd38, 0x0000000000000000))
        .step(Step::axis(Player(0), MOVE, [0.0, -1.0]))
        .step(Step::advance(80))
        .step(Step::axis(Player(0), MOVE, [0.0, 0.0]))
        .step(Step::press(Player(0), "act"))
        .expect(pin(0xf7960d061e4dc929, 0x0000000000000000));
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
        .expect(pin(0x875ad90ffcb004ef, 0x0000000000000000))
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
