//! open-agent2mind desktop shell: a local connect page, then the agent2mind dashboard served by the server.

/// Start the app with the `main` window on the bundled connect page.
pub fn run() {
    if let Err(error) = tauri::Builder::default().run(tauri::generate_context!()) {
        eprintln!("open-agent2mind failed to start: {error}");
        std::process::exit(1);
    }
}
