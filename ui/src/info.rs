//! The «i» button in every screen's toolbar: a short note on what the screen is for and how its
//! numbers and controls work in Shenavar. A popover (HIG › Popovers: small, one at a time, closes
//! on an outside press or Esc), also opened by F1, the platform's help key.
//!
//! The text is written from the rules in `CLAUDE.md` and from what the screens really show, and
//! stays short (HIG › Offering help: tied to the task at hand, no lessons on standard controls);
//! the long version is Help. A dot on the button says "not read yet" for that screen, and goes
//! once the note has been opened.

use leptos::prelude::*;
use leptos_router::components::A;
use wasm_bindgen::JsCast;

use crate::app::Icon;
use crate::fields::on_outside_press;

const ICON_INFO: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.6 9a2.4 2.4 0 1 1 3.93 1.85c-.86.72-1.53 1.24-1.53 2.15M12 16.5h.01";

/// What one screen's note says.
#[derive(PartialEq, Eq)]
pub struct Info {
    /// Remembers that the note was read.
    pub key: &'static str,
    pub title: &'static str,
    pub lead: &'static str,
    /// A short heading and a sentence or two each.
    pub points: &'static [(&'static str, &'static str)],
    /// Keys that work on this screen, and what they do.
    pub keys: &'static [(&'static str, &'static str)],
    /// «بیشتر در راهنما» is offered where Help has more to say.
    pub help: bool,
}

static TODAY: Info = Info {
    key: "today",
    title: "امروز",
    lead: "ساعت رفتن و کارکرد امروزت، تا همین حالا.",
    points: &[
        (
            "ساعت رفتن",
            "زودترین ساعتی که می‌توانی بروی و کسری نداشته باشی: ساعت ورود + ۹ ساعت. پیش از ۱۶:۰۰ هم نمی‌شود رفت.",
        ),
        (
            "ساعت ثابت",
            "کسری در ساعت ثابت (به‌طور پیش‌فرض ۱۰ تا ۱۶) دو برابر حساب می‌شود؛ دیر آمدنت ساعت رفتن را عقب می‌برد.",
        ),
        (
            "ترددت نیامده؟",
            "ترددهای دستگاه با تأخیر به سامانه می‌رسند. تا آن موقع ورود و خروجت را خودت یادداشت کن؛ فقط روی همین رایانه می‌ماند.",
        ),
    ],
    keys: &[],
    help: true,
};

static CALENDAR: Info = Info {
    key: "calendar",
    title: "تقویم",
    lead: "همه‌ی روزهای دوره، یک‌جا. روی یک روز بزن تا جزئیاتش کنار تقویم باز شود.",
    points: &[
        (
            "جزئیات روز",
            "ترددها، مرخصی‌ها و فرمول حساب: کارکرد، ورودِ دیر و خروجِ زود. هر عددی که می‌بینی از همین‌ها درآمده.",
        ),
        (
            "راهنمای رنگ‌ها",
            "زیر تقویم است. تعطیلی با نقطه و نامش از روزهای دیگرِ تعطیل جدا می‌شود.",
        ),
        (
            "ردیفی یا جدولی",
            "دکمه‌ی بالای تقویم روزها را جدولی مثل اکسل می‌چیند: سرستون‌ها، جستجو و صافی وضعیت. انتخابت در همین رایانه می‌ماند.",
        ),
        (
            "ثبت سریع",
            "دکمه‌ی آبی ساعت‌های جاافتاده‌ی دوره را پیشنهاد می‌دهد. هر کدام را می‌بینی و ویرایش می‌کنی؛ فقط با تأیید خودت می‌رود.",
        ),
    ],
    keys: &[(
        "← →  ↑ ↓",
        "روی مرز تقویم و جزئیات، پهنای جزئیات را عوض می‌کنند",
    )],
    help: true,
};

