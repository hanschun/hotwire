//! The city: a 68 by 68 tile grid of water, roads, sidewalks, crosswalks, rooftops and a
//! park, and the atlas that paints it (and every sprite) from code.

use exact_game_2d::Atlas;
use exact_game_tiles::{Cell, Layer, SOLID};

/// Tiles along one side of the map.
pub const SIZE: i32 = 68;
const WATER: i32 = 2;
const PERIOD: i32 = 20;
const ROAD: i32 = 4;
const SIDEWALK: i32 = 2;
const BLOCK: i32 = PERIOD - ROAD;

const CELL_PX: u32 = 32;
const COLUMNS: u32 = 8;
const ROWS: u32 = 5;

/// Atlas cells. A tile's id is its cell plus one; sprites name cells directly.
pub mod art {
    pub const ASPHALT: u16 = 0;
    /// Four lanes across a road running north to south, west to east.
    pub const ROAD_NS: u16 = 1;
    /// Four lanes across a road running west to east, south to north.
    pub const ROAD_WE: u16 = 5;
    pub const SIDEWALK: u16 = 9;
    pub const ZEBRA_NS: u16 = 10;
    pub const ZEBRA_WE: u16 = 11;
    /// Three roof colours, each plain or with a vent: `ROOF + colour * 2 + vent`.
    pub const ROOF: u16 = 12;
    pub const GRASS: u16 = 18;
    pub const WATER: u16 = 19;
    pub const TREE: u16 = 20;
    pub const COUPE: u16 = 21;
    pub const SEDAN: u16 = 22;
    pub const TAXI: u16 = 23;
    /// The police cruiser: lightbar dark, then its red and its blue frame.
    pub const POLICE: u16 = 24;
    pub const PLAYER: u16 = 27;
    /// Three pedestrians' jackets, and a pedestrian knocked down.
    pub const PED: u16 = 28;
    pub const DOWNED: u16 = 31;
    /// A payphone booth from above, quiet, then its two ringing frames.
    pub const PAYPHONE: u16 = 32;
}

/// Roads each way across the map.
pub const ROADS: i32 = 4;

/// The middle line of road `k`, across x for a north-south road, across y for an east-west one.
pub fn road_centre(k: u8) -> f32 {
    (WATER + ROAD / 2 + PERIOD * i32::from(k)) as f32
}

/// A corner of block `(bx, by)`'s sidewalk ring, on the outer sidewalk tile, in line with
/// the zebras.
pub fn corner(bx: i32, by: i32, east: bool, north: bool) -> exact_game_core::math::Vec2 {
    let edge = |b: i32, far: bool| {
        (WATER + ROAD + PERIOD * b) as f32 + if far { BLOCK as f32 - 0.5 } else { 0.5 }
    };
    exact_game_core::math::Vec2::new(edge(bx, east), edge(by, north))
}

fn tile(cell: u16, solid: bool) -> Cell {
    Cell {
        tile: cell + 1,
        flags: if solid { SOLID } else { 0 },
    }
}

