//! The animation on the hint line while a remote operation runs (D273).
//!
//! Every animation is a function from a frame and a dot to on or off, drawn over one grid of
//! 8 by 4 Braille dots: four cells, so every frame of every animation is four columns wide and
//! the text after it never moves.

use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

/// Columns of the animation: one per Braille cell.
#[cfg(test)]
pub const WIDTH: usize = 4;
/// Dots across and down the grid.
const DOTS_X: i32 = 8;
const DOTS_Y: i32 = 4;
/// How long a frame shows: a multiple of the loop's tick, so frames land on wake-ups.
pub const INTERVAL: Duration = Duration::from_millis(100);

/// One animation: how many frames it has, and whether dot `(x, y)` is on in frame `t`.
pub struct Variant {
    pub frames: u32,
    dot: fn(u32, i32, i32) -> bool,
}

/// Every animation the hint line picks from, each named by its function.
pub static VARIANTS: &[Variant] = &[
    Variant::new(6, pulse),
    Variant::new(8, breathe),
    Variant::new(8, waverows),
    Variant::new(8, waverows_back),
    Variant::new(24, sparkle),
    Variant::new(24, sparkle_dense),
    Variant::new(8, helix),
    Variant::new(12, scan),
    Variant::new(6, rain),
    Variant::new(20, orbit),
];

impl Variant {
    const fn new(frames: u32, dot: fn(u32, i32, i32) -> bool) -> Self {
        Self { frames, dot }
    }

    /// Frame `t` as four Braille characters.
    pub fn frame(&self, t: u32) -> String {
        let t = t % self.frames;
        (0..DOTS_X / 2)
            .map(|cell| {
                let mut bits = 0u32;
                for y in 0..DOTS_Y {
                    for dx in 0..2 {
                        if (self.dot)(t, cell * 2 + dx, y) {
                            bits |= bit(dx, y);
                        }
                    }
                }
                char::from_u32(0x2800 + bits).unwrap_or(' ')
            })
            .collect()
    }
}

/// The Braille bit of the dot at column `dx` (0 or 1) and row `y` (0 to 3) of a cell.
fn bit(dx: i32, y: i32) -> u32 {
    match (dx, y) {
        (0, 0) => 0x01,
        (0, 1) => 0x02,
        (0, 2) => 0x04,
        (1, 0) => 0x08,
        (1, 1) => 0x10,
        (1, 2) => 0x20,
        (0, 3) => 0x40,
        _ => 0x80,
    }
}

/// The squared distance from the grid's center, in half dots.
fn distance2(x: i32, y: i32) -> i32 {
    let (dx, dy) = (2 * x - (DOTS_X - 1), 2 * y - (DOTS_Y - 1));
    dx * dx + dy * dy
}

/// A ring that leaves the center and fades out, then a pause.
fn pulse(t: u32, x: i32, y: i32) -> bool {
    let r = i32::try_from(t).unwrap_or(0) * 2;
    (r * r..(r + 2) * (r + 2)).contains(&distance2(x, y))
}

/// A disc that grows from the center and shrinks back.
fn breathe(t: u32, x: i32, y: i32) -> bool {
    let k = i32::try_from(if t < 4 { t } else { 7 - t }).unwrap_or(0);
    distance2(x, y) < (2 * k + 2) * (2 * k + 2)
}

/// The height of a column of a wave that moves one column a frame.
fn wave_height(phase: i32) -> i32 {
    [1, 2, 3, 4, 4, 3, 2, 1][usize::try_from(phase.rem_euclid(8)).unwrap_or(0)]
}

/// Columns filled from the bottom, their heights a wave moving left.
fn waverows(t: u32, x: i32, y: i32) -> bool {
    DOTS_Y - y <= wave_height(x + i32::try_from(t).unwrap_or(0))
}

/// The same wave, moving right.
fn waverows_back(t: u32, x: i32, y: i32) -> bool {
    DOTS_Y - y <= wave_height(x - i32::try_from(t).unwrap_or(0))
}

