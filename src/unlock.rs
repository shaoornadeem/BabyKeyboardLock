//! State machines for unlocking: Hold chord, typed passphrase, and mouse escape.
//! Designed for zero heap allocation and high-speed execution inside hook callbacks.

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ChordEvent {
    None,
    StartHoldTimer,
    CancelHoldTimer,
}

pub const VK_U_CODE: u16 = 0x55;
pub const VK_K_CODE: u16 = 0x4B;
pub const VK_N_CODE: u16 = 0x4E;

/// Normalizes virtual key codes so that distinguishing left/right physical keys
/// (e.g. VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RMENU) match generic definitions (e.g. VK_SHIFT, VK_CONTROL, VK_MENU),
/// ensuring modifier keys work seamlessly across low-level hooks and configuration.
#[inline]
pub fn normalize_vk(vk: u16) -> u16 {
    match vk {
        0xA0 | 0xA1 => 0x10, // VK_LSHIFT, VK_RSHIFT -> VK_SHIFT
        0xA2 | 0xA3 => 0x11, // VK_LCONTROL, VK_RCONTROL -> VK_CONTROL
        0xA4 | 0xA5 => 0x12, // VK_LMENU, VK_RMENU -> VK_MENU
        0x5C => 0x5B,        // VK_RWIN -> VK_LWIN
        _ => vk,
    }
}

/// Tracks holding specific chord keys simultaneously (e.g. U + K, U + N + K, or custom keys).
#[derive(Debug, Clone)]
pub struct HoldChordTracker {
    pub key1: u16,
    pub key2: u16,
    keys: [u16; 8],
    key_count: usize,
    keys_down: [bool; 8],
    n_down: bool,
    both_active: bool,
}

impl HoldChordTracker {
    pub const fn new(key1: u16, key2: u16) -> Self {
        let mut keys = [0; 8];
        keys[0] = key1;
        keys[1] = key2;
        Self {
            key1,
            key2,
            keys,
            key_count: 2,
            keys_down: [false; 8],
            n_down: false,
            both_active: false,
        }
    }

    pub fn from_keys(chord_keys: &[u16]) -> Self {
        let mut tracker = Self::new(
            chord_keys.first().copied().unwrap_or(VK_U_CODE),
            chord_keys.get(1).copied().unwrap_or(VK_K_CODE),
        );
        tracker.set_chord_keys(chord_keys);
        tracker
    }

    pub fn set_chord_keys(&mut self, chord_keys: &[u16]) {
        self.key_count = chord_keys.len().min(8);
        for i in 0..self.key_count {
            self.keys[i] = chord_keys[i];
        }
        if self.key_count >= 1 {
            self.key1 = self.keys[0];
        }
        if self.key_count >= 2 {
            self.key2 = self.keys[1];
        }
        self.reset();
    }

    pub fn set_keys(&mut self, key1: u16, key2: u16) {
        self.key1 = key1;
        self.key2 = key2;
        self.set_chord_keys(&[key1, key2]);
    }

    pub fn reset(&mut self) -> ChordEvent {
        let had_both = self.both_active;
        for d in &mut self.keys_down {
            *d = false;
        }
        self.n_down = false;
        self.both_active = false;
        if had_both {
            ChordEvent::CancelHoldTimer
        } else {
            ChordEvent::None
        }
    }

    fn involves_u_and_k(&self) -> bool {
        let mut has_u = false;
        let mut has_k = false;
        for i in 0..self.key_count {
            if self.keys[i] == VK_U_CODE { has_u = true; }
            if self.keys[i] == VK_K_CODE { has_k = true; }
        }
        has_u && has_k
    }