static ISSUES: Info = Info {
    key: "issues",
    title: "مشکلات",
    lead: "هرچه در این دوره درست نیست و باید درستش کنی.",
    points: &[
        (
            "چه چیزهایی؟",
            "ورود یا خروج جاافتاده، روز بدون تردد، مرخصی نامعتبر، درخواست ردشده و دورکاری ثبت‌نشده در سامانه.",
        ),
        (
            "حدس نمی‌زنیم",
            "شناور تردد جاافتاده را خودش نمی‌گذارد. هر مشکل دکمه‌ای دارد که درخواستش را آماده می‌کند و فقط با تأیید تو می‌رود.",
        ),
        (
            "روز بدون تردد",
            "مثل سامانه، کل روز (۹ ساعت) کسری حساب می‌شود، تا ترددش را بفرستی یا مرخصی بگیری.",
        ),
        (
            "مرخصی می‌خواهد",
            "ورود بعد از ۱۰:۰۰، و بیرون رفتن بیش از ۵ دقیقه در ساعت شناور.",
        ),
    ],
    keys: &[],
    help: true,
};

static BALANCE: Info = Info {
    key: "balance",
    title: "تراز",
    lead: "جمع کسری و اضافه‌کار دوره. اضافه‌کار کسری همان دوره را جبران می‌کند.",
    points: &[
        ("علامت", "منفی یعنی کسری، مثبت یعنی اضافه‌کار."),
        (
            "روز ناقص",
            "روزی که ورود یا خروجش جا افتاده، تا درست شود فقط با جفت‌های کاملش در تراز است؛ ترددی که جفت ندارد چیزی اضافه نمی‌کند. در «مشکلات» درستش کن.",
        ),
        (
            "میانگین ورود و خروج",
            "فقط روی روزهای کامل حساب می‌شود، همان‌طور که در اکسل می‌آید.",
        ),
        (
            "دوره",
            "با فلش‌ها دوره عوض می‌شود. پیش‌فرض ماه شمسی است؛ در تنظیمات می‌شود دوره‌ی سامانه (۲۱ تا ۲۰) را برداشت.",
        ),
    ],
    keys: &[],
    help: true,
};

static REPORTS: Info = Info {
    key: "reports",
    title: "گزارش‌ها و اکسل",
    lead: "اکسل دوره‌ات، گزارش خود سامانه، و ورود ساعت‌ها از یک فایل اکسل.",
    points: &[
        (
            "خروجی اکسل",
            "بازه و برگه‌ها را انتخاب کن. پیش از ذخیره می‌پرسد فایل کجا برود.",
        ),
        (
            "گزارش سامانه",
            "همان چاپ «کارکرد دوره‌ای» سامانه (PDF یا Word). فقط برای دوره‌های خود سامانه است، ۲۱ تا ۲۰.",
        ),
        (
            "ورود از اکسل",
            "ستون‌ها را به فیلدها وصل می‌کنی، پیش‌نمایش را می‌بینی و ردیف‌ها را یادداشت می‌کنی یا به‌صورت درخواست می‌فرستی. بدون تأیید تو چیزی نمی‌رود.",
        ),
        (
            "ردیف کنار گذاشته",
            "ردیفی که نمی‌شود یادداشت یا ارسالش کرد، با دلیلش کنار گذاشته می‌شود.",
        ),
    ],
    keys: &[],
    help: false,
};

