//! Pitch Scale Mode for BabyLock Play Mode
//! - Maps keys A-Z to 26 ascending pentatonic musical notes
//! - Procedural ADSR instrument synthesis (Xylophone, Piano, Chime)
//! - Percussion synthesis for Number keys (0-9) and Space
//! - Rainbow visual color and vertical elevation mapping

use std::f32::consts::PI;
use std::sync::Arc;

pub const SAMPLE_RATE: u32 = 44100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InstrumentType {
    Xylophone,
    Piano,
    Chime,
}

impl InstrumentType {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "piano" => InstrumentType::Piano,
            "chime" => InstrumentType::Chime,
            _ => InstrumentType::Xylophone,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            InstrumentType::Xylophone => "Xylophone",
            InstrumentType::Piano => "Piano",
            InstrumentType::Chime => "Chime",
        }
    }
}

pub struct NoteInfo {
    pub name: &'static str,
    pub freq: f32,
    pub color_rgb: (u8, u8, u8),
    pub normalized_pitch: f32, // 0.0 (lowest) to 1.0 (highest)
}

// 26 Ascending Pentatonic Notes across ~3 octaves (C4 to D7)
// Guaranteed completely pleasant and consonant harmony even under extreme mashing!
const PENTATONIC_SCALE: &[(&str, f32, (u8, u8, u8))] = &[
    ("C4", 261.63, (255, 64, 64)),     // A -> Red
    ("D4", 293.66, (255, 112, 64)),    // B -> Red-Orange
    ("E4", 329.63, (255, 160, 64)),    // C -> Orange
    ("G4", 392.00, (255, 208, 64)),    // D -> Yellow-Orange
    ("A4", 440.00, (255, 240, 64)),    // E -> Yellow
    ("C5", 523.25, (192, 255, 64)),    // F -> Lime
    ("D5", 587.33, (128, 255, 64)),    // G -> Light Green
    ("E5", 659.25, (64, 255, 96)),     // H -> Green
    ("G5", 783.99, (64, 255, 176)),    // I -> Mint
    ("A5", 880.00, (64, 240, 240)),    // J -> Cyan
    ("C6", 1046.50, (64, 192, 255)),   // K -> Sky Blue
    ("D6", 1174.66, (64, 144, 255)),   // L -> Light Blue
    ("E6", 1318.51, (64, 96, 255)),    // M -> Blue
    ("G6", 1567.98, (112, 64, 255)),   // N -> Indigo
    ("A6", 1760.00, (160, 64, 255)),   // O -> Deep Purple
    ("C7", 2093.00, (208, 64, 255)),   // P -> Purple
    ("D7", 2349.32, (240, 64, 240)),   // Q -> Violet
    ("E7", 2637.02, (255, 64, 192)),   // R -> Magenta
    ("G7", 3135.96, (255, 64, 144)),   // S -> Rose
    ("A7", 3520.00, (255, 64, 112)),   // T -> Pink
    ("C8", 4186.01, (255, 96, 128)),   // U -> Soft Coral
    ("D8", 4698.64, (255, 128, 144)),  // V -> Light Rose
    ("E8", 5274.04, (255, 160, 160)),  // W -> Pastel Pink
    ("G8", 6271.93, (255, 192, 176)),  // X -> Pastel Peach
    ("A8", 7040.00, (255, 224, 192)),  // Y -> Pearl Gold
    ("C9", 8372.02, (255, 255, 224)),  // Z -> Starlight White
];

pub fn get_key_note(vk: u16) -> Option<NoteInfo> {
    if (0x41..=0x5A).contains(&vk) {
        let idx = (vk - 0x41) as usize;
        let (name, freq, color) = PENTATONIC_SCALE[idx];
        Some(NoteInfo {
            name,
            freq,
            color_rgb: color,
            normalized_pitch: idx as f32 / 25.0,
        })
    } else {
        None
    }
}

pub fn synthesize_note(freq: f32, inst: InstrumentType) -> Arc<Vec<i16>> {
    let duration = match inst {
        InstrumentType::Xylophone => 0.45,
        InstrumentType::Piano => 0.65,
        InstrumentType::Chime => 0.85,
    };

    let num_samples = (duration * SAMPLE_RATE as f32) as usize;
    let mut samples = Vec::with_capacity(num_samples);

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let v = match inst {
            InstrumentType::Xylophone => {
                let env = (-7.5 * t).exp();
                let fundamental = (2.0 * PI * freq * t).sin();
                let overtone = 0.25 * (2.0 * PI * 3.0 * freq * t).sin() * (-14.0 * t).exp();
                (fundamental + overtone) * env
            }
            InstrumentType::Piano => {
                let env = (-4.0 * t).exp();
                let h1 = (2.0 * PI * freq * t).sin() * 0.7;
                let h2 = (2.0 * PI * 2.0 * freq * t).sin() * 0.3 * (-6.0 * t).exp();
                let h3 = (2.0 * PI * 3.0 * freq * t).sin() * 0.15 * (-9.0 * t).exp();
                (h1 + h2 + h3) * env
            }
            InstrumentType::Chime => {
                let env = (-3.0 * t).exp();
                let h1 = (2.0 * PI * freq * t).sin() * 0.6;
                let h2 = (2.0 * PI * 2.76 * freq * t).sin() * 0.35 * (-5.0 * t).exp();
                let h3 = (2.0 * PI * 5.40 * freq * t).sin() * 0.20 * (-8.0 * t).exp();
                (h1 + h2 + h3) * env
            }
        };

        let clamped = (v * 20000.0).clamp(-32767.0, 32767.0) as i16;
        samples.push(clamped);
    }

    Arc::new(samples)
}