    /// Called on key down event.
    /// Supports holding configured keys (U + K, U + N + K, etc.).
    /// If an unrelated key is pressed down, cancels immediately to prevent random baby mashing.
    pub fn on_key_down(&mut self, vk_code: u16) -> ChordEvent {
        let norm_vk = normalize_vk(vk_code);
        // 1. Check if vk_code matches one of the primary chord keys
        let mut matched_index = None;
        for i in 0..self.key_count {
            if normalize_vk(self.keys[i]) == norm_vk {
                matched_index = Some(i);
                break;
            }
        }

        if let Some(idx) = matched_index {
            self.keys_down[idx] = true;
            let all_down = self.key_count > 0 && self.keys_down[0..self.key_count].iter().all(|&d| d);
            if all_down && !self.both_active {
                self.both_active = true;
                return ChordEvent::StartHoldTimer;
            }
            return ChordEvent::None;
        }

        // 2. Tolerance for 'N' key when chord involves U and K
        // If chord is configured as U + K (or contains U + K), holding N (as in U-N-K)
        // is fully tolerated and MUST NOT cancel or reset the chord!
        if norm_vk == VK_N_CODE && self.involves_u_and_k() {
            self.n_down = true;
            return ChordEvent::None;
        }

        // 3. Unrelated key pressed down!
        if self.both_active {
            self.reset();
            ChordEvent::CancelHoldTimer
        } else {
            for d in &mut self.keys_down {
                *d = false;
            }
            self.n_down = false;
            ChordEvent::None
        }
    }

    /// Called on key up event.
    /// If either chord key (or companion N key) is released, the timer is cancelled.
    pub fn on_key_up(&mut self, vk_code: u16) -> ChordEvent {
        let norm_vk = normalize_vk(vk_code);
        let mut matched = false;
        for i in 0..self.key_count {
            if normalize_vk(self.keys[i]) == norm_vk {
                self.keys_down[i] = false;
                matched = true;
                break;
            }
        }

        if norm_vk == VK_N_CODE && self.involves_u_and_k() {
            self.n_down = false;
        }

        if matched && self.both_active {
            self.both_active = false;
            return ChordEvent::CancelHoldTimer;
        }

        ChordEvent::None
    }

    pub fn is_both_held(&self) -> bool {
        self.both_active
    }
}

/// Tracks typing a passphrase (e.g. 4-16 characters) without heap allocation.
#[derive(Debug, Clone)]
pub struct PassphraseTracker {
    expected: [u16; 16],
    len: usize,
    matched_count: usize,
    last_press_ms: u64,
    timeout_ms: u64,
    enabled: bool,
}

impl PassphraseTracker {
    pub const fn empty() -> Self {
        Self {
            expected: [0; 16],
            len: 0,
            matched_count: 0,
            last_press_ms: 0,
            timeout_ms: 5000,
            enabled: false,
        }
    }

    pub fn set_passphrase(&mut self, keys: &[u16], enabled: bool) {
        self.enabled = enabled && !keys.is_empty();
        self.len = keys.len().min(16);
        for i in 0..self.len {
            self.expected[i] = keys[i];
        }
        self.matched_count = 0;
        self.last_press_ms = 0;
    }

    pub fn reset(&mut self) {
        self.matched_count = 0;
        self.last_press_ms = 0;
    }

    /// Processes a key down event. Returns true if the passphrase was successfully typed!
    pub fn on_key_down(&mut self, vk_code: u16, now_ms: u64) -> bool {
        if !self.enabled || self.len == 0 {
            return false;
        }

        // Check timeout
        if self.matched_count > 0 && now_ms.saturating_sub(self.last_press_ms) > self.timeout_ms {
            self.matched_count = 0;
        }
        self.last_press_ms = now_ms;

        let expected_key = self.expected[self.matched_count];
        if vk_code == expected_key {
            self.matched_count += 1;
            if self.matched_count == self.len {
                self.matched_count = 0;
                return true;
            }
        } else {
            // Check if key matches the FIRST key of passphrase as a fresh start
            if vk_code == self.expected[0] {
                self.matched_count = 1;
                if self.len == 1 {
                    self.matched_count = 0;
                    return true;
                }
            } else {
                self.matched_count = 0;
            }
        }

        false
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.matched_count, self.len)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum MouseEscapeEvent {
    None,
    StartEscapeTimer,
    CancelEscapeTimer,
}

/// Tracks holding Left and Right mouse buttons simultaneously for escape.
#[derive(Debug, Clone)]
pub struct MouseEscapeTracker {
    lbutton_down: bool,
    rbutton_down: bool,
    both_active: bool,
    enabled: bool,
}

impl MouseEscapeTracker {
    pub const fn new(enabled: bool) -> Self {
        Self {
            lbutton_down: false,
            rbutton_down: false,
            both_active: false,
            enabled,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.reset();
        }
    }