static REQUESTS: Info = Info {
    key: "requests",
    title: "درخواست‌ها",
    lead: "ورود و خروج دستی، مرخصی و مجوز اضافه‌کار را از همین‌جا به سامانه بفرست.",
    points: &[
        (
            "پیش از ارسال",
            "درخواست را همان‌طور که می‌رود می‌بینی و تأیید می‌کنی. بعد، منتظر تأیید سرپرست می‌ماند.",
        ),
        (
            "مرخصی روزانه",
            "نوعش را از «نوع مرخصی» انتخاب کن. استحقاقی هر روز ۹ ساعت از سهمیه کم می‌کند؛ استعلاجی و بدون حقوق نه.",
        ),
        (
            "صف ارسال",
            "«افزودن به صف» درخواست را نگه می‌دارد تا چند درخواست را با هم بفرستی.",
        ),
        (
            "ویرایش و حذف",
            "درخواست در انتظار را از فهرست درخواست‌ها ویرایش یا حذف کن؛ در سامانه جدید، مرخصی و ماموریت همان‌جا به‌روز می‌شوند.",
        ),
    ],
    keys: &[],
    help: true,
};

static SETTINGS: Info = Info {
    key: "settings",
    title: "تنظیمات",
    lead: "حساب، دوره، قوانین حساب، اعلان‌ها، ظاهر برنامه و چند چیز آزمایشی.",
    points: &[
        (
            "قوانین",
            "ساعت‌ها و حدها را می‌شود عوض کرد. فقط آنچه فرق دارد ذخیره می‌شود و هر مورد «بازگشت به پیش‌فرض» دارد.",
        ),
        (
            "ذخیره",
            "بیشتر تنظیم‌ها همان لحظه ذخیره می‌شوند. «قوانین» با نوار پایین ذخیره می‌شود، چون ساعت‌هایش با هم سنجیده می‌شوند.",
        ),
        (
            "رمز",
            "فقط در مخزن کلید سیستم می‌ماند؛ در تنظیمات، لاگ و گزارش مشکل نیست.",
        ),
        (
            "به‌روزرسانی",
            "در «حساب و همگام‌سازی»، زیر نسخه: «بررسی به‌روزرسانی»، و اگر نسخه تازه آمده باشد «دانلود و نصب». شناور بعد از نصب دوباره باز می‌شود.",
        ),
    ],
    keys: &[("Ctrl ,   ⌘ ,", "تنظیمات را از هر صفحه باز می‌کند")],
    help: false,
};

static HELP: Info = Info {
    key: "help",
    title: "راهنما",
    lead: "قانون‌های حساب، مثال‌ها و پرسش‌های پرتکرار.",
    points: &[
        (
            "امتحان کن",
            "ورود و خروج، بیرون رفتن وسط روز، مرخصی ساعتی یا روزانه را خودت بچین و ببین روز چه می‌شود و در «مشکلات» چه می‌آورد. این‌جا چیزی ذخیره یا فرستاده نمی‌شود.",
        ),
        (
            "نشانه‌ها",
            "دکمه‌های تقویم، درخواست‌ها، مشکلات، اکسل، تراز، ثبت سریع و همگام‌سازی هر کدام یک کار را می‌کنند؛ فهرست کاملشان در راهنماست.",
        ),
    ],
    keys: &[],
    help: false,
};

static ABOUT: Info = Info {
    key: "about",
    title: "درباره",
    lead: "شناور همراه ساعت کار توست؛ داده‌هایش از سامانه می‌آید و روی همین رایانه می‌ماند.",
    points: &[
        (
            "فقط با تأیید تو",
            "شناور خودش هیچ تردد یا درخواستی نمی‌فرستد. هر درخواست فقط از پنجره‌ی تأیید می‌رود.",
        ),
        (
            "به‌روزرسانی",
            "شناور هر چند ساعت یک بار سر می‌زند که نسخه‌ی تازه‌ای آمده یا نه. اگر آمده باشد، پایین پنجره خبر می‌دهد و فقط با «به‌روزرسانی» تو نصبش می‌کند.",
        ),
    ],
    keys: &[],
    help: false,
};

static CHANGES: Info = Info {
    key: "changes",
    title: "تغییرات",
    lead: "هر نسخه چه چیز تازه‌ای دارد.",
    points: &[],
    keys: &[],
    help: false,
};

