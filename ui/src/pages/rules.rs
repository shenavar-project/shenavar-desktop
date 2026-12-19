//! Settings → «قوانین»: every rule of the day formula, over `policy.toml` (`api::rules`). The
//! rules are edited as one draft and saved together, since their times are checked against each
//! other (the window, floating and core hours in order); a changed rule shows its default and
//! goes back to it. Only what differs from `policy.toml` is stored (`config.toml [policy]`).

use domain::{Minutes, Weekday};
use dto::{RuleSetDto, RulesDto};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::ctx;
use crate::fields::{ClockInput, NumberInput, Switch};
use crate::format::{self, clock, latin, span, weekday_name};
use crate::noted::parse_clock;

const WEEK: [Weekday; 7] = [
    Weekday::Saturday,
    Weekday::Sunday,
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

const NO_LIMIT: (Minutes, Minutes) = (Minutes(0), Minutes(24 * 60));

/// The draft: what each field shows, read back into a `RuleSetDto` on save.
#[derive(Clone, Copy)]
struct Draft {
    required: RwSignal<String>,
    float_start: RwSignal<String>,
    core_start: RwSignal<String>,
    core_end: RwSignal<String>,
    float_end: RwSignal<String>,
    gap_free: RwSignal<String>,
    window: RwSignal<bool>,
    count_from: RwSignal<String>,
    count_until: RwSignal<String>,
    daily_leave: RwSignal<String>,
    evening: RwSignal<bool>,
    core_double: RwSignal<bool>,
    fixed_double: RwSignal<bool>,
    no_punches: RwSignal<bool>,
    women: RwSignal<String>,
    sick: RwSignal<String>,
    hourly_max: RwSignal<String>,
    late_absent: RwSignal<bool>,
    gap_leave: RwSignal<bool>,
    work_days: RwSignal<Vec<Weekday>>,
}

impl Draft {
    fn new() -> Draft {
        Draft {
            required: RwSignal::new(String::new()),
            float_start: RwSignal::new(String::new()),
            core_start: RwSignal::new(String::new()),
            core_end: RwSignal::new(String::new()),
            float_end: RwSignal::new(String::new()),
            gap_free: RwSignal::new(String::new()),
            window: RwSignal::new(true),
            count_from: RwSignal::new(String::new()),
            count_until: RwSignal::new(String::new()),
            daily_leave: RwSignal::new(String::new()),
            evening: RwSignal::new(true),
            core_double: RwSignal::new(true),
            fixed_double: RwSignal::new(false),
            no_punches: RwSignal::new(true),
            women: RwSignal::new(String::new()),
            sick: RwSignal::new(String::new()),
            hourly_max: RwSignal::new(String::new()),
            late_absent: RwSignal::new(true),
            gap_leave: RwSignal::new(true),
            work_days: RwSignal::new(Vec::new()),
        }
    }

    fn fill(self, r: &RuleSetDto) {
        self.required.set(clock(r.required));
        self.float_start.set(clock(r.float_start));
        self.core_start.set(clock(r.core_start));
        self.core_end.set(clock(r.core_end));
        self.float_end.set(clock(r.float_end));
        self.gap_free.set(clock(r.gap_free));
        let limited = (r.count_from, r.count_until) != NO_LIMIT;
        self.window.set(limited);
        // A window turned off shows the defaults to turn it back on with.
        self.count_from.set(clock(if limited {
            r.count_from
        } else {
            Minutes::hm(7, 30)
        }));
        self.count_until.set(clock(if limited {
            r.count_until
        } else {
            Minutes::hm(20, 0)
        }));
        self.daily_leave.set(clock(r.daily_leave));
        self.evening.set(r.evening_leave_enabled);
        self.core_double.set(r.core_double);
        self.fixed_double.set(r.fixed_shortage_double);
        self.no_punches.set(r.no_punches_deficit);
        self.women.set(format::num(r.women_days_per_period));
        self.sick.set(format::num(r.sick_days_per_year));
        self.hourly_max.set(clock(r.hourly_leave_max));
        self.late_absent.set(r.late_entry_absent);
        self.gap_leave.set(r.gap_needs_leave);
        self.work_days.set(r.work_days.clone());
    }

    /// The draft as rules, or what to fix first.
    fn read(self) -> Result<RuleSetDto, String> {
        let time = |s: RwSignal<String>, what: &str| {
            parse_clock(&s.get())
                .map(Minutes)
                .ok_or_else(|| format!("{what} را مثل ۰۸:۰۰ بنویس"))
        };
        let count = |s: RwSignal<String>, what: &str| {
            latin(&s.get())
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("{what} را با عدد بنویس"))
        };
        let (count_from, count_until) = if self.window.get() {
            (
                time(self.count_from, "شروع حساب")?,
                time(self.count_until, "پایان حساب")?,
            )
        } else {
            NO_LIMIT
        };
        Ok(RuleSetDto {
            required: time(self.required, "کارکرد لازم")?,
            work_days: WEEK
                .into_iter()
                .filter(|d| self.work_days.get().contains(d))
                .collect(),
            float_start: time(self.float_start, "شروع شناور")?,
            core_start: time(self.core_start, "شروع ساعت ثابت")?,
            core_end: time(self.core_end, "پایان ساعت ثابت")?,
            float_end: time(self.float_end, "پایان شناور")?,
            count_from,
            count_until,
            evening_leave_enabled: self.evening.get(),
            daily_leave: time(self.daily_leave, "هزینه مرخصی روزانه")?,
            no_punches_deficit: self.no_punches.get(),
            women_days_per_period: count(self.women, "استعلاجی خانم‌ها")?,
            sick_days_per_year: count(self.sick, "روز استعلاجی")?,
            core_double: self.core_double.get(),
            fixed_shortage_double: self.fixed_double.get(),
            gap_free: time(self.gap_free, "فاصله بخشوده‌شده")?,
            hourly_leave_max: time(self.hourly_max, "سقف مرخصی ساعتی")?,
            late_entry_absent: self.late_absent.get(),
            gap_needs_leave: self.gap_leave.get(),
        })
    }
}