    pub fn reset(&mut self) -> MouseEscapeEvent {
        let had_both = self.both_active;
        self.lbutton_down = false;
        self.rbutton_down = false;
        self.both_active = false;
        if had_both {
            MouseEscapeEvent::CancelEscapeTimer
        } else {
            MouseEscapeEvent::None
        }
    }

    pub fn on_lbutton_down(&mut self) -> MouseEscapeEvent {
        if !self.enabled {
            return MouseEscapeEvent::None;
        }
        self.lbutton_down = true;
        if self.rbutton_down && !self.both_active {
            self.both_active = true;
            return MouseEscapeEvent::StartEscapeTimer;
        }
        MouseEscapeEvent::None
    }

    pub fn on_lbutton_up(&mut self) -> MouseEscapeEvent {
        self.lbutton_down = false;
        if self.both_active {
            self.both_active = false;
            return MouseEscapeEvent::CancelEscapeTimer;
        }
        MouseEscapeEvent::None
    }

    pub fn on_rbutton_down(&mut self) -> MouseEscapeEvent {
        if !self.enabled {
            return MouseEscapeEvent::None;
        }
        self.rbutton_down = true;
        if self.lbutton_down && !self.both_active {
            self.both_active = true;
            return MouseEscapeEvent::StartEscapeTimer;
        }
        MouseEscapeEvent::None
    }

    pub fn on_rbutton_up(&mut self) -> MouseEscapeEvent {
        self.rbutton_down = false;
        if self.both_active {
            self.both_active = false;
            return MouseEscapeEvent::CancelEscapeTimer;
        }
        MouseEscapeEvent::None
    }
}

/// Tracks rapid repeated tapping of a single designated key (e.g. 2 taps of 'L' or 'Space' within 2-3 seconds)
/// to immediately lock the keyboard when unlocked.
#[derive(Debug, Clone)]
pub struct QuickLockTracker {
    pub key: u16,
    pub required_taps: u32,
    pub window_ms: u64,
    pub strict_consecutive: bool,
    pub enabled: bool,

    current_taps: u32,
    first_tap_ms: u64,
    last_tap_ms: u64,
    key_is_down: bool,
}

impl QuickLockTracker {
    pub const fn new(
        key: u16,
        required_taps: u32,
        window_ms: u64,
        strict_consecutive: bool,
        enabled: bool,
    ) -> Self {
        Self {
            key,
            required_taps,
            window_ms,
            strict_consecutive,
            enabled,
            current_taps: 0,
            first_tap_ms: 0,
            last_tap_ms: 0,
            key_is_down: false,
        }
    }

    pub fn configure(
        &mut self,
        key: u16,
        required_taps: u32,
        window_ms: u64,
        strict_consecutive: bool,
        enabled: bool,
    ) {
        self.key = key;
        self.required_taps = required_taps.max(1);
        self.window_ms = window_ms;
        self.strict_consecutive = strict_consecutive;
        self.enabled = enabled;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.current_taps = 0;
        self.first_tap_ms = 0;
        self.last_tap_ms = 0;
        self.key_is_down = false;
    }

    pub fn on_key_down(&mut self, vk_code: u16, now_ms: u64) -> bool {
        if !self.enabled {
            return false;
        }

        let is_target_key = normalize_vk(vk_code) == normalize_vk(self.key);

        if is_target_key {
            // Check for typematic auto-repeat: if key is already held down without key-up, ignore!
            if self.key_is_down {
                return false;
            }
            self.key_is_down = true;

            // Check if existing sequence has timed out
            if self.current_taps > 0 && now_ms.saturating_sub(self.first_tap_ms) > self.window_ms {
                self.current_taps = 0;
                self.first_tap_ms = 0;
            }

            if self.current_taps == 0 {
                self.current_taps = 1;
                self.first_tap_ms = now_ms;
                self.last_tap_ms = now_ms;
                if self.required_taps <= 1 {
                    self.reset();
                    return true;
                }
                false
            } else {
                self.current_taps += 1;
                self.last_tap_ms = now_ms;
                if self.current_taps >= self.required_taps {
                    self.reset();
                    return true;
                }
                false
            }
        } else {
            // Different key was pressed
            if self.strict_consecutive && self.current_taps > 0 {
                self.current_taps = 0;
                self.first_tap_ms = 0;
            }
            false
        }
    }