/// The login screen has no toolbar; it shows the same button.
pub static SETUP: Info = Info {
    key: "setup",
    title: "اتصال به سامانه",
    lead: "شناور با شماره پرسنلی و رمزت از سامانه می‌خواند.",
    points: &[
        (
            "رمز کجا می‌رود؟",
            "فقط به نشانی‌ای که همین‌جا می‌نویسی، و در مخزن کلید سیستم می‌ماند. جای دیگری ذخیره نمی‌شود.",
        ),
        (
            "نوع سامانه",
            "خودش از روی نشانی شناخته می‌شود؛ چیزی برای انتخاب نیست.",
        ),
        (
            "بیرون از اداره",
            "سامانه فقط از شبکه اداره در دسترس است. بیرون هم داده‌های آخرین همگام‌سازی را می‌بینی.",
        ),
    ],
    keys: &[],
    help: false,
};

/// The note for the screen at `path`, if it has one.
pub fn for_path(path: &str) -> Option<&'static Info> {
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    Some(match first {
        "" => &TODAY,
        "month" | "day" => &CALENDAR,
        "issues" => &ISSUES,
        "balance" => &BALANCE,
        "reports" => &REPORTS,
        "requests" | "leaves" => &REQUESTS,
        "settings" => &SETTINGS,
        "help" => &HELP,
        "about" => &ABOUT,
        "changes" => &CHANGES,
        "setup" => &SETUP,
        _ => return None,
    })
}

const SEEN: &str = "info-seen";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn seen(key: &str) -> bool {
    storage()
        .and_then(|s| s.get_item(SEEN).ok().flatten())
        .is_some_and(|v| v.split(',').any(|k| k == key))
}

fn mark_seen(key: &str) {
    if let Some(s) = storage() {
        let mut all = s.get_item(SEEN).ok().flatten().unwrap_or_default();
        if !all.split(',').any(|k| k == key) {
            if !all.is_empty() {
                all.push(',');
            }
            all.push_str(key);
            let _ = s.set_item(SEEN, &all);
        }
    }
}

