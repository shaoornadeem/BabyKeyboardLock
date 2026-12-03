use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use crate::hooks::uninstall_hooks;
use crate::indicator::hide_indicator;
use crate::lock_state::GLOBAL_LOCK_STATE;
use crate::system_guard::SYSTEM_GUARD;

static STOP_WATCHDOG: AtomicBool = AtomicBool::new(false);

pub fn start_watchdog() {
    STOP_WATCHDOG.store(false, Ordering::SeqCst);

    thread::spawn(|| {
        let mut last_seen_hb = 0;
        let mut stall_count = 0;

        while !STOP_WATCHDOG.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(10));

            if GLOBAL_LOCK_STATE.is_locked() {
                let current_hb = GLOBAL_LOCK_STATE.get_heartbeat();
                if current_hb == last_seen_hb {
                    stall_count += 1;
                    // 3 consecutive 10s cycles with no heartbeat = 30 seconds frozen!
                    if stall_count >= 3 {
                        // Emergency release: main loop is hung or unresponsive!
                        uninstall_hooks();
                        SYSTEM_GUARD.on_lock_released();
                        hide_indicator();
                        GLOBAL_LOCK_STATE.set_locked(false, 0);
                        stall_count = 0;
                    }
                } else {
                    last_seen_hb = current_hb;
                    stall_count = 0;
                }
            } else {
                stall_count = 0;
                last_seen_hb = GLOBAL_LOCK_STATE.get_heartbeat();
            }
        }
    });
}

pub fn stop_watchdog() {
    STOP_WATCHDOG.store(true, Ordering::SeqCst);
}
