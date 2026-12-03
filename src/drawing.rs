//! Drawing Mode for BabyLock Play Mode
//! - Pre-allocated bounded ring buffers for rainbow brush trails, particles, and shapes
//! - Zero memory allocations in render loop (strict O(1) bounded memory)
//! - Star/confetti burst on mouse click + soft pop audio
//! - Keyboard shapes & brush color cycling
//! - Multi-monitor coordinate support

use std::sync::Arc;

pub const MAX_TRAIL_SEGMENTS: usize = 512;
pub const MAX_PARTICLES: usize = 128;
pub const MAX_SHAPES: usize = 32;

pub const RAINBOW_PALETTE: &[(u8, u8, u8)] = &[
    (255, 82, 82),   // Coral Red
    (255, 145, 0),   // Orange
    (255, 215, 64),  // Warm Gold
    (118, 255, 3),   // Lime Green
    (0, 230, 118),   // Spring Green
    (24, 255, 255),  // Electric Teal
    (68, 138, 255),  // Sky Blue
    (124, 77, 255),  // Violet
    (224, 64, 251),  // Purple
    (255, 64, 129),  // Hot Pink
];

#[derive(Clone, Copy)]
pub struct TrailSegment {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub color_rgb: (u8, u8, u8),
    pub width: f32,
    pub spawn_time_ms: u64,
    pub lifetime_ms: u64,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub color_rgb: (u8, u8, u8),
    pub spawn_time_ms: u64,
    pub lifetime_ms: u64,
    pub is_star: bool,
}

#[derive(Clone, Copy)]
pub enum SpawnedShapeType {
    Star,
    Heart,
    Bubble,
    Flower,
}

#[derive(Clone, Copy)]
pub struct SpawnedShape {
    pub shape_type: SpawnedShapeType,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub color_rgb: (u8, u8, u8),
    pub spawn_time_ms: u64,
    pub lifetime_ms: u64,
}

pub struct DrawingState {
    pub brush_x: f32,
    pub brush_y: f32,
    pub last_brush_x: f32,
    pub last_brush_y: f32,
    pub color_idx: usize,
    pub trail_ring: Vec<Option<TrailSegment>>,
    pub trail_head: usize,
    pub particles: Vec<Option<Particle>>,
    pub shapes: Vec<Option<SpawnedShape>>,
    pub pop_sound_samples: Arc<Vec<i16>>,
}

impl DrawingState {
    pub fn new() -> Self {
        // Pre-allocate pools
        let mut trail = Vec::with_capacity(MAX_TRAIL_SEGMENTS);
        trail.resize(MAX_TRAIL_SEGMENTS, None);

        let mut particles = Vec::with_capacity(MAX_PARTICLES);
        particles.resize(MAX_PARTICLES, None);

        let mut shapes = Vec::with_capacity(MAX_SHAPES);
        shapes.resize(MAX_SHAPES, None);

        Self {
            brush_x: 400.0,
            brush_y: 400.0,
            last_brush_x: 400.0,
            last_brush_y: 400.0,
            color_idx: 0,
            trail_ring: trail,
            trail_head: 0,
            particles,
            shapes,
            pop_sound_samples: Arc::new(generate_soft_pop_samples()),
        }
    }

    pub fn set_brush_pos(&mut self, x: f32, y: f32, now_ms: u64) {
        let dx = x - self.last_brush_x;
        let dy = y - self.last_brush_y;
        let dist_sq = dx * dx + dy * dy;

        // Add segment if moved at least 6 pixels
        if dist_sq >= 36.0 {
            let color = RAINBOW_PALETTE[self.color_idx % RAINBOW_PALETTE.len()];
            let segment = TrailSegment {
                x1: self.last_brush_x,
                y1: self.last_brush_y,
                x2: x,
                y2: y,
                color_rgb: color,
                width: 20.0,
                spawn_time_ms: now_ms,
                lifetime_ms: 2500, // 2.5s fade
            };

            self.trail_ring[self.trail_head] = Some(segment);
            self.trail_head = (self.trail_head + 1) % MAX_TRAIL_SEGMENTS;

            self.last_brush_x = x;
            self.last_brush_y = y;
        }

        self.brush_x = x;
        self.brush_y = y;
    }

    pub fn on_mouse_click(&mut self, now_ms: u64) {
        // Burst 16 star/confetti particles at current brush position
        let count = 16;
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::PI * 2.0;
            let speed = 2.5 + ((i % 3) as f32) * 1.5;
            let color = RAINBOW_PALETTE[(self.color_idx + i) % RAINBOW_PALETTE.len()];

            let p = Particle {
                x: self.brush_x,
                y: self.brush_y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 1.0, // slight upward impulse
                size: 14.0 + (i % 4) as f32 * 4.0,
                color_rgb: color,
                spawn_time_ms: now_ms,
                lifetime_ms: 1200,
                is_star: i % 2 == 0,
            };

            // Find free particle slot or replace oldest
            let mut placed = false;
            for slot in self.particles.iter_mut() {
                if slot.is_none() {
                    *slot = Some(p);
                    placed = true;
                    break;
                }
            }
            if !placed {
                self.particles[i % MAX_PARTICLES] = Some(p);
            }
        }

