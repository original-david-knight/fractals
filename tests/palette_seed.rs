use fractals::palette::{PALETTE_STOP_COUNT, Palette, PaletteSeed};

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
            "#ce7242", "#36e33a", "#6593de", "#db68d4", "#cb7b3e", "#27af3d", "#1842a6", "#b21caf"
        ]
    );
    assert_eq!(palette.interior().to_hex(), "#000000");
    assert_eq!(palette.sample_escape(0.25).to_hex(), "#6593de");
    assert_eq!(palette.sample_escape(1.25).to_hex(), "#6593de");
}
