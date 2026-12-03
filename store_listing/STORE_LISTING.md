# Microsoft Store Submission Kit: BabyLock

This document contains **all the exact copy, configuration values, and step-by-step instructions** needed to publish **BabyLock** on the Microsoft Store with a **14-Day Free Trial** converting to a **Paid One-Time Purchase**.

---

## 1. Store Listing Copy (Copy & Paste directly into Partner Center)

### Product Name
```text
BabyLock: Toddler Keyboard & Mouse Lock
```

### Short Description (Max 255 characters)
```text
Safely lock your keyboard & mouse while letting your toddler or pet enjoy cheerful animations, educational A–Z phonics, and cute little girl or boy voice pronunciations! Includes emergency unlock chords and hearing-safe volume limits.
```

### Full Description
```text
Protect your work, presentations, movies, and video calls from accidental keystrokes while transforming your PC into a delightful, safe sensory playground for your child or pet!

BabyLock is an ultra-lightweight, high-performance Windows utility engineered specifically for parents, caregivers, and pet owners. With a single click or global hotkey, your keyboard and mouse are securely locked against accidental typing, rogue mouse clicks, and Windows system shortcuts (including Windows key, Alt+Tab, and sticky keys).

While locked, BabyLock offers an interactive, educational sensory experience: toddlers can safely mash the keyboard to explore vibrant illustrations, acoustic animal/vehicle sound effects, and cheerful educational phonics with crystal-clear voice pronunciations!

========================================
KEY FEATURES
========================================

🔒 TOTAL INPUT PROTECTION
• Complete keyboard, mouse, and trackpad lockdown with zero leaks.
• Blocks disruptive Windows shortcuts: Windows Key, Alt+Tab, Ctrl+Esc, and sticky key triggers.
• Restricts mouse cursor to prevent accidental file deletion or app switching.

🎨 DELIGHTFUL PLAY MODE (4 MODES)
1. Random Themes: Engaging pictures pop with real acoustic sound effects (Duckling quack, Puppy bark, Cow moo, Steam train choo-choo, and more!).
2. Educational Phonics (A–Z & 0–9): High-contrast flashcards teach the alphabet with cheerful "Cute Little Girl" or "Cute Little Boy" voice pronunciations!
3. Pitch Scale Mode: Ascending 26-note pentatonic scale with Xylophone, Piano, and Chimes. Guaranteed harmonious music with zero dissonance even under frantic mashing!
4. Sensory Drawing Mode: Glowing rainbow trail follows toddler mouse movement with floating confetti stars and hearts.

🎙️ CUTE CHILD VOICE PRONUNCIATIONS
• Switch seamlessly between "Cute Little Girl" (bright & encouraging) and "Cute Little Boy" (cheerful & energetic) voice styles.
• Plays acoustic sounds + cute spoken words simultaneously (e.g., hear the duck quack while the voice says "Duckling!").

🛡️ TRIPLE EMERGENCY UNLOCK (NO LOCKOUTS)
• Hold Chord: Simply hold U + K together for 3 seconds.
• Passphrase: Type your custom secret word (e.g. "baby") anywhere.
• Mouse Corner Escape: Push cursor to the top-left corner for 5 seconds.
• Auto-Unlock Timer: Optional countdown timer automatically unlocks after 5, 15, or 30 minutes.

🔊 PURE-RUST HEARING PROTECTION
• Built-in -12 dBFS soft limiter prevents sudden loud volume spikes during rapid mashing.
• Volume presets: Low (Safe), Medium, and High (Capped).

🔒 100% PRIVATE & OFFLINE
• Zero telemetry, zero analytics SDKs, and zero internet connections.
• Operates completely offline with near-zero idle RAM usage (< 4 MB).

========================================
TRY FREE FOR 14 DAYS
========================================
Download BabyLock today with a full-featured 14-day free trial. Experience total peace of mind while your little one explores safely!
```

### Product Feature Bullets (Up to 20 bullets)
```text
• Complete keyboard and mouse locking against accidental toddler or pet input
• Educational Phonics Mode (A–Z & 0–9) with cheerful voice pronunciation
• Choice between Cute Little Girl and Cute Little Boy voice styles
• Simultaneous acoustic sound effects + spoken word pronunciations (Duckling, Puppy, Cow, etc.)
• Pentatonic Pitch Scale synthesizer (Xylophone, Piano, Chime) with harmonious notes
• Smooth rainbow sensory drawing brush with confetti particles
• Triple emergency unlock system: Hold U+K for 3s, custom passphrase, or mouse corner escape
• Automatic quiet timer and bedtime countdown
• Built-in -12 dBFS audio headroom limiter for toddler hearing protection
• Lightweight Win32 architecture (< 4 MB memory footprint)
• 100% offline with zero telemetry, tracking, or network calls
```

