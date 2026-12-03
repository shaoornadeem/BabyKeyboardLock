use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LockMode {
    KeyboardOnly = 0,
    MouseOnly = 1,
    Both = 2,
}

impl LockMode {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => LockMode::KeyboardOnly,
            1 => LockMode::MouseOnly,
            _ => LockMode::Both,
        }
    }

    pub fn to_u8(self) -> u8 {
        self as u8
    }

    pub fn locks_keyboard(self) -> bool {
        matches!(self, LockMode::KeyboardOnly | LockMode::Both)
    }

    pub fn locks_mouse(self) -> bool {
        matches!(self, LockMode::MouseOnly | LockMode::Both)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            LockMode::KeyboardOnly => "Keyboard Only",
            LockMode::MouseOnly => "Mouse Only",
            LockMode::Both => "Keyboard & Mouse",
        }
    }
}

pub struct LockState {
    is_locked: AtomicBool,
    mode: AtomicU8,
    locked_at_ms: AtomicU64,
    auto_unlock_minutes: AtomicU32,
    remaining_secs: AtomicU32,
    watchdog_heartbeat: AtomicU64,
}

impl LockState {
    pub const fn new() -> Self {
        Self {
            is_locked: AtomicBool::new(false),
            mode: AtomicU8::new(LockMode::Both as u8),
            locked_at_ms: AtomicU64::new(0),
            auto_unlock_minutes: AtomicU32::new(15),
            remaining_secs: AtomicU32::new(0),
            watchdog_heartbeat: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn is_locked(&self) -> bool {
        self.is_locked.load(Ordering::SeqCst)
    }

    pub fn set_locked(&self, locked: bool, current_time_ms: u64) {
        self.is_locked.store(locked, Ordering::SeqCst);
        if locked {
            self.locked_at_ms.store(current_time_ms, Ordering::SeqCst);
            let mins = self.auto_unlock_minutes.load(Ordering::SeqCst);
            self.remaining_secs.store(mins * 60, Ordering::SeqCst);
        } else {
            self.remaining_secs.store(0, Ordering::SeqCst);
        }
    }

    pub fn get_mode(&self) -> LockMode {
        LockMode::from_u8(self.mode.load(Ordering::SeqCst))
    }

    pub fn set_mode(&self, mode: LockMode) {
        self.mode.store(mode.to_u8(), Ordering::SeqCst);
    }

    pub fn set_auto_unlock_minutes(&self, minutes: u32) {
        self.auto_unlock_minutes.store(minutes, Ordering::SeqCst);
        if self.is_locked() {
            self.remaining_secs.store(minutes * 60, Ordering::SeqCst);
        }
    }

    pub fn get_auto_unlock_minutes(&self) -> u32 {
        self.auto_unlock_minutes.load(Ordering::SeqCst)
    }

    pub fn tick_second(&self) -> Option<u32> {
        if !self.is_locked() {
            return None;
        }
        let auto_mins = self.auto_unlock_minutes.load(Ordering::SeqCst);
        if auto_mins == 0 {
            return None; // timeout disabled
        }
        let current = self.remaining_secs.load(Ordering::SeqCst);
        if current > 0 {
            let next = current - 1;
            self.remaining_secs.store(next, Ordering::SeqCst);
            Some(next)
        } else {
            Some(0)
        }
    }

    pub fn get_remaining_seconds(&self) -> u32 {
        self.remaining_secs.load(Ordering::SeqCst)
    }

    pub fn bump_heartbeat(&self) {
        self.watchdog_heartbeat.fetch_add(1, Ordering::SeqCst);
    }

    pub fn get_heartbeat(&self) -> u64 {
        self.watchdog_heartbeat.load(Ordering::SeqCst)
    }
}

pub static GLOBAL_LOCK_STATE: LockState = LockState::new();