fn hash(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

/// The cell at tile `(x, y)`.
fn cell_at(x: i32, y: i32) -> Cell {
    let (lx, ly) = (x - WATER, y - WATER);
    let span = 3 * PERIOD + ROAD;
    if !(0..span).contains(&lx) || !(0..span).contains(&ly) {
        return tile(art::WATER, true);
    }
    let (ox, oy) = (lx % PERIOD, ly % PERIOD);
    let (road_x, road_y) = (ox < ROAD, oy < ROAD);
    match (road_x, road_y) {
        (true, true) => tile(art::ASPHALT, false),
        (true, false) => {
            let crossing = matches!(oy - ROAD, 0 | BLOCK_LAST);
            tile(
                if crossing {
                    art::ZEBRA_NS
                } else {
                    art::ROAD_NS + ox as u16
                },
                false,
            )
        }
        (false, true) => {
            let crossing = matches!(ox - ROAD, 0 | BLOCK_LAST);
            tile(
                if crossing {
                    art::ZEBRA_WE
                } else {
                    art::ROAD_WE + oy as u16
                },
                false,
            )
        }
        (false, false) => block_cell(lx / PERIOD, ly / PERIOD, ox - ROAD, oy - ROAD, x, y),
    }
}

const BLOCK_LAST: i32 = BLOCK - 1;

/// A cell inside block `(bx, by)` at offset `(ox, oy)` from its corner.
fn block_cell(bx: i32, by: i32, ox: i32, oy: i32, x: i32, y: i32) -> Cell {
    let inner = |v: i32| (SIDEWALK..BLOCK - SIDEWALK).contains(&v);
    if !(inner(ox) && inner(oy)) {
        return tile(art::SIDEWALK, false);
    }
    if (bx, by) == (1, 1) {
        let tree = hash(x, y).is_multiple_of(9) && (ox + oy) % 2 == 0;
        return tile(if tree { art::TREE } else { art::GRASS }, tree);
    }
    // Four buildings to a block, each with its own roof.
    let quarter = i32::from(ox >= BLOCK / 2) + 2 * i32::from(oy >= BLOCK / 2);
    let colour = (bx * 3 + by * 5 + quarter).rem_euclid(3) as u16;
    let vent = u16::from(hash(x, y).is_multiple_of(11));
    tile(art::ROOF + colour * 2 + vent, true)
}

/// The city's tiles.
pub fn layer() -> Layer {
    let mut layer = Layer::default();
    for y in 0..SIZE {
        for x in 0..SIZE {
            layer.set([x, y], cell_at(x, y));
        }
    }
    layer
}

struct Canvas {
    rgba: Vec<u8>,
}

impl Canvas {
    fn put(&mut self, cell: u16, x: u32, y: u32, colour: [u8; 4]) {
        let (cx, cy) = (u32::from(cell) % COLUMNS, u32::from(cell) / COLUMNS);
        let width = COLUMNS * CELL_PX;
        let at = (((cy * CELL_PX + y) * width + cx * CELL_PX + x) * 4) as usize;
        self.rgba[at..at + 4].copy_from_slice(&colour);
    }

    /// Paints every pixel of a cell from `paint(x, y)`.
    fn cell(&mut self, cell: u16, paint: impl Fn(i32, i32) -> [u8; 4]) {
        for y in 0..CELL_PX {
            for x in 0..CELL_PX {
                let colour = paint(x as i32, y as i32);
                self.put(cell, x, y, colour);
            }
        }
    }
}

fn shade(base: [u8; 3], amount: i32) -> [u8; 4] {
    let mix = |c: u8| (i32::from(c) + amount).clamp(0, 255) as u8;
    [mix(base[0]), mix(base[1]), mix(base[2]), 255]
}

fn grain(cell: u16, x: i32, y: i32, spread: i32) -> i32 {
    (hash(x + i32::from(cell) * 64, y) % (2 * spread as u32 + 1)) as i32 - spread
}

/// The lane paint of one road pixel: `across` runs over the road's four tiles, `along` down it.
fn road_pixel(cell: u16, across: i32, along: i32, x: i32, y: i32) -> [u8; 4] {
    let asphalt = shade([58, 60, 66], grain(cell, x, y, 4));
    let yellow = matches!(across, 60..=61 | 66..=67);
    let dash = matches!(across, 31..=32 | 95..=96) && along.rem_euclid(16) < 9;
    let edge = matches!(across, 2..=3 | 124..=125);
    if yellow {
        [226, 190, 60, 255]
    } else if dash || edge {
        [214, 214, 208, 255]
    } else {
        asphalt
    }
}

fn paint_car(canvas: &mut Canvas, cell: u16, body: [u8; 3], cabin: [u8; 3], long_cabin: bool) {
    canvas.cell(cell, |x, y| {
        let inside = (8..24).contains(&x) && (1..31).contains(&y);
        let corner = (x == 8 || x == 23) && (y <= 2 || y >= 29);
        if !inside || corner {
            return [0; 4];
        }
        let outline = x == 8 || x == 23 || y == 1 || y == 30;
        let (cabin_top, cabin_bottom) = if long_cabin { (10, 25) } else { (12, 22) };
        let windshield = (10..22).contains(&x) && (cabin_top - 3..cabin_top).contains(&y);
        let rear_window = (10..22).contains(&x) && (cabin_bottom..cabin_bottom + 3).contains(&y);
        let roof = (9..23).contains(&x) && (cabin_top..cabin_bottom).contains(&y);
        let headlight = y <= 3 && (x <= 11 || x >= 20);
        let taillight = y >= 28 && (x <= 11 || x >= 20);
        let mirror = (y == 11 || y == 12) && (x == 8 || x == 23);
        if outline && !headlight && !taillight {
            shade(body, -70)
        } else if headlight {
            [255, 240, 150, 255]
        } else if taillight {
            [210, 30, 30, 255]
        } else if windshield || rear_window {
            [34, 52, 84, 255]
        } else if roof {
            shade(cabin, grain(cell, x, y, 3))
        } else if mirror {
            shade(body, -40)
        } else {
            shade(body, grain(cell, x, y, 3))
        }
    });
}

fn paint_taxi_details(canvas: &mut Canvas, cell: u16) {
    for x in 13..19 {
        for y in 15..18 {
            canvas.put(cell, x, y, [250, 250, 240, 255]);
        }
    }
    for x in 14..18 {
        canvas.put(cell, x, 16, [20, 20, 20, 255]);
    }
    for y in (4..28).step_by(4) {
        for x in [9, 22] {
            canvas.put(cell, x, y, [20, 20, 20, 255]);
        }
    }
}

fn paint_coupe_stripe(canvas: &mut Canvas, cell: u16) {
    for y in 4..28 {
        if !(9..=24).contains(&y) {
            for x in 15..17 {
                canvas.put(cell, x, y, [240, 240, 240, 255]);
            }
        }
    }
}

fn ellipse(x: i32, y: i32, cx: i32, cy: i32, rx: i32, ry: i32) -> bool {
    let (dx, dy) = (x - cx, y - cy);
    dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry
}

fn paint_person(canvas: &mut Canvas, cell: u16, jacket: [u8; 3], hair: [u8; 3]) {
    canvas.cell(cell, |x, y| {
        if ellipse(x, y, 16, 17, 6, 11) {
            if ellipse(x, y, 16, 14, 4, 4) {
                shade(hair, 0)
            } else if ellipse(x, y, 16, 12, 2, 2) {
                [236, 188, 150, 255]
            } else {
                shade(jacket, 0)
            }
        } else if ellipse(x, y, 16, 17, 8, 10) && y < 13 {
            [236, 188, 150, 255]
        } else if ellipse(x, y, 16, 17, 9, 6) {
            shade(jacket, -42)
        } else {
            [0; 4]
        }
    });
}

/// Black and white cruisers, each with its lightbar dark, red-lit or blue-lit.
fn paint_police(canvas: &mut Canvas) {
    for frame in 0..3u16 {
        let cell = art::POLICE + frame;
        paint_car(canvas, cell, [28, 30, 38], [236, 236, 232], false);
        for y in 15..18 {
            for x in 10..22 {
                let left = x < 16;
                let lit = (frame == 1 && left) || (frame == 2 && !left);
                let colour = match (left, lit) {
                    (true, true) => [255, 40, 40, 255],
                    (false, true) => [60, 120, 255, 255],
                    (true, false) => [110, 24, 28, 255],
                    (false, false) => [26, 44, 110, 255],
                };
                canvas.put(cell, x, y, colour);
            }
        }
        for y in [4u32, 27] {
            for x in 12..20 {
                canvas.put(cell, x, y, [236, 236, 232, 255]);
            }
        }
    }
}

/// A pedestrian flat on the ground, arms out, in a grey coat.
fn paint_downed(canvas: &mut Canvas) {
    canvas.cell(art::DOWNED, |x, y| {
        if ellipse(x, y, 13, 16, 3, 3) {
            [236, 188, 150, 255]
        } else if ellipse(x, y, 19, 16, 7, 4) || ellipse(x, y, 18, 16, 2, 10) {
            [120, 120, 128, 255]
        } else if ellipse(x, y, 17, 19, 12, 7) {
            [120, 22, 26, 150]
        } else {
            [0; 4]
        }
    });
}

/// A payphone seen from above: a teal hood over a dark box, its handset on the hook, and
/// while it rings (frames 1 and 2) the handset lifts and yellow sound arcs pulse out.
fn paint_payphone(canvas: &mut Canvas) {
    for frame in 0..3u16 {
        let cell = art::PAYPHONE + frame;
        canvas.cell(cell, |x, y| {
            let hood = (9..23).contains(&x) && (8..24).contains(&y);
            let rim = hood && (x == 9 || x == 22 || y == 8 || y == 23);
            let panel = (12..20).contains(&x) && (11..17).contains(&y);
            let lift = if frame == 0 { 0 } else { 1 };
            let handset = (11..21).contains(&x) && (18 - lift..20 - lift).contains(&y);
            let (dx, dy) = (x - 16, y - 16);
            let d = dx * dx + dy * dy;
            let arc = frame > 0 && dx.abs() > 8 && dy.abs() < 7;
            let wave = if frame == 1 {
                10 * 10..12 * 12
            } else {
                13 * 13..15 * 15
            };
            if arc && wave.contains(&d) {
                [255, 214, 70, 255]
            } else if rim {
                [20, 70, 74, 255]
            } else if handset {
                [24, 24, 28, 255]
            } else if panel {
                [176, 196, 200, 255]
            } else if hood {
                shade([38, 140, 146], grain(cell, x, y, 4))
            } else {
                [0; 4]
            }
        });
    }
}

/// The atlas of every tile and sprite, painted from code.
pub fn atlas() -> Atlas {
    let size = [COLUMNS * CELL_PX, ROWS * CELL_PX];
    let mut canvas = Canvas {
        rgba: vec![0; (size[0] * size[1] * 4) as usize],
    };
    canvas.cell(art::ASPHALT, |x, y| {
        shade([58, 60, 66], grain(art::ASPHALT, x, y, 4))
    });
    for lane in 0..4 {
        let (ns, we) = (art::ROAD_NS + lane as u16, art::ROAD_WE + lane as u16);
        canvas.cell(ns, |x, y| road_pixel(ns, lane * 32 + x, y, x, y));
        canvas.cell(we, |x, y| road_pixel(we, lane * 32 + 31 - y, x, x, y));
    }
    canvas.cell(art::SIDEWALK, |x, y| {
        let joint = x == 0 || y == 0 || x == 16 && y > 16;
        shade(
            [168, 164, 154],
            grain(art::SIDEWALK, x, y, 3) - if joint { 22 } else { 0 },
        )
    });
    canvas.cell(art::ZEBRA_NS, |x, y| {
        let bar = x.rem_euclid(16) < 8 && (2..30).contains(&y);
        if bar {
            [226, 226, 220, 255]
        } else {
            shade([58, 60, 66], grain(art::ZEBRA_NS, x, y, 4))
        }
    });
    canvas.cell(art::ZEBRA_WE, |x, y| {
        let bar = y.rem_euclid(16) < 8 && (2..30).contains(&x);
        if bar {
            [226, 226, 220, 255]
        } else {
            shade([58, 60, 66], grain(art::ZEBRA_WE, x, y, 4))
        }
    });
    let roofs = [[142, 78, 64], [92, 104, 120], [170, 152, 112]];
    for (colour, base) in roofs.into_iter().enumerate() {
        for vent in 0..2u16 {
            let cell = art::ROOF + colour as u16 * 2 + vent;
            canvas.cell(cell, |x, y| {
                let seam = x == 31 || y == 31;
                let light = x == 0 || y == 0;
                let unit = vent == 1 && (9..23).contains(&x) && (9..23).contains(&y);
                let amount = grain(cell, x, y, 4)
                    + if seam { -28 } else { 0 }
                    + if light { 12 } else { 0 }
                    + if unit { -34 } else { 0 };
                shade(base, amount)
            });
        }
    }
    canvas.cell(art::GRASS, |x, y| {
        shade([74, 130, 66], grain(art::GRASS, x, y, 7))
    });
    canvas.cell(art::WATER, |x, y| {
        let wave = (x + y * 2).rem_euclid(24) < 2;
        shade(
            [38, 92, 150],
            grain(art::WATER, x, y, 3) + if wave { 18 } else { 0 },
        )
    });
    canvas.cell(art::TREE, |x, y| {
        let (dx, dy) = (x - 16, y - 16);
        let d = dx * dx + dy * dy;
        let ground = shade([74, 130, 66], grain(art::TREE, x, y, 7));
        if d <= 13 * 13 {
            let light = if dx + dy < 0 { 14 } else { -10 };
            shade([36, 96, 48], light + grain(art::TREE, x, y, 8))
        } else if d <= 15 * 15 {
            shade([40, 80, 40], -30)
        } else {
            ground
        }
    });
    paint_car(&mut canvas, art::COUPE, [196, 36, 44], [214, 70, 76], false);
    paint_coupe_stripe(&mut canvas, art::COUPE);
    paint_car(
        &mut canvas,
        art::SEDAN,
        [48, 104, 168],
        [78, 132, 196],
        true,
    );
    paint_car(&mut canvas, art::TAXI, [240, 196, 40], [248, 214, 90], true);
    paint_taxi_details(&mut canvas, art::TAXI);
    paint_police(&mut canvas);
    paint_person(&mut canvas, art::PLAYER, [232, 120, 40], [60, 38, 28]);
    let jackets = [[64, 170, 96], [70, 112, 222], [168, 72, 186]];
    let hair = [[30, 24, 20], [150, 110, 60], [90, 60, 40]];
    for (i, jacket) in jackets.into_iter().enumerate() {
        paint_person(&mut canvas, art::PED + i as u16, jacket, hair[i]);
    }
    paint_downed(&mut canvas);
    paint_payphone(&mut canvas);
    Atlas::new(size, [COLUMNS, ROWS], canvas.rgba)
}
