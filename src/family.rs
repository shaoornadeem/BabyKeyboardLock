//! Family Picture Mode for BabyLock
//! - Allows parents to assign custom pictures to any letter A-Z (e.g. F -> Father, M -> Mom, A -> Ant)
//! - Multiple pictures per letter supported with automatic cycling/looping on repeated key presses
//! - Native Windows Open File Dialog integration (`GetOpenFileNameW`)
//! - Persistent storage in `%APPDATA%\BabyLock\family_pictures.json`

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OPENFILENAMEW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST,
};

use crate::config::get_app_dir;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FamilyPictureItem {
    pub path: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FamilyPicturesConfig {
    #[serde(default = "default_false")]
    pub enabled: bool,
    #[serde(default)]
    pub pictures: BTreeMap<String, Vec<FamilyPictureItem>>,
}

fn default_false() -> bool {
    false
}

impl Default for FamilyPicturesConfig {
    fn default() -> Self {
        let mut pictures = BTreeMap::new();
        // Pre-populate empty slots for A through Z so map is orderly
        for b in b'A'..=b'Z' {
            pictures.insert((b as char).to_string(), Vec::new());
        }

        Self {
            enabled: false,
            pictures,
        }
    }
}

pub fn get_family_config_path() -> PathBuf {
    get_app_dir().join("family_pictures.json")
}

impl FamilyPicturesConfig {
    pub fn load_or_default() -> Self {
        let path = get_family_config_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<FamilyPicturesConfig>(&content) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = get_family_config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn get_pictures(&self, letter: char) -> &[FamilyPictureItem] {
        let key = letter.to_ascii_uppercase().to_string();
        if let Some(list) = self.pictures.get(&key) {
            list.as_slice()
        } else {
            &[]
        }
    }

    pub fn add_picture_in_memory(&mut self, letter: char, path: String, custom_label: Option<String>) {
        let key = letter.to_ascii_uppercase().to_string();
        let label = match custom_label {
            Some(l) if !l.trim().is_empty() => l.trim().to_string(),
            _ => {
                let path_obj = Path::new(&path);
                let stem = path_obj
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Picture");
                clean_filename_to_label(stem)
            }
        };

        let item = FamilyPictureItem { path, label };
        self.pictures.entry(key).or_default().push(item);
    }

    pub fn add_picture(&mut self, letter: char, path: String, custom_label: Option<String>) {
        self.add_picture_in_memory(letter, path, custom_label);
        self.save();
    }

    pub fn remove_picture(&mut self, letter: char, index: usize) {
        let key = letter.to_ascii_uppercase().to_string();
        if let Some(list) = self.pictures.get_mut(&key) {
            if index < list.len() {
                list.remove(index);
                self.save();
            }
        }
    }

    pub fn clear_letter(&mut self, letter: char) {
        let key = letter.to_ascii_uppercase().to_string();
        if let Some(list) = self.pictures.get_mut(&key) {
            list.clear();
            self.save();
        }
    }

    pub fn set_label(&mut self, letter: char, index: usize, new_label: String) {
        let key = letter.to_ascii_uppercase().to_string();
        if let Some(list) = self.pictures.get_mut(&key) {
            if let Some(item) = list.get_mut(index) {
                item.label = new_label.trim().to_string();
                self.save();
            }
        }
    }

    pub fn total_pictures_count(&self) -> usize {
        self.pictures.values().map(|v| v.len()).sum()
    }

    pub fn letters_with_pictures_count(&self) -> usize {
        self.pictures.values().filter(|v| !v.is_empty()).count()
    }

    pub fn count_for_letter(&self, letter: char) -> usize {
        let key = letter.to_ascii_uppercase().to_string();
        self.pictures.get(&key).map(|v| v.len()).unwrap_or(0)
    }
}

/// Converts a filename stem (e.g. "father_smiling_outdoors") into a clean Title Case string ("Father Smiling Outdoors")
pub fn clean_filename_to_label(stem: &str) -> String {
    let replaced = stem.replace(['_', '-'], " ");
    let mut words: Vec<String> = Vec::new();
    for word in replaced.split_whitespace() {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            let cap: String = first.to_uppercase().collect::<String>() + chars.as_str();
            words.push(cap);
        }
    }
    if words.is_empty() {
        "Picture".to_string()
    } else {
        words.join(" ")
    }
}

/// Triggers asynchronous background generation of a 3D Pixar character card for a family member photo.
pub fn trigger_auto_pixar_generation(image_path: &str, letter: char, label: &str) {
    let script_locations = [
        "tools\\auto_pixar_generator.py",
        "assets\\family\\auto_pixar_generator.py",
    ];
    let mut script_path = None;
    for loc in &script_locations {
        let p = Path::new(loc);
        if p.exists() {
            script_path = Some(p.to_path_buf());
            break;
        }
    }

    if let Some(script) = script_path {
        let img = image_path.to_string();
        let let_ch = letter.to_string();
        let lbl = label.to_string();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("python")
                .arg(&script)
                .arg(&img)
                .arg(&let_ch)
                .arg(&lbl)
                .spawn();
        });
    }
}