pub fn synthesize_percussion(vk: u16) -> Option<(&'static str, Arc<Vec<i16>>)> {
    let (name, duration, synth_fn): (&str, f32, fn(f32) -> f32) = match vk {
        0x30 => ("Kick Drum", 0.30, |t| { // '0'
            let f = 150.0 * (-12.0 * t).exp() + 45.0;
            (2.0 * PI * f * t).sin() * (-7.0 * t).exp()
        }),
        0x31 => ("Snare", 0.22, |t| { // '1'
            let noise = ((t * 123456.7).sin() * 43758.5453).fract() * 2.0 - 1.0;
            let tone = (2.0 * PI * 220.0 * t).sin() * 0.4;
            (noise * 0.6 + tone) * (-10.0 * t).exp()
        }),
        0x32 => ("Hi-Hat", 0.12, |t| { // '2'
            let noise = ((t * 98765.4).sin() * 12345.6789).fract() * 2.0 - 1.0;
            noise * (-25.0 * t).exp()
        }),
        0x33 => ("Woodblock", 0.15, |t| { // '3'
            let f = 840.0;
            (2.0 * PI * f * t).sin() * (-18.0 * t).exp()
        }),
        0x34 => ("Triangle", 0.50, |t| { // '4'
            let h1 = (2.0 * PI * 3500.0 * t).sin() * 0.7;
            let h2 = (2.0 * PI * 5800.0 * t).sin() * 0.4;
            (h1 + h2) * (-6.0 * t).exp()
        }),
        0x35 => ("Shaker", 0.18, |t| { // '5'
            let noise = ((t * 54321.0).sin() * 34567.89).fract() * 2.0 - 1.0;
            let env = (PI * (t / 0.18)).sin().powf(2.0);
            noise * env * 0.8
        }),
        0x36 => ("Cowbell", 0.35, |t| { // '6'
            let h1 = (2.0 * PI * 580.0 * t).sin() * 0.6;
            let h2 = (2.0 * PI * 840.0 * t).sin() * 0.5;
            (h1 + h2) * (-8.0 * t).exp()
        }),
        0x37 => ("Bongo High", 0.25, |t| { // '7'
            let f = 340.0 * (-9.0 * t).exp() + 180.0;
            (2.0 * PI * f * t).sin() * (-9.0 * t).exp()
        }),
        0x38 => ("Bongo Low", 0.30, |t| { // '8'
            let f = 240.0 * (-7.0 * t).exp() + 120.0;
            (2.0 * PI * f * t).sin() * (-7.0 * t).exp()
        }),
        0x39 => ("Finger Snap", 0.14, |t| { // '9'
            let click = if t < 0.005 { 1.0 } else { 0.0 };
            let pop = (2.0 * PI * 1800.0 * t).sin() * (-20.0 * t).exp();
            click * 0.5 + pop * 0.6
        }),
        0x20 => ("Chime Shimmer", 0.75, |t| { // Space
            let h1 = (2.0 * PI * 1760.0 * t).sin() * 0.5;
            let h2 = (2.0 * PI * 2637.0 * t).sin() * 0.4;
            let h3 = (2.0 * PI * 3520.0 * t).sin() * 0.3;
            (h1 + h2 + h3) * (-4.0 * t).exp()
        }),
        _ => return None,
    };

    let num_samples = (duration * SAMPLE_RATE as f32) as usize;
    let mut samples = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let v = synth_fn(t);
        let clamped = (v * 20000.0).clamp(-32767.0, 32767.0) as i16;
        samples.push(clamped);
    }

    Some((name, Arc::new(samples)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pitch_scale_mapping_all_letters() {
        for vk in 0x41..=0x5A {
            let info = get_key_note(vk).expect("All A-Z keys should map to notes");
            assert!(info.freq > 200.0);
            assert!(info.normalized_pitch >= 0.0 && info.normalized_pitch <= 1.0);
        }

        // Ascending order check
        let note_a = get_key_note(0x41).unwrap();
        let note_z = get_key_note(0x5A).unwrap();
        assert!(note_a.freq < note_z.freq);
    }

    #[test]
    fn test_percussion_mapping() {
        assert!(synthesize_percussion(0x30).is_some()); // '0'
        assert!(synthesize_percussion(0x39).is_some()); // '9'
        assert!(synthesize_percussion(0x20).is_some()); // Space
        assert!(synthesize_percussion(0x41).is_none()); // 'A' is not percussion
    }

    #[test]
    fn test_instrument_synthesis() {
        for inst in [InstrumentType::Xylophone, InstrumentType::Piano, InstrumentType::Chime] {
            let samples = synthesize_note(440.0, inst);
            assert!(!samples.is_empty());
            assert!(samples.iter().any(|&s| s != 0));
        }
    }
}
