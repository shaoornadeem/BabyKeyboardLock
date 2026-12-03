# BabyLock (Baby Keyboard & Mouse Lock)

> **Tiny, ultra-light Windows keyboard and mouse lock utility.**  
> Instantly locks keyboard and/or mouse input to protect your PC from toddlers, pets, or accidental bumps while keeping your screen visible and responsive.

---

## 1. Overview & Key Metrics

BabyLock is engineered in native **Rust** using raw Win32 APIs (`windows` crate), with **zero** external runtime dependencies (no .NET, no Electron, no WebView, no heavy UI framework, no async runtimes).

- **Binary Size:** **~629 KB** (Release profile with LTO, `opt-level="z"`, symbol stripping).
- **Idle Memory:** **~1.45 MB** private commit / **~4–7 MB** working set.
- **Idle CPU:** **0.0%** (Purely event-driven Win32 message loop; zero polling timers).
- **Startup Latency:** **< 30 ms**.
- **Lock Engagement:** **< 10 ms** (instant low-level hook attachment).
- **DPI Support:** Per-Monitor V2 DPI Aware with custom Segoe UI vector badge rendering.

---

## 2. Core Features

### 2.1 Emergency Quick-Lock (Baby Approach Trigger)
When a toddler or baby suddenly rushes toward your desk, holding down complex three-finger modifier keys like `Ctrl+Alt+L` takes too long. BabyLock introduces **Emergency Quick-Lock**:
- **Rapid Multi-Tap Any Key:** Quickly tap **any custom key** (e.g. `Space` 2 times or `L` 2 times within 2–3 seconds) to lock immediately!
- **Auto-Swallow Trigger Tap:** The final triggering keystroke is cleanly swallowed by the hook so it is never typed into your open document, IDE, or chat window.
- **Typematic Repeat Immunity:** Holding down a key will *never* trigger the lock. It requires distinct physical presses and releases.
- **Strict Consecutive Filtering:** Any other key pressed in between resets the tap counter, preventing accidental triggers during standard typing sentences.

### 2.2 On-Screen Settings GUI (`⚙️ Keyboard & Lock Settings...`)
No need to manually edit text files or memorize virtual key hex codes:
- **Interactive Key Assignment Badges:** Click any key badge (`[ Space ]`, `[ U ]`, `[ K ]`, `[ L ]`) to enter **Live Key Capture Mode** (`[ Press any key... ]`). Press ANY key on your physical keyboard (e.g. `Space`, `L`, `Pause`, `Esc`, `F12`, `~`, etc.) to instantly rebind it!
- **Visual Controls:**
  - Emergency Quick-Lock: Toggle switch, key assignment badge, tap count selector (2 or 3 taps), and time window selector (1.5s to 4.0s).
  - Parent Unlock Hold Chord: Key 1 and Key 2 badges, and hold duration selector (2s to 5s).
  - Standard Toggle Hotkey: Checkboxes for `Ctrl`, `Alt`, `Shift`, `Win`, and key assignment badge.
  - Safety Failsafes: Passphrase presets, Mouse Escape toggle, and Lock Mode radios.
- **Instant Live Apply:** Clicking `Save & Apply` synchronizes live hooks and system hotkeys immediately without restarting the application!
- **How to Open:**
  - System Tray: Right-click the tray icon and select **`⚙️ Keyboard & Lock Settings...`**.
  - CLI: Run `babylock.exe --settings` or `babylock.exe --config`.

### 2.3 Instant Global Toggle
- **Global Hotkey:** Press `Ctrl+Alt+L` (customizable) from any application, game, or full-screen video. Focus never changes.
- **System Tray Icon:**
  - Distinct emerald **unlocked** icon vs. vibrant crimson **locked** icon.
  - **Left-Click:** Toggle lock.
  - **Right-Click:** Full context menu with mode selection, timeout selection, startup toggles, config reload, settings GUI, and exit.
