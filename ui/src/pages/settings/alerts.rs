//! «اعلان و صدا»: what Shenavar tells you, and with what sound.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::settings as words;

use super::{Label, SwitchRow, choices, hint, of, save};
use crate::app::{Icon, ctx};
use crate::fields::{Choice, Select};
use crate::{api, format, icons, look};

/// The sound's own «بی‌صدا», beside the sounds' names.
const SILENT: &str = "silent";

#[component]
pub fn Alerts() -> impl IntoView {
    let c = ctx();
    let quiet = of(c, false, |s| s.do_not_disturb);
    let leave = of(c, true, |s| s.notifications);
    let before = of(c, 0, |s| s.notify_before_minutes);
    let decisions = of(c, true, |s| s.notify_decisions);
    let sync_failed = of(c, false, |s| s.notify_sync_failure);
    let own = of(c, true, |s| s.notify_own_birthday);
    let colleagues = of(c, true, |s| s.notify_birthdays);
    let card = of(c, false, |s| s.birthday_popup);
    let ahead = of(c, 7, |s| s.birthday_days_before);
    let sound = of(c, (true, "punch".to_string()), |s| {
        (s.notify_sound, s.sound.clone())
    });
    let volume = of(c, 100, |s| s.sound_volume);
    let own_file = of(c, None, |s| s.custom_sound_name.clone());

    // The device's, or whichever one is set; every one of them once their room was found.
    let sounds = Signal::derive(move || {
        let (_, now) = sound.get();
        let mut out: Vec<Choice> = if c.secret_found.get() {
            look::SOUNDS
                .iter()
                .map(|(id, name, _)| Choice::new(*id, *name))
                .collect()
        } else {
            vec![Choice::new("punch", look::sound_name("punch"))]
        };
        if !out.iter().any(|o| o.value == now) || own_file.get().is_some() {
            let id = if look::SOUNDS.iter().any(|(k, ..)| *k == now) {
                now.clone()
            } else {
                "custom".into()
            };
            if !out.iter().any(|o| o.value == id) {
                out.push(Choice::new(id.clone(), look::sound_name(&id)));
            }
        }
        out.push(Choice::new(SILENT, words::sound::SILENT));
        out
    });
    let set_sound = move |id: String| {
        let (on, now) = sound.get_untracked();
        save(c, async move {
            if id == SILENT {
                return api::set_notify_sound(false).await;
            }
            let mut s = api::set_notify_sound(true).await?;
            if id != now {
                s = api::set_sound(&id).await?;
            }
            if id != now || !on {
                let _ = api::play_sound().await;
            }
            Ok(s)
        });
    };
    let silent = Signal::derive(move || !sound.get().0);
    view! {
        <div class="set-col">
            <div class="grp">
                <SwitchRow text=words::alerts::DO_NOT_DISTURB hint=hint(words::alerts::DO_NOT_DISTURB_NOTE) on=quiet
                    set=move |on: bool| crate::profile::set_do_not_disturb(c, on)/>
            </div>
            <section>
                <h2 class="cap">{words::alerts::LEAVE}</h2>
                <div class="grp">
                    <SwitchRow text=words::alerts::LEAVE_LABEL hint=hint(words::alerts::LEAVE_NOTE) on=leave
                        set=move |on: bool| save(c, async move { api::set_notifications(on).await })/>
                    <div class="row">
                        <Label text=words::alerts::BEFORE/>
                        <Select id="notify-before" label=words::alerts::BEFORE width="130px"
                            options=choices(&[0, 5, 10, 15, 30, 60], |m| if m == 0 { words::alerts::OFF.to_string() } else { words::alerts::minutes_before(format::num(m)) })
                            value=Signal::derive(move || before.get().to_string())
                            on_change=Callback::new(move |v: String| if let Ok(m) = v.parse::<u32>() {
                                let failed = sync_failed.get_untracked();
                                save(c, async move { api::set_notify_options(m, failed).await });
                            })/>
                    </div>
                </div>
            </section>
            <section>
                <h2 class="cap">{words::alerts::REQUESTS}</h2>
                <div class="grp">
                    <SwitchRow text=words::alerts::DECISIONS on=decisions
                        set=move |on: bool| save(c, async move { api::set_notify_decisions(on).await })/>
                    <SwitchRow text=words::alerts::SYNC_FAILED hint=hint(words::alerts::SYNC_FAILED_NOTE) on=sync_failed
                        set=move |on: bool| {
                            let m = before.get_untracked();
                            save(c, async move { api::set_notify_options(m, on).await });
                        }/>
                </div>
            </section>
        </div>
        <div class="set-col">
            <section>
                <h2 class="cap">{words::alerts::BIRTHDAY}</h2>
                <div class="grp">
                    <SwitchRow text=words::alerts::OWN_BIRTHDAY hint=hint(words::alerts::OWN_BIRTHDAY_NOTE) on=own
                        set=move |on: bool| {
                            let d = ahead.get_untracked();
                            save(c, async move { api::set_birthday_options(d, on).await });
                        }/>
                    <SwitchRow text=words::alerts::COLLEAGUES hint=hint(words::alerts::COLLEAGUES_NOTE) on=colleagues
                        set=move |on: bool| save(c, async move { api::set_notify_birthdays(on).await })/>
                    <SwitchRow text=words::alerts::CARD hint=hint(words::alerts::CARD_NOTE) on=card
                        set=move |on: bool| save(c, async move { api::set_birthday_popup(on).await })/>
                    <div class="row" class:off=move || !colleagues.get()>
                        <Label text=words::alerts::AHEAD/>
                        <Select id="birthday-lead" label=words::alerts::AHEAD width="130px"
                            disabled=Signal::derive(move || !colleagues.get())
                            options=choices(&[0, 1, 2, 3, 7, 14], |d| match d {
                                0 => words::alerts::SAME_DAY.to_string(),
                                1 => words::alerts::ONE_DAY.to_string(),
                                7 => words::alerts::ONE_WEEK.to_string(),
                                14 => words::alerts::TWO_WEEKS.to_string(),
                                d => words::alerts::days_before(format::num(d)),
                            })
                            value=Signal::derive(move || ahead.get().to_string())
                            on_change=Callback::new(move |v: String| if let Ok(d) = v.parse::<u32>() {
                                let on = own.get_untracked();
                                save(c, async move { api::set_birthday_options(d, on).await });
                            })/>
                    </div>
                </div>
            </section>
            <section>
                <h2 class="cap">{words::sound::TITLE}</h2>
                <div class="grp">
                    <div class="row">
                        <Label text=words::sound::ALERTS hint=hint(words::sound::NOTE)/>
                        <span class="acts">
                            <Select id="alert-sound" label=words::sound::ALERTS width="120px" options=sounds
                                value=Signal::derive(move || { let (on, id) = sound.get(); if on { id } else { SILENT.into() } })
                                on_change=Callback::new(set_sound)/>
                            <button class="btn" type="button" disabled=move || silent.get()
                                on:click=move |_| spawn_local(async { let _ = api::play_sound().await; })>{words::sound::PLAY}</button>
                        </span>
                    </div>
                    <div class="row" class:off=move || silent.get()>
                        <Label text=words::sound::VOLUME/>
                        <span class="seg" role="group" aria-label=words::sound::VOLUME>
                            {[(40u8, words::sound::LOW), (70, words::sound::MEDIUM), (100, words::sound::HIGH)].into_iter().map(|(v, label)| view! {
                                <button type="button" disabled=move || silent.get() aria-pressed=move || (volume.get() == v).to_string()
                                    on:click=move |_| save(c, async move {
                                        let s = api::set_sound_volume(v).await?;
                                        let _ = api::play_sound().await;
                                        Ok(s)
                                    })>{label}</button>
                            }).collect_view()}
                        </span>
                    </div>
                    // Found first, as ever (`secret`).
                    <Show when=move || c.secret_found.get()>
                        <button class="row row-btn" type="button" on:click=move |_| crate::secret::open()>
                            <Label text=words::sound::OTHERS hint=hint(words::sound::OTHERS_NOTE)/>
                            <Icon d=icons::NEXT/>
                        </button>
                    </Show>
                </div>
            </section>
        </div>
    }
}
