//! Phonics & Educational Mode for BabyLock Play Mode
//! - A-Z mapping to colorful letters, labels, and original object illustrations
//! - Numbers 0-9 shape counts and names
//! - Voice pack loading (`%APPDATA%\BabyLock\voice_pack\`)
//! - Windows Speech Synthesizer (SAPI) fallback with disk caching (`%APPDATA%\BabyLock\voice_cache\`)
//! - Uninterrupted speech and friendly repeat logic

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::audio::{decode_wav_to_16bit_mono, time_stretch_samples, VoiceSpeed};
use crate::config::get_app_dir;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceSource {
    CuteGirl,
    CuteBoy,
    Recorded,
    Synth,
}

impl VoiceSource {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "cute_boy" | "boy" => VoiceSource::CuteBoy,
            "recorded" => VoiceSource::Recorded,
            "synth" => VoiceSource::Synth,
            _ => VoiceSource::CuteGirl,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            VoiceSource::CuteGirl => "Cute Little Girl",
            VoiceSource::CuteBoy => "Cute Little Boy",
            VoiceSource::Recorded => "Recorded Voice Pack",
            VoiceSource::Synth => "Windows Speech Synthesizer",
        }
    }

    pub fn folder_name(&self) -> &'static str {
        match self {
            VoiceSource::CuteBoy => "cute_boy",
            VoiceSource::CuteGirl | VoiceSource::Recorded | VoiceSource::Synth => "cute_girl",
        }
    }
}

pub struct PhonicsItem {
    pub letter: char,
    pub word: &'static str,
    pub phonics_phrase: &'static str,
    pub color_rgb: (u8, u8, u8),
}

pub fn get_phonics_item(vk: u16) -> Option<PhonicsItem> {
    if (0x41..=0x5A).contains(&vk) {
        let letter = (vk as u8) as char;
        let (word, color) = match letter {
            'A' => ("Apple", (229, 57, 53)),
            'B' => ("Ball", (30, 136, 229)),
            'C' => ("Cat", (251, 140, 0)),
            'D' => ("Dog", (141, 110, 99)),
            'E' => ("Egg", (255, 238, 88)),
            'F' => ("Fish", (38, 166, 154)),
            'G' => ("Goat", (176, 190, 197)),
            'H' => ("Hat", (171, 71, 188)),
            'I' => ("Ice cream", (244, 143, 177)),
            'J' => ("Jam", (216, 27, 96)),
            'K' => ("Kite", (66, 165, 245)),
            'L' => ("Lion", (255, 167, 38)),
            'M' => ("Monkey", (141, 110, 99)),
            'N' => ("Nest", (121, 85, 72)),
            'O' => ("Orange", (255, 152, 0)),
            'P' => ("Pig", (244, 143, 177)),
            'Q' => ("Queen", (255, 213, 79)),
            'R' => ("Rain", (79, 195, 247)),
            'S' => ("Sun", (255, 238, 88)),
            'T' => ("Tree", (102, 187, 106)),
            'U' => ("Umbrella", (236, 64, 122)),
            'V' => ("Van", (92, 107, 192)),
            'W' => ("Water", (41, 182, 246)),
            'X' => ("Xylophone", (171, 71, 188)),
            'Y' => ("Yo-yo", (239, 83, 80)),
            'Z' => ("Zebra", (97, 97, 97)),
            _ => ("Star", (255, 213, 79)),
        };

        // Static phrase string
        let phonics_phrase = match letter {
            'A' => "A... ah... A is for Apple",
            'B' => "B... buh... B is for Ball",
            'C' => "C... kuh... C is for Cat",
            'D' => "D... duh... D is for Dog",
            'E' => "E... eh... E is for Egg",
            'F' => "F... fuh... F is for Fish",
            'G' => "G... guh... G is for Goat",
            'H' => "H... huh... H is for Hat",
            'I' => "I... ih... I is for Ice cream",
            'J' => "J... juh... J is for Jam",
            'K' => "K... kuh... K is for Kite",
            'L' => "L... luh... L is for Lion",
            'M' => "M... mm... M is for Monkey",
            'N' => "N... nn... N is for Nest",
            'O' => "O... ah... O is for Orange",
            'P' => "P... puh... P is for Pig",
            'Q' => "Q... kwuh... Q is for Queen",
            'R' => "R... er... R is for Rain",
            'S' => "S... ss... S is for Sun",
            'T' => "T... tuh... T is for Tree",
            'U' => "U... uh... U is for Umbrella",
            'V' => "V... vv... V is for Van",
            'W' => "W... wuh... W is for Water",
            'X' => "X... ks... X is for Xylophone",
            'Y' => "Y... yuh... Y is for Yo-yo",
            'Z' => "Z... zz... Z is for Zebra",
            _ => "Letter",
        };

        Some(PhonicsItem {
            letter,
            word,
            phonics_phrase,
            color_rgb: color,
        })
    } else {
        None
    }
}

