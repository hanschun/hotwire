//! The page's schema: arguments, input, the readout the HUD reads, the actions it presses,
//! and the names a delivery does not carry.
use hotwire::{Args, TheGame as Drift};

mod exact_game_drift {
    pub const SEED: u64 = hotwire::SEED;
}

mod schema {
    use super::*;
    include!("../engine/game/web/fixture/examples/schema/body.rs");
    pub fn print() {
        let (name, value) = hotwire::look::READOUT.shape();
        let readout = format!("{name:?}:{}", shape_with_caps(&value, Some((256, 4096))));
        println!("export const publications = {{{readout}}};");
        println!("export const messagesIn = {{}};");
        println!("export const messagesOut = {{}};");
        println!(
            "export const bridgeWire = {};",
            shape(&Vec::<exact_game_web::HostRecord>::shape())
        );
        println!("export const actions = {:?};", hotwire::ACTIONS);
        main();
    }
}

fn main() {
    schema::print();
}