/// Opens a native Windows Open File Dialog letting the user pick an image file
pub fn open_picture_file_dialog(hwnd: HWND) -> Option<PathBuf> {
    let mut file_buf = [0u16; 1024];

    // Double-null terminated filter string for GetOpenFileNameW
    let filter = windows::core::w!(
        "Pictures (*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.gif)\0*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.gif\0All Files (*.*)\0*.*\0\0"
    );
    let title = windows::core::w!("Select Picture for Key");

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: filter,
        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: title,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER,
        ..Default::default()
    };

    unsafe {
        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..len]);
            let p = PathBuf::from(path_str);
            if p.exists() {
                return Some(p);
            }
        }
    }

    None
}

/// Suggests friendly example labels for letters to guide parents
pub fn get_example_for_letter(letter: char) -> &'static str {
    match letter.to_ascii_uppercase() {
        'A' => "Ant, Apple, or Alice",
        'B' => "Baby, Brother, or Ball",
        'C' => "Cat, Cousin, or Charlie",
        'D' => "Dad, Daddy, or Dog",
        'E' => "Emma, Elephant, or Egg",
        'F' => "Father, Family, or Fish",
        'G' => "Grandma, Grandpa, or Goat",
        'H' => "Harry, Hat, or Horse",
        'I' => "Ice cream, Ian, or Island",
        'J' => "Jack, Jam, or Joy",
        'K' => "Katie, Kite, or Kitten",
        'L' => "Lily, Lion, or Leo",
        'M' => "Mom, Mommy, or Mother",
        'N' => "Noah, Nest, or Nana",
        'O' => "Oliver, Orange, or Owl",
        'P' => "Papa, Puppy, or Peter",
        'Q' => "Queen or Quinn",
        'R' => "Rain, Riley, or Rabbit",
        'S' => "Sister, Sam, or Sun",
        'T' => "Teddy, Tree, or Train",
        'U' => "Uncle or Umbrella",
        'V' => "Victor, Violet, or Van",
        'W' => "Water, William, or Whale",
        'X' => "Xavier or Xylophone",
        'Y' => "Yo-yo or Yellow",
        'Z' => "Zoe or Zebra",
        _ => "Family Photo",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_filename_to_label() {
        assert_eq!(clean_filename_to_label("father_smiling"), "Father Smiling");
        assert_eq!(clean_filename_to_label("mom-and-baby"), "Mom And Baby");
        assert_eq!(clean_filename_to_label("ant"), "Ant");
        assert_eq!(clean_filename_to_label(""), "Picture");
    }

    #[test]
    fn test_family_config_crud_and_looping() {
        let mut cfg = FamilyPicturesConfig::default();
        assert_eq!(cfg.count_for_letter('A'), 0);
        assert_eq!(cfg.total_pictures_count(), 0);

        // Add 3 pictures to 'A'
        cfg.add_picture_in_memory('A', "C:\\photos\\ant.png".to_string(), Some("Ant".to_string()));
        cfg.add_picture_in_memory('A', "C:\\photos\\apple.png".to_string(), Some("Apple".to_string()));
        cfg.add_picture_in_memory('A', "C:\\photos\\alice.jpg".to_string(), Some("Alice".to_string()));

        assert_eq!(cfg.count_for_letter('A'), 3);
        assert_eq!(cfg.total_pictures_count(), 3);
        assert_eq!(cfg.letters_with_pictures_count(), 1);

        let pics = cfg.get_pictures('A');
        assert_eq!(pics.len(), 3);
        assert_eq!(pics[0].label, "Ant");
        assert_eq!(pics[1].label, "Apple");
        assert_eq!(pics[2].label, "Alice");

        // Verify index cycling loop simulation
        let mut cur_idx = 0;
        let loop_results: Vec<String> = (0..6)
            .map(|_| {
                let label = pics[cur_idx].label.clone();
                cur_idx = (cur_idx + 1) % pics.len();
                label
            })
            .collect();

        assert_eq!(
            loop_results,
            vec!["Ant", "Apple", "Alice", "Ant", "Apple", "Alice"]
        );

        // Test rename in memory
        if let Some(list) = cfg.pictures.get_mut("A") {
            list[0].label = "Tiny Ant".to_string();
        }
        assert_eq!(cfg.get_pictures('A')[0].label, "Tiny Ant");

        // Test remove in memory
        if let Some(list) = cfg.pictures.get_mut("A") {
            list.remove(1);
        }
        assert_eq!(cfg.count_for_letter('A'), 2);
        assert_eq!(cfg.get_pictures('A')[1].label, "Alice");

        // Test clear in memory
        if let Some(list) = cfg.pictures.get_mut("A") {
            list.clear();
        }
        assert_eq!(cfg.count_for_letter('A'), 0);
    }

    #[test]
    fn test_family_config_serialization() {
        let mut cfg = FamilyPicturesConfig::default();
        cfg.enabled = true;
        cfg.add_picture_in_memory('F', "father.jpg".to_string(), Some("Father".to_string()));
        cfg.add_picture_in_memory('M', "mom.png".to_string(), Some("Mom".to_string()));

        let json = serde_json::to_string(&cfg).expect("JSON serialization must succeed");
        let parsed: FamilyPicturesConfig = serde_json::from_str(&json).expect("JSON deserialization must succeed");

        assert!(parsed.enabled);
        assert_eq!(parsed.count_for_letter('F'), 1);
        assert_eq!(parsed.count_for_letter('M'), 1);
        assert_eq!(parsed.get_pictures('F')[0].label, "Father");
    }
}
