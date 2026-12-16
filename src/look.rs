//! What is seen: the city's tiles, the cars, the person, a touch stick, and a camera that
//! pulls back as the car speeds up.
#![allow(clippy::manual_clamp)] // `f32::clamp` trips the engine's float guard; max/min is the same rule.

use crate::car::{Car, POLICE};
use crate::city::{self, art};
use crate::intent::{Touch, Zone};
use crate::mission::{Mission, Outcome, Phase, Phone};
use crate::ped::Ped;
use crate::police::Heat;
use crate::sound;
use crate::traffic::{Ai, Role};
use crate::{pose, Player, Readout, ON_FOOT};
use exact_game_2d::{Blend, Shape, Sprite, Sprites};
use exact_game_audio::Voice;
use exact_game_camera::Follow;
use exact_game_core::math::{Vec2, Vec3};
use exact_game_core::*;
use exact_game_render_core::Place;
use exact_game_tiles::{Layer, TileLayer, Tiles};
use exact_game_web::Renderer;

/// The readout the page shows.
pub const READOUT: Publication<Readout> = Publication::named("readout");

/// Tiles of view height on foot, and the most the view widens by at speed.
const BASE_HEIGHT: f32 = 16.0;
const MAX_HEIGHT: f32 = 30.0;
const ZOOM_PER_SPEED: f32 = 1.0;
const ZOOM_EASE: f32 = 0.03;
/// How far the touch ring reaches, in tiles.
const RING: f32 = 1.8;

pub fn producers(renderer: &mut Renderer) {
    renderer.add(Tiles::new(city::atlas()));
    renderer.add(Sprites::new(city::atlas()).shapes());
}

pub fn present(read: &Read, present: &mut Present) {
    present.global(|out| {
        let layer = out.resource::<Layer>(read);
        out.instance("city").look(TileLayer::new(&layer));
        out.look(Publish::new(READOUT, &readout(read)));
        // The cruisers' wail while the player is wanted, stepping between two pitches.
        if read.resource::<Heat>().wanted > 0 {
            let low = (read.tick().0 / 30) % 2 == 1;
            out.instance("siren")
                .look(
                    Voice::new(sound::SIREN)
                        .gain(0.14)
                        .pitch(if low { 0.78 } else { 1.0 }),
                );
        }
    });
    present.each_always::<Phone>(read, |_, _, out| {
        let mission = read.resource::<Mission>();
        let frame = if mission.ringing() {
            1 + ((read.tick().0 / 12) % 2) as u16
        } else {
            0
        };
        out.look(
            Shape::circle(0.5, [0, 0, 0, 60])
                .blend(Blend::Alpha)
                .layer(1),
        );
        out.look(
            Sprite::cell(art::PAYPHONE + frame, Vec2::splat(1.3))
                .blend(Blend::Alpha)
                .layer(2),
        );
    });
    present.each_always::<Car>(read, |entity, car, out| {
        out.look(
            Shape::rounded_box(Vec2::new(0.62, 1.05), 0.25, [0, 0, 0, 70])
                .blend(Blend::Alpha)
                .layer(1),
        );
        let cop = read
            .get::<Ai>(entity)
            .is_some_and(|ai| ai.role == Role::Cop);
        let cell = if car.model == POLICE {
            let siren = if cop {
                read.resource::<Heat>().siren(read.tick().0)
            } else {
                0
            };
            art::POLICE + siren
        } else {
            art::COUPE + u16::from(car.model)
        };
        out.look(
            Sprite::cell(cell, Vec2::splat(2.0))
                .blend(Blend::Alpha)
                .layer(2),
        );
    });
    present.each::<Ped>(read, |_, ped, out| {
        if ped.down() {
            out.look(
                Sprite::cell(art::DOWNED, Vec2::splat(1.2))
                    .blend(Blend::Alpha)
                    .layer(1),
            );
        } else {
            out.look(
                Shape::circle(0.32, [0, 0, 0, 60])
                    .blend(Blend::Alpha)
                    .layer(1),
            );
            out.look(
                Sprite::cell(art::PED + u16::from(ped.jacket % 3), Vec2::splat(0.95))
                    .blend(Blend::Alpha)
                    .layer(3),
            );
        }
    });
    present.each::<Player>(read, |_, player, out| {
        if player.car == ON_FOOT {
            out.look(
                Shape::circle(0.4, [0, 0, 0, 70])
                    .blend(Blend::Alpha)
                    .layer(1),
            );
            out.look(
                Sprite::cell(art::PLAYER, Vec2::splat(1.1))
                    .blend(Blend::Alpha)
                    .layer(3),
            );
        } else {
            // The engine's drone, rising with the car's speed.
            let speed = player.speed.max(0.0).min(20.0);
            out.look(
                Voice::new(sound::HUM)
                    .gain(0.18 + speed * 0.01)
                    .pitch(0.7 + speed * 0.075),
            );
        }
    });
}

/// What the page's readout shows now.
fn readout(read: &Read) -> Readout {
    let mut players = read.query::<&Player>();
    let Some((_, player)) = players.iter().next() else {
        return Readout::default();
    };
    let mut cars = read.query::<&Car>();
    let driven = cars.iter().find(|(_, car)| car.id == player.car);
    let heat = *read.resource::<Heat>();
    let mission = *read.resource::<Mission>();
    let active = mission.phase == Phase::Active;
    let result = match (mission.banner > 0, mission.outcome) {
        (true, Outcome::Passed) => 1,
        (true, Outcome::Failed) => 2,
        _ => 0,
    };
    Readout {
        speed: (player.speed * 10.0) as u32,
        mode: driven.map_or(0, |(_, car)| car.model + 1),
        wanted: heat.wanted,
        score: heat.score,
        busted: heat.flash > 0,
        multiplier: mission.multiplier,
        job: if active { mission.kind.number() } else { 0 },
        left: if active {
            mission.timer.div_ceil(60)
        } else {
            0
        },
        hits: mission.hits,
        ringing: mission.ringing(),
        result,
        paid: mission.paid,
    }
}

