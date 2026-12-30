//! One rhythm for the whole app (1405/10/08): four times and three curves, the same in the style sheets and in what a
//! script moves. There were seventy times and eighteen curves, a few hundredths apart, and nothing moved alike.

use std::path::{Path, PathBuf};

use ui::motion::{EASE, MOVE, SPRING, T1, T2, T3, T4};

fn sheets() -> Vec<(PathBuf, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![dir.join("style.css")];
    all.extend(
        std::fs::read_dir(dir.join("css"))
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "css")),
    );
    all.into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            (p, text)
        })
        .collect()
}

/// Each part of a `transition` or an `animation` in a style sheet, with its line.
fn moves(css: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for name in ["transition:", "animation:"] {
        for (at, _) in css.match_indices(name) {
            if css[..at].ends_with(|c: char| c.is_alphanumeric() || c == '-') {
                continue;
            }
            let rest = &css[at + name.len()..];
            let value = &rest[..rest.find([';', '}']).unwrap_or(rest.len())];
            let line = css[..at].lines().count();
            let (mut depth, mut part) = (0, String::new());
            for c in value.chars().chain([',']) {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    ',' if depth == 0 => {
                        out.push((line, std::mem::take(&mut part)));
                        continue;
                    }
                    _ => {}
                }
                part.push(c);
            }
        }
    }
    out
}

/// `.34s` or `340ms`, in milliseconds.
fn time(word: &str) -> Option<f64> {
    let (n, by) = match word.strip_suffix("ms") {
        Some(n) => (n, 1.0),
        None => (word.strip_suffix('s')?, 1000.0),
    };
    n.parse::<f64>().ok().map(|n| n * by)
}

#[test]
fn a_change_takes_one_of_four_times() {
    let mut own = Vec::new();
    for (path, css) in sheets() {
        for (line, part) in moves(&css) {
            // What runs by itself (snow, a spinner) has its own pace, and so has a drawing that takes its time.
            if part.contains("infinite") {
                continue;
            }
            let first = part.split_whitespace().find_map(|w| {
                if w.starts_with("var(--t") || w.starts_with("var(--d") {
                    return Some(None);
                }
                time(w).map(Some)
            });
            if let Some(Some(ms)) = first
                && ms > 0.0
                && ms < 600.0
            {
                let file = path.file_name().unwrap().to_string_lossy().into_owned();
                own.push(format!("{file}:{line}: {}", part.trim()));
            }
        }
    }
    assert!(
        own.is_empty(),
        "use --t1 … --t4 (ui/css/tokens.css):\n{}",
        own.join("\n")
    );
}

#[test]
fn the_scripts_and_the_styles_keep_the_same_time() {
    let sheets = sheets();
    let tokens = &sheets
        .iter()
        .find(|(p, _)| p.ends_with("tokens.css"))
        .unwrap()
        .1;
    let token = |name: &str| {
        let from = tokens.find(&format!("\n  {name}:")).unwrap() + name.len() + 4;
        let rest = &tokens[from..];
        rest[..rest.find(';').unwrap()].trim().to_string()
    };
    for (name, ms) in [("--t1", T1), ("--t2", T2), ("--t3", T3), ("--t4", T4)] {
        assert_eq!(time(&token(name)), Some(ms as f64), "{name}");
    }
    assert_eq!(token("--ease-out"), EASE);
    assert_eq!(token("--sp"), SPRING);
    assert_eq!(token("--ease-move"), MOVE);
}

/// The height of a fold isn't animated: it lays the whole page out on every frame (`glide::Around`).
#[test]
fn no_height_changes_frame_by_frame() {
    const LAID_OUT: [&str; 7] = [
        "grid-template-rows",
        "height",
        "max-height",
        "margin",
        "margin-top",
        "padding",
        "gap",
    ];
    for (path, css) in sheets() {
        for (line, part) in moves(&css) {
            let what = part.split_whitespace().next().unwrap_or_default();
            // The side bar's pill and the tour's light float by themselves: nothing makes way for them.
            let floats = path.ends_with("shell.css") || path.ends_with("first.css");
            assert!(
                !LAID_OUT.contains(&what) || floats,
                "{}:{line}: {part}",
                path.display()
            );
        }
    }
}