/// The «قوانین» tab.
#[component]
pub fn RulesTab() -> impl IntoView {
    let c = ctx();
    let loaded = RwSignal::new(None::<Result<RulesDto, dto::ErrorDto>>);
    let draft = Draft::new();
    let error = RwSignal::new(None::<String>);
    // Bumped on each refused save, so the bar shakes again.
    let shake = RwSignal::new(0u32);
    let saving = RwSignal::new(false);
    let saved_note = RwSignal::new(false);
    spawn_local(async move {
        let r = api::rules().await;
        if let Ok(d) = &r {
            draft.fill(&d.rules);
        }
        loaded.try_set(Some(r));
    });

    let defaults = move || loaded.get().and_then(Result::ok).map(|d| d.defaults);
    let current = move || loaded.get().and_then(Result::ok).map(|d| d.rules);
    let dirty = move || match (draft.read(), current()) {
        (Ok(d), Some(c)) => d != c,
        (Err(_), _) => true,
        _ => false,
    };
    let changed_count = move || {
        let (Some(c), Some(d)) = (current(), defaults()) else {
            return 0;
        };
        [
            c.required != d.required,
            c.work_days != d.work_days,
            c.float_start != d.float_start,
            c.core_start != d.core_start,
            c.core_end != d.core_end,
            c.float_end != d.float_end,
            (c.count_from, c.count_until) != (d.count_from, d.count_until),
            c.evening_leave_enabled != d.evening_leave_enabled,
            c.daily_leave != d.daily_leave,
            c.no_punches_deficit != d.no_punches_deficit,
            c.women_days_per_period != d.women_days_per_period,
            c.sick_days_per_year != d.sick_days_per_year,
            c.core_double != d.core_double,
            c.fixed_shortage_double != d.fixed_shortage_double,
            c.gap_free != d.gap_free,
            c.hourly_leave_max != d.hourly_leave_max,
            c.late_entry_absent != d.late_entry_absent,
            c.gap_needs_leave != d.gap_needs_leave,
        ]
        .into_iter()
        .filter(|x| *x)
        .count()
    };

    let save = move |_| {
        let rules = match draft.read() {
            Ok(r) => r,
            Err(e) => {
                error.set(Some(e));
                shake.update(|n| *n += 1);
                return;
            }
        };
        saving.set(true);
        spawn_local(async move {
            match api::set_rules(&rules).await {
                Ok(d) => {
                    draft.fill(&d.rules);
                    loaded.try_set(Some(Ok(d)));
                    error.try_set(None);
                    saved_note.try_set(true);
                    c.refresh();
                }
                Err(e) => {
                    error.try_set(Some(if e.message.is_empty() {
                        api::error_text(&e)
                    } else {
                        e.message
                    }));
                    shake.try_update(|n| *n += 1);
                }
            }
            saving.try_set(false);
        });
    };
    let undo = move |_| {
        if let Some(r) = current() {
            draft.fill(&r);
        }
        error.set(None);
    };
    let all_defaults = move |_| {
        if let Some(d) = defaults() {
            draft.fill(&d);
        }
        error.set(None);
    };

    // A clock-time rule: its field, and once it differs from the default, the default and a
    // way back to it (both pop in).
    let time_row = move |id: &'static str,
                         text: &'static str,
                         hint: &'static str,
                         value: RwSignal<String>,
                         default: fn(&RuleSetDto) -> Minutes,
                         duration: bool,
                         n: usize| {
        let shown_default = move || {
            let d = default(&defaults()?);
            (parse_clock(&value.get()) != Some(d.0)).then_some(d)
        };
        view! {
            <div class="row rule-row" style=format!("--i: {n}")>
                <label class="lbl" for=id>
                    <span>{text}{move || shown_default().map(|_| view! { <span class="rule-dot" aria-label="تغییر کرده"></span> })}</span>
                    <span class="hint">{hint}</span>
                </label>
                <span class="acts rule-acts">
                    {move || shown_default().map(|d| view! {
                        <button class="btn sm rule-reset" type="button"
                            title="بازگشت به پیش‌فرض برنامه"
                            on:click=move |_| value.set(clock(d))>
                            {format!("پیش‌فرض {}", if duration { span(d) } else { clock(d) })}
                        </button>
                    })}
                    <ClockInput id=id value=value placeholder="۰۰:۰۰"/>
                </span>
            </div>
        }
    };
    let count_row = move |id: &'static str,
                          text: &'static str,
                          hint: &'static str,
                          value: RwSignal<String>,
                          default: fn(&RuleSetDto) -> u32,
                          n: usize| {
        let shown_default = move || {
            let d = default(&defaults()?);
            (latin(&value.get()).trim().parse::<u32>().ok() != Some(d)).then_some(d)
        };
        view! {
            <div class="row rule-row" style=format!("--i: {n}")>
                <label class="lbl" for=id>
                    <span>{text}{move || shown_default().map(|_| view! { <span class="rule-dot" aria-label="تغییر کرده"></span> })}</span>
                    <span class="hint">{hint}</span>
                </label>
                <span class="acts rule-acts">
                    {move || shown_default().map(|d| view! {
                        <button class="btn sm rule-reset" type="button" title="بازگشت به پیش‌فرض برنامه"
                            on:click=move |_| value.set(format::num(d))>{format!("پیش‌فرض {}", format::num(d))}</button>
                    })}
                    <NumberInput id=id value=value maxlength=3/>
                </span>
            </div>
        }
    };
    let switch_row = move |text: &'static str,
                           hint: &'static str,
                           on: RwSignal<bool>,
                           default: fn(&RuleSetDto) -> bool,
                           n: usize| {
        let differs = move || defaults().is_some_and(|d| default(&d) != on.get());
        view! {
            <div class="row rule-row" style=format!("--i: {n}")>
                <span class="lbl">
                    <span>{text}{move || differs().then(|| view! { <span class="rule-dot" aria-label="تغییر کرده"></span> })}</span>
                    <span class="hint">{hint}</span>
                </span>
                <span class="acts rule-acts">
                    {move || differs().then(|| view! {
                        <button class="btn sm rule-reset" type="button" on:click=move |_| on.update(|v| *v = !*v)>
                            {if on.get_untracked() { "پیش‌فرض: خاموش" } else { "پیش‌فرض: روشن" }}
                        </button>
                    })}
                    <Switch on=Signal::derive(move || on.get()) label=text set=move |v: bool| on.set(v)/>
                </span>
            </div>
        }
    };
    let day_chip = move |d: Weekday| {
        let on = move || draft.work_days.get().contains(&d);
        view! {
            <button type="button" class="chipb day-chip" aria-pressed=move || on().to_string()
                on:click=move |_| draft.work_days.update(|w| {
                    if let Some(i) = w.iter().position(|x| *x == d) {
                        w.remove(i);
                    } else {
                        w.push(d);
                    }
                })>
                {weekday_name(d)}
            </button>
        }
    };
    let days_differ = move || {
        defaults().is_some_and(|d| {
            let mut a = d.work_days.clone();
            let mut b = draft.work_days.get();
            a.sort_by_key(|x| WEEK.iter().position(|w| w == x));
            b.sort_by_key(|x| WEEK.iter().position(|w| w == x));
            a != b
        })
    };

    let body = move || {
        match loaded.get() {
        None => view! { <div class="grp skel" aria-hidden="true">{(0..5).map(|i| view! { <span class="skel-row" style=format!("--i: {i}")></span> }).collect_view()}</div> }.into_any(),
        Some(Err(e)) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
        Some(Ok(_)) => view! {
            <section>
                <div class="cap">"روز کاری"</div>
                <div class="grp">
                    {time_row("rule-required", "کارکرد لازم", "هر روز کاری این‌قدر کار لازم است؛ کمترش کسری و بیشترش اضافه‌کار است.", draft.required, |d| d.required, true, 0)}
                    <div class="row rule-row" style="--i: 1">
                        <span class="lbl">
                            <span>"روزهای کاری"{move || days_differ().then(|| view! { <span class="rule-dot" aria-label="تغییر کرده"></span> })}</span>
                            <span class="hint">"بقیه روزها تعطیل‌اند. تعطیلات رسمی از تقویم کاری سامانه می‌آیند."</span>
                        </span>
                        <span class="day-chips" role="group" aria-label="روزهای کاری">
                            {WEEK.into_iter().map(day_chip).collect_view()}
                        </span>
                    </div>
                    {move || days_differ().then(|| view! {
                        <div class="row rule-row">
                            <span class="sub">"روزهای کاری با پیش‌فرض برنامه فرق دارند."</span>
                            <button class="btn sm rule-reset" type="button"
                                on:click=move |_| if let Some(d) = defaults() { draft.work_days.set(d.work_days) }>
                                "پیش‌فرض"
                            </button>
                        </div>
                    })}
                </div>
            </section>
            <section>
                <div class="cap">"ساعت‌ها"</div>
                <div class="grp">
                    {time_row("rule-float-start", "شروع شناور", "مرخصی ساعتی صبح از این ساعت تا ورود است.", draft.float_start, |d| d.float_start, false, 0)}
                    {time_row("rule-core-start", "شروع ساعت ثابت", "تأخیر بعد از آن (L) کسری ساعت ثابت است.", draft.core_start, |d| d.core_start, false, 1)}
                    {time_row("rule-core-end", "پایان ساعت ثابت", "رفتن پیش از آن (E) کسری ساعت ثابت است.", draft.core_end, |d| d.core_end, false, 2)}
                    {time_row("rule-float-end", "پایان شناور", "مرخصی ساعتی عصر از خروج تا این ساعت است.", draft.float_end, |d| d.float_end, false, 3)}
                    {switch_row("کسری ساعت ثابت دو برابر", "روشن: تأخیر و زودرفتن در ساعت ثابت دو برابر کم می‌شود، مثل سامانه. خاموش: فقط همان مدتی که نبودی کم می‌شود.", draft.core_double, |d| d.core_double, 4)}
                    {switch_row("کسری روز بعد از ساعت ثابت دو برابر", "روشن: اگر بعد از شروع ساعت ثابت بیایی یا پیش از پایانش بروی، کل کسری آن روز دو برابر می‌شود؛ ورود ۱۰:۰۳ و خروج ۱۷:۰۰ می‌شود ۴:۰۶ کسری، نه ۲:۰۶. خاموش: کسری یک‌بار حساب می‌شود.", draft.fixed_double, |d| d.fixed_shortage_double, 5)}
                    {time_row("rule-gap-free", "فاصله بخشوده‌شده", "هر بار که از شرکت می‌روی و برمی‌گردی، باید اثر انگشت بزنی. فاصله‌ای که از این بیشتر نباشد حضور حساب می‌شود؛ فاصله بلندتر کامل کم می‌شود.", draft.gap_free, |d| d.gap_free, true, 6)}
                    {switch_row("وقفه‌ی بلندتر، مرخصی می‌خواهد", "روشن: اگر در ساعت شناور بیشتر از فاصله بخشوده‌شده بیرون بروی و مرخصی ساعتی رویش نباشد، در «مشکلات» هشدار می‌گیری. حساب روز عوض نمی‌شود؛ آن مدت در هر حال کم می‌شود.", draft.gap_leave, |d| d.gap_needs_leave, 7)}
                </div>
            </section>
            <section>
                <div class="cap">"بازه حساب"</div>
                <div class="grp">
                    <div class="row rule-row">
                        <span class="lbl">
                            <span>"فقط بین دو ساعت حساب شود"{move || defaults().is_some_and(|d| ((d.count_from, d.count_until) != NO_LIMIT) != draft.window.get()).then(|| view! { <span class="rule-dot" aria-label="تغییر کرده"></span> })}</span>
                            <span class="hint">"ورود زودتر از شروع، از شروع حساب می‌شود و خروج دیرتر از پایان، تا پایان؛ حتی در تراز."</span>
                        </span>
                        <Switch on=Signal::derive(move || draft.window.get()) label="بازه حساب" set=move |v: bool| draft.window.set(v)/>
                    </div>
                    <div class="rule-fold" class:open=move || draft.window.get()>
                        <div>
                            {time_row("rule-count-from", "شروع حساب", "ورود زودتر از این ساعت از همین ساعت حساب می‌شود.", draft.count_from, |d| if (d.count_from, d.count_until) == NO_LIMIT { Minutes::hm(7, 30) } else { d.count_from }, false, 0)}
                            {time_row("rule-count-until", "پایان حساب", "بعد از این ساعت هیچ دقیقه‌ای حساب نمی‌شود.", draft.count_until, |d| if (d.count_from, d.count_until) == NO_LIMIT { Minutes::hm(20, 0) } else { d.count_until }, false, 1)}
                        </div>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">"مرخصی و غیبت"</div>
                <div class="grp">
                    {switch_row("مرخصی ساعتی عصر", "از خروج تا پایان شناور حضور حساب می‌شود و E را صفر می‌کند.", draft.evening, |d| d.evening_leave_enabled, 0)}
                    {time_row("rule-daily-leave", "هزینه مرخصی روزانه", "هر روز مرخصی روزانه این‌قدر از سهمیه مرخصی کم می‌کند.", draft.daily_leave, |d| d.daily_leave, true, 1)}
                    {time_row("rule-hourly-max", "سقف مرخصی ساعتی", "مرخصی ساعتی بلندتر از این را پیش از ارسال هشدار می‌دهد؛ سامانه تصمیم می‌گیرد. ۰۰:۰۰ یعنی بی‌سقف.", draft.hourly_max, |d| d.hourly_leave_max, true, 2)}
                    {switch_row("روز بی‌تردد، یک روز کسری", "روز کاری گذشته بی‌تردد و بی‌مرخصی، مثل سامانه کل کارکرد لازم را کسری می‌آورد.", draft.no_punches, |d| d.no_punches_deficit, 3)}
                    {switch_row("ورود بعد از ساعت ثابت، کل روز", "روشن: روز گذشته‌ای که بعد از شروع ساعت ثابت آمدی و مرخصی‌ای تا ورودت نداری، تا مرخصی بگیری کل روز کسری حساب می‌شود. خاموش: همان ساعت‌هایش حساب می‌شود و فقط در «مشکلات» می‌آید.", draft.late_absent, |d| d.late_entry_absent, 4)}
                    {count_row("rule-women", "استعلاجی خانم‌ها در هر دوره", "بیشتر از این را پیش از ارسال هشدار می‌دهد.", draft.women, |d| d.women_days_per_period, 5)}
                    {count_row("rule-sick", "استعلاجی در سال", "روزهای «استعلاجی» در هر سال شمسی؛ بیشترش را پیش از ارسال هشدار می‌دهد.", draft.sick, |d| d.sick_days_per_year, 6)}
                </div>
            </section>
            <div class="rules-bar" class:dirty=dirty>
                <span class="rules-state">
                    {move || match (error.get(), dirty(), changed_count()) {
                        (Some(e), _, _) => view! { <span class="diff" role="alert">{e}</span> }.into_any(),
                        (None, true, _) => view! { <span class="st"><span class="dot pending pulse"></span>"تغییرها هنوز ذخیره نشده"</span> }.into_any(),
                        (None, false, 0) => view! { <span class="sub">"همه قوانین همان پیش‌فرض برنامه است."</span> }.into_any(),
                        (None, false, n) => view! { <span class="sub">{format!("{} قانون با پیش‌فرض برنامه فرق دارد.", format::num(n))}</span> }.into_any(),
                    }}
                    {move || (saved_note.get() && !dirty() && error.get().is_none()).then(|| view! { <span class="st saved-row"><span class="dot approved"></span>"ذخیره شد؛ همه‌چیز دوباره حساب شد"</span> })}
                </span>
                <span class="actbar-btns">
                    <button class="btn" type="button" disabled=move || changed_count() == 0 && !dirty()
                        on:click=all_defaults>"همه پیش‌فرض"</button>
                    <button class="btn" type="button" disabled=move || !dirty() on:click=undo>"انصراف"</button>
                    {move || {
                        // Re-made on each refusal so the shake plays again.
                        let shaking = shake.get() > 0;
                        view! {
                            <button class="btn pri" class:shake=shaking type="button"
                                disabled=move || !dirty() || saving.get() on:click=save>
                                {move || if saving.get() {
                                    view! { <span class="spin light" aria-hidden="true"></span>"در حال ذخیره…" }.into_any()
                                } else {
                                    "ذخیره قوانین".into_any()
                                }}
                            </button>
                        }
                    }}
                </span>
            </div>
        }.into_any(),
    }
    };
    view! { <div class="stack rules" style="gap: 18px">{body}</div> }
}