pub struct NumberItem {
    pub digit: char,
    pub name: &'static str,
    pub shape_count: usize,
    pub color_rgb: (u8, u8, u8),
}

pub fn get_number_item(vk: u16) -> Option<NumberItem> {
    let digit = if (0x30..=0x39).contains(&vk) {
        Some((vk as u8) as char)
    } else if (0x60..=0x69).contains(&vk) {
        Some(((vk - 0x60) as u8 + b'0') as char)
    } else {
        None
    };

    if let Some(digit) = digit {
        let (name, count, color) = match digit {
            '0' => ("Zero", 0, (158, 158, 158)),
            '1' => ("One", 1, (244, 67, 54)),
            '2' => ("Two", 2, (255, 152, 0)),
            '3' => ("Three", 3, (255, 235, 59)),
            '4' => ("Four", 4, (76, 175, 80)),
            '5' => ("Five", 5, (0, 188, 212)),
            '6' => ("Six", 6, (33, 150, 243)),
            '7' => ("Seven", 7, (156, 39, 176)),
            '8' => ("Eight", 8, (233, 30, 99)),
            '9' => ("Nine", 9, (121, 85, 72)),
            _ => ("Number", 0, (0, 0, 0)),
        };
        Some(NumberItem {
            digit,
            name,
            shape_count: count,
            color_rgb: color,
        })
    } else {
        None
    }
}

pub fn get_voice_pack_dir() -> PathBuf {
    let p = get_app_dir().join("voice_pack");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn get_voice_cache_dir() -> PathBuf {
    let p = get_app_dir().join("voice_cache");
    let _ = fs::create_dir_all(&p);
    p
}

/// Plays audio for the given phonics key with recorded vs synth fallback
pub fn load_or_synthesize_phonics_audio(
    item: &PhonicsItem,
    source: VoiceSource,
    speech_style: &str,
    is_repeat: bool,
    speed: VoiceSpeed,
) -> Option<Arc<Vec<i16>>> {
    let letter_char = item.letter.to_ascii_lowercase();
    let is_simple = speech_style.eq_ignore_ascii_case("simple") || is_repeat;

    // Candidate file names: if simple mode, prefer single word e.g. "a_word.wav"
    let file_names = if is_simple {
        vec![
            format!("{}_word.wav", letter_char),
            format!("word_{}.wav", letter_char),
            format!("{}.wav", letter_char),
        ]
    } else {
        vec![
            format!("{}.wav", letter_char),
            format!("phrase_{}.wav", letter_char),
            format!("{}_word.wav", letter_char),
        ]
    };

    // 1. If Recorded mode: Check user voice pack folder first
    if source == VoiceSource::Recorded {
        let pack_dir = get_voice_pack_dir();
        for fname in &file_names {
            let p = pack_dir.join(fname);
            if p.exists() {
                if let Ok(bytes) = fs::read(&p) {
                    if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                        let final_samples = if speed == VoiceSpeed::Medium {
                            samples
                        } else {
                            time_stretch_samples(&samples, speed.speed_factor())
                        };
                        return Some(Arc::new(final_samples));
                    }
                }
            }
        }
    }

    // 2. Check bundled / extracted cute voice assets
    let folder = source.folder_name();
    let search_dirs = [
        PathBuf::from("assets").join("voice").join(folder),
        get_app_dir().join("voice").join(folder),
    ];

    for s_dir in &search_dirs {
        for fname in &file_names {
            let candidate = s_dir.join(fname);
            if candidate.exists() {
                if let Ok(bytes) = fs::read(&candidate) {
                    if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                        let final_samples = if speed == VoiceSpeed::Medium {
                            samples
                        } else {
                            time_stretch_samples(&samples, speed.speed_factor())
                        };
                        return Some(Arc::new(final_samples));
                    }
                }
            }
        }
    }

    // 3. Check cached synthesized file in %APPDATA%\BabyLock\voice_cache\
    let cache_dir = get_voice_cache_dir();
    let spoken_text = if is_simple { item.word } else { item.phonics_phrase };
    let mode_suffix = if is_simple { "simple" } else { "phrase" };
    let cache_file = cache_dir.join(format!("{}_{}_{}_{}.wav", folder, letter_char, mode_suffix, speed.as_str()));
    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    // 4. Synthesize via Windows Speech Synthesizer and cache to disk
    synthesize_and_cache_sapi(spoken_text, &cache_file, source, speed);

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    // 5. Fallback: procedural pleasant chime tone if synthesis unavailable
    let duration = 0.6f32 / speed.speed_factor();
    let rate = 44100;
    let num_samples = (duration * rate as f32) as usize;
    let mut samples = Vec::with_capacity(num_samples);
    let freq = 523.25; // C5
    for i in 0..num_samples {
        let t = i as f32 / rate as f32;
        let v = (2.0 * std::f32::consts::PI * freq * t).sin() * (-4.0 * t).exp();
        samples.push((v * 18000.0) as i16);
    }
    Some(Arc::new(samples))
}

