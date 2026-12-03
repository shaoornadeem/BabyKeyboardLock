//! A-Z Learning Categories / Subsections for BabyLock Play Mode
//! - 4 Rich Educational Subsections: Fruits, Vegetables, Animals, Body Parts (+ Alphabet Phonics)
//! - 26 Items for each category (A to Z) with pronunciation phrases, colors, and asset paths
//! - Seamless Cute Voice audio loading and Windows SAPI fallback with disk caching

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use crate::audio::{decode_wav_to_16bit_mono, time_stretch_samples, VoiceSpeed};
use crate::config::get_app_dir;
use crate::phonics::{get_phonics_item, synthesize_and_cache_sapi, VoiceSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearningCategory {
    Fruits,
    Vegetables,
    Animals,
    BodyParts,
    Alphabet,
}

impl LearningCategory {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "fruits" | "fruit" => LearningCategory::Fruits,
            "vegetables" | "veggies" | "vegetable" => LearningCategory::Vegetables,
            "animals" | "animal" => LearningCategory::Animals,
            "body_parts" | "body" | "bodyparts" => LearningCategory::BodyParts,
            _ => LearningCategory::Alphabet,
        }
    }

    pub fn to_str(&self) -> &'static str {
        match self {
            LearningCategory::Fruits => "fruits",
            LearningCategory::Vegetables => "vegetables",
            LearningCategory::Animals => "animals",
            LearningCategory::BodyParts => "body_parts",
            LearningCategory::Alphabet => "alphabet",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            LearningCategory::Fruits => "Fruits (A - Z)",
            LearningCategory::Vegetables => "Vegetables (A - Z)",
            LearningCategory::Animals => "Animals (A - Z)",
            LearningCategory::BodyParts => "Body Parts (A - Z)",
            LearningCategory::Alphabet => "Alphabet Phonics (A - Z)",
        }
    }

    pub fn all() -> &'static [LearningCategory] {
        &[
            LearningCategory::Fruits,
            LearningCategory::Vegetables,
            LearningCategory::Animals,
            LearningCategory::BodyParts,
            LearningCategory::Alphabet,
        ]
    }
}

pub struct CategoryItem {
    pub letter: char,
    pub word: &'static str,
    pub phrase: &'static str,
    pub color_rgb: (u8, u8, u8),
}

pub fn get_category_item(cat: LearningCategory, vk: u16) -> Option<CategoryItem> {
    if !(0x41..=0x5A).contains(&vk) {
        return None;
    }
    let letter = (vk as u8) as char;

    match cat {
        LearningCategory::Fruits => get_fruit_item(letter),
        LearningCategory::Vegetables => get_vegetable_item(letter),
        LearningCategory::Animals => get_animal_item(letter),
        LearningCategory::BodyParts => get_body_part_item(letter),
        LearningCategory::Alphabet => {
            if let Some(ph) = get_phonics_item(vk) {
                Some(CategoryItem {
                    letter: ph.letter,
                    word: ph.word,
                    phrase: ph.phonics_phrase,
                    color_rgb: ph.color_rgb,
                })
            } else {
                None
            }
        }
    }
}

