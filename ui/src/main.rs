fn main() {
    console_error_panic_hook::set_once();
    ui::app::apply_saved_theme();
    ui::app::apply_saved_skin();
    ui::app::apply_saved_shape();
    ui::app::watch_system_mode();
    if let Some(splash) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("splash"))
    {
        splash.remove();
    }
    // The widget is the same page in a small window (`reminder::toggle_widget`): it mounts the
    // compact view instead of the app around it.
    if ui::api::window_label() == "widget" {
        leptos::mount::mount_to_body(ui::widget::Widget);
    } else {
        leptos::mount::mount_to_body(ui::app::App);
    }
}