pub fn load_or_synthesize_number_audio(
    item: &NumberItem,
    source: VoiceSource,
    speed: VoiceSpeed,
) -> Option<Arc<Vec<i16>>> {
    let folder = source.folder_name();
    let fname = format!("num_{}.wav", item.digit);

    let search_dirs = [
        PathBuf::from("assets").join("voice").join(folder),
        get_app_dir().join("voice").join(folder),
    ];

    for s_dir in &search_dirs {
        let candidate = s_dir.join(&fname);
        if candidate.exists() {
            if let Ok(bytes) = fs::read(&candidate) {
                if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                    let final_samples = if speed == VoiceSpeed::Medium {
                        samples
                    } else {
                        time_stretch_samples(&samples, speed.speed_factor())
                    };
                    return Some(Arc::new(final_samples));
                }
            }
        }
    }

    let cache_dir = get_voice_cache_dir();
    let cache_file = cache_dir.join(format!("{}_num_{}_{}.wav", folder, item.digit, speed.as_str()));

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    // Synthesize number name (e.g. "One", "Two")
    synthesize_and_cache_sapi(item.name, &cache_file, source, speed);

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    None
}

/// Loads cute voice pronunciation audio for a theme card (e.g. "Duckling", "Puppy", "Cow")
pub fn load_theme_item_voice_audio(
    label: &str,
    source: VoiceSource,
    speed: VoiceSpeed,
) -> Option<Arc<Vec<i16>>> {
    let folder = source.folder_name();
    let wid = label.to_ascii_lowercase().replace(' ', "_").replace('-', "_");
    let fname = format!("word_{}.wav", wid);

    let search_dirs = [
        PathBuf::from("assets").join("voice").join(folder),
        get_app_dir().join("voice").join(folder),
    ];

    for s_dir in &search_dirs {
        let candidate = s_dir.join(&fname);
        if candidate.exists() {
            if let Ok(bytes) = fs::read(&candidate) {
                if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                    let final_samples = if speed == VoiceSpeed::Medium {
                        samples
                    } else {
                        time_stretch_samples(&samples, speed.speed_factor())
                    };
                    return Some(Arc::new(final_samples));
                }
            }
        }
    }

    let cache_dir = get_voice_cache_dir();
    let cache_file = cache_dir.join(format!("{}_word_{}_{}.wav", folder, wid, speed.as_str()));

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    synthesize_and_cache_sapi(label, &cache_file, source, speed);

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    None
}

/// Loads or synthesizes speech pronunciation audio for family pictures: "<Letter> is for <Label>"
/// E.g. "H is for Hamza", "B is for Baba", "F is for Father", "M is for Mom"
pub fn load_family_voice_audio(
    letter: char,
    label: &str,
    source: VoiceSource,
    speed: VoiceSpeed,
) -> Option<Arc<Vec<i16>>> {
    let folder = source.folder_name();
    let upper_letter = letter.to_ascii_uppercase();
    let safe_slug = label.to_ascii_lowercase().replace(' ', "_").replace('-', "_");

    let cache_dir = get_voice_cache_dir();
    let cache_file = cache_dir.join(format!("{}_family_{}_{}_{}.wav", folder, upper_letter, safe_slug, speed.as_str()));

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    let phrase = format!("{} is for {}", upper_letter, label.trim());
    synthesize_and_cache_sapi(&phrase, &cache_file, source, speed);

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    None
}