pub fn view(read: &Read, view: &mut ViewTick) {
    let player = read.query::<&Player>().iter().next().map(|(e, p)| (e, *p));
    let Some((entity, player)) = player else {
        view.camera(Camera::new(
            pose(Vec2::ZERO, 0.0),
            Lens::orthographic(BASE_HEIGHT),
        ));
        return;
    };
    view.rig(|| ChaseCam::new(entity));
    if read.tick() <= Tick(1) {
        view.cut_camera();
    }
    waypoint(read, view, player);
    let touch = *read.resource::<Touch>();
    if touch.zone == Zone::Stick {
        let knob = touch.stick() * RING;
        view.instance("touch-ring")
            .look(
                Shape::ring(RING, 0.07, [255, 255, 255, 90])
                    .blend(Blend::Alpha)
                    .layer(6),
            )
            .look(Place(pose(player.pos, 0.0)));
        view.instance("touch-knob")
            .look(
                Shape::circle(0.45, [255, 255, 255, 120])
                    .blend(Blend::Alpha)
                    .layer(7),
            )
            .look(Place(pose(player.pos + knob, 0.0)));
    }
}

/// The job's waypoint: a pulsing ring on the drop or the mark and, while it is far, an
/// arrow at the edge of the view pointing the way.
fn waypoint(read: &Read, view: &mut ViewTick, player: Player) {
    let Some(goal) = read.resource::<Mission>().waypoint() else {
        return;
    };
    let pulse = ((read.tick().0 % 40) as f32) / 40.0;
    let gold = [255, 206, 60, 220];
    view.instance("waypoint")
        .look(
            Shape::ring(1.1 + pulse * 0.5, 0.16, gold)
                .blend(Blend::Alpha)
                .layer(5),
        )
        .look(Place(pose(goal, 0.0)));
    view.instance("waypoint-dot")
        .look(Shape::circle(0.22, gold).blend(Blend::Alpha).layer(5))
        .look(Place(pose(goal, 0.0)));
    let gap = goal - player.pos;
    let far = exact_game_core::math::sqrt(gap.length_squared());
    // Just inside the view's shorter half, which widens as the camera pulls back.
    let reach =
        ((BASE_HEIGHT + player.speed * ZOOM_PER_SPEED).min(MAX_HEIGHT) * 0.5 - 1.6).max(2.0);
    if far <= reach + 1.0 {
        return;
    }
    let way = gap / far;
    let side = Vec2::new(-way.y, way.x);
    let tip = player.pos + way * reach;
    let tail = tip - way * 1.5;
    let stroke = |to: Vec2| {
        Shape::line(to, 0.24, [255, 206, 60, 235])
            .blend(Blend::Alpha)
            .layer(8)
    };
    view.instance("arrow-shaft")
        .look(stroke(tip - tail))
        .look(Place(pose(tail, 0.0)));
    for (name, wing) in [("arrow-left", side), ("arrow-right", -side)] {
        view.instance(name)
            .look(stroke((wing - way) * 0.7))
            .look(Place(pose(tip, 0.0)));
    }
}

/// `centre` held so a view `half` wide either side of it stays on the map, or the map's
/// middle where the view is wider than the map.
fn inside(centre: f32, half: f32) -> f32 {
    let size = city::SIZE as f32;
    if half * 2.0 >= size {
        size * 0.5
    } else {
        centre.max(half).min(size - half)
    }
}

/// A [`Follow`] camera whose lens widens with the speed of what it follows.
#[derive(Clone)]
pub struct ChaseCam {
    follow: Follow,
    height: f32,
}

impl ChaseCam {
    fn new(target: Entity) -> Self {
        let follow = Follow::new(target, Lens::orthographic(BASE_HEIGHT))
            .offset(Vec3::new(0.0, 0.0, 10.0))
            .dead_zone(Vec2::new(0.04, 0.04))
            .half_life(5.0)
            .look_ahead(14.0, 10.0);
        Self {
            follow,
            height: BASE_HEIGHT,
        }
    }
}

impl Rig for ChaseCam {
    fn step(&mut self, w: &Read, at: &RigTick) -> Shot {
        let shot = self.follow.step(w, at);
        let speed = w
            .query::<&Player>()
            .iter()
            .next()
            .map_or(0.0, |(_, p)| p.speed);
        let want = (BASE_HEIGHT + speed * ZOOM_PER_SPEED).min(MAX_HEIGHT);
        let settling = (want - self.height).abs() > 0.001;
        self.height += (want - self.height) * ZOOM_EASE;
        let mut pose = shot.camera.pose;
        let half_height = self.height * 0.5;
        let half_width = half_height * at.size.width / at.size.height;
        pose.translation.x = inside(pose.translation.x, half_width);
        pose.translation.y = inside(pose.translation.y, half_height);
        let camera = Camera::new(pose, Lens::orthographic(self.height));
        Shot::new(camera, shot.cut, shot.moving || settling)
    }

    fn cut(&mut self) {
        self.follow.cut();
    }

    fn clone_rig(&self) -> Box<dyn Rig> {
        Box::new(self.clone())
    }
}