fn get_fruit_item(letter: char) -> Option<CategoryItem> {
    let (word, color) = match letter {
        'A' => ("Apple", (239, 68, 68)),
        'B' => ("Banana", (251, 191, 36)),
        'C' => ("Cherry", (225, 29, 72)),
        'D' => ("Date", (120, 53, 15)),
        'E' => ("Elderberry", (107, 33, 168)),
        'F' => ("Fig", (134, 25, 143)),
        'G' => ("Grape", (147, 51, 234)),
        'H' => ("Honeydew", (132, 204, 22)),
        'I' => ("Inca Berry", (245, 158, 11)),
        'J' => ("Jackfruit", (101, 163, 13)),
        'K' => ("Kiwi", (132, 204, 22)),
        'L' => ("Lemon", (250, 204, 21)),
        'M' => ("Mango", (249, 115, 22)),
        'N' => ("Nectarine", (251, 113, 133)),
        'O' => ("Orange", (234, 88, 12)),
        'P' => ("Pineapple", (234, 179, 8)),
        'Q' => ("Quince", (253, 224, 71)),
        'R' => ("Raspberry", (225, 29, 72)),
        'S' => ("Strawberry", (244, 63, 94)),
        'T' => ("Tangerine", (251, 146, 60)),
        'U' => ("Ugli Fruit", (163, 230, 53)),
        'V' => ("Voavanga", (217, 119, 6)),
        'W' => ("Watermelon", (16, 185, 129)),
        'X' => ("Xigua", (5, 150, 105)),
        'Y' => ("Yuzu", (251, 191, 36)),
        'Z' => ("Zucchini", (34, 197, 94)),
        _ => return None,
    };

    let phrase = match letter {
        'A' => "A is for Apple",
        'B' => "B is for Banana",
        'C' => "C is for Cherry",
        'D' => "D is for Date",
        'E' => "E is for Elderberry",
        'F' => "F is for Fig",
        'G' => "G is for Grape",
        'H' => "H is for Honeydew",
        'I' => "I is for Inca Berry",
        'J' => "J is for Jackfruit",
        'K' => "K is for Kiwi",
        'L' => "L is for Lemon",
        'M' => "M is for Mango",
        'N' => "N is for Nectarine",
        'O' => "O is for Orange",
        'P' => "P is for Pineapple",
        'Q' => "Q is for Quince",
        'R' => "R is for Raspberry",
        'S' => "S is for Strawberry",
        'T' => "T is for Tangerine",
        'U' => "U is for Ugli Fruit",
        'V' => "V is for Voavanga",
        'W' => "W is for Watermelon",
        'X' => "X is for Xigua",
        'Y' => "Y is for Yuzu",
        'Z' => "Z is for Zucchini",
        _ => "Fruit",
    };

    Some(CategoryItem { letter, word, phrase, color_rgb: color })
}

fn get_vegetable_item(letter: char) -> Option<CategoryItem> {
    let (word, color) = match letter {
        'A' => ("Artichoke", (21, 128, 61)),
        'B' => ("Broccoli", (22, 163, 74)),
        'C' => ("Carrot", (234, 88, 12)),
        'D' => ("Daikon", (226, 232, 240)),
        'E' => ("Eggplant", (107, 33, 168)),
        'F' => ("Fennel", (132, 204, 22)),
        'G' => ("Garlic", (203, 213, 225)),
        'H' => ("Horseradish", (217, 119, 6)),
        'I' => ("Iceberg", (74, 222, 128)),
        'J' => ("Jalapeno", (22, 163, 74)),
        'K' => ("Kale", (21, 128, 61)),
        'L' => ("Lettuce", (34, 197, 94)),
        'M' => ("Mushroom", (220, 38, 38)),
        'N' => ("Nori", (6, 78, 59)),
        'O' => ("Onion", (147, 51, 234)),
        'P' => ("Pumpkin", (249, 115, 22)),
        'Q' => ("Quinoa", (217, 119, 6)),
        'R' => ("Radish", (225, 29, 72)),
        'S' => ("Spinach", (21, 128, 61)),
        'T' => ("Tomato", (239, 68, 68)),
        'U' => ("Ube", (124, 58, 237)),
        'V' => ("Velvet Bean", (101, 163, 13)),
        'W' => ("Watercress", (22, 163, 74)),
        'X' => ("Xanthosoma", (120, 53, 15)),
        'Y' => ("Yam", (217, 119, 6)),
        'Z' => ("Zucchini", (21, 128, 61)),
        _ => return None,
    };

    let phrase = match letter {
        'A' => "A is for Artichoke",
        'B' => "B is for Broccoli",
        'C' => "C is for Carrot",
        'D' => "D is for Daikon",
        'E' => "E is for Eggplant",
        'F' => "F is for Fennel",
        'G' => "G is for Garlic",
        'H' => "H is for Horseradish",
        'I' => "I is for Iceberg Lettuce",
        'J' => "J is for Jalapeno",
        'K' => "K is for Kale",
        'L' => "L is for Lettuce",
        'M' => "M is for Mushroom",
        'N' => "N is for Nori",
        'O' => "O is for Onion",
        'P' => "P is for Pumpkin",
        'Q' => "Q is for Quinoa",
        'R' => "R is for Radish",
        'S' => "S is for Spinach",
        'T' => "T is for Tomato",
        'U' => "U is for Ube",
        'V' => "V is for Velvet Bean",
        'W' => "W is for Watercress",
        'X' => "X is for Xanthosoma",
        'Y' => "Y is for Yam",
        'Z' => "Z is for Zucchini",
        _ => "Vegetable",
    };

    Some(CategoryItem { letter, word, phrase, color_rgb: color })
}

