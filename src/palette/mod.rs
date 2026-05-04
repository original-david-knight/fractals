//! Pure randomized palette generation from stable seed identities.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PALETTE_STOP_COUNT: usize = 8;

static GENERATED_SEED_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaletteSeed(u64);

impl PaletteSeed {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn generate() -> Self {
        let duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let counter = GENERATED_SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mixed_input = duration.as_secs().rotate_left(32)
            ^ u64::from(duration.subsec_nanos())
            ^ u64::from(std::process::id())
            ^ counter.rotate_left(17);
        let generated = splitmix64(mixed_input);

        if generated == 0 {
            Self(0x9E37_79B9_7F4A_7C15)
        } else {
            Self(generated)
        }
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PaletteSeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:016x}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaletteColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl PaletteColor {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    fn from_unit_rgb(r: f64, g: f64, b: f64) -> Self {
        Self {
            r: unit_to_byte(r),
            g: unit_to_byte(g),
            b: unit_to_byte(b),
        }
    }

    fn lerp(self, rhs: Self, amount: f64) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let r = f64::from(self.r) + (f64::from(rhs.r) - f64::from(self.r)) * amount;
        let g = f64::from(self.g) + (f64::from(rhs.g) - f64::from(self.g)) * amount;
        let b = f64::from(self.b) + (f64::from(rhs.b) - f64::from(self.b)) * amount;
        Self::new(
            unit_to_byte(r / 255.0),
            unit_to_byte(g / 255.0),
            unit_to_byte(b / 255.0),
        )
    }
}

impl fmt::Display for PaletteColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaletteStop {
    pub position: f64,
    pub color: PaletteColor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    seed: PaletteSeed,
    interior: PaletteColor,
    stops: Vec<PaletteStop>,
}

impl Palette {
    pub fn random() -> Self {
        Self::from_seed(PaletteSeed::generate())
    }

    pub fn from_seed(seed: PaletteSeed) -> Self {
        let mut stream = SeedStream::new(seed);
        let base_hue = stream.next_unit_f64();
        let hue_step = 0.11 + stream.next_unit_f64() * 0.17;
        let saturation_base = 0.62 + stream.next_unit_f64() * 0.25;
        let lightness_base = 0.38 + stream.next_unit_f64() * 0.20;

        let mut stops = Vec::with_capacity(PALETTE_STOP_COUNT);
        for index in 0..PALETTE_STOP_COUNT {
            let index_ratio = index as f64 / PALETTE_STOP_COUNT as f64;
            let hue_jitter = (stream.next_unit_f64() - 0.5) * 0.055;
            let hue = (base_hue + hue_step * index as f64 + hue_jitter).rem_euclid(1.0);
            let saturation =
                (saturation_base + (stream.next_unit_f64() - 0.5) * 0.18).clamp(0.45, 0.95);
            let lightness_wave = (index_ratio * std::f64::consts::TAU).sin() * 0.12;
            let lightness =
                (lightness_base + lightness_wave + (stream.next_unit_f64() - 0.5) * 0.12)
                    .clamp(0.25, 0.80);

            stops.push(PaletteStop {
                position: index_ratio,
                color: hsl_to_rgb(hue, saturation, lightness),
            });
        }

        Self {
            seed,
            interior: PaletteColor::BLACK,
            stops,
        }
    }

    pub fn seed(&self) -> PaletteSeed {
        self.seed
    }

    pub fn interior(&self) -> PaletteColor {
        self.interior
    }

    pub fn stops(&self) -> &[PaletteStop] {
        &self.stops
    }

    pub fn sample_escape(&self, normalized_escape: f64) -> PaletteColor {
        if self.stops.is_empty() {
            return self.interior;
        }

        let wrapped = normalized_escape.rem_euclid(1.0);
        let scaled = wrapped * self.stops.len() as f64;
        let left_index = scaled.floor() as usize % self.stops.len();
        let right_index = (left_index + 1) % self.stops.len();
        let amount = scaled - scaled.floor();

        self.stops[left_index]
            .color
            .lerp(self.stops[right_index].color, amount)
    }

    pub fn snapshot(&self) -> PaletteSnapshot {
        PaletteSnapshot {
            seed: self.seed,
            interior: self.interior,
            stops: self.stops.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteSnapshot {
    pub seed: PaletteSeed,
    pub interior: PaletteColor,
    pub stops: Vec<PaletteStop>,
}

#[derive(Debug, Clone, Copy)]
struct SeedStream {
    state: u64,
}

impl SeedStream {
    fn new(seed: PaletteSeed) -> Self {
        Self {
            state: seed.as_u64(),
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        splitmix64(self.state)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let value = self.next_u64() >> 11;
        value as f64 * (1.0 / ((1_u64 << 53) as f64))
    }
}

fn splitmix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> PaletteColor {
    if s <= f64::EPSILON {
        return PaletteColor::from_unit_rgb(l, l, l);
    }

    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    PaletteColor::from_unit_rgb(
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    )
}

fn hue_to_rgb(p: f64, q: f64, t: f64) -> f64 {
    let t = t.rem_euclid(1.0);
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 1.0 / 2.0 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn unit_to_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