    pub fn on_key_up(&mut self, vk_code: u16) {
        if normalize_vk(vk_code) == normalize_vk(self.key) {
            self.key_is_down = false;
        }
    }

    pub fn current_taps(&self) -> u32 {
        self.current_taps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VK_U: u16 = 0x55;
    const VK_K: u16 = 0x4B;
    const VK_A: u16 = 0x41;
    const VK_B: u16 = 0x42;
    const VK_L: u16 = 0x4C;
    const VK_Y: u16 = 0x59;
    const VK_SPACE: u16 = 0x20;

    #[test]
    fn test_hold_chord_normal_lifecycle() {
        let mut chord = HoldChordTracker::new(VK_U, VK_K);

        // Press U first
        assert_eq!(chord.on_key_down(VK_U), ChordEvent::None);
        assert!(!chord.is_both_held());

        // Press K while U is still down -> timer starts!
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());

        // Release U -> timer cancels!
        assert_eq!(chord.on_key_up(VK_U), ChordEvent::CancelHoldTimer);
        assert!(!chord.is_both_held());

        // Release K -> nothing extra
        assert_eq!(chord.on_key_up(VK_K), ChordEvent::None);
    }

    #[test]
    fn test_hold_chord_cancelled_on_random_mash() {
        let mut chord = HoldChordTracker::new(VK_U, VK_K);

        // Both down
        chord.on_key_down(VK_U);
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());

        // Baby or pet mashes 'A' key while U and K were down -> cancels!
        assert_eq!(chord.on_key_down(VK_A), ChordEvent::CancelHoldTimer);
        assert!(!chord.is_both_held());
    }

    #[test]
    fn test_hold_chord_unk_tolerance() {
        const VK_N: u16 = 0x4E;
        let mut chord = HoldChordTracker::new(VK_U, VK_K);

        // User presses U, then N, then K
        assert_eq!(chord.on_key_down(VK_U), ChordEvent::None);
        assert_eq!(chord.on_key_down(VK_N), ChordEvent::None); // N does not cancel!
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());

        // Releasing U cancels
        assert_eq!(chord.on_key_up(VK_U), ChordEvent::CancelHoldTimer);
        assert!(!chord.is_both_held());