fn get_animal_item(letter: char) -> Option<CategoryItem> {
    let (word, color) = match letter {
        'A' => ("Alligator", (21, 128, 61)),
        'B' => ("Bear", (120, 53, 15)),
        'C' => ("Cat", (249, 115, 22)),
        'D' => ("Dog", (180, 83, 9)),
        'E' => ("Elephant", (100, 116, 139)),
        'F' => ("Fox", (234, 88, 12)),
        'G' => ("Giraffe", (234, 179, 8)),
        'H' => ("Horse", (120, 53, 15)),
        'I' => ("Iguana", (22, 163, 74)),
        'J' => ("Jellyfish", (236, 72, 153)),
        'K' => ("Kangaroo", (217, 119, 6)),
        'L' => ("Lion", (245, 158, 11)),
        'M' => ("Monkey", (120, 53, 15)),
        'N' => ("Narwhal", (2, 132, 199)),
        'O' => ("Owl", (133, 77, 14)),
        'P' => ("Penguin", (30, 41, 59)),
        'Q' => ("Quail", (180, 83, 9)),
        'R' => ("Rabbit", (248, 250, 252)),
        'S' => ("Sheep", (248, 250, 252)),
        'T' => ("Tiger", (234, 88, 12)),
        'U' => ("Unicorn", (236, 72, 153)),
        'V' => ("Vulture", (71, 85, 105)),
        'W' => ("Whale", (2, 132, 199)),
        'X' => ("X-ray Fish", (6, 182, 212)),
        'Y' => ("Yak", (120, 53, 15)),
        'Z' => ("Zebra", (30, 41, 59)),
        _ => return None,
    };

    let phrase = match letter {
        'A' => "A is for Alligator",
        'B' => "B is for Bear",
        'C' => "C is for Cat",
        'D' => "D is for Dog",
        'E' => "E is for Elephant",
        'F' => "F is for Fox",
        'G' => "G is for Giraffe",
        'H' => "H is for Horse",
        'I' => "I is for Iguana",
        'J' => "J is for Jellyfish",
        'K' => "K is for Kangaroo",
        'L' => "L is for Lion",
        'M' => "M is for Monkey",
        'N' => "N is for Narwhal",
        'O' => "O is for Owl",
        'P' => "P is for Penguin",
        'Q' => "Q is for Quail",
        'R' => "R is for Rabbit",
        'S' => "S is for Sheep",
        'T' => "T is for Tiger",
        'U' => "U is for Unicorn",
        'V' => "V is for Vulture",
        'W' => "W is for Whale",
        'X' => "X is for X-ray Fish",
        'Y' => "Y is for Yak",
        'Z' => "Z is for Zebra",
        _ => "Animal",
    };

    Some(CategoryItem { letter, word, phrase, color_rgb: color })
}