### Search Terms / Keywords (7 tags max)
```text
1. toddler keyboard lock
2. baby lock
3. cat keyboard lock
4. phonics for kids
5. child proof keyboard
6. sensory play
7. keyboard blocker
```

### Category & Subcategory
- **Primary Category:** `Utilities & tools`
- **Subcategory:** `File & system management` or `Personalization`
- **Secondary Category (Optional):** `Family & kids`

---

## 2. Pricing & 14-Day Free Trial Configuration

When configuring the **Pricing and availability** section in Microsoft Partner Center:

1. **Markets:** Select **All markets** (240+ countries).
2. **Base Price:**
   - Recommended: **$2.99 USD** (Tier 2) or **$1.99 USD** (Tier 1).
   - Microsoft automatically converts this to local currencies worldwide.
3. **Free Trial:**
   - Check the box **"Enable a free trial"**.
   - Select **"Time-limited trial"**.
   - Set duration to: **14 days** (or 7 days if you prefer quicker conversion).
4. **Sale Pricing / Pre-order:** Leave default (immediate availability).
5. **Revenue Share:** You retain **85% – 88%** of all earnings for non-gaming apps. Microsoft handles all international VAT, sales taxes, and payouts to your bank account.

---

## 3. Win32 Package & Installer Configuration

In the **Packages** step in Partner Center:

| Field | Value |
| :--- | :--- |
| **Package Type** | Win32 (.exe installer) |
| **Installer File** | `BabyLock_Setup_v1.0.0.exe` (found in `dist/`) |
| **Silent Install Arguments** | `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-` |
| **Silent Uninstall Arguments** | `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART` |
| **Success Exit Code** | `0` |
| **Installer Architecture** | `x64` |
| **Installer Language** | `English` |

---

## 4. Age Rating Questionnaire (IARC)

In the **Age ratings** section, fill out the IARC questionnaire:
- **Application Type:** Utility / Productivity / Non-game
- **Violence / Blood:** No
- **Fear / Horror:** No
- **Sexuality / Nudity:** No
- **Gambling:** No
- **Language / Profanity:** No
- **Controlled Substances:** No
- **User-generated content or chat:** No
- **Shares user location:** No
- **Digital Purchases of physical goods:** No

**Result:** You will receive **PEGI 3**, **ESRB Everyone (E)**, and **USK 0** ratings globally.

---

## 5. Visual Assets Checklist

All required store visual assets are pre-generated in the `store_listing/` folder:

| Asset File | Dimensions | Purpose |
| :--- | :--- | :--- |
| `Square512x512Logo.png` | 512 × 512 | Main Microsoft Store App Icon (Mandatory) |
| `Square300x300Logo.png` | 300 × 300 | Small Store Logo |
| `Square150x150Logo.png` | 150 × 150 | Medium Start Tile |
| `Square44x44Logo.png` | 44 × 44 | App List Icon |
| `Screenshot_1_Phonics.png` | 1920 × 1080 | Phonics Mode & Cute Voice Pronunciation |
| `Screenshot_2_PlayMode.png` | 1920 × 1080 | Animal / Vehicle Sounds + Spoken Words |
| `Screenshot_3_Safety.png` | 1920 × 1080 | Safety Locks, Emergency Chords, Audio Limiter |
| `Screenshot_4_Drawing.png` | 1920 × 1080 | Sensory Rainbow Drawing & Confetti |

---

## 6. Privacy Policy URL

Microsoft requires a public URL for your Privacy Policy. You can either:
1. **GitHub Pages (Free & Instant):**
   - Host `store_listing/privacy_policy.html` on your GitHub repository's GitHub Pages.
   - Example URL: `https://<your-username>.github.io/<repo-name>/privacy_policy.html`
2. **Free Hosting (Pastebin / Gist / Netlify / Vercel):**
   - Copy the text from `store_listing/PRIVACY_POLICY.md` into a public GitHub Gist or free static page.
