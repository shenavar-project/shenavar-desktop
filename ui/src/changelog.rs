//! `CHANGELOG.md`, built into the app and read for the «تغییرات» screen. Only the shapes the
//! file uses: `## <version> — <date>`, `### <group>`, `- <item>`, plain lines (a note under a
//! version) and an HTML comment for maintainers, which is skipped, but for `<!-- pic: <name> -->` under an item: the
//! pictures of what moved (`shots`).

pub const TEXT: &str = include_str!("../../CHANGELOG.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub title: String,
    pub note: Option<String>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub title: String,
    pub items: Vec<Line>,
}

/// An item, and the name of its pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub pic: Option<String>,
}

impl Release {
    /// Its version, and its date if it is out: «1.1.1 — 1405/09/28».
    pub fn head(&self) -> (&str, Option<&str>) {
        match self.title.split_once(" — ") {
            Some((v, d)) => (v.trim(), Some(d.trim())),
            None => (&self.title, None),
        }
    }
}

/// What an item says it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item<'a> {
    /// «تراز ← تقویم، نمای ستونی»: where a thing was, and where it is now.
    Moved(&'a str, &'a str),
    /// «چیدمان تازه: هر صفحه…»: a name of a few words, then the rest.
    Named(&'a str, &'a str),
    Plain(&'a str),
}

/// Reads an item. The file stays plain text, so GitHub's page and an older Shenavar read it as well.
pub fn item(text: &str) -> Item<'_> {
    if let Some((from, to)) = text.split_once(" ← ")
        && from.split_whitespace().count() <= 8
        && !to.contains(" ← ")
    {
        return Item::Moved(from.trim(), to.trim());
    }
    match text.split_once(": ") {
        Some((name, rest))
            if name.split_whitespace().count() <= 5 && !name.contains(['،', '.', '؛', '(']) =>
        {
            Item::Named(name.trim(), rest.trim())
        }
        _ => Item::Plain(text),
    }
}

/// An item's text with Persian digits, but for those of a name in Latin letters: `F5`, `Ctrl+1`, `arm64`.
pub fn digits(text: &str) -> String {
    let mut latin = false;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        // A digit goes with what it touches: a letter, or the plus of a pair of keys.
        latin = c.is_ascii_alphabetic() || latin && (c.is_ascii_digit() || c == '+');
        match c {
            '0'..='9' if !latin => out.push_str(&crate::format::fa(c.encode_utf8(&mut [0; 4]))),
            c => out.push(c),
        }
    }
    out
}

/// The name in `<!-- pic: <name> -->`.
fn pic(line: &str) -> Option<&str> {
    let name = line
        .trim()
        .strip_prefix("<!-- pic: ")?
        .strip_suffix("-->")?;
    Some(name.trim())
}

/// The item read last.
fn last(out: &mut [Release]) -> Option<&mut Line> {
    out.last_mut()?.groups.last_mut()?.items.last_mut()
}

pub fn parse(text: &str) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    let mut in_comment = false;
    for line in text.lines() {
        let line = line.trim_end();
        if in_comment {
            in_comment = !line.contains("-->");
            continue;
        }
        if line.trim_start().starts_with("<!--") {
            if let Some(name) = pic(line)
                && let Some(last) = last(&mut out)
            {
                last.pic = Some(name.to_owned());
            }
            in_comment = !line.contains("-->");
            continue;
        }
        if let Some(t) = line.strip_prefix("## ") {
            out.push(Release {
                title: t.trim().to_owned(),
                note: None,
                groups: Vec::new(),
            });
            continue;
        }
        let Some(release) = out.last_mut() else {
            continue; // the file's own title and anything before the first version
        };
        if let Some(t) = line.strip_prefix("### ") {
            release.groups.push(Group {
                title: t.trim().to_owned(),
                items: Vec::new(),
            });
        } else if let Some(item) = line.strip_prefix("- ") {
            if let Some(group) = release.groups.last_mut() {
                group.items.push(Line {
                    text: item.trim().to_owned(),
                    pic: None,
                });
            }
        } else if line.starts_with("  ") && !line.trim().is_empty() {
            // A wrapped item.
            if let Some(last) = last(&mut out) {
                last.text.push(' ');
                last.text.push_str(line.trim());
            }
        } else if !line.trim().is_empty() && release.groups.is_empty() {
            let note = release.note.get_or_insert_with(String::new);
            if !note.is_empty() {
                note.push(' ');
            }
            note.push_str(line.trim());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_groups_items_and_notes() {
        let text = "# title\n<!--\n## not a version\n-->\n\n## 0.2.0 — 1405/08/01\n\nA note\non two lines.\n\n### تازه‌ها\n- one\n- two\n  wrapped\n  <!-- pic: here -->\n### رفع اشکال\n- three\n\n## 0.1.0\n### تازه‌ها\n- first\n";
        let r = parse(text);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "0.2.0 — 1405/08/01");
        assert_eq!(r[0].note.as_deref(), Some("A note on two lines."));
        let line = |text: &str, pic: Option<&str>| Line {
            text: text.into(),
            pic: pic.map(Into::into),
        };
        assert_eq!(
            r[0].groups[0].items,
            [line("one", None), line("two wrapped", Some("here"))]
        );
        assert_eq!(r[0].groups[1].title, "رفع اشکال");
        assert_eq!(r[1].groups[0].items, [line("first", None)]);
        assert_eq!(r[1].note, None);
    }

    #[test]
    fn a_keys_digits_stay_latin() {
        assert_eq!(digits("F5 و Ctrl+R"), "F5 و Ctrl+R");
        assert_eq!(digits("Ctrl+1 «امروز»"), "Ctrl+1 «امروز»");
        assert_eq!(digits("arm64، aarch64"), "arm64، aarch64");
        assert_eq!(digits("تهران +3:30، 60 اعلان"), "تهران +۳:۳۰، ۶۰ اعلان");
        assert_eq!(digits("GitHub 1.1.1"), "GitHub ۱.۱.۱");
    }

    #[test]
    fn an_item_is_moved_named_or_plain() {
        assert_eq!(
            item("تراز ← تقویم، نمای ستونی"),
            Item::Moved("تراز", "تقویم، نمای ستونی")
        );
        assert_eq!(
            item("چیدمان تازه: همه کنار تقویم"),
            Item::Named("چیدمان تازه", "همه کنار تقویم")
        );
        // A sentence with a colon, or a path through two menus, is only a sentence.
        for plain in [
            "هر نسخه، از امروز: یک سطر",
            "یک جمله‌ی بلند با بیش از پنج کلمه: ادامه‌اش",
            "تنظیمات ← قوانین ← ساعت ثابت",
            "بدون نشانه",
        ] {
            assert_eq!(item(plain), Item::Plain(plain));
        }
    }

    #[test]
    fn a_release_has_its_version_and_date() {
        let r = parse("## 1.1.1 — 1405/09/28\n### a\n- b\n## نسخه بعد\n### a\n- b\n");
        assert_eq!(r[0].head(), ("1.1.1", Some("1405/09/28")));
        assert_eq!(r[1].head(), ("نسخه بعد", None));
    }

    #[test]
    fn the_shipped_changelog_parses() {
        let r = parse(TEXT);
        assert!(r.iter().any(|x| x.title.starts_with("0.1.0")));
        assert!(r.iter().all(|x| !x.groups.is_empty()), "{r:#?}");
        assert!(
            r.iter()
                .all(|x| x.groups.iter().all(|g| !g.items.is_empty()))
        );
    }
}
