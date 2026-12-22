//! The files whose texts have moved to the catalog (`core/text/*.toml`, the `text` crate) keep no
//! Persian in their string literals: a new text goes into the catalog, so every text stays in one
//! place to read and reword. Comments are left alone, and so is the test module at the end (tests
//! assert what the screens say). A file joins `MOVED` once its texts have moved.

use std::path::Path;

const MOVED: &[&str] = &[
    "src/status.rs",
    "src/pages/today.rs",
    "src/pages/day.rs",
    "src/pages/month.rs",
    "src/pages/issues.rs",
    "src/pages/mod.rs",
];

#[test]
fn moved_files_keep_no_persian_literals() {
    let mut found = Vec::new();
    for file in MOVED {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
        let code = src.split("#[cfg(test)]").next().unwrap_or_default();
        for (line, lit) in persian_literals(code) {
            found.push(format!("{file}:{line}: {lit}"));
        }
    }
    assert!(
        found.is_empty(),
        "Persian text in the code; put it in core/text/*.toml:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scanner_finds_literals_not_comments() {
    let src = "// «امروز»\n/* «فردا» */ let a = \"ورود\";\nlet b = r#\"خروج\"#;\nlet c = 'x'; let d = \"ok\";\nfn f<'a>() {}\n";
    assert_eq!(
        persian_literals(src),
        vec![(2, "ورود".to_string()), (3, "خروج".to_string())]
    );
}

fn persian(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// The string literals with Persian in them, with their line: a small lexer that knows comments,
/// strings, raw strings, char literals and lifetimes.
fn persian_literals(src: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\n' => {
                line += 1;
                i += 1;
            }
            '/' if at(i + 1) == '/' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if at(i + 1) == '*' => {
                let mut depth = 0;
                while i < chars.len() {
                    if chars[i] == '/' && at(i + 1) == '*' {
                        depth += 1;
                        i += 2;
                    } else if chars[i] == '*' && at(i + 1) == '/' {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if chars[i] == '\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                }
            }
            '"' => {
                let start = line;
                let mut s = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        s.push(chars[i]);
                        i += 1;
                    }
                    if at(i) == '\n' {
                        line += 1;
                    }
                    s.push(at(i));
                    i += 1;
                }
                i += 1;
                if persian(&s) {
                    out.push((start, s));
                }
            }
            'r' if (at(i + 1) == '"' || at(i + 1) == '#')
                && !(i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) =>
            {
                let mut j = i + 1;
                let mut hashes = 0;
                while at(j) == '#' {
                    hashes += 1;
                    j += 1;
                }
                if at(j) != '"' {
                    i += 1;
                    continue;
                }
                let start = line;
                let close: String = std::iter::once('"')
                    .chain(std::iter::repeat_n('#', hashes))
                    .collect();
                let rest: String = chars[j + 1..].iter().collect();
                let end = rest.find(&close).unwrap_or(rest.len());
                let s = &rest[..end];
                line += s.matches('\n').count();
                if persian(s) {
                    out.push((start, s.to_string()));
                }
                i = j + 1 + s.chars().count() + close.chars().count();
            }
            // A char literal ('x', '\n', '"'), or a lifetime ('a), which has no closing quote.
            '\'' if at(i + 1) == '\\' => {
                i += 2;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if at(i + 2) == '\'' => i += 3,
            _ => i += 1,
        }
    }
    out
}
