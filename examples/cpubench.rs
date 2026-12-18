//! CPU check: an 8-note chord through every factory preset (engine only), timed, and the
//! output written to a file so a change can be checked to sound the same.
//! cargo run --release --example cpubench -- out.f32
use alias::engine::{Engine, WAVES};
use alias::presets::{settings, FACTORY};
use std::io::Write;
use std::time::Instant;

fn main() {
    let out = std::env::args().nth(1);
    let sr = 48_000.0;
    let secs = 4.0;
    let n = (secs * sr) as usize;
    let mut all: Vec<f32> = Vec::new();
    let mut total = 0.0;
    let mut rendered = 0.0;
    let mut runs: Vec<(String, f32, usize)> = FACTORY.iter().map(|p| (p.name.to_string(), 0.0, usize::MAX)).collect();
    for w in 0..WAVES.len() {
        runs.push((format!("wave {}", WAVES[w]), 0.0, w));
    }
    for (name, _, wave) in &runs {
        let p = FACTORY.iter().find(|p| p.name == name).unwrap_or(&FACTORY[0]);
        let mut s = settings(p, 120.0);
        s.mts = false;
        if *wave != usize::MAX {
            s.wave = *wave;
        }
        let mut e = Engine::new(sr, None);
        e.set(s);
        for (i, note) in [48u8, 52, 55, 59, 62, 65, 69, 72].iter().enumerate() {
            e.note_on(*note, 0, 0.6 + 0.05 * i as f32);
        }
        let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
        let t = Instant::now();
        for c in (0..n).step_by(128) {
            let end = (c + 128).min(n);
            if c == n / 2 {
                for note in [48u8, 52, 55, 59, 62, 65, 69, 72] {
                    e.note_off(note);
                }
            }
            e.render(&mut l[c..end], &mut r[c..end]);
        }
        let el = t.elapsed().as_secs_f64();
        total += el;
        rendered += secs as f64;
        println!("{:<20} {:6.2}% of one core", name, 100.0 * el / secs as f64);
        all.extend(l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]));
    }
    println!("ALL                  {:6.2}% of one core", 100.0 * total / rendered);
    if let Some(path) = out {
        let mut f = std::fs::File::create(path).unwrap();
        for x in all {
            f.write_all(&x.to_le_bytes()).unwrap();
        }
    }
}
