//! The sound names a page reads its refusals with: each bus and sound id, and its name.
#![forbid(unsafe_code)]

fn main() {
    let audio = hotwire::sound::bank();
    let mut rows = Vec::new();
    for (id, name) in audio.buses() {
        rows.push(format!("\"{:#018x}\":{name:?}", id.0));
    }
    for (id, name) in audio.sounds() {
        rows.push(format!("\"{:#018x}\":{name:?}", id.0));
    }
    println!("{{{}}}", rows.join(","));
}
