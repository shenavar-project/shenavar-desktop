//! The window and the tray keep no Persian in their string literals: a text goes into the core's
//! catalog (`core/text/*.toml`, the `text` crate), so every text stays in one place to read and
//! reword. Comments and tests are left alone. The core's own crates have the same guard
//! (`core/crates/text-gen/tests/no_persian.rs`).

use std::path::Path;

/// Names of months and weekdays, beside the digits: how a date is written, not a text.
const DATES: &[&str] = &[
    "فروردین",
    "اردیبهشت",
    "خرداد",
    "تیر",
    "مرداد",
    "شهریور",
    "مهر",
    "آبان",
    "آذر",
    "دی",
    "بهمن",
    "اسفند",
    "شنبه",
    "یکشنبه",
    "دوشنبه",
    "سه‌شنبه",
    "چهارشنبه",
    "پنجشنبه",
    "جمعه",
];

#[test]
fn the_app_keeps_no_persian_literals() {
    let found = text_gen::scan::left_in(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
        &[
            "ui/src",
            "app/src",
            "crates/sound/src",
            "crates/webshot/src",
        ],
        &[("ui/src/format.rs", DATES), ("app/src/reminder.rs", DATES)],
    );
    assert!(
        found.is_empty(),
        "Persian text in the code; put it in core/text/*.toml:\n{}",
        found.join("\n")
    );
}
