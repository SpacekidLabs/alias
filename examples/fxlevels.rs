//! Dev only: ALIAS's level going into the FX tab (after OUTPUT, before the limiter) next to the
//! clip MULTI's effects were calibrated on. cargo run --release --example fxlevels
use alias::engine::Engine;
use alias::presets::{settings, FACTORY};
const SR: f32 = 48_000.0;

fn run(p: &alias::presets::Preset, notes: &[(f32, f32, u8, f32)], secs: f32) -> (f32, f32) {
    let mut e = Engine::new(SR, None);
    e.set(settings(p, 120.0));
    let n = (SR * secs) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut ev: Vec<(usize, u8, f32)> = Vec::new();
    for &(t, len, note, vel) in notes {
        ev.push(((t * SR) as usize, note, vel));
        ev.push((((t + len).min(secs) * SR) as usize, note, 0.0));
    }
    ev.sort_by_key(|e| (e.0, (e.2 > 0.0) as u8));
    let mut i = 0;
    for s in (0..n).step_by(64) {
        while i < ev.len() && ev[i].0 <= s {
            let (_, note, v) = ev[i];
            if v > 0.0 { e.note_on(note, 0, v) } else { e.note_off(note) }
            i += 1;
        }
        let end = (s + 64).min(n);
        e.render(&mut l[s..end], &mut r[s..end]);
    }
    let g = 10f32.powf(p.output / 20.0);
    let peak = l.iter().chain(&r).fold(0f32, |m, x| m.max(x.abs())) * g;
    // RMS over the part where notes sound.
    let rms = ((l.iter().chain(&r).map(|x| x * x).sum::<f32>()) / (2 * n) as f32).sqrt() * g;
    (peak, rms)
}

fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }

fn main() {
    // MULTI's calibration clip (presets.rs clip()).
    let mut seed = 1u64;
    let clip: Vec<f32> = (0..144_000).map(|n| {
        let tt = n as f32 / 48_000.; let b = (tt / 0.25) as u64; let u = tt % 0.25;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let h = (seed >> 40) as f32 / (1u64 << 24) as f32 * 2. - 1.;
        let kick = if b % 4 == 0 { (std::f32::consts::TAU * (50. * u + 2.7 * (1. - (-u / 0.03).exp()))).sin() * (-u / 0.18).exp() } else { 0. };
        let snare = if b % 4 == 2 { h * (-u * 11.).exp() * 0.45 } else { 0. };
        let chord: f32 = [220., 277.2, 329.6].iter().map(|f| 0.07 * (std::f32::consts::TAU * f * tt).sin()).sum();
        0.6 * (0.7 * kick + snare) + chord
    }).collect();
    let cp = clip.iter().fold(0f32, |m, x| m.max(x.abs()));
    let cr = (clip.iter().map(|x| x * x).sum::<f32>() / clip.len() as f32).sqrt();
    println!("MULTI clip        peak {:+6.1}  rms {:+6.1} dBFS", db(cp), db(cr));
    let line: Vec<(f32, f32, u8, f32)> = [(0.0, 0.9, 45u8, 0.7), (1.0, 0.9, 52, 0.8), (2.0, 0.9, 57, 0.9), (3.0, 0.9, 60, 0.8)].to_vec();
    let mut chord = Vec::new();
    for (i, root) in [48u8, 53].iter().enumerate() {
        for k in [0u8, 4, 7, 11] { chord.push((i as f32 * 2.0, 1.8, root + k, 0.8)); }
    }
    let (mut sum_l, mut sum_c) = (0., 0.);
    println!("{:<16} {:>12} {:>12} {:>12} {:>12}", "preset", "line pk", "line rms", "4-chord pk", "4-chord rms");
    for p in FACTORY.iter() {
        let (lp, lr) = run(p, &line, 4.0);
        let (kp, kr) = run(p, &chord, 4.0);
        sum_l += db(lr); sum_c += db(kr);
        println!("{:<16} {:>12.1} {:>12.1} {:>12.1} {:>12.1}", p.name, db(lp), db(lr), db(kp), db(kr));
    }
    let n = FACTORY.len() as f32;
    println!("mean rms: line {:+.1}, chords {:+.1} dBFS", sum_l / n, sum_c / n);
}