        // Try order: N, then U, then K
        chord.reset();
        assert_eq!(chord.on_key_down(VK_N), ChordEvent::None);
        assert_eq!(chord.on_key_down(VK_U), ChordEvent::None);
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());
    }

    #[test]
    fn test_hold_chord_explicit_3keys() {
        const VK_N: u16 = 0x4E;
        let mut chord = HoldChordTracker::from_keys(&[VK_U, VK_N, VK_K]);

        assert_eq!(chord.on_key_down(VK_U), ChordEvent::None);
        assert_eq!(chord.on_key_down(VK_N), ChordEvent::None);
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());

        // Release N -> cancels
        assert_eq!(chord.on_key_up(VK_N), ChordEvent::CancelHoldTimer);
        assert!(!chord.is_both_held());
    }

    #[test]
    fn test_passphrase_matching() {
        let mut p = PassphraseTracker::empty();
        // Passphrase "baby" -> VK_B, VK_A, VK_B, VK_Y
        p.set_passphrase(&[VK_B, VK_A, VK_B, VK_Y], true);

        let now = 1000;
        assert!(!p.on_key_down(VK_B, now));
        assert_eq!(p.progress(), (1, 4));

        assert!(!p.on_key_down(VK_A, now + 100));
        assert_eq!(p.progress(), (2, 4));

        assert!(!p.on_key_down(VK_B, now + 200));
        assert_eq!(p.progress(), (3, 4));

        assert!(p.on_key_down(VK_Y, now + 300)); // Complete!
        assert_eq!(p.progress(), (0, 4));
    }

    #[test]
    fn test_passphrase_reset_on_wrong_key() {
        let mut p = PassphraseTracker::empty();
        p.set_passphrase(&[VK_B, VK_A, VK_B, VK_Y], true);

        let now = 1000;
        assert!(!p.on_key_down(VK_B, now));
        assert_eq!(p.progress(), (1, 4));

        // Wrong key 'U' resets progress
        assert!(!p.on_key_down(VK_U, now + 50));
        assert_eq!(p.progress(), (0, 4));

        // Start again correctly
        assert!(!p.on_key_down(VK_B, now + 100));
        assert_eq!(p.progress(), (1, 4));
    }

    #[test]
    fn test_passphrase_timeout() {
        let mut p = PassphraseTracker::empty();
        p.set_passphrase(&[VK_B, VK_A, VK_B, VK_Y], true);

        let now = 1000;
        assert!(!p.on_key_down(VK_B, now));
        assert_eq!(p.progress(), (1, 4));

        // Wait 6 seconds (timeout is 5 seconds)
        assert!(!p.on_key_down(VK_A, now + 6000));
        // Reset because timeout expired before VK_A
        assert_eq!(p.progress(), (0, 4));
    }

    #[test]
    fn test_mouse_escape_lifecycle() {
        let mut esc = MouseEscapeTracker::new(true);

        assert_eq!(esc.on_lbutton_down(), MouseEscapeEvent::None);
        assert_eq!(esc.on_rbutton_down(), MouseEscapeEvent::StartEscapeTimer);

        assert_eq!(esc.on_lbutton_up(), MouseEscapeEvent::CancelEscapeTimer);
        assert_eq!(esc.on_rbutton_up(), MouseEscapeEvent::None);
    }

    #[test]
    fn test_quick_lock_double_tap_l_key() {
        // User requested: pressing 'L' key 2 times in 3 seconds locks keyboard
        let mut tracker = QuickLockTracker::new(VK_L, 2, 3000, true, true);

        let mut now = 1000;
        // First tap: KeyDown then KeyUp
        assert!(!tracker.on_key_down(VK_L, now));
        assert_eq!(tracker.current_taps(), 1);
        tracker.on_key_up(VK_L);

        // Advance 1.2 seconds (within 3 seconds window)
        now += 1200;
        // Second tap: triggers lock!
        assert!(tracker.on_key_down(VK_L, now));
        assert_eq!(tracker.current_taps(), 0); // reset after triggering
    }

    #[test]
    fn test_quick_lock_double_tap_space_key() {
        // User requested: space bar two times within 2-3 seconds
        let mut tracker = QuickLockTracker::new(VK_SPACE, 2, 2500, true, true);

        let mut now = 5000;
        assert!(!tracker.on_key_down(VK_SPACE, now));
        assert_eq!(tracker.current_taps(), 1);
        tracker.on_key_up(VK_SPACE);

        now += 800; // 0.8s later
        assert!(tracker.on_key_down(VK_SPACE, now));
        assert_eq!(tracker.current_taps(), 0);
    }

    #[test]
    fn test_quick_lock_auto_repeat_ignored() {
        // Holding down the key produces repeated WM_KEYDOWN without WM_KEYUP
        let mut tracker = QuickLockTracker::new(VK_L, 2, 3000, true, true);

        let now = 1000;
        assert!(!tracker.on_key_down(VK_L, now));
        assert_eq!(tracker.current_taps(), 1);

        // Key is NOT released! Auto-repeat fires key-down again at now + 100ms
        assert!(!tracker.on_key_down(VK_L, now + 100));
        assert_eq!(tracker.current_taps(), 1); // Still 1! Not counted as 2nd tap

        // Another auto-repeat
        assert!(!tracker.on_key_down(VK_L, now + 200));
        assert_eq!(tracker.current_taps(), 1);

        // Key is finally released
        tracker.on_key_up(VK_L);

        // Now a genuine 2nd tap triggers!
        assert!(tracker.on_key_down(VK_L, now + 600));
    }

    #[test]
    fn test_quick_lock_window_timeout() {
        let mut tracker = QuickLockTracker::new(VK_L, 2, 2000, true, true);

        let mut now = 1000;
        assert!(!tracker.on_key_down(VK_L, now));
        tracker.on_key_up(VK_L);

        // Wait 3.5 seconds (window is 2 seconds)
        now += 3500;
        // This should restart as tap 1, NOT trigger
        assert!(!tracker.on_key_down(VK_L, now));
        assert_eq!(tracker.current_taps(), 1);
        tracker.on_key_up(VK_L);

        // Another tap within 1 second will trigger
        now += 500;
        assert!(tracker.on_key_down(VK_L, now));
    }

    #[test]
    fn test_quick_lock_intervening_key_resets_when_strict() {
        let mut tracker = QuickLockTracker::new(VK_L, 2, 3000, true, true);

        let mut now = 1000;
        assert!(!tracker.on_key_down(VK_L, now));
        tracker.on_key_up(VK_L);
        assert_eq!(tracker.current_taps(), 1);

        // User types 'A' in between
        now += 200;
        assert!(!tracker.on_key_down(VK_A, now));
        tracker.on_key_up(VK_A);
        assert_eq!(tracker.current_taps(), 0); // Reset by 'A'

        // Next 'L' is tap 1 again
        now += 200;
        assert!(!tracker.on_key_down(VK_L, now));
        assert_eq!(tracker.current_taps(), 1);
    }

    const VK_SHIFT_GENERIC: u16 = 0x10;
    const VK_LSHIFT_CODE: u16 = 0xA0;
    const VK_RSHIFT_CODE: u16 = 0xA1;
    const VK_CTRL_GENERIC: u16 = 0x11;
    const VK_LCONTROL_CODE: u16 = 0xA2;
    const VK_MENU_GENERIC: u16 = 0x12;
    const VK_LMENU_CODE: u16 = 0xA4;

    #[test]
    fn test_quick_lock_double_tap_shift_lshift_and_rshift() {
        let mut tracker = QuickLockTracker::new(VK_SHIFT_GENERIC, 2, 2500, true, true);
        let mut now = 1000;
        // First tap: Left Shift
        assert!(!tracker.on_key_down(VK_LSHIFT_CODE, now));
        assert_eq!(tracker.current_taps(), 1);
        tracker.on_key_up(VK_LSHIFT_CODE);

        // Second tap: Left Shift triggers lock!
        now += 300;
        assert!(tracker.on_key_down(VK_LSHIFT_CODE, now));
        assert_eq!(tracker.current_taps(), 0);

        // Now test mixed: Left Shift then Right Shift triggers!
        now += 1000;
        assert!(!tracker.on_key_down(VK_LSHIFT_CODE, now));
        assert_eq!(tracker.current_taps(), 1);
        tracker.on_key_up(VK_LSHIFT_CODE);

        now += 250;
        assert!(tracker.on_key_down(VK_RSHIFT_CODE, now));
    }

    #[test]
    fn test_quick_lock_double_tap_control_and_alt() {
        // Control
        let mut ctrl_tracker = QuickLockTracker::new(VK_CTRL_GENERIC, 2, 2500, true, true);
        let mut now = 1000;
        assert!(!ctrl_tracker.on_key_down(VK_LCONTROL_CODE, now));
        ctrl_tracker.on_key_up(VK_LCONTROL_CODE);
        now += 200;
        assert!(ctrl_tracker.on_key_down(VK_LCONTROL_CODE, now));

        // Alt (Menu)
        let mut alt_tracker = QuickLockTracker::new(VK_MENU_GENERIC, 2, 2500, true, true);
        now = 1000;
        assert!(!alt_tracker.on_key_down(VK_LMENU_CODE, now));
        alt_tracker.on_key_up(VK_LMENU_CODE);
        now += 200;
        assert!(alt_tracker.on_key_down(VK_LMENU_CODE, now));
    }

    #[test]
    fn test_hold_chord_with_modifier_keys() {
        // Chord: Shift (generic 0x10) + K (0x4B)
        let mut chord = HoldChordTracker::new(VK_SHIFT_GENERIC, VK_K);
        // Press Left Shift (0xA0)
        assert_eq!(chord.on_key_down(VK_LSHIFT_CODE), ChordEvent::None);
        // Press K
        assert_eq!(chord.on_key_down(VK_K), ChordEvent::StartHoldTimer);
        assert!(chord.is_both_held());
        // Release Left Shift
        assert_eq!(chord.on_key_up(VK_LSHIFT_CODE), ChordEvent::CancelHoldTimer);
        assert!(!chord.is_both_held());
    }
}