/// Invokes Windows Speech Synthesizer via background PowerShell with SSML pitch shift to render clean WAV to disk
pub fn synthesize_and_cache_sapi(phrase: &str, output_path: &Path, source: VoiceSource, speed: VoiceSpeed) {
    let out_str = output_path.to_string_lossy().replace('\'', "''");
    let safe_phrase = phrase.replace('\'', "''");

    let voice_name = match source {
        VoiceSource::CuteBoy => "Microsoft David Desktop",
        _ => "Microsoft Zira Desktop",
    };

    let pitch = match source {
        VoiceSource::CuteBoy => "+55%",
        VoiceSource::CuteGirl | VoiceSource::Recorded => "+70%",
        VoiceSource::Synth => "+0%",
    };

    let rate = match (speed, source) {
        (VoiceSpeed::Slow, VoiceSource::CuteBoy) => "-18%",
        (VoiceSpeed::Slow, VoiceSource::CuteGirl | VoiceSource::Recorded) => "-20%",
        (VoiceSpeed::Slow, VoiceSource::Synth) => "-25%",
        (VoiceSpeed::Medium, VoiceSource::CuteBoy) => "+10%",
        (VoiceSpeed::Medium, VoiceSource::CuteGirl | VoiceSource::Recorded) => "+8%",
        (VoiceSpeed::Medium, VoiceSource::Synth) => "+0%",
        (VoiceSpeed::Fast, VoiceSource::CuteBoy) => "+30%",
        (VoiceSpeed::Fast, VoiceSource::CuteGirl | VoiceSource::Recorded) => "+28%",
        (VoiceSpeed::Fast, VoiceSource::Synth) => "+25%",
    };

    let script = format!(
        "Add-Type -AssemblyName System.Speech; \
         $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         try {{ $s.SelectVoice('{}') }} catch {{}}; \
         $s.SetOutputToWaveFile('{}'); \
         $ssml = \"<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='en-US'><prosody pitch='{}' rate='{}'>{}</prosody></speak>\"; \
         $s.SpeakSsml($ssml); \
         $s.Dispose()",
        voice_name, out_str, pitch, rate, safe_phrase
    );

    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phonics_mapping_all_letters() {
        for vk in 0x41..=0x5A {
            let item = get_phonics_item(vk).expect("A-Z must have phonics entry");
            assert!(!item.word.is_empty());
            assert!(item.phonics_phrase.contains(item.word));
        }
    }

    #[test]
    fn test_number_mapping_0_to_9() {
        for vk in 0x30..=0x39 {
            let item = get_number_item(vk).expect("0-9 must have number entry");
            let expected_count = (vk - 0x30) as usize;
            assert_eq!(item.shape_count, expected_count);
        }
    }

    #[test]
    fn test_voice_source_parsing() {
        assert_eq!(VoiceSource::from_str("cute_girl"), VoiceSource::CuteGirl);
        assert_eq!(VoiceSource::from_str("girl"), VoiceSource::CuteGirl);
        assert_eq!(VoiceSource::from_str("cute_boy"), VoiceSource::CuteBoy);
        assert_eq!(VoiceSource::from_str("boy"), VoiceSource::CuteBoy);
        assert_eq!(VoiceSource::from_str("recorded"), VoiceSource::Recorded);
        assert_eq!(VoiceSource::from_str("synth"), VoiceSource::Synth);
        assert_eq!(VoiceSource::from_str("other"), VoiceSource::CuteGirl);
    }

    #[test]
    fn test_load_phonics_audio_cute_girl() {
        let item = get_phonics_item(0x41).expect("Key A");
        let audio_phrase = load_or_synthesize_phonics_audio(&item, VoiceSource::CuteGirl, "full_phrase", false, VoiceSpeed::Medium);
        assert!(audio_phrase.is_some(), "Must load audio for letter A in CuteGirl full_phrase mode");
        let samples = audio_phrase.unwrap();
        assert!(!samples.is_empty(), "Must have non-empty samples");

        let audio_simple = load_or_synthesize_phonics_audio(&item, VoiceSource::CuteGirl, "simple", false, VoiceSpeed::Medium);
        assert!(audio_simple.is_some(), "Must load audio for letter A in CuteGirl simple mode");

        // Slow speed test
        let audio_slow = load_or_synthesize_phonics_audio(&item, VoiceSource::CuteGirl, "full_phrase", false, VoiceSpeed::Slow);
        assert!(audio_slow.is_some());
        assert!(audio_slow.unwrap().len() > samples.len(), "Slow phonics must have more samples than normal");
    }

    #[test]
    fn test_load_theme_item_voice_duckling() {
        let audio = load_theme_item_voice_audio("Duckling", VoiceSource::CuteGirl, VoiceSpeed::Medium);
        assert!(audio.is_some(), "Must load voice audio for Duckling");
        let samples = audio.unwrap();
        assert!(!samples.is_empty(), "Duckling voice samples must not be empty");
    }

    #[test]
    fn test_load_family_voice_audio_phrase() {
        let audio = load_family_voice_audio('B', "Baba", VoiceSource::CuteGirl, VoiceSpeed::Medium);
        assert!(audio.is_some(), "Must load family voice audio for 'B is for Baba'");
        let samples = audio.unwrap();
        assert!(!samples.is_empty(), "Family voice samples must not be empty");
    }
}
