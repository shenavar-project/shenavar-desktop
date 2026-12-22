//! The names the app's look gives things: the skins are in `app::SKINS`, the notification
//! sound's names here, shared by Settings and the secret room.
use text::look as words;

/// The built-in sounds as config.toml names them, with their Persian name and a line about each.
pub const SOUNDS: [(&str, &str, &str); 6] = [
    (
        "punch",
        text::settings::sound::PUNCH,
        words::sound::PUNCH_NOTE,
    ),
    ("coin", words::sound::COIN, words::sound::COIN_NOTE),
    ("alert", words::sound::ALERT, words::sound::ALERT_NOTE),
    ("secret", words::sound::SECRET, words::sound::SECRET_NOTE),
    ("powerup", words::sound::POWERUP, words::sound::POWERUP_NOTE),
    ("lotus", words::sound::LOTUS, words::sound::LOTUS_NOTE),
];

/// The Persian name of sound `id`: a built-in one's, or «فایل خودت» for the user's own.
pub fn sound_name(id: &str) -> &'static str {
    SOUNDS
        .iter()
        .find(|(k, ..)| *k == id)
        .map_or(words::sound::OWN_FILE, |(_, name, _)| name)
}
