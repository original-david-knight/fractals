use fractals::app::monitor::{
    MonitorInfo, MonitorInfoSource, MonitorPosition, PhysicalPoint, WindowPhysicalFrame,
    focused_monitor_candidates, pixel_dimensions,
};
use fractals::app::runtime::{
    HeadlessWindowSmokeOptions, RecordingRuntimeCommandHooks, dispatch_runtime_commands,
    parse_key_sequence, simulate_headless_window_smoke,
};
use fractals::app::window::keyboard_key_from_winit_parts;
use fractals::app::{AppState, KeyboardKey};
use fractals::config::RuntimeConfig;
use fractals::palette::PaletteSeed;
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

#[test]
fn headless_window_smoke_simulates_required_keyboard_sequence_without_display() {
    let report = simulate_headless_window_smoke(HeadlessWindowSmokeOptions::new(
        "Tab,C,E,Arrow,R,F,Esc,I,H,Q",
    ))
    .unwrap();

    let actions = report
        .key_results
        .iter()
        .filter_map(|result| result.action_name)
        .collect::<Vec<_>>();

    assert!(actions.contains(&"toggle_fractal_mode"));
    assert!(actions.contains(&"derive_julia_from_mandelbrot_center"));
    assert!(actions.contains(&"toggle_julia_edit_mode"));
    assert!(actions.contains(&"adjust_julia_real_decrease_fine"));
    assert!(actions.contains(&"adjust_julia_real_increase_fine"));
    assert!(actions.contains(&"adjust_julia_imaginary_decrease_fine"));
    assert!(actions.contains(&"adjust_julia_imaginary_increase_fine"));
    assert!(actions.contains(&"regenerate_palette"));
    assert!(actions.contains(&"toggle_fullscreen"));
    assert!(actions.contains(&"dismiss_or_leave"));
    assert!(actions.contains(&"toggle_details_overlay"));
    assert!(actions.contains(&"toggle_help_overlay"));
    assert!(actions.contains(&"request_quit"));
    assert_eq!(report.fullscreen_requests, vec![true]);
    assert!(report.final_fullscreen);
    assert!(report.quit_requested);
}

#[test]
fn esc_sequence_preserves_interaction_priority_in_window_smoke() {
    let report = simulate_headless_window_smoke(HeadlessWindowSmokeOptions::new(
        "F,E,I,H,Esc,Esc,Esc,Esc,Q",
    ))
    .unwrap();

    assert_eq!(report.fullscreen_requests, vec![true, false]);
    assert!(!report.final_help_overlay);
    assert!(!report.final_details_overlay);
    assert!(!report.final_julia_edit_mode);
    assert!(!report.final_fullscreen);
    assert!(report.quit_requested);
}

#[test]
fn export_runtime_hook_receives_request_and_active_monitor_context() {
    let render_resolution = pixel_dimensions(800, 600).unwrap();
    let export_monitor = MonitorInfo::new(
        Some("focused".to_owned()),
        pixel_dimensions(3000, 2000).unwrap(),
        MonitorPosition::new(0, 0),
        1.25,
        MonitorInfoSource::TestFixture,
    )
    .with_focused(true);
    let candidates = focused_monitor_candidates(
        Some(export_monitor.clone()),
        vec![export_monitor],
        Some(WindowPhysicalFrame::new(
            PhysicalPoint::new(0, 0),
            render_resolution,
        )),
        Vec::new(),
    );
    let mut state = AppState::with_palette_seed(
        RuntimeConfig::default(),
        render_resolution,
        PaletteSeed::new(0x1234),
    );
    let outcome = state.apply_keyboard_input(fractals::app::KeyboardInput::new(
        KeyboardKey::character('p'),
    ));
    let mut hooks = RecordingRuntimeCommandHooks::default();
    let effects =
        dispatch_runtime_commands(&outcome.unwrap().commands, &state, &candidates, &mut hooks);

    assert!(effects.export_requested);
    assert_eq!(hooks.exports.len(), 1);
    assert_eq!(
        hooks.exports[0].context.active_monitor_physical_pixels(),
        Some(pixel_dimensions(3000, 2000).unwrap())
    );
    assert_eq!(
        hooks.exports[0].request.quality.current_render_resolution,
        render_resolution
    );
}

#[test]
fn smoke_key_parser_expands_arrow_alias_and_shift_arrows() {
    let parsed = parse_key_sequence("Shift+Arrow").unwrap();

    assert_eq!(parsed.len(), 4);
    assert!(parsed.iter().all(|input| input.input.modifiers.shift));
}

#[test]
fn winit_keyboard_adapter_maps_named_text_and_physical_fallbacks() {
    assert_eq!(
        keyboard_key_from_winit_parts(
            &Key::Named(NamedKey::Escape),
            &PhysicalKey::Code(KeyCode::F1),
            None,
        ),
        Some(KeyboardKey::Escape)
    );
    assert_eq!(
        keyboard_key_from_winit_parts(
            &Key::Character("?".into()),
            &PhysicalKey::Code(KeyCode::F1),
            Some("?"),
        ),
        Some(KeyboardKey::character('?'))
    );
    assert_eq!(
        keyboard_key_from_winit_parts(
            &Key::Named(NamedKey::F1),
            &PhysicalKey::Code(KeyCode::KeyQ),
            None,
        ),
        Some(KeyboardKey::character('q'))
    );
}
