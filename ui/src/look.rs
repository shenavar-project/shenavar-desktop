//! The names the app's look gives things: the skins are in `app::SKINS`, the notification
//! sound's names here, shared by Settings and the secret room.

/// The built-in sounds as config.toml names them, with their Persian name and a line about each.
pub const SOUNDS: [(&str, &str, &str); 6] = [
    ("punch", "کارت‌زنی", "ساعت کارت‌زنی قدیمی؛ صدای همیشگی شناور"),
    (
        "coin",
        "سکه",
        "سه نت تند و روشن، مثل جمع کردن سکه در بازی‌های قدیمی",
    ),
    (
        "alert",
        "هشدار!",
        "یک ضربه تیز و ناگهانی؛ انگار کسی پیدایت کرد",
    ),
    (
        "secret",
        "کشف راز",
        "نت‌هایی که بالا می‌روند؛ انگار دری مخفی باز شد",
    ),
    (
        "powerup",
        "پاورآپ",
        "صدایی که بالا می‌رود و می‌لرزد؛ قدرت گرفتی",
    ),
    ("lotus", "نیلوفر", "زنگی نرم و آرام، مثل کالیمبا"),
];

/// The Persian name of sound `id`: a built-in one's, or «فایل خودت» for the user's own.
pub fn sound_name(id: &str) -> &'static str {
    SOUNDS
        .iter()
        .find(|(k, ..)| *k == id)
        .map_or("فایل خودت", |(_, name, _)| name)
}
