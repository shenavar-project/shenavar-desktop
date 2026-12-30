//! Settings → «قوانین»: every rule of the day formula, over `policy.toml` (`api::rules`). The
//! rules are edited as one draft and saved together, since their times are checked against each
//! other (the window, floating and core hours in order); a changed rule shows its default and
//! goes back to it. Only what differs from `policy.toml` is stored (`config.toml [policy]`).

use domain::{Minutes, Weekday};
use dto::{RuleSetDto, RulesDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::rules as words;

use crate::api;
use crate::app::ctx;
use crate::fields::{ClockInput, NumberInput, Switch};
use crate::fold::Unfold;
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
            late_absent: RwSignal::new(false),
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
        self.gap_free.set(format::num(r.gap_free.0));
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
                .ok_or_else(|| words::error::time(what))
        };
        let count = |s: RwSignal<String>, what: &str| {
            latin(&s.get())
                .trim()
                .parse::<u32>()
                .map_err(|_| words::error::number(what))
        };
        let (count_from, count_until) = if self.window.get() {
            (
                time(self.count_from, words::name::COUNT_FROM)?,
                time(self.count_until, words::name::COUNT_UNTIL)?,
            )
        } else {
            NO_LIMIT
        };
        Ok(RuleSetDto {
            required: time(self.required, words::name::REQUIRED)?,
            work_days: WEEK
                .into_iter()
                .filter(|d| self.work_days.get().contains(d))
                .collect(),
            float_start: time(self.float_start, words::name::FLOAT_START)?,
            core_start: time(self.core_start, words::name::CORE_START)?,
            core_end: time(self.core_end, words::name::CORE_END)?,
            float_end: time(self.float_end, words::name::FLOAT_END)?,
            count_from,
            count_until,
            evening_leave_enabled: self.evening.get(),
            daily_leave: time(self.daily_leave, words::name::DAILY_LEAVE)?,
            no_punches_deficit: self.no_punches.get(),
            women_days_per_period: count(self.women, words::leave::WOMEN)?,
            sick_days_per_year: count(self.sick, words::leave::SICK)?,
            core_double: self.core_double.get(),
            fixed_shortage_double: self.fixed_double.get(),
            gap_free: count(self.gap_free, words::name::GAP_FREE)?
                .try_into()
                .map(Minutes)
                .map_err(|_| words::error::number(words::name::GAP_FREE))?,
            hourly_leave_max: time(self.hourly_max, words::name::HOURLY_LEAVE_MAX)?,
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

    // A rule's row: its name and phrase, and once it differs from the default, the default and a way
    // back to it (it pops in).
    let row = move |id: &'static str,
                    text: &'static str,
                    note: &'static str,
                    default: Signal<Option<String>>,
                    reset: Callback<()>,
                    field: AnyView,
                    n: usize| {
        view! {
            <div class="row rule-row" style=format!("--i: {n}")>
                <label class="lbl" for=id>
                    <span>{text}{move || default.get().map(|_| view! { <span class="rule-dot" aria-label=words::state::CHANGED></span> })}</span>
                    {(!note.is_empty()).then(|| view! { <span class="hint">{note}</span> })}
                </label>
                <span class="acts rule-acts">
                    {move || default.get().map(|d| view! {
                        <button class="btn sm rule-reset" type="button" title=words::state::RESET
                            on:click=move |_| reset.run(())>{d}</button>
                    })}
                    {field}
                </span>
            </div>
        }
    };
    let time_row = move |id: &'static str,
                         text: &'static str,
                         note: &'static str,
                         value: RwSignal<String>,
                         default: fn(&RuleSetDto) -> Minutes,
                         duration: bool,
                         n: usize| {
        let other = Signal::derive(move || {
            let d = default(&defaults()?);
            (parse_clock(&value.get()) != Some(d.0))
                .then(|| words::state::default_is(if duration { span(d) } else { clock(d) }))
        });
        let reset = Callback::new(move |()| {
            if let Some(d) = defaults() {
                value.set(clock(default(&d)));
            }
        });
        let field =
            view! { <ClockInput id=id value=value placeholder=words::state::NO_CAP_EXAMPLE/> }
                .into_any();
        row(id, text, note, other, reset, field, n)
    };
    // A whole number and what it counts.
    let count_row = move |id: &'static str,
                          text: &'static str,
                          note: &'static str,
                          unit: &'static str,
                          value: RwSignal<String>,
                          default: fn(&RuleSetDto) -> u32,
                          n: usize| {
        let other = Signal::derive(move || {
            let d = default(&defaults()?);
            (latin(&value.get()).trim().parse::<u32>().ok() != Some(d))
                .then(|| words::state::default_is(format::num(d)))
        });
        let reset = Callback::new(move |()| {
            if let Some(d) = defaults() {
                value.set(format::num(default(&d)));
            }
        });
        let field = view! {
            <label class="unit-field" for=id style=move || format!("--n: {}ch", value.with(|v| v.chars().count().max(1)))><NumberInput id=id value=value maxlength=3/><span aria-hidden="true">{unit}</span></label>
        }
        .into_any();
        row(id, text, note, other, reset, field, n)
    };
    let switch_row = move |text: &'static str,
                           note: &'static str,
                           on: RwSignal<bool>,
                           default: fn(&RuleSetDto) -> bool,
                           n: usize| {
        let other = Signal::derive(move || {
            let d = default(&defaults()?);
            (d != on.get()).then(|| {
                String::from(if d {
                    words::state::DEFAULT_ON
                } else {
                    words::state::DEFAULT_OFF
                })
            })
        });
        let reset = Callback::new(move |()| on.update(|v| *v = !*v));
        let field = view! { <Switch on=on label=text set=move |v: bool| on.set(v)/> }.into_any();
        row("", text, note, other, reset, field, n)
    };
    let day_chip = move |d: Weekday| {
        view! {
            <button type="button" class="chipb" aria-pressed=move || draft.work_days.with(|w| w.contains(&d)).to_string()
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

    let window_differs = move || {
        defaults()
            .is_some_and(|d| ((d.count_from, d.count_until) != NO_LIMIT) != draft.window.get())
    };
    // A window that is off by default still shows hours to turn it on with.
    fn from(d: &RuleSetDto) -> Minutes {
        if (d.count_from, d.count_until) == NO_LIMIT {
            Minutes::hm(7, 30)
        } else {
            d.count_from
        }
    }
    fn until(d: &RuleSetDto) -> Minutes {
        if (d.count_from, d.count_until) == NO_LIMIT {
            Minutes::hm(20, 0)
        } else {
            d.count_until
        }
    }
    use words::{deficit, leave, name, times, work};
    // Built once: a save fills the draft again, and the fields stay.
    let ready = Memo::new(move |_| loaded.with(|l| matches!(l, Some(Ok(_)))));
    let failed = Memo::new(move |_| {
        loaded.with(|l| match l {
            Some(Err(e)) => Some(api::error_text(e)),
            _ => None,
        })
    });
    let form = move || {
        view! {
            <div class="set-col">
                <section>
                    <h2 class="cap">{work::TITLE}</h2>
                    <div class="grp">
                        {time_row("rule-required", name::REQUIRED, work::REQUIRED_NOTE, draft.required, |d| d.required, true, 0)}
                        <div class="row block rule-row" style="--i: 1">
                            <span class="rule-days">
                                <span>{work::DAYS}{move || days_differ().then(|| view! { <span class="rule-dot" aria-label=words::state::CHANGED></span> })}</span>
                                {move || days_differ().then(|| view! {
                                    <button class="btn sm rule-reset" type="button" title=words::state::RESET
                                        on:click=move |_| if let Some(d) = defaults() { draft.work_days.set(d.work_days) }>
                                        {words::state::DEFAULT_SHORT}
                                    </button>
                                })}
                            </span>
                            <span class="chips" role="group" aria-label=work::DAYS>
                                {WEEK.into_iter().map(day_chip).collect_view()}
                            </span>
                        </div>
                        {count_row("rule-gap-free", name::GAP_FREE, work::GAP_FREE_NOTE, words::state::MINUTES, draft.gap_free, |d| d.gap_free.0.unsigned_abs(), 2)}
                        {switch_row(work::GAP_LEAVE, work::GAP_LEAVE_NOTE, draft.gap_leave, |d| d.gap_needs_leave, 3)}
                    </div>
                </section>
                <section>
                    <h2 class="cap">{leave::TITLE}</h2>
                    <div class="grp">
                        {switch_row(leave::EVENING, leave::EVENING_NOTE, draft.evening, |d| d.evening_leave_enabled, 4)}
                        {time_row("rule-daily-leave", name::DAILY_LEAVE, leave::DAILY_NOTE, draft.daily_leave, |d| d.daily_leave, true, 5)}
                        {time_row("rule-hourly-max", name::HOURLY_LEAVE_MAX, leave::HOURLY_MAX_NOTE, draft.hourly_max, |d| d.hourly_leave_max, true, 6)}
                        {count_row("rule-women", leave::WOMEN, "", words::state::DAYS, draft.women, |d| d.women_days_per_period, 7)}
                        {count_row("rule-sick", leave::SICK, "", words::state::DAYS, draft.sick, |d| d.sick_days_per_year, 8)}
                    </div>
                </section>
            </div>
            <div class="set-col">
                <section>
                    <h2 class="cap">{times::TITLE}</h2>
                    <div class="grp">
                        {time_row("rule-float-start", name::FLOAT_START, "", draft.float_start, |d| d.float_start, false, 0)}
                        {time_row("rule-core-start", name::CORE_START, "", draft.core_start, |d| d.core_start, false, 1)}
                        {time_row("rule-core-end", name::CORE_END, "", draft.core_end, |d| d.core_end, false, 2)}
                        {time_row("rule-float-end", name::FLOAT_END, "", draft.float_end, |d| d.float_end, false, 3)}
                        <div class="row rule-row" style="--i: 4">
                            <span class="lbl">
                                <span>{times::WINDOW}{move || window_differs().then(|| view! { <span class="rule-dot" aria-label=words::state::CHANGED></span> })}</span>
                                <span class="hint">{times::WINDOW_NOTE}</span>
                            </span>
                            <Switch on=draft.window label=times::WINDOW set=move |v: bool| draft.window.set(v)/>
                        </div>
                        <Unfold open=draft.window>
                            {time_row("rule-count-from", name::COUNT_FROM, "", draft.count_from, from, false, 5)}
                            {time_row("rule-count-until", name::COUNT_UNTIL, "", draft.count_until, until, false, 6)}
                        </Unfold>
                    </div>
                </section>
                <section>
                    <h2 class="cap">{deficit::TITLE}</h2>
                    <div class="grp">
                        {switch_row(deficit::CORE, deficit::CORE_NOTE, draft.core_double, |d| d.core_double, 7)}
                        {switch_row(deficit::FIXED, deficit::FIXED_NOTE, draft.fixed_double, |d| d.fixed_shortage_double, 8)}
                        {switch_row(deficit::LATE, deficit::LATE_NOTE, draft.late_absent, |d| d.late_entry_absent, 9)}
                        {switch_row(deficit::NO_PUNCHES, "", draft.no_punches, |d| d.no_punches_deficit, 10)}
                    </div>
                </section>
            </div>
        }
    };
    let state = move || match (error.get(), dirty(), changed_count()) {
        (Some(e), _, _) => (Some("missing"), e),
        (None, true, _) => (Some("pending pulse"), words::state::UNSAVED.to_string()),
        (None, false, n) if saved_note.get() && n == 0 => {
            (Some("approved"), words::state::SAVED.to_string())
        }
        (None, false, 0) => (None, words::state::ALL_DEFAULT.to_string()),
        (None, false, n) => (
            saved_note.get().then_some("approved"),
            words::state::differ(format::num(n)),
        ),
    };
    view! {
        {move || failed.get().map(|e| view! {
            <div class="banner" role="alert"><span class="ban-ic bad"><crate::app::Icon d=crate::icons::PROB/></span><span>{e}</span></div>
        })}
        {move || if ready.get() {
            form().into_any()
        } else if failed.get().is_some() {
            ().into_any()
        } else {
            [6, 7].map(|n| view! {
                <div class="set-col" aria-hidden="true"><div class="grp">
                    {(0..n).map(|_| view! { <div class="row"><span class="bone" style="width: 38%"></span><span class="bone" style="width: 70px; height: 30px"></span></div> }).collect_view()}
                </div></div>
            }).collect_view().into_any()
        }}
        <Show when=move || ready.get()>
            <div class="rules-bar glass" class:dirty=dirty>
                {move || {
                    let (dot, text) = state();
                    let role = if error.get().is_some() { "alert" } else { "status" };
                    view! {
                        <span class="rules-state" role=role class:bad=move || error.get().is_some()>
                            {dot.map(|d| view! { <span class=format!("dot {d}")></span> })}{text}
                        </span>
                    }
                }}
                <span class="acts">
                    <button class="btn" type="button" disabled=move || changed_count() == 0 && !dirty()
                        on:click=all_defaults>{words::state::RESET_ALL}</button>
                    <button class="btn" type="button" disabled=move || !dirty() on:click=undo>{text::noted::CANCEL}</button>
                    {move || {
                        // Re-made on each refusal so the shake plays again.
                        let shaking = shake.get() > 0;
                        view! {
                            <button class="btn pri" class:shake=shaking type="button"
                                disabled=move || !dirty() || saving.get() on:click=save>
                                {move || if saving.get() {
                                    view! { <span class="spin light" aria-hidden="true"></span>{words::state::SAVING} }.into_any()
                                } else {
                                    words::state::SAVE.into_any()
                                }}
                            </button>
                        }
                    }}
                </span>
            </div>
        </Show>
    }
}