        // Cycle brush color
        self.cycle_color();
    }

    pub fn cycle_color(&mut self) {
        self.color_idx = (self.color_idx + 1) % RAINBOW_PALETTE.len();
    }

    pub fn on_key_press(&mut self, now_ms: u64, screen_w: f32, screen_h: f32) {
        self.cycle_color();
        let color = RAINBOW_PALETTE[self.color_idx];

        let shapes = [
            SpawnedShapeType::Star,
            SpawnedShapeType::Heart,
            SpawnedShapeType::Bubble,
            SpawnedShapeType::Flower,
        ];
        let shape_type = shapes[(now_ms as usize) % shapes.len()];

        // If brush moved, spawn at brush; otherwise spawn at playful jittered position
        let (sx, sy) = if self.brush_x > 0.0 && self.brush_y > 0.0 {
            (self.brush_x, self.brush_y)
        } else {
            (
                (screen_w * 0.2) + ((now_ms % 1000) as f32 / 1000.0) * (screen_w * 0.6),
                (screen_h * 0.2) + (((now_ms / 13) % 1000) as f32 / 1000.0) * (screen_h * 0.6),
            )
        };

        let shape = SpawnedShape {
            shape_type,
            x: sx,
            y: sy,
            size: 60.0,
            color_rgb: color,
            spawn_time_ms: now_ms,
            lifetime_ms: 1800,
        };

        for slot in self.shapes.iter_mut() {
            if slot.is_none() {
                *slot = Some(shape);
                return;
            }
        }
        self.shapes[0] = Some(shape);
    }

    /// Ticks physics on particles and prunes expired objects
    /// Returns true if any active visuals exist
    pub fn update(&mut self, now_ms: u64, dt_secs: f32) -> bool {
        let mut active = false;

        // Check trail
        for slot in self.trail_ring.iter_mut() {
            if let Some(seg) = slot {
                if now_ms.saturating_sub(seg.spawn_time_ms) > seg.lifetime_ms {
                    *slot = None;
                } else {
                    active = true;
                }
            }
        }

        // Update particles
        for slot in self.particles.iter_mut() {
            if let Some(p) = slot {
                let age = now_ms.saturating_sub(p.spawn_time_ms);
                if age > p.lifetime_ms {
                    *slot = None;
                } else {
                    p.x += p.vx * (dt_secs * 60.0);
                    p.y += p.vy * (dt_secs * 60.0);
                    p.vy += 0.15 * (dt_secs * 60.0); // Gentle gravity
                    active = true;
                }
            }
        }

        // Update shapes
        for slot in self.shapes.iter_mut() {
            if let Some(s) = slot {
                let age = now_ms.saturating_sub(s.spawn_time_ms);
                if age > s.lifetime_ms {
                    *slot = None;
                } else {
                    active = true;
                }
            }
        }

        active
    }

    pub fn clear(&mut self) {
        for slot in self.trail_ring.iter_mut() {
            *slot = None;
        }
        for slot in self.particles.iter_mut() {
            *slot = None;
        }
        for slot in self.shapes.iter_mut() {
            *slot = None;
        }
    }
}

fn generate_soft_pop_samples() -> Vec<i16> {
    let duration = 0.18f32;
    let rate = 44100;
    let num_samples = (duration * rate as f32) as usize;
    let mut samples = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / rate as f32;
        let f = 380.0 + 850.0 * (t / duration);
        let env = (-14.0 * t).exp();
        let v = (2.0 * std::f32::consts::PI * f * t).sin() * env;
        samples.push((v * 16000.0) as i16);
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drawing_ring_buffer_bounded() {
        let mut ds = DrawingState::new();
        assert_eq!(ds.trail_ring.len(), MAX_TRAIL_SEGMENTS);

        // Feed 1000 movements
        for i in 0..1000 {
            ds.set_brush_pos(i as f32 * 10.0, i as f32 * 10.0, 1000 + i);
        }

        // Capacity stays exactly MAX_TRAIL_SEGMENTS
        assert_eq!(ds.trail_ring.len(), MAX_TRAIL_SEGMENTS);
    }

    #[test]
    fn test_color_cycling() {
        let mut ds = DrawingState::new();
        let start_color = ds.color_idx;
        ds.cycle_color();
        assert_ne!(ds.color_idx, start_color);
    }

    #[test]
    fn test_particle_pruning() {
        let mut ds = DrawingState::new();
        ds.on_mouse_click(1000);
        assert!(ds.particles.iter().any(|p| p.is_some()));

        // Simulate 2000 ms elapsed
        let active = ds.update(3500, 0.02);
        assert!(!active);
        assert!(ds.particles.iter().all(|p| p.is_none()));
    }
}