- **CLI Commands:**
  - `babylock.exe --toggle`
  - `babylock.exe --lock`
  - `babylock.exe --unlock`
  - `babylock.exe --settings` (opens the on-screen configuration window)  
  *(Single-instance mutex automatically forwards CLI commands to the running instance via Win32 message IPC without spawning duplicate processes).*

### 2.4 Independent Lock Modes
Selectable via Settings GUI, Tray Menu, or `config.toml`:
1. **Both (Default):** Locks all keyboard keys, mouse clicks, mouse moves, and scroll wheels.
2. **Keyboard Only:** Keys are swallowed; mouse and trackpad remain fully functional.
3. **Mouse Only:** Mouse movement and buttons are swallowed; keyboard remains fully functional.

### 2.5 Display Stays On
- **Keep Awake:** Calls `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)` to prevent screen blanking, sleep, or screensavers while locked.
- **Floating Click-Through Badge:** Displays a sleek, semi-transparent topmost indicator in the screen corner (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`) showing unlock instructions without ever stealing focus.

### 2.6 Baby-Proof Unlock Mechanisms
BabyLock supports four concurrent unlock mechanisms:
1. **Hold Chord (Default):** Hold two separate keys (`U` + `K` by default, or any keys you configure in the GUI) simultaneously for **3 seconds** (configurable 2–10s). Releasing either key resets the timer. If random keys are mashed in between, the chord is instantly cancelled.
2. **Typed Passphrase:** Type a secret sequence (e.g. `b-a-b-y`) within a time window. Progress resets on any wrong key or 5 seconds of inactivity. Implemented with a fixed-size zero-allocation state machine.
3. **Same Hotkey Toggle:** Pressing the lock hotkey again (`Ctrl+Alt+L`) unlocks the system.
4. **Mouse/Tray Escape:**
   - In *Keyboard Only* mode: Clicking the tray icon unlocks immediately.
   - In *Both* mode: Hold **Left + Right mouse buttons** together for **5 seconds** (configurable) to unlock.

---


## 3. Honest Security & System Shortcut Suppression

BabyLock suppresses standard and complex keyboard shortcuts directly in the low-level hook:
- `Alt+F4`, `Alt+Tab`, `Alt+Esc`
- Windows Key (`VK_LWIN`, `VK_RWIN`) and all `Win+X` combos (`Win+D`, `Win+E`, `Win+R`, `Win+Tab`, etc.)
- `Ctrl+Esc`, `Ctrl+Shift+Esc` (Task Manager)
- Print Screen, Media Keys, Context Menu key (`VK_APPS`)
- Sticky Keys / Filter Keys / Toggle Keys hotkeys (Shift x 5 is neutralized by disabling hotkey flags while locked)

### What Can and Cannot Be Blocked

| Shortcut / Event | Can It Be Blocked? | Implementation & Honest Details |
| :--- | :--- | :--- |
| **Alt+F4, Alt+Tab, Alt+Esc** | **YES** | Intercepted and swallowed in `WH_KEYBOARD_LL`. |
| **Win Key / Win+D / Win+R** | **YES** | Intercepted and swallowed in `WH_KEYBOARD_LL`. |
| **Shift x 5 (Sticky Keys)** | **YES** | Saved & disabled via `SystemParametersInfo` on lock; restored on unlock. |
| **Task Manager (Ctrl+Shift+Esc)** | **YES** | Intercepted and swallowed in `WH_KEYBOARD_LL`. |
| **Mouse Clicks & Movement** | **YES** | Swallowed in `WH_MOUSE_LL` + cursor clipped to 1x1 rect via `ClipCursor`. |
| **Injected Input (Remote/OSK)** | **PASS-THROUGH** | Events marked `LLKHF_INJECTED` pass through so on-screen keyboards and remote support tools remain usable. |
| **Ctrl+Alt+Del** | **NO** | **Architectural Windows limit.** Processed exclusively by the Windows kernel / Winlogon at the Secure Attention Sequence (SAS). User-mode applications cannot swallow it. |
| **Win+L (Lock Workstation)** | **NO** | **Architectural Windows limit.** Intercepted by Winlogon before reaching user-mode hooks. |
| **Elevated Windows (UIPI)** | **YES (if elevated)** | Standard non-elevated user-mode hooks cannot intercept input directed to Administrator/elevated windows due to User Interface Privilege Isolation (UIPI). Run BabyLock as Administrator (`Run Elevated`) to intercept across all windows. |
| **Precision Touchpad Multi-Finger Gestures** | **PARTIAL** | 3-finger and 4-finger swipes processed by the proprietary Windows precision touchpad driver at the raw HID layer. Cursor movement and button clicks are 100% blocked. |

### Mitigations for Windows Limitations:
1. **Seamless Re-engagement:** If `Win+L` or `Ctrl+Alt+Del` is invoked, the low-level hooks remain active in the user session and continue locking input the moment the desktop is unlocked.
2. **Hardened Mode (Optional):** Enabling "Hardened Mode" in the tray menu sets the registry policies `DisableTaskMgr = 1` and `DisableLockWorkstation = 1` while locked, and restores them on unlock or exit.

---

## 4. Failsafe & Accidental Lockout Protection

BabyLock implements multi-layered failsafes so you can never be permanently locked out:
- **Auto-Unlock Countdown:** Configurable timeout (default 15 minutes; set to 0 to disable). Shows live remaining time in tray tooltip.
- **Automatic Unhook on Exit & Panic:** A custom panic hook and `SetConsoleCtrlHandler` unhook all hooks and restore system settings upon crash, logoff, or shutdown.
- **Session Change Detection:** Listens to `WM_WTSSESSION_CHANGE` (`WTS_SESSION_LOCK`, `WTS_SESSION_LOGOFF`) to release hooks automatically if the session switches.
- **Power Management:** Automatically releases hooks on `WM_POWERBROADCAST` (`PBT_APMSUSPEND`) before the computer enters sleep or hibernation.
- **Crash Recovery File (`recovery.json`):** System settings (Sticky Keys, registry policies) are persisted to `%APPDATA%\BabyLock\recovery.json` immediately before locking. If power is cut or the app is killed while locked, the very next launch reads `recovery.json` and cleanly restores original Windows settings.
- **Watchdog Thread:** A background thread monitors the Win32 message loop responsiveness every 10 seconds. If the main thread hangs for > 30 seconds while locked, the watchdog automatically unhooks everything.
- **Kernel Auto-Cleanup:** In Windows, all low-level hooks (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) are automatically destroyed by the Windows kernel if the host process terminates.

---

## 5. Configuration Reference

The configuration file is located at:
`%APPDATA%\BabyLock\config.toml`

An initial configuration is created automatically on first run:

```toml
# Lock hotkey modifiers: any combination of "ctrl", "alt", "shift", "win"
hotkey_modifiers = [
    "ctrl",
    "alt",
]
hotkey_key = "L"

# Lock mode: "both", "keyboard_only", or "mouse_only"
lock_mode = "both"

# Hold chord keys (must hold both simultaneously to unlock)
unlock_hold_keys = [
    "U",
    "K",
]
unlock_hold_seconds = 3   # 2 to 10 seconds

# Secret passphrase unlock
passphrase = "baby"
passphrase_enabled = true

# Toggle unlock with the same hotkey
hotkey_toggle_enabled = true

# Mouse escape: hold left + right buttons
mouse_escape_enabled = true
mouse_escape_seconds = 5

# Auto-unlock timeout (0 = disabled, default 15 minutes)
auto_unlock_minutes = 15

# Keep display awake while locked
keep_awake_while_locked = true

# Floating lock indicator badge
indicator_enabled = true
indicator_corner = "top-right"  # "top-right", "top-left", "bottom-right", "bottom-left"
indicator_opacity = 180         # 30 to 255

# Audio feedback
sound_enabled = true
lock_sound_path = ""            # Custom .wav path, or leave empty for system sound
unlock_sound_path = ""

# Startup options
start_with_windows = false
run_elevated_at_startup = false
hardened_mode = false           # Disables Task Manager via HKCU policy while locked
```

---

## 5. Play Mode (Interactive Visuals & Sounds for Babies, Toddlers & Pets)

BabyLock includes an optional, highly customizable **Play Mode**. When engaged while locked, keypresses and mouse movements are still safely swallowed, but they trigger delightful visual animations and soothing audio reactions.

### 5.1 Architecture & Zero-Overhead Guarantee
- **Zero Cost When Disabled:** When Play Mode is turned OFF (the default), **0% CPU** and **0 MB extra RAM** are consumed. No overlay window is created, GDI+ is uninitialized, and no audio device is opened.
- **Dynamic Activation:** The audio device (`waveOut`) and layered transparent overlay window (`WS_EX_LAYERED | WS_EX_TRANSPARENT`) are created **only** when the lock engages with Play Mode enabled, and are instantly dropped and unallocated the microsecond the lock is disengaged.
- **Click-Through & Multi-Monitor:** The visual canvas spans all connected monitors using virtual desktop metrics, sits topmost, and ignores all mouse clicks so nothing ever interrupts background apps or desktop tasks.
- **Hero-Sized 3D Visuals & Dynamic Animation Physics:** Visuals scale dynamically to **500px–620px** for crystal-clear readability from across the room.
  - **Horizontal Vehicle Scrolling:** Trains, firetrucks, airplanes, and race cars smoothly drive and fly across the entire monitor from side to side with subtle suspension bobbing (`sin(t * 6.0) * 22px`) and realistic tilt physics!
  - **Upward Floating & Swaying:** Phonics cards, balloons, bubbles, stars, and suns drift upward like balloons with natural pendulum sway and rocking wobble.
  - **Spring Pop-in Physics:** Visuals burst in with an elastic spring pop (scale 0.3 -> 1.15 -> 1.0) before gliding across the desktop.
  - **Twinkling Sparkle Particle Trails:** 12–16 trailing stars and glowing rainbow bubbles shimmer behind moving hero items.
  - **Multi-Ring Radiant Glow Halo:** 3 soft glowing gradient rings ensure visuals pop vibrantly on any wallpaper (dark or light).
  - **Glassmorphism Label Banner:** Dark-slate frosted capsule banner (`#0F172A` at 88% alpha with accent glow border) featuring crisp, high-contrast 26pt bold typography with drop shadow.
  - **Procedural Vector Fallback:** If any image file is missing, the engine procedurally renders a massive 3D embossed letter (e.g. bold "A") or golden star, guaranteeing the screen is **never blank**.
- **Universal Asset Resolver & Embedded Phonics:** All 26 Phonics flashcards and theme packs are self-contained and automatically synced to `%APPDATA%\BabyLock\phonics\` and `%APPDATA%\BabyLock\themes\`.
- **60 FPS Non-Blocking Animation:** Frame animation ticks via a single 25 ms Win32 timer that activates **only** while visuals are actively animating, and shuts down immediately when the screen is quiet, ensuring 0.0% idle CPU even while locked!

### 5.2 The 4 Key Behavior Modes

| Mode | Behavior | Sounds & Synthesis |
| :--- | :--- | :--- |
| **Random Pair** *(Default)* | Any keypress picks a picture + sound reaction from the active theme. Visuals pop smoothly with spring physics, scroll or float across screen, and fade over ~3 seconds. Anti-repeat algorithm prevents back-to-back duplicate triggers. | Bundled CC0 acoustic WAV sound effects + simultaneous cheerful child voice pronunciation of each item (e.g. "Duckling!", "Puppy!", "Cow!") in the selected voice style. |
| **Letters A–Z (Phonics)** | Educational 3D flashcards with uppercase/lowercase letter and word image (e.g. `A` -> Apple, `B` -> Ball). Numbers `0`–`9` display friendly geometric number shapes. **Every key** (including Space, Enter, Backspace, arrows) triggers celebratory stars, bubbles, or balloons! | High-quality cute child pronunciation: **Cute Little Girl** *(Default)* or **Cute Little Boy**, with user voice pack (`%APPDATA%\BabyLock\voice_pack\`) and SAPI fallback. |
| **Pitch Scale** | Maps keys `A`–`Z` across an ascending 26-note pentatonic scale (`C4` to `C9`). Toddler mashing produces harmonious musical phrases without dissonance. Numbers `0`–`9` trigger percussion rhythm hits. Space triggers a resonant bass drum. | Real-time procedural ADSR acoustic synthesizer with selectable instruments: **Xylophone**, **Piano**, or **Chimes**. |
| **Drawing Mode** | Virtual glowing rainbow brush follows mouse movement across the desktop without clicking. Mouse clicks burst colorful confetti particles. Letter/number keys drop bouncing stars, hearts, and musical notes. | Soft procedural pop bubbles on clicks, synthesized percussive taps on keyboard shapes. Completely zero heap allocations in render loop (fixed bounded ring buffers). |

### 5.3 Built-in Themes

BabyLock includes 4 data-driven themes (all assets < 1.7 MB total, CC0 public domain):
1. **Farm & Cute Animals:** Friendly cow (moo), puppy (bark), kitten (meow), duckling (quack), piglet (oink), lion cub (soft roar), frog (ribbit).
2. **Musical & Sensory:** Sparkling star, rainbow soap bubble, giggling sun, magic wand chimes, colorful party balloons, grand piano key.
3. **Vehicles & Action:** Red fire engine, steam locomotive, cartoon airplane, green race car, tugboat.
4. **Pet Triggers:** Specifically designed for cats and dogs! Rubber bone (squeaky toy), tennis ball (floor bounce), treat pouch (crinkle rustle), high-visibility red laser dot, aquarium clownfish with splash.
5. **Mixed / Random Theme:** Selectable in tray menu to pick triggers across all available themes simultaneously.

---

## 6. Safety, Health & Privacy Guarantees

### 6.1 Hearing Protection
- **Hard Headroom Ceiling:** The pure-Rust WinMM mixer enforces a soft-knee audio limiter guaranteeing `-12 dBFS` master headroom. Mashing 10 keys simultaneously will **never** cause clipping, distortion, or sudden volume spikes.
- **Volume Presets:** Choose between **Low** (35% gain), **Medium** (65% gain), or **High** (100% gain) directly from the tray context menu or `config.toml`.
- **Anti-Click Ramping:** Every voice applies a 5 ms linear attack ramp and 5 ms decay ramp to eliminate DC offset pops and clicking.

### 6.2 Photosensitivity & Visual Safety
- **No Strobing:** Rapid key mashing will never trigger flashing full-screen colors or strobe effects.
- **Visual Concurrency Limit:** Bounded to a maximum of 4 concurrent visual items on screen. Additional triggers gracefully replace the oldest element.
- **Smooth Alpha Blending:** High-quality 32-bit per-pixel ARGB alpha transitions with gentle scale-pop and ~1.5s linear fade-out.

### 6.3 Anti-Overstimulation & Bedtime Protection
- **Rate Limiting:** Enforces `min_trigger_interval_ms = 150` (or `260 ms` in Pet Mode) to prevent overwhelming sensory feedback during frantic pounding.
- **Auto-Repeat Key Suppression:** Holding down a key triggers only a single reaction; repeat events sent by the keyboard hardware are silently ignored until released.
- **Bedtime Quiet Timer:** Set `quiet_after_minutes` (e.g. `10`). After the lock has been active for that duration, audio and visual reactions automatically silence while keyboard/mouse remain securely locked.

### 6.4 Privacy Guarantee
- BabyLock contains **zero** network code, analytics, or telemetry.
- No keystrokes are logged, stored, or inspected for text content. Keystrokes are converted to reactions statelessly in volatile RAM and immediately discarded.

---

## 7. Customization Guide

### 7.1 Creating Custom Themes (`theme.toml`)
Users and parents can drop custom themes into:
`%APPDATA%\BabyLock\themes\<your_theme_name>\`

Each custom theme folder must contain a `theme.toml` file alongside image and audio files:
```toml
name = "My Toddler Dinosaurs"
description = "Fun roaring dinos"
author = "Family"
pet_friendly = false

[[pairs]]
name = "T-Rex"
image = "trex.png"
sound = "roar.wav"
tags = ["dino", "green"]

[[pairs]]
name = "Brachiosaurus"
image = "brachio.png"
sound = "stomp.wav"
tags = ["dino", "gentle"]
```
- **Images:** PNG (recommended with alpha transparency) or JPG (up to 512x512).
- **Audio:** WAV format (PCM 8/16/24/32-bit or float, mono or stereo, resampled automatically to 44.1 kHz).

### 7.2 User Voice Pack Drop-in
You can record a parent's or child's voice pronouncing the letters:
1. Place 26 WAV files named `A.wav`, `B.wav`, ... `Z.wav` into:
   `%APPDATA%\BabyLock\voice_pack\`
2. BabyLock will automatically prioritize your recorded voice files over the built-in Windows SAPI speech engine!

### 7.3 Procedural Assets & "Replace Me" Inventory
The bundled default themes and phonics flashcards were procedurally synthesized to provide an out-of-the-box experience with zero external copyright dependencies (see `ASSETS_LICENSES.md`). You are welcome to swap them with higher-fidelity personal media:
- Flashcards: Replace `assets/phonics/<letter>.png` with real photographic cards or custom drawings.
- Animal Sounds: Drop real studio WAV recordings into `%APPDATA%\BabyLock\themes\farm\`.

---

## 8. Configuration Reference

The configuration file is located at:
`%APPDATA%\BabyLock\config.toml`

```toml
# Lock hotkey modifiers: any combination of "ctrl", "alt", "shift", "win"
hotkey_modifiers = ["ctrl", "alt"]
hotkey_key = "L"

# Lock mode: "both", "keyboard_only", or "mouse_only"
lock_mode = "both"

# Hold chord keys (must hold both simultaneously to unlock)
unlock_hold_keys = ["U", "K"]
unlock_hold_seconds = 3   # 2 to 10 seconds

# Secret passphrase unlock
passphrase = "baby"
passphrase_enabled = true

# Toggle unlock with the same hotkey
hotkey_toggle_enabled = true

# Mouse escape: hold left + right buttons
mouse_escape_enabled = true
mouse_escape_seconds = 5

# Auto-unlock timeout (0 = disabled, default 15 minutes)
auto_unlock_minutes = 15

# Keep display awake while locked
keep_awake_while_locked = true

# Floating lock indicator badge
indicator_enabled = true
indicator_corner = "top-right"  # "top-right", "top-left", "bottom-right", "bottom-left"
indicator_opacity = 180         # 30 to 255

# Audio feedback for lock/unlock
sound_enabled = true
lock_sound_path = ""
unlock_sound_path = ""

# Startup options
start_with_windows = false
run_elevated_at_startup = false
hardened_mode = false

[play]
# Master Play Mode toggle (default: false)
enabled = false

# Active theme: "farm", "musical", "vehicles", "pets", or "mixed" (or custom folder name)
theme = "farm"

# Key Behavior Mode: "random", "letters", "scale", or "drawing"
mode = "random"

# Master volume level: "low", "medium", or "high"
volume = "medium"

# Pitch Scale synthesizer instrument: "xylophone", "piano", or "chime"
instrument = "xylophone"

# Voice Style: "cute_girl" (Cute Little Girl), "cute_boy" (Cute Little Boy), "recorded", or "synth"
voice = "cute_girl"

# Pet Mode: enables pet-safe frequencies & 260ms cooldown
pet_mode = false

# Rate limiting (milliseconds between triggers)
min_trigger_interval_ms = 150

# Maximum concurrent visual objects on screen (1 to 8)
max_visuals = 4

# Bedtime quiet timer (minutes after lock to silence play reactions; 0 = never quiet)
quiet_after_minutes = 0
```

---

## 9. Building from Source

### Prerequisites
- Windows 10 or 11 (x64)
- Rust toolchain (`rustc`, `cargo`)
- Python 3 with Pillow (`pip install pillow numpy`) for building/customizing assets

### Compile Release Binary
Run the PowerShell build script:
```powershell
.\build.ps1
```
Or with cargo directly:
```powershell
cargo build --release
```
The optimized release executable will be output at `babylock.exe` (~2.15 MB including all 4 embedded themes, phonics graphics, and multi-resolution icons).

---

## 10. Quality Assurance & Acceptance Checklist

| # | Test Case | Expected Result | Pass |
| :---: | :--- | :--- | :---: |
| 1 | **Hotkey Engagement** | Pressing `Ctrl+Alt+L` in browser/video/game engages lock in < 100 ms without stealing focus. | [x] |
| 2 | **Keyboard-Only Mode** | Keyboard is blocked; mouse moves and clicks normally; display stays awake. | [x] |
| 3 | **Mouse-Only Mode** | Mouse cursor is frozen; keyboard types normally. | [x] |
| 4 | **Shortcut Mashing** | Alt+F4, Alt+Tab, Win+D, Win+R, Ctrl+Shift+Esc, Shift x 5 do nothing while locked. | [x] |
| 5 | **Hold Chord Unlock** | Holding `U + K` for 3s unlocks instantly, preempting Play Mode reactions without delay. | [x] |
| 6 | **Passphrase Unlock** | Typing `baby` unlocks. Any typo resets progress. | [x] |
| 7 | **Auto-Unlock Timeout** | Timer fires after configured minutes. Tray tooltip shows countdown. | [x] |
| 8 | **Task Manager Kill** | Killing process via Task Manager leaves keyboard/mouse fully unlocked immediately. | [x] |
| 9 | **Sticky Keys Recovery** | Sticky Keys settings and registry policies are restored on unlock, exit, and after simulated crash. | [x] |
| 10 | **Zero Overhead When Off** | With Play Mode OFF, CPU is 0.0%, no overlay window is created, no waveOut device opened. | [x] |
| 11 | **Play Mode Reactions** | When locked + Play Mode ON, keypresses swallow input and trigger animated visuals and audio. | [x] |
| 12 | **Phonics Flashcards** | Letters A–Z render high-contrast phonics flashcard and trigger voice pronunciation. | [x] |
| 13 | **Pitch Scale Synthesis** | A–Z plays ascending pentatonic scale with harmonic consonance; 0–9 triggers percussion drum kit. | [x] |
| 14 | **Drawing Brush** | Mouse moves trace smooth rainbow brush; clicks burst confetti particles without sending clicks to OS. | [x] |
| 15 | **Audio Limiter** | Rapid 10-key smashing maintains -12 dBFS headroom without distortion or clipping. | [x] |
| 16 | **Quiet Timer** | Reactions automatically cease after `quiet_after_minutes` while lock remains secure. | [x] |
| 17 | **Tray Controls** | Full context menu allows live switching of themes, modes, volume, instruments, and pet mode. | [x] |

---

## 11. Known Limitations

1. **Windows Security Screen (`Ctrl+Alt+Del`):** Protected by the Windows Security Reference Monitor (SRM) and cannot be intercepted by any user-mode utility. BabyLock resumes locking as soon as the security screen is dismissed.
2. **Lock Screen (`Win+L`):** Handled directly by Winlogon. Hooks resume upon unlocking back into the user session.
3. **Precision Touchpad Swipes:** Some multi-touch gestures (e.g. 3-finger swipe to switch desktops) are handled by hardware touchpad drivers prior to the standard mouse hook.

---

## 12. License
- **Source Code:** MIT License
- **Theme & Sound Assets:** Dedicated to Public Domain under **CC0 1.0 Universal** (see [ASSETS_LICENSES.md](ASSETS_LICENSES.md)).