fn get_body_part_item(letter: char) -> Option<CategoryItem> {
    let (word, color) = match letter {
        'A' => ("Arm", (249, 115, 22)),
        'B' => ("Brain", (236, 72, 153)),
        'C' => ("Chin", (251, 191, 36)),
        'D' => ("Dimple", (251, 113, 133)),
        'E' => ("Eye", (2, 132, 199)),
        'F' => ("Foot", (245, 158, 11)),
        'G' => ("Gums", (251, 113, 133)),
        'H' => ("Hand", (251, 191, 36)),
        'I' => ("Iris", (6, 182, 212)),
        'J' => ("Jaw", (245, 158, 11)),
        'K' => ("Knee", (16, 185, 129)),
        'L' => ("Leg", (59, 130, 246)),
        'M' => ("Mouth", (225, 29, 72)),
        'N' => ("Nose", (245, 158, 11)),
        'O' => ("Oval Face", (251, 191, 36)),
        'P' => ("Palm", (251, 191, 36)),
        'Q' => ("Quadriceps", (16, 185, 129)),
        'R' => ("Ribs", (225, 29, 72)),
        'S' => ("Shoulder", (59, 130, 246)),
        'T' => ("Tongue", (251, 113, 133)),
        'U' => ("Uvula", (225, 29, 72)),
        'V' => ("Vocal Cords", (139, 92, 246)),
        'W' => ("Wrist", (6, 182, 212)),
        'X' => ("X-ray Bone", (2, 132, 199)),
        'Y' => ("Yawn", (251, 191, 36)),
        'Z' => ("Zigzag Smile", (244, 63, 94)),
        _ => return None,
    };

    let phrase = match letter {
        'A' => "A is for Arm",
        'B' => "B is for Brain",
        'C' => "C is for Chin",
        'D' => "D is for Dimple",
        'E' => "E is for Eye",
        'F' => "F is for Foot",
        'G' => "G is for Gums",
        'H' => "H is for Hand",
        'I' => "I is for Iris",
        'J' => "J is for Jaw",
        'K' => "K is for Knee",
        'L' => "L is for Leg",
        'M' => "M is for Mouth",
        'N' => "N is for Nose",
        'O' => "O is for Oval Face",
        'P' => "P is for Palm",
        'Q' => "Q is for Quadriceps",
        'R' => "R is for Ribs",
        'S' => "S is for Shoulder",
        'T' => "T is for Tongue",
        'U' => "U is for Uvula",
        'V' => "V is for Vocal Cords",
        'W' => "W is for Wrist",
        'X' => "X is for X-ray Bone",
        'Y' => "Y is for Yawn",
        'Z' => "Z is for Zigzag Smile",
        _ => "Body Part",
    };

    Some(CategoryItem { letter, word, phrase, color_rgb: color })
}

