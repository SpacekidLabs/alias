//! Every factory preset plays a short phrase: it sounds, stays sane, and ends in silence.
//! With ALIAS_RENDER_DIR set, each phrase is also written there as a WAV for ear tests.

use alias::engine::Engine;
use alias::limit;
use alias::presets::{settings, FACTORY};

const SR: f32 = 48_000.0;

fn wav(path: &std::path::Path, l: &[f32], r: &[f32]) {
    let mut out = Vec::new();
    let n = l.len() as u32;
    let data = n * 4;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&(SR as u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for (a, b) in l.iter().zip(r) {
        out.extend_from_slice(&((a.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        out.extend_from_slice(&((b.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn every_preset_plays_a_phrase() {
    // (start s, length s, MIDI note, velocity): a line, then a chord.
    let phrase = [
        (0.0, 0.45, 45, 0.7), (0.5, 0.45, 52, 0.5), (1.0, 0.45, 57, 0.9), (1.5, 0.9, 60, 0.8),
        (2.5, 0.45, 55, 0.6), (3.0, 1.2, 48, 1.0), (4.4, 2.2, 45, 0.7), (4.4, 2.2, 52, 0.7), (4.4, 2.2, 57, 0.7),
    ];
    let dir = std::env::var_os("ALIAS_RENDER_DIR").map(std::path::PathBuf::from);
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    for (pi, p) in FACTORY.iter().enumerate() {
        let mut e = Engine::new(SR, None);
        e.set(settings(p, 120.0));
        let secs = 10.0 + p.release.min(3.0) * 2.0;
        let n = (SR * secs) as usize;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        // Events in time order.
        let mut events: Vec<(usize, u8, f32)> = Vec::new();
        for &(t, len, note, vel) in &phrase {
            events.push(((t * SR) as usize, note, vel));
            events.push((((t + len) * SR) as usize, note, 0.0));
        }
        events.sort_by_key(|e| (e.0, (e.2 > 0.0) as u8));
        let mut next = 0;
        let block = 128;
        for start in (0..n).step_by(block) {
            while next < events.len() && events[next].0 <= start {
                let (_, note, vel) = events[next];
                if vel > 0.0 { e.note_on(note, 0, vel) } else { e.note_off(note) }
                next += 1;
            }
            let end = (start + block).min(n);
            e.render(&mut l[start..end], &mut r[start..end]);
        }
        let g = 10f32.powf(p.output / 20.0);
        for x in l.iter_mut().chain(r.iter_mut()) {
            assert!(x.is_finite(), "{}: not finite", p.name);
            *x = limit(*x * g);
        }
        let peak = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.05, "{}: too quiet ({peak})", p.name);
        let tail = &l[n - 4800..];
        assert!(tail.iter().all(|x| x.abs() < 1e-3), "{}: still sounding at the end", p.name);
        assert_eq!(e.active(), 0, "{}: voices left", p.name);
        if let Some(d) = &dir {
            wav(&d.join(format!("{:02} {}.wav", pi + 1, p.name)), &l, &r);
        }
    }
}
