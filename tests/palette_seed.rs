use fractals::palette::{PALETTE_STOP_COUNT, Palette, PaletteColor, PaletteSeed};

#[test]
fn palette_seed_is_the_palette_identity() {
    let seed = PaletteSeed::new(0x0123_4567_89ab_cdef);
    let palette = Palette::from_seed(seed);

    assert_eq!(palette.seed(), seed);
    assert_eq!(palette.seed().as_u64(), 0x0123_4567_89ab_cdef);
    assert_eq!(palette.seed().to_string(), "0x0123456789abcdef");
    assert_eq!(palette.stops().len(), PALETTE_STOP_COUNT);
}

#[test]
fn same_seed_generates_identical_palette_and_different_seed_changes_it() {
    let seed = PaletteSeed::new(7_777);
    let first = Palette::from_seed(seed);
    let second = Palette::from_seed(seed);
    let different = Palette::from_seed(PaletteSeed::new(7_778));

    assert_eq!(first, second);
    assert_ne!(first.snapshot(), different.snapshot());
}

#[test]
fn fixed_seed_palette_output_is_deterministic() {
    let palette = Palette::from_seed(PaletteSeed::new(0x0123_4567_89ab_cdef));
    let stop_hexes: Vec<String> = palette
        .stops()
        .iter()
        .map(|stop| stop.color.to_hex())
        .collect();

    assert_eq!(
        stop_hexes,
        [
            "#532540", "#753147", "#8e394c", "#973d4e", "#943b4d", "#8e394c", "#923b4d", "#a54150"
        ]
    );
    assert_eq!(palette.interior().to_hex(), "#000000");
    assert_eq!(palette.sample_escape(0.25).to_hex(), "#8e394c");
    assert_eq!(palette.sample_escape(1.25).to_hex(), "#8e394c");
}

#[test]
fn generated_palettes_include_muted_low_value_and_channel_limited_profiles() {
    let palettes: Vec<Palette> = (0..128)
        .map(|seed| Palette::from_seed(PaletteSeed::new(seed)))
        .collect();

    assert!(
        palettes
            .iter()
            .any(|palette| average_saturation(palette) < 0.12),
        "expected some seeds to produce low-saturation palettes"
    );
    assert!(
        palettes
            .iter()
            .any(|palette| max_stop_channel_value(palette) <= 160),
        "expected some seeds to produce palettes without bright channel values"
    );
    assert!(
        palettes
            .iter()
            .any(|palette| minimum_channel_span(palette) <= 45),
        "expected some seeds to produce palettes with at least one constrained RGB channel"
    );
}

fn average_saturation(palette: &Palette) -> f64 {
    let total: f64 = palette
        .stops()
        .iter()
        .map(|stop| color_saturation(stop.color))
        .sum();
    total / palette.stops().len() as f64
}

fn color_saturation(color: PaletteColor) -> f64 {
    let max = f64::from(color.r.max(color.g).max(color.b));
    let min = f64::from(color.r.min(color.g).min(color.b));

    if max <= f64::EPSILON {
        0.0
    } else {
        (max - min) / max
    }
}

fn max_stop_channel_value(palette: &Palette) -> u8 {
    palette
        .stops()
        .iter()
        .map(|stop| stop.color.r.max(stop.color.g).max(stop.color.b))
        .max()
        .unwrap()
}

fn minimum_channel_span(palette: &Palette) -> u8 {
    let mut min = [u8::MAX; 3];
    let mut max = [u8::MIN; 3];

    for stop in palette.stops() {
        for (index, channel) in [stop.color.r, stop.color.g, stop.color.b]
            .into_iter()
            .enumerate()
        {
            min[index] = min[index].min(channel);
            max[index] = max[index].max(channel);
        }
    }

    max.into_iter()
        .zip(min)
        .map(|(high, low)| high - low)
        .min()
        .unwrap()
}
