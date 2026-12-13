//! `CHANGELOG.md`, built into the app and read for the «تغییرات» screen. Only the shapes the
//! file uses: `## <version> — <date>`, `### <group>`, `- <item>`, plain lines (a note under a
//! version) and an HTML comment for maintainers, which is skipped.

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
    pub items: Vec<String>,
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
                group.items.push(item.trim().to_owned());
            }
        } else if line.starts_with("  ") && !line.trim().is_empty() {
            // A wrapped item.
            if let Some(last) = release.groups.last_mut().and_then(|g| g.items.last_mut()) {
                last.push(' ');
                last.push_str(line.trim());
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
        let text = "# title\n<!--\n## not a version\n-->\n\n## 0.2.0 — 1405/08/01\n\nA note\non two lines.\n\n### تازه‌ها\n- one\n- two\n  wrapped\n### رفع اشکال\n- three\n\n## 0.1.0\n### تازه‌ها\n- first\n";
        let r = parse(text);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "0.2.0 — 1405/08/01");
        assert_eq!(r[0].note.as_deref(), Some("A note on two lines."));
        assert_eq!(r[0].groups[0].items, ["one", "two wrapped"]);
        assert_eq!(r[0].groups[1].title, "رفع اشکال");
        assert_eq!(r[1].groups[0].items, ["first"]);
        assert_eq!(r[1].note, None);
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
