#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/views/mod.rs"]
mod views;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
use state::AppState;

const DESIGNED_SCREENS: [(&str, &str); 6] = [
    ("nav-dashboard", "view-dashboard"),
    ("nav-fleet", "view-fleet"),
    ("nav-providers", "view-providers"),
    ("nav-projects", "view-projects"),
    ("nav-tooling", "view-tooling"),
    ("nav-settings", "view-settings"),
];

fn open_shell(
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<AppState>, Entity<views::Shell>) {
    cx.update(gpui_kit::init);
    cx.update(views::bind_keys);
    let state = cx.new(AppState::sample);
    // Use the same bootstrap helper as main.rs so Root ownership is exercised too.
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open shell")
    });
    (handle, state, shell)
}

// Keep URL strings intact and avoid counting braces inside string/character literals.
fn audit_line(line: &str) -> (&str, isize) {
    let bytes = line.as_bytes();
    let mut index = 0;
    let mut in_string = false;
    let mut depth = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' if in_string => index += 1,
            b'"' => in_string = !in_string,
            _ if in_string => {}
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                return (line[..index].trim(), depth);
            }
            b'\'' if bytes.get(index + 2) == Some(&b'\'') => index += 2,
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    (line.trim(), depth)
}

fn token_violations(source: &str, is_views_mod: bool) -> Vec<(usize, &str)> {
    let mut violations = Vec::new();
    let mut test_attribute = false;
    let mut attribute_depth = 0_isize;
    let mut test_module_depth = None;
    let mut window_options_depth = None;
    for (index, line) in source.lines().enumerate() {
        let (code, brace_delta) = audit_line(line);
        if let Some(depth) = window_options_depth.as_mut() {
            *depth += brace_delta;
            if *depth == 0 {
                window_options_depth = None;
            }
            continue;
        }
        // Window bounds need pixels before a window provides theme tokens or rem sizing.
        if is_views_mod && code.starts_with("pub fn window_options(") {
            window_options_depth = Some(brace_delta);
            continue;
        }
        if let Some(depth) = test_module_depth.as_mut() {
            *depth += brace_delta;
            if *depth == 0 && code.contains('}') {
                test_module_depth = None;
            }
            continue;
        }
        if code == "#[cfg(test)]" {
            test_attribute = true;
            continue;
        }
        if test_attribute && (code.starts_with("#[") || attribute_depth > 0) {
            attribute_depth += code.bytes().fold(0_isize, |depth, byte| match byte {
                b'[' => depth + 1,
                b']' => depth - 1,
                _ => depth,
            });
        } else if test_attribute && !code.is_empty() {
            test_attribute = false;
            if code.split_whitespace().any(|word| word == "mod") {
                // Out-of-line test modules have no body in this source file.
                if !(code.ends_with(';') || brace_delta == 0 && code.contains('}')) {
                    test_module_depth = Some(brace_delta);
                }
                continue;
            }
        }
        let raw_color = code
            .as_bytes()
            .windows(8)
            .any(|bytes| bytes.starts_with(b"0x") && bytes[2..].iter().all(u8::is_ascii_hexdigit));
        if raw_color
            || ["rgb(", "hsla(", "rgba(", "px("]
                .iter()
                .any(|raw| code.contains(raw))
        {
            violations.push((index + 1, line));
        }
    }
    violations
}

#[test]
fn views_use_theme_tokens_only() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    let mut paths: Vec<_> = std::fs::read_dir(&directory)
        .expect("read src/views")
        .map(|entry| entry.expect("read view directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    paths.sort();
    assert!(
        !paths.is_empty(),
        "no view sources in {}",
        directory.display()
    );
    let mut violations = Vec::new();
    for path in paths {
        let source = std::fs::read_to_string(&path).expect("read view source");
        for (line, code) in token_violations(
            &source,
            path.file_name().is_some_and(|name| name == "mod.rs"),
        ) {
            violations.push(format!("{}:{line}: {code}", path.display()));
        }
    }
    assert!(
        violations.is_empty(),
        "views must use theme tokens and rem-based sizing:\n{}",
        violations.join("\n")
    );
}

#[gpui_kit::test]
fn new_screens_render_their_ids_with_sample_data(cx: &mut TestAppContext) {
    let (handle, _, _) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Start elsewhere so the Dashboard click must navigate too.
        window.click("nav-architecture", cx);
        assert!(window.find("view-architecture").visible());
        for (navigation, view) in DESIGNED_SCREENS {
            window.click(navigation, cx);
            assert!(window.find(view).visible(), "{view} must be visible");
        }
    })
    .expect("render all six designed screens with sample data");
}

#[gpui_kit::test]
fn placeholder_is_gone_for_designed_screens(cx: &mut TestAppContext) {
    let (handle, _, _) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (navigation, view) in DESIGNED_SCREENS {
            window.click(navigation, cx);
            assert!(window.find(view).visible(), "{view} must be visible");
            assert!(
                !texts(window)
                    .iter()
                    .any(|text| text.text() == "Coming in the next step."),
                "{view} still contains the placeholder description"
            );
        }
    })
    .expect("check all six designed screens for placeholder text");
}