/// The button and its popover. `fixed` shows one screen's note whatever the route (the login
/// screen, which has no route-keyed toolbar); otherwise the route decides.
#[component]
pub fn InfoButton(#[prop(optional)] fixed: Option<&'static Info>) -> impl IntoView {
    let location = leptos_router::hooks::use_location();
    let info = Memo::new(move |_| fixed.or_else(|| for_path(&location.pathname.get())));
    let open = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let unread = RwSignal::new(false);
    let root = NodeRef::<leptos::html::Span>::new();

    let close = move || {
        if !open.get_untracked() || leaving.get_untracked() {
            return;
        }
        leaving.set(true);
        set_timeout(
            move || {
                open.set(false);
                leaving.set(false);
            },
            std::time::Duration::from_millis(130),
        );
    };
    let show = move || {
        if open.get_untracked() {
            return;
        }
        if let Some(i) = info.get_untracked() {
            mark_seen(i.key);
            unread.set(false);
        }
        // F1 from a scrolled page: the toolbar (and the note under it) is out of view, so bring
        // it back first.
        if let Some(r) = root.get_untracked()
            && r.get_bounding_client_rect().top() < 0.0
        {
            r.scroll_into_view();
        }
        leaving.set(false);
        open.set(true);
    };
    let toggle = move || {
        if open.get_untracked() {
            close()
        } else {
            show()
        }
    };

    // The right-click menu's «درباره‌ی این صفحه».
    let asked = crate::app::ctx().info_ask;
    Effect::watch(move || asked.get(), move |_, _, _| show(), false);
    // Whether this screen's note was read before.
    Effect::new(move |_| {
        unread.set(info.get().is_some_and(|i| !seen(i.key)));
    });
    // Another screen closes it.
    if fixed.is_none() {
        Effect::new(move |_| {
            location.pathname.track();
            open.set(false);
            leaving.set(false);
        });
    }
    on_outside_press(root, move || open.get_untracked(), close);
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        match e.key().as_str() {
            "F1" if info.get_untracked().is_some() => {
                e.prevent_default();
                toggle();
            }
            "Escape" if open.get_untracked() => {
                // Only when focus isn't in something that closes on its own Esc first.
                let in_list = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|el| el.closest("[role=combobox]").ok().flatten().is_some());
                if !in_list {
                    close();
                }
            }
            _ => {}
        }
    });
    on_cleanup(move || keys.remove());

    move || {
        info.get().map(|i| {
            view! {
                <span class="pginfo" node_ref=root class:open=move || open.get() && !leaving.get()>
                    <button class="tbb info-btn" type="button" aria-haspopup="dialog"
                        aria-expanded=move || open.get().to_string()
                        aria-label=move || if unread.get() {
                            format!("درباره‌ی {} (یادداشت تازه)", i.title)
                        } else {
                            format!("درباره‌ی {}", i.title)
                        }
                        title="درباره‌ی این صفحه (F1)"
                        on:click=move |_| toggle()>
                        <Icon d=ICON_INFO/>
                        <Show when=move || unread.get()><span class="info-dot" aria-hidden="true"></span></Show>
                    </button>
                    <Show when=move || open.get()>
                        <div class="info-pop glass" class:leaving=move || leaving.get()
                            role="dialog" aria-label=format!("درباره‌ی {}", i.title)>
                            <div class="info-head">
                                <span class="info-badge" aria-hidden="true"><Icon d=ICON_INFO/></span>
                                <h2 class="info-title">{i.title}</h2>
                            </div>
                            <p class="info-lead">{i.lead}</p>
                            <ul class="info-list">
                                {i.points.iter().enumerate().map(|(n, (h, t))| view! {
                                    <li style=format!("--i: {n}")><b>{*h}</b><span>{*t}</span></li>
                                }).collect_view()}
                            </ul>
                            {(!i.keys.is_empty()).then(|| view! {
                                <div class="info-keys">
                                    {i.keys.iter().map(|(k, t)| view! {
                                        <span><kbd class="ltr">{*k}</kbd>{*t}</span>
                                    }).collect_view()}
                                </div>
                            })}
                            <div class="info-foot">
                                <span class="sub"><kbd class="ltr">"F1"</kbd>"این یادداشت را باز و بسته می‌کند"</span>
                                {i.help.then(|| view! {
                                    <A href="/help" attr:class="info-more">"بیشتر در راهنما"</A>
                                })}
                            </div>
                        </div>
                    </Show>
                </span>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::for_path;

    #[test]
    fn every_screen_has_a_note_and_the_calendar_covers_its_days() {
        for p in [
            "/",
            "/month",
            "/month/1405/08",
            "/day/1405/08/26",
            "/issues",
            "/balance",
            "/balance/1405/8",
            "/reports",
            "/requests",
            "/leaves",
            "/settings",
            "/help",
            "/about",
            "/changes",
            "/setup",
        ] {
            assert!(for_path(p).is_some(), "{p}");
        }
        assert_eq!(for_path("/day/1405/08/26").map(|i| i.key), Some("calendar"));
        assert!(for_path("/nowhere").is_none());
    }

    #[test]
    fn notes_stay_short() {
        // HIG › Offering help: brief. A note is read in a popover, not a page.
        for p in [
            "/",
            "/month",
            "/issues",
            "/balance",
            "/reports",
            "/requests",
            "/settings",
            "/help",
            "/about",
            "/changes",
            "/setup",
        ] {
            let i = for_path(p).expect("note");
            assert!(i.points.len() <= 4, "{p}");
            let words: usize = i.lead.split_whitespace().count()
                + i.points
                    .iter()
                    .map(|(h, t)| h.split_whitespace().count() + t.split_whitespace().count())
                    .sum::<usize>();
            assert!(words <= 95, "{p}: {words} words");
        }
    }
}
