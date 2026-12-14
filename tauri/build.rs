fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "connect",
            "forget_saved",
            "saved_server",
            "oa2m_window_minimize",
            "oa2m_window_toggle_maximize",
            "oa2m_window_close",
            "oa2m_window_start_drag",
            "oa2m_window_state",
            "oa2m_change_server",
            "oa2m_forget_saved",
            "oa2m_chrome_ready",
        ]));
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("tauri build script failed: {error}");
        std::process::exit(1);
    }
}