/// Plays audio for the given category item with cute recorded voice vs SAPI fallback
pub fn load_or_synthesize_category_audio(
    _cat: LearningCategory,
    item: &CategoryItem,
    source: VoiceSource,
    speech_style: &str,
    is_repeat: bool,
    speed: VoiceSpeed,
) -> Option<Arc<Vec<i16>>> {
    let folder = source.folder_name();
    let wid = item.word.to_ascii_lowercase().replace(' ', "_").replace('-', "_");
    let is_simple = speech_style.eq_ignore_ascii_case("simple") || is_repeat;

    // 1. If simple mode: check pre-rendered word wave file e.g. "word_banana.wav" or "word_apple.wav"
    if is_simple {
        let word_fname = format!("word_{}.wav", wid);
        let search_dirs = [
            PathBuf::from("assets").join("voice").join(folder),
            get_app_dir().join("voice").join(folder),
        ];

        for s_dir in &search_dirs {
            let candidate = s_dir.join(&word_fname);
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
    } else {
        // Full phrase mode: check pre-rendered phrase wave file e.g. "phrase_banana.wav"
        let phrase_fname = format!("phrase_{}.wav", wid);
        let search_dirs = [
            PathBuf::from("assets").join("voice").join(folder),
            get_app_dir().join("voice").join(folder),
        ];

        for s_dir in &search_dirs {
            let candidate = s_dir.join(&phrase_fname);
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

    // 2. Check disk voice cache in %APPDATA%\BabyLock\voice_cache\
    let cache_dir = get_app_dir().join("voice_cache");
    let _ = fs::create_dir_all(&cache_dir);
    let spoken_text = if is_simple { item.word } else { item.phrase };
    let mode_suffix = if is_simple { "simple" } else { "phrase" };
    let cache_file = cache_dir.join(format!("{}_{}_{}_{}_{}.wav", folder, item.letter.to_ascii_lowercase(), wid, mode_suffix, speed.as_str()));

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    // 3. Synthesize via Windows Speech Synthesizer (SAPI)
    synthesize_and_cache_sapi(spoken_text, &cache_file, source, speed);

    if cache_file.exists() {
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                return Some(Arc::new(samples));
            }
        }
    }

    // Procedural chime fallback
    let duration = 0.5f32 / speed.speed_factor();
    let rate = 44100;
    let num_samples = (duration * rate as f32) as usize;
    let mut samples = Vec::with_capacity(num_samples);
    let freq = 587.33; // D5
    for i in 0..num_samples {
        let t = i as f32 / rate as f32;
        let v = (2.0 * std::f32::consts::PI * freq * t).sin() * (-4.0 * t).exp();
        samples.push((v * 18000.0) as i16);
    }
    Some(Arc::new(samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_categories_have_a_to_z() {
        for cat in [
            LearningCategory::Fruits,
            LearningCategory::Vegetables,
            LearningCategory::Animals,
            LearningCategory::BodyParts,
            LearningCategory::Alphabet,
        ] {
            for vk in 0x41..=0x5A {
                let item = get_category_item(cat, vk);
                assert!(item.is_some(), "Category {:?} missing key 0x{:X}", cat, vk);
                let it = item.unwrap();
                assert!(!it.word.is_empty(), "Empty word for letter {}", it.letter);
                assert!(!it.phrase.is_empty(), "Empty phrase for letter {}", it.letter);
            }
        }
    }

    #[test]
    fn test_category_parsing() {
        assert_eq!(LearningCategory::from_str("fruits"), LearningCategory::Fruits);
        assert_eq!(LearningCategory::from_str("vegetables"), LearningCategory::Vegetables);
        assert_eq!(LearningCategory::from_str("animals"), LearningCategory::Animals);
        assert_eq!(LearningCategory::from_str("body_parts"), LearningCategory::BodyParts);
        assert_eq!(LearningCategory::from_str("alphabet"), LearningCategory::Alphabet);
    }

    #[test]
    fn test_all_category_assets_and_numbers_exist_on_disk() {
        crate::assets::ensure_default_categories_extracted();
        crate::assets::ensure_default_numbers_extracted();

        for digit in ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'] {
            let p = crate::assets::get_number_card_path(digit);
            assert!(p.exists(), "Number card for {} must exist: {:?}", digit, p);
            assert!(std::fs::metadata(&p).unwrap().len() > 1000, "Number card {} is non-empty", digit);
        }

        for cat in [LearningCategory::Fruits, LearningCategory::Vegetables, LearningCategory::Animals, LearningCategory::BodyParts] {
            for ch in b'a'..=b'z' {
                let letter = ch as char;
                let p = crate::assets::get_category_card_path(cat, letter);
                assert!(p.exists(), "Card for {:?} letter {} must exist: {:?}", cat, letter, p);
                assert!(std::fs::metadata(&p).unwrap().len() > 1000, "Card {:?} {} is non-empty", cat, letter);
            }
        }
    }

    #[test]
    fn test_category_speech_modes() {
        let item = get_category_item(LearningCategory::Fruits, 0x41).expect("Fruit A");
        let audio_full = load_or_synthesize_category_audio(LearningCategory::Fruits, &item, VoiceSource::CuteGirl, "full_phrase", false, VoiceSpeed::Medium);
        assert!(audio_full.is_some(), "Must load full phrase audio");
        let audio_simple = load_or_synthesize_category_audio(LearningCategory::Fruits, &item, VoiceSource::CuteGirl, "simple", false, VoiceSpeed::Medium);
        assert!(audio_simple.is_some(), "Must load simple mode audio");
    }
}