/// A fixed mix of the frame and the dot, so sparkles are the same on every run.
fn mix(t: u32, x: i32, y: i32) -> u32 {
    let mut h = t.wrapping_mul(0x9E37_79B9) ^ x.unsigned_abs().wrapping_mul(0x85EB_CA6B);
    h ^= y.unsigned_abs().wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Dots that light up here and there, each for two frames.
fn sparkle(t: u32, x: i32, y: i32) -> bool {
    mix(t / 2, x, y).is_multiple_of(6)
}

/// More sparkles, each for one frame.
fn sparkle_dense(t: u32, x: i32, y: i32) -> bool {
    mix(t, x, y).is_multiple_of(3)
}

/// Two strands that cross each other as they move.
fn helix(t: u32, x: i32, y: i32) -> bool {
    let row = [0, 1, 2, 3, 3, 2, 1, 0]
        [usize::try_from((x + i32::try_from(t).unwrap_or(0)).rem_euclid(8)).unwrap_or(0)];
    y == row || y == DOTS_Y - 1 - row
}

/// A bar two dots wide that sweeps across and back.
fn scan(t: u32, x: i32, _y: i32) -> bool {
    let t = i32::try_from(t).unwrap_or(0);
    let at = if t <= 6 { t } else { 12 - t };
    x == at || x == at + 1
}

/// Drops two dots long falling down each column, each column late by its own amount.
fn rain(t: u32, x: i32, y: i32) -> bool {
    let late = [0, 3, 1, 4, 2, 5, 1, 3][usize::try_from(x).unwrap_or(0) % 8];
    let head = (i32::try_from(t).unwrap_or(0) + late) % 6;
    y == head || y == head - 1
}

/// A snake four dots long that runs around the edge of the grid.
fn orbit(t: u32, x: i32, y: i32) -> bool {
    // The edge, clockwise from the top left: 8 across the top, 2 down, 8 back, 2 up.
    let place = match (x, y) {
        (x, 0) => x,
        (7, y) => 7 + y,
        (x, 3) => 10 + (7 - x),
        (0, y) => 17 + (3 - y),
        _ => return false,
    };
    let head = i32::try_from(t).unwrap_or(0);
    (head - place).rem_euclid(20) < 4
}

/// The animation of one remote operation: the variant picked when it started, and the frame
/// on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spinner {
    pub variant: usize,
    pub started: Instant,
    pub shown: u32,
}

impl Spinner {
    /// A spinner of the variant `seed` picks, from `started`.
    pub fn new(seed: u64, started: Instant) -> Self {
        let count = u64::try_from(VARIANTS.len()).unwrap_or(1);
        Self {
            variant: usize::try_from(seed % count).unwrap_or(0),
            started,
            shown: 0,
        }
    }

    /// A spinner of a variant picked at random.
    pub fn random(started: Instant) -> Self {
        Self::new(random_seed(), started)
    }

    fn variant(&self) -> &'static Variant {
        &VARIANTS[self.variant % VARIANTS.len()]
    }

    /// The frame due at `now`.
    pub fn frame_at(&self, now: Instant) -> u32 {
        let elapsed = now.saturating_duration_since(self.started).as_millis();
        let step = elapsed / INTERVAL.as_millis();
        u32::try_from(step % u128::from(self.variant().frames)).unwrap_or(0)
    }

    /// The characters of the frame on screen.
    pub fn glyphs(&self) -> String {
        self.variant().frame(self.shown)
    }
}

/// A seed from the standard library's per-process random keys: no dependency needed.
fn random_seed() -> u64 {
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Span;

    #[test]
    fn braille_bits_match_known_glyphs() {
        let all = Variant::new(1, |_, _, _| true);
        let first = Variant::new(1, |_, x, y| x == 0 && y == 0);
        let none = Variant::new(1, |_, _, _| false);
        assert_eq!(all.frame(0), "⣿⣿⣿⣿");
        assert_eq!(first.frame(0), "⠁⠀⠀⠀");
        assert_eq!(none.frame(0), "⠀⠀⠀⠀");
    }

    #[test]
    fn every_frame_of_every_variant_has_the_same_width() {
        for (at, variant) in VARIANTS.iter().enumerate() {
            for t in 0..variant.frames {
                let frame = variant.frame(t);
                assert_eq!(
                    Span::raw(frame.as_str()).width(),
                    WIDTH,
                    "variant {at} frame {t}: {frame}"
                );
            }
        }
    }

    #[test]
    fn every_variant_moves_and_is_not_blank_throughout() {
        for (at, variant) in VARIANTS.iter().enumerate() {
            let frames: Vec<String> = (0..variant.frames).map(|t| variant.frame(t)).collect();
            assert!(
                frames.iter().any(|f| f != &frames[0]),
                "variant {at} never moves"
            );
            assert!(
                frames.iter().any(|f| f != "⠀⠀⠀⠀"),
                "variant {at} is always blank"
            );
        }
    }

    #[test]
    fn the_frame_follows_the_clock_and_wraps() {
        let start = Instant::now();
        let spinner = Spinner::new(0, start);
        assert_eq!(spinner.frame_at(start), 0);
        assert_eq!(spinner.frame_at(start + INTERVAL), 1);
        let frames = VARIANTS[0].frames;
        assert_eq!(spinner.frame_at(start + INTERVAL * frames), 0);
    }

    #[test]
    fn the_seed_picks_the_variant() {
        let start = Instant::now();
        assert_eq!(Spinner::new(3, start).variant, 3);
        let count = u64::try_from(VARIANTS.len()).unwrap();
        assert_eq!(Spinner::new(count + 1, start).variant, 1);
    }
}
