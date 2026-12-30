//! What moved, in two pictures: where it was in the version before, and where it is now. The pictures are
//! `assets/moved/<name>-<before|after>-<light|dark>.webp`, crops of the two versions with a made-up user's days, the
//! thing itself ringed. The changelog asks for one with a line of its own under the item, `<!-- pic: <name> -->`,
//! which GitHub's page hides and an older Shenavar skips. On a release the pictures of the version before go.

use leptos::prelude::*;
use text::changes::page as words;

use crate::icons::{self, Icon};

/// The pictures this version has. A version still to come (the update's window) names others: those stay words.
pub const NAMES: [&str; 12] = [
    "problems", "requests", "reports", "views", "balance", "sums", "ring", "info", "sample", "lab",
    "window", "women",
];

/// The pair called `name`, under the words for each side.
#[component]
pub fn Shots(name: &'static str, from: String, to: String) -> impl IntoView {
    let side = move |side: &'static str, when: &'static str, place: String| {
        view! {
            <figure class=side>
                <figcaption><span class="when">{when}</span>{place}</figcaption>
                <span class="shot">
                    // `loading` before `src`, or all of them are fetched and kept (30 MB): the other theme's, and those
                    // far down the page, wait until they are seen.
                    {["light", "dark"].map(|mode| view! {
                        <img class=mode loading="lazy" decoding="async" src=format!("/assets/moved/{name}-{side}-{mode}.webp") alt="" width="640" height="360"/>
                    })}
                </span>
            </figure>
        }
    };
    view! {
        <div class="shots">
            {side("before", words::BEFORE, from)}
            <Icon d=icons::NEXT/>
            {side("after", words::NOW, to)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_picture_is_there_and_used() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/moved");
        let there: BTreeSet<String> = std::fs::read_dir(dir)
            .expect("assets/moved")
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        let named: BTreeSet<String> = NAMES
            .iter()
            .flat_map(|n| {
                ["before", "after"]
                    .into_iter()
                    .flat_map(move |s| ["light", "dark"].map(|m| format!("{n}-{s}-{m}.webp")))
            })
            .collect();
        assert_eq!(there, named);
        let asked: BTreeSet<String> = crate::changelog::parse(crate::changelog::TEXT)
            .into_iter()
            .flat_map(|r| r.groups)
            .flat_map(|g| g.items)
            .filter_map(|i| i.pic)
            .collect();
        assert_eq!(asked, NAMES.map(String::from).into());
    }
}
