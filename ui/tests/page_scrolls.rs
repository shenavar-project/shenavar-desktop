//! The page must go on scrolling with the wheel. In WebKitGTK (Linux) `overscroll-behavior` with any value but
//! `auto` on `html` or `body`, on either axis, makes the page ignore the wheel altogether: found 1405/10/08, when no
//! screen scrolled but by dragging its bar. Lists inside the page may have it. Chromium may too, so a rule in the
//! `@supports` block only it reads is let through.

use std::path::Path;

/// Asked for by what only Chromium has.
const CHROMIUM: &str = "@supports (-webkit-app-region: none)";

/// The rules of `css` outside `@supports` for Chromium, comments out.
fn for_webkit(css: &str) -> String {
    let mut plain = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        plain.push_str(&rest[..at]);
        rest = rest[at..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 2..]);
    }
    plain.push_str(rest);
    while let Some(at) = plain.find(CHROMIUM) {
        let mut depth = 0;
        let end = plain[at..]
            .char_indices()
            .find_map(|(n, c)| {
                depth += match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                };
                (c == '}' && depth == 0).then_some(at + n + 1)
            })
            .unwrap_or(plain.len());
        plain.replace_range(at..end, "");
    }
    plain
}

/// The selectors of `css` that style the page itself and stop it from scrolling.
fn stops(css: &str) -> Vec<String> {
    for_webkit(css)
        .split('}')
        .filter_map(|rule| {
            let (selector, body) = rule.rsplit_once('{')?;
            let selector = selector.rsplit('{').next()?.trim();
            let page = selector.split(',').any(|s| {
                let last = s.split_whitespace().last().unwrap_or_default();
                last.starts_with("html") || last.starts_with("body") || last.starts_with(":root")
            });
            let set = body.split(';').any(|d| {
                d.split_once(':').is_some_and(|(name, value)| {
                    name.trim().starts_with("overscroll-behavior")
                        && value.split_whitespace().any(|v| v != "auto")
                })
            });
            (page && set).then(|| selector.to_string())
        })
        .collect()
}

#[test]
fn nothing_stops_the_page_from_scrolling() {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![ui.join("style.css")];
    files.extend(
        std::fs::read_dir(ui.join("css"))
            .expect("ui/css")
            .map(|f| f.expect("a file").path()),
    );
    for f in files {
        let css = std::fs::read_to_string(&f).expect("a stylesheet");
        assert_eq!(stops(&css), Vec::<String>::new(), "{}", f.display());
    }
}

#[test]
fn it_tells_the_page_from_a_list() {
    assert_eq!(stops("html { overscroll-behavior: none; }"), ["html"]);
    assert_eq!(
        stops("a{} @media (x) { html, body { color: red; overscroll-behavior-x: none } }"),
        ["html, body"]
    );
    assert!(stops("html .sel-list { overscroll-behavior: contain; }").is_empty());
    assert!(stops("/* html { overscroll-behavior: none; } */").is_empty());
    assert!(
        stops("@supports (-webkit-app-region: none) and (x) { html { overscroll-behavior: none; } } p {}")
            .is_empty()
    );
}
