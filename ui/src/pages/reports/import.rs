//! Reading a sheet of times: a file is picked, its columns matched, its rows judged; then they
//! become noted times (on this machine only) or manual punch requests to the system, which go only
//! through the confirm dialog (`send::open`), each one listed.

use domain::Minutes;
use dto::{
    ImportCheck, ImportMapping, ImportPreviewDto, ImportResultDto, ImportRowDto, PunchKind,
    RequestDto,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use text::reports as words;

use crate::app::{Ctx, Icon, Toolbar};
use crate::fields::{Choice, Select};
use crate::format::{clock, fa, jalali_path, num};
use crate::icons;
use crate::{api, send};

/// The picked file, kept while its preview is on screen: the app holds its bytes under
/// `token`, and its sheets are known before any is read.
#[derive(Clone)]
struct Picked {
    token: u32,
    sheets: Vec<String>,
}

/// How many rows the preview table shows at first, and adds each time «نمایش بیشتر» is pressed.
const ROWS_PAGE: usize = 200;

fn check_text(c: ImportCheck) -> &'static str {
    match c {
        ImportCheck::Ok => words::check::OK,
        ImportCheck::Replaces => words::check::REPLACES_NOTE,
        ImportCheck::NoDate => words::check::NO_DATE,
        ImportCheck::BadDate => words::check::BAD_DATE,
        ImportCheck::BadTime => words::check::BAD_TIME,
        ImportCheck::NoArrival => text::calendar::cell::NO_ENTRY,
        ImportCheck::NoDeparture => text::issues::unpaired::NO_EXIT,
        ImportCheck::DepartureBeforeArrival => words::check::EXIT_BEFORE_ENTRY,
        ImportCheck::Future => text::day::state::FUTURE,
        ImportCheck::LaterThanNow => words::check::EXIT_LATER,
        ImportCheck::Duplicate => words::check::DUPLICATE,
        ImportCheck::NotSynced => text::quick::skipped::NOT_SYNCED,
        ImportCheck::DayOff => text::calendar::cell::HOLIDAY,
        ImportCheck::OfficeDay => words::check::OFFICE_DAY,
        ImportCheck::InSystem => words::check::IN_SYSTEM,
        ImportCheck::Approved => words::check::APPROVED,
        ImportCheck::PendingSame => text::send::check::PENDING_SAME,
        ImportCheck::PendingOther => text::send::check::PENDING_OTHER,
        ImportCheck::WomenDayTaken => words::check::WOMEN_DAY_TAKEN,
        ImportCheck::SickDaysUsed => words::check::SICK_DAYS_USED,
        ImportCheck::HourlyLeaveTooLong => words::check::HOURLY_LEAVE_TOO_LONG,
        ImportCheck::Unknown => text::common::approval::UNKNOWN,
    }
}

fn imports(c: ImportCheck) -> bool {
    matches!(c, ImportCheck::Ok | ImportCheck::Replaces)
}

/// The manual punch requests a sheet's rows make (`ImportRowDto::send`), with `note`, and what
/// each waits for (`send::Batch::after`): a time that replaces a request waiting at another time
/// goes as an edit, the new request and then the old one withdrawn once the new one is in.
fn requests(rows: &[ImportRowDto], note: &str) -> (Vec<RequestDto>, Vec<Option<usize>>) {
    let mut reqs = Vec::new();
    let mut after = Vec::new();
    for r in rows.iter().filter(|r| r.send == ImportCheck::Ok) {
        let Some(date) = r.date else {
            continue;
        };
        let parts = [
            (
                r.arrival,
                r.send_in,
                r.send_in_why,
                r.pending_in,
                PunchKind::In,
            ),
            (
                r.departure,
                r.send_out,
                r.send_out_why,
                r.pending_out,
                PunchKind::Out,
            ),
        ];
        for (at, sends, why, pending, kind) in parts {
            let (Some(at), true) = (at, sends) else {
                continue;
            };
            reqs.push(RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: note.trim().to_string(),
            });
            after.push(None);
            if let (ImportCheck::PendingOther, Some(was)) = (why, pending) {
                let new = reqs.len() - 1;
                reqs.push(RequestDto::WithdrawPunch {
                    date,
                    at: was,
                    kind,
                });
                after.push(Some(new));
            }
        }
    }
    (reqs, after)
}

/// `s`, cut to `n` characters with an ellipsis (a header can be a whole sentence).
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// What sending a row does, time by time: «ورود ارسال می‌شود · خروج: تأییدشده…», or the
/// row's reason when nothing of it can go (`ImportRowDto::send`).
fn send_text(r: &ImportRowDto) -> String {
    let one = |what: &str, why: ImportCheck, pending: Option<Minutes>| match why {
        ImportCheck::Unknown => None,
        ImportCheck::Ok => Some(words::check::sent(what)),
        ImportCheck::PendingOther => Some(
            words::check::ReplacesPending {
                what,
                time: pending.map(clock).unwrap_or_default(),
            }
            .to_string(),
        ),
        why => Some(format!("{what}: {}", check_text(why))),
    };
    let parts: Vec<String> = one(
        text::calendar::table::column::ENTRY,
        r.send_in_why,
        r.pending_in,
    )
    .into_iter()
    .chain(one(
        text::calendar::table::column::EXIT,
        r.send_out_why,
        r.pending_out,
    ))
    .collect();
    if parts.is_empty() {
        check_text(r.send).to_string()
    } else {
        parts.join(" · ")
    }
}

/// How a row stands: a dot's color, a phrase, and what more there is to say of it.
fn verdict(r: &ImportRowDto) -> (&'static str, String, Option<String>) {
    use ImportCheck as C;
    let (notes, sends) = (imports(r.check), r.send == C::Ok);
    if sends {
        let whole = [r.send_in_why, r.send_out_why]
            .iter()
            .all(|w| matches!(w, C::Ok | C::Unknown));
        let edits = [r.send_in_why, r.send_out_why].contains(&C::PendingOther);
        let more = (!whole || r.send_in != r.send_out).then(|| send_text(r));
        return (
            if edits { "pending" } else { "approved" },
            words::check::OK.into(),
            more,
        );
    }
    if notes {
        let why = if r.check == C::Replaces {
            check_text(r.check).to_string()
        } else {
            send_text(r)
        };
        return (
            "approved",
            words::check::OK.into(),
            Some(words::import::note_only(why)),
        );
    }
    let why = if r.send == C::Unknown {
        r.check
    } else {
        r.send
    };
    let tone = match why {
        C::NoDate | C::BadDate | C::BadTime | C::DepartureBeforeArrival | C::Duplicate => "deficit",
        C::NoArrival | C::NoDeparture | C::Future | C::LaterThanNow | C::NotSynced => "warn",
        _ => "idle",
    };
    // What the cell says, so it can be found in the file.
    let says = matches!(why, C::BadDate | C::BadTime)
        .then(|| r.unread.as_deref().map(words::check::unread))
        .flatten();
    (tone, check_text(why).to_string(), says)
}

/// The rows left out of the preview, counted by why. Most first.
fn hidden_text(hidden: &[dto::ImportHiddenDto]) -> String {
    let mut by: Vec<(ImportCheck, u32)> = Vec::new();
    for h in hidden {
        let why = if h.send == ImportCheck::Unknown {
            h.check
        } else {
            h.send
        };
        match by.iter_mut().find(|(c, _)| *c == why) {
            Some((_, n)) => *n += h.count,
            None => by.push((why, h.count)),
        }
    }
    by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    by.iter()
        .map(|(c, n)| format!("{} {}", num(*n), check_text(*c)))
        .collect::<Vec<_>>()
        .join(text::common::LIST_COMMA)
}

/// How many of the rows' times are worth a word: approved (a request can't change them, so they
/// are held back) and waiting at another time (sent as an edit of that request).
fn held_back(rows: &[ImportRowDto]) -> (usize, usize) {
    let whys = || rows.iter().flat_map(|r| [r.send_in_why, r.send_out_why]);
    let count = |c| whys().filter(|w| *w == c).count();
    (
        count(ImportCheck::Approved),
        count(ImportCheck::PendingOther),
    )
}

/// The file being read, and what became of it. Kept by the Reports screen, which shows [`Pick`]
/// without one and [`Page`] with one.
#[derive(Clone, Copy)]
pub struct File {
    c: Ctx,
    picked: StoredValue<Option<Picked>, LocalStorage>,
    pub name: RwSignal<Option<String>>,
    preview: RwSignal<Option<Result<ImportPreviewDto, dto::ErrorDto>>>,
    busy: RwSignal<bool>,
    done: RwSignal<Option<Result<ImportResultDto, dto::ErrorDto>>>,
    /// The sheet being read or shown: with several, nothing is read until one is chosen.
    sheet: RwSignal<Option<String>>,
    note: RwSignal<String>,
    /// The description goes to the system only when asked: off, requests go without one.
    with_note: RwSignal<bool>,
}

impl File {
    pub fn new(c: Ctx) -> Self {
        let f = File {
            c,
            picked: StoredValue::new_local(None),
            name: RwSignal::new(None),
            preview: RwSignal::new(None),
            busy: RwSignal::new(false),
            done: RwSignal::new(None),
            sheet: RwSignal::new(None),
            note: RwSignal::new(String::new()),
            with_note: RwSignal::new(false),
        };
        // After a sync or a send, the rows are judged again (what the system has now).
        Effect::new(move |first: Option<()>| {
            c.epoch.track();
            if first.is_some()
                && let Some(Ok(p)) = f.preview.get_untracked()
            {
                f.load(Some(p.sheet), Some(p.mapping));
            }
        });
        f
    }

    fn load(self, which: Option<String>, mapping: Option<ImportMapping>) {
        let Some(p) = self.picked.get_value() else {
            return;
        };
        self.sheet.set(which.clone());
        self.busy.set(true);
        spawn_local(async move {
            let r = api::import_preview(p.token, which.as_deref(), mapping).await;
            // A newer pick or sheet meanwhile wins.
            if self
                .picked
                .try_get_value()
                .flatten()
                .is_some_and(|q| q.token == p.token)
                && self.sheet.try_get_untracked().flatten() == which
            {
                self.preview.try_set(Some(r));
            }
            self.busy.try_set(false);
        });
    }

    /// The system's open dialog shows only Excel files; closing it changes nothing.
    fn pick(self) {
        spawn_local(async move {
            match api::pick_excel().await {
                Ok(Some(f)) => {
                    let Some(token) = f.token else {
                        return;
                    };
                    let only = (f.sheets.len() == 1).then(|| f.sheets[0].clone());
                    self.picked.set_value(Some(Picked {
                        token,
                        sheets: f.sheets,
                    }));
                    self.done.set(None);
                    self.preview.set(None);
                    self.sheet.set(None);
                    self.name.set(Some(f.name.clone()));
                    // One sheet: read it now. Several: ask which (`SheetChips`).
                    if let Some(s) = only {
                        self.load(Some(s), None);
                    }
                }
                Ok(None) => {}
                Err(e) => self.preview.set(Some(Err(e))),
            }
        });
    }

    fn close(self) {
        self.picked.set_value(None);
        self.name.set(None);
        self.preview.set(None);
        self.sheet.set(None);
    }

    fn apply(self) {
        let (Some(p), Some(Ok(pv))) = (self.picked.get_value(), self.preview.get_untracked())
        else {
            return;
        };
        self.busy.set(true);
        spawn_local(async move {
            let r = api::import_apply(p.token, Some(&pv.sheet), Some(pv.mapping)).await;
            if r.is_ok() {
                self.close();
                self.c.refresh();
            }
            self.done.set(Some(r));
            self.busy.set(false);
        });
    }

    fn send(self) {
        let Some(Ok(pv)) = self.preview.get_untracked() else {
            return;
        };
        let note = if self.with_note.get_untracked() {
            self.note.get_untracked()
        } else {
            String::new()
        };
        let (reqs, after) = requests(&pv.rows, &note);
        // Only what each day lacks: every request must pass its checks (`Batch::strict`).
        send::open(send::Batch {
            title: words::import::DIALOG_TITLE.into(),
            requests: reqs,
            after,
            strict: true,
            ..send::Batch::default()
        });
    }
}

/// Where a file comes in, on the Reports screen; and what the last one left.
#[component]
pub fn Pick(file: File) -> impl IntoView {
    let wrong = move |e: &dto::ErrorDto| {
        view! {
            <div class="grp"><div class="row rep-done bad" role="alert">
                <span class="rep-mark" aria-hidden="true"><Icon d=icons::PROB/></span>
                <span class="two">{api::error_text(e)}</span>
            </div></div>
        }
        .into_any()
    };
    view! {
        <section class="rep-pick" aria-label=words::import::TITLE>
            <h2 class="cap">{words::import::TITLE}</h2>
            <button class="drop" type="button" on:click=move |_| file.pick()>
                <Icon d=icons::XLS/>
                <b>{words::import::PICK}</b>
                <span class="sub">{words::import::PICK_NOTE}</span>
                <span class="btn">{words::import::PICK_BUTTON}</span>
            </button>
            {move || match file.preview.get() {
                Some(Err(e)) => Some(wrong(&e)),
                _ => None,
            }}
            {move || file.done.get().map(|r| match r {
                Ok(d) => view! {
                    <div class="grp"><div class="row rep-done" role="status">
                        <span class="rep-mark" aria-hidden="true"><Icon d=icons::CHECK/></span>
                        <span class="two"><span>{words::import::noted(num(d.noted))}</span>
                            {(d.remote_added > 0).then(|| view! { <span class="sub">{words::import::remote_added(num(d.remote_added))}</span> })}</span>
                        <A href="/issues" attr:class="btn">{text::day::issues::TITLE}</A>
                    </div></div>
                }.into_any(),
                Err(e) => wrong(&e),
            })}
        </section>
    }
}

/// The page of a picked file.
#[component]
pub fn Page(file: File) -> impl IntoView {
    let several = move || {
        let p = file.picked.get_value()?;
        (p.sheets.len() > 1).then_some(p.sheets)
    };
    // The parts ease in once for a file; its rows, whenever they are read.
    let first = StoredValue::new(true);
    let name = file.name.get_untracked().unwrap_or_default();
    view! {
        <Toolbar title=text::calendar::toolbar::REPORTS_LABEL.into()>
            <button class="tbb" type="button" on:click=move |_| file.close()>{text::calendar::menu::CANCEL}</button>
            <button class="tbb" type="button" on:click=move |_| file.pick()>{words::import::OTHER_FILE}</button>
        </Toolbar>
        <div class="body reports importing">
            <header class="rep-head">
                <p class="over"><bdi title=name.clone()>{move || short(&file.name.get().unwrap_or_default(), 60)}</bdi>
                    {move || match file.preview.get() {
                        Some(Ok(p)) => words::import::Size {
                            rows: num((p.total_rows as usize).max(p.rows.len())),
                            columns: num(p.columns.len()),
                        }.to_string(),
                        _ => String::new(),
                    }}</p>
                <h1 class="lt">{words::import::TITLE}</h1>
            </header>
            // Always there, even when a sheet failed or is still being read, so a sheet that can't
            // be read never traps the file.
            {move || { file.name.track(); several().map(|sheets| view! {
                <SheetChips sheets=sheets current=file.sheet on_pick=move |s| file.load(Some(s), None)/>
            }) }}
            {move || match file.preview.get() {
                None if file.busy.get() || several().is_none() => view! { <Bones/> }.into_any(),
                None => view! {
                    <p class="nothing-yet">{words::import::which_sheet(num(several().map_or(0, |s| s.len())))}</p>
                }.into_any(),
                Some(Err(e)) => view! {
                    <div class="grp"><div class="row rep-done bad" role="alert">
                        <span class="rep-mark" aria-hidden="true"><Icon d=icons::PROB/></span>
                        <span class="two">{api::error_text(&e)}</span>
                        <button class="btn" type="button" on:click=move |_| file.pick()>{words::import::OTHER_FILE}</button>
                    </div></div>
                }.into_any(),
                Some(Ok(p)) => {
                    let play = first.get_value();
                    first.set_value(false);
                    read(p, file, play).into_any()
                }
            }}
        </div>
    }
}

/// Which rows an action takes: they light up while the pointer is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    Note,
    Send,
}

fn read(p: ImportPreviewDto, file: File, play: bool) -> impl IntoView {
    let noted = p.rows.iter().filter(|r| imports(r.check)).count();
    // New requests, not counting the withdrawals an edit adds.
    let sends = requests(&p.rows, "")
        .0
        .iter()
        .filter(|r| matches!(r, RequestDto::ManualPunch { .. }))
        .count();
    let send_days = p.rows.iter().filter(|r| r.send == ImportCheck::Ok).count();
    let (approved, pending_other) = held_back(&p.rows);
    // Counted over every row: the answer may leave some of them out.
    let approved = approved.max(p.approved_times as usize);
    let sheet = p.sheet.clone();
    let mapping = p.mapping;
    let columns = p.columns.clone();
    let field = move |n: usize,
                      label: &'static str,
                      get: fn(&ImportMapping) -> Option<u32>,
                      set: fn(&mut ImportMapping, Option<u32>)| {
        let sheet = sheet.clone();
        let current = get(&mapping);
        // «بدون ستون» first, then the sheet's columns by their header (or their number).
        let rows: Vec<Choice> = std::iter::once(Choice::new("", words::import::NO_COLUMN))
            .chain(columns.iter().enumerate().map(|(i, h)| {
                let n = i as u32;
                let label = if h.is_empty() {
                    words::import::column(num(n + 1))
                } else {
                    short(h, 40)
                };
                Choice::new(n, label)
            }))
            .collect();
        view! {
            <div class="grp map-card" style=format!("--i: {n}")>
                <span class="sub">{label}</span>
                <Select id=format!("map-{n}") label=words::import::column(label) block=true
                    options=rows
                    value=Signal::derive(move || current.map(|i| i.to_string()).unwrap_or_default())
                    on_change=Callback::new(move |v: String| {
                        let mut m = mapping;
                        set(&mut m, v.parse::<u32>().ok());
                        file.load(Some(sheet.clone()), Some(m));
                    })/>
            </div>
        }
    };
    let time = |m: Option<Minutes>| m.map_or_else(|| "–".to_string(), clock);
    // The day's kind has a column when the sheet has one, or a row makes its day a remote one.
    let kinds = mapping.kind.is_some() || p.rows.iter().any(|r| r.adds_remote);
    let row_count = p.rows.len();
    // A big sheet renders a page of rows at a time, never all at once.
    let shown = RwSignal::new(ROWS_PAGE.min(row_count));
    let rows = StoredValue::new(p.rows);
    let hidden_total: u32 = p.hidden.iter().map(|h| h.count).sum();
    let hidden = hidden_text(&p.hidden);
    let lit = RwSignal::new(None::<Takes>);
    let sending = [
        (sends > 0).then(|| {
            words::import::SendText {
                requests: num(sends),
                days: num(send_days),
            }
            .to_string()
        }),
        (pending_other > 0).then(|| words::import::pending_other(num(pending_other))),
        (approved > 0).then(|| words::import::approved(num(approved))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let sending = if sending.is_empty() {
        words::import::NO_REQUESTS.to_string()
    } else {
        sending
    };
    view! {
        <div class="map-grid" class:play=play>
            {field(0, text::calendar::table::column::DATE, |m| m.date, |m, v| m.date = v)}
            {field(1, text::calendar::table::column::ENTRY, |m| m.arrival, |m, v| m.arrival = v)}
            {field(2, text::calendar::table::column::EXIT, |m| m.departure, |m, v| m.departure = v)}
            {field(3, words::import::DAY_KIND, |m| m.kind, |m, v| m.kind = v)}
        </div>
        <section>
            <h2 class="cap">{words::import::CHECK}</h2>
            <div class="grp table-box" class:reading=move || file.busy.get() aria-busy=move || file.busy.get().to_string()
                class:lit-note=move || lit.get() == Some(Takes::Note) class:lit-send=move || lit.get() == Some(Takes::Send)>
                <table class="tbl imp">
                    <thead><tr>
                        <th scope="col">{words::import::ROW}</th><th scope="col">{text::calendar::table::column::DATE}</th>
                        <th scope="col">{text::calendar::table::column::ENTRY}</th><th scope="col">{text::calendar::table::column::EXIT}</th>
                        {kinds.then(|| view! { <th scope="col">{words::import::DAY_KIND}</th> })}
                        <th scope="col">{words::import::CHECK}</th>
                    </tr></thead>
                    <tbody>
                        <For each=move || 0..shown.get() key=|i| *i let:i>
                        {{ let r = rows.with_value(|rows| rows[i].clone());
                            let kind = match (r.remote, r.adds_remote) {
                                (true, true) => words::import::TELEWORK_NEW,
                                (true, false) => text::balance::legend::TELEWORK,
                                (false, _) => text::common::day_kind::WORK,
                            };
                            let kind = if r.date.is_some() { kind } else { "–" };
                            let (tone, says, more) = verdict(&r);
                            // Only the first screenful eases in; later pages appear at once.
                            let ease = (i < 24).then(|| format!("--i: {i}"));
                            view! {
                                <tr class:row-in=i < 24 class:noted=imports(r.check) class:sent=r.send == ImportCheck::Ok style=ease>
                                    <td>{num(r.row)}</td>
                                    <td>{r.jalali.map_or_else(|| "–".to_string(), |j| fa(&jalali_path(j)))}</td>
                                    <td class:goes=r.send_in>{time(r.arrival)}</td>
                                    <td class:goes=r.send_out>{time(r.departure)}</td>
                                    {kinds.then(|| view! { <td>{kind}</td> })}
                                    <td><span class="st"><span class=format!("dot {tone}")></span><span class="two"><span>{says}</span>{more.map(|m| view! { <span class="sub">{m}</span> })}</span></span></td>
                                </tr>
                            }
                        }}
                        </For>
                    </tbody>
                </table>
                {move || (shown.get() < row_count).then(|| {
                    let left = row_count - shown.get();
                    view! {
                        <button class="btn more-rows" type="button"
                            on:click=move |_| shown.update(|n| *n = (*n + ROWS_PAGE).min(row_count))>
                            {words::import::show_more(num(left.min(ROWS_PAGE)))}
                            <span class="sub">{words::import::more_left(num(left))}</span>
                        </button>
                    }
                })}
                {(hidden_total > 0).then(|| view! {
                    <p class="sub hidden-rows">{words::import::hidden(num(hidden_total))}{hidden}</p>
                })}
            </div>
        </section>
        <section>
            <h2 class="cap">{words::import::GO_ON}</h2>
            <div class="grp">
                <div class="row" on:mouseenter=move |_| lit.set(Some(Takes::Send)) on:mouseleave=move |_| lit.set(None)>
                    <span class="two"><span>{text::send::server::TO_SYSTEM}</span><span class="sub">{sending}</span></span>
                    {(sends > 0).then(|| view! {
                        <button class="btn pri" type="button" disabled=move || file.busy.get() on:click=move |_| file.send()>
                            {words::import::review(num(sends))}
                        </button>
                    })}
                </div>
                {(sends > 0).then(|| view! {
                    <div class="row imp-why">
                        <label class="pick-row">
                            <input type="checkbox" prop:checked=move || file.with_note.get()
                                on:change=move |e| file.with_note.set(event_target_checked(&e))/>
                            {words::import::DESCRIPTIONS}
                        </label>
                        <input class="input" type="text" aria-label=words::import::DESCRIPTIONS placeholder=text::requests::form::NOTE_EXAMPLE
                            disabled=move || !file.with_note.get() prop:value=move || file.note.get()
                            on:input=move |e| file.note.set(event_target_value(&e))/>
                    </div>
                })}
                <div class="row" on:mouseenter=move |_| lit.set(Some(Takes::Note)) on:mouseleave=move |_| lit.set(None)>
                    <span class="two"><span>{words::import::NOTE}</span><span class="sub">{if noted > 0 { words::import::note_text(num(noted)) } else { words::import::NO_NOTES.into() }}</span></span>
                    {(noted > 0).then(|| view! {
                        <button class="btn" type="button" disabled=move || file.busy.get() on:click=move |_| file.apply()>
                            {words::import::note_button(num(noted))}
                        </button>
                    })}
                </div>
            </div>
            {move || file.done.get().and_then(Result::err).map(|e| view! {
                <div class="grp rep-wrong"><div class="row rep-done bad" role="alert">
                    <span class="rep-mark" aria-hidden="true"><Icon d=icons::PROB/></span>
                    <span class="two">{api::error_text(&e)}</span>
                </div></div>
            })}
        </section>
    }
}

/// A workbook's sheets, one chip each: pressing one reads it. The one being read or shown is
/// pressed; they pop in one after another.
#[component]
fn SheetChips(
    sheets: Vec<String>,
    current: RwSignal<Option<String>>,
    #[prop(into)] on_pick: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="sheet-chips" role="group" aria-label=words::import::SHEETS>
            {sheets.into_iter().enumerate().map(|(i, s)| {
                let pressed = {
                    let s = s.clone();
                    move || current.get().as_deref() == Some(s.as_str())
                };
                let label = short(&s, 30);
                view! {
                    <button type="button" class="chipb" style=format!("--i: {i}")
                        title=s.clone() aria-pressed=move || pressed().to_string()
                        on:click=move |_| on_pick.run(s.clone())>{label}</button>
                }
            }).collect_view()}
        </div>
    }
}

/// The page's shapes while a sheet is read.
#[component]
fn Bones() -> impl IntoView {
    view! {
        <div class="map-grid" role="status" aria-label=words::import::READING_SHEET>
            {(0..4).map(|i| view! { <div class="grp map-card" style=format!("--i: {i}")><i class="bone"></i><i class="bone lg"></i></div> }).collect_view()}
        </div>
        <div class="grp imp-bones" aria-hidden="true">
            {(0..6).map(|i| view! { <span class="row"><i class="bone" style=format!("width: {}%", [62, 48, 70, 55, 66, 44][i])></i></span> }).collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(send: ImportCheck, send_in: bool, send_out: bool) -> ImportRowDto {
        let date = domain::Date::from_jalali(1405, 7, 14).unwrap();
        ImportRowDto {
            row: 2,
            date: Some(date),
            jalali: Some(date.jalali()),
            arrival: Some(Minutes::hm(8, 30)),
            departure: Some(Minutes::hm(17, 30)),
            unread: None,
            remote: true,
            adds_remote: false,
            check: ImportCheck::Ok,
            send,
            send_in,
            send_out,
            send_in_why: if send_in {
                ImportCheck::Ok
            } else {
                ImportCheck::Unknown
            },
            send_out_why: if send_out {
                ImportCheck::Ok
            } else {
                ImportCheck::Unknown
            },
            pending_in: None,
            pending_out: None,
        }
    }

    /// Only the times the system lacks become requests, each with the note given.
    #[test]
    fn rows_become_the_requests_they_say() {
        let rows = [
            row(ImportCheck::Ok, true, true),
            row(ImportCheck::Ok, false, true),
            row(ImportCheck::InSystem, false, false),
            row(ImportCheck::Future, false, false),
        ];
        let (reqs, after) = requests(&rows, " دورکاری ");
        assert_eq!(after, [None, None, None]);
        let kinds: Vec<(Minutes, PunchKind, String)> = reqs
            .into_iter()
            .map(|r| match r {
                RequestDto::ManualPunch { at, kind, note, .. } => (at, kind, note),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (Minutes::hm(8, 30), PunchKind::In, "دورکاری".to_string()),
                (Minutes::hm(17, 30), PunchKind::Out, "دورکاری".to_string()),
                (Minutes::hm(17, 30), PunchKind::Out, "دورکاری".to_string()),
            ]
        );
        assert_eq!(send_text(&rows[1]), "خروج ارسال می‌شود");
    }

    /// A time waiting at another time goes as an edit: the new one, then the old withdrawn.
    #[test]
    fn a_pending_time_is_replaced() {
        let mut r = row(ImportCheck::Ok, false, true);
        r.send_out_why = ImportCheck::PendingOther;
        r.pending_out = Some(Minutes::hm(16, 0));
        let (reqs, after) = requests(&[r.clone()], "");
        assert_eq!(after, [None, Some(0)]);
        assert!(matches!(
            reqs[1],
            RequestDto::WithdrawPunch { at, kind: PunchKind::Out, .. } if at == Minutes::hm(16, 0)
        ));
        assert_eq!(send_text(&r), "خروج به جای درخواست ۱۶:۰۰ که در انتظار است");
    }

    /// A row's phrase and color: what goes, what is only noted, and what stays aside and why.
    #[test]
    fn a_row_says_how_it_stands() {
        let ok = row(ImportCheck::Ok, true, true);
        assert_eq!(verdict(&ok), ("approved", "درست".to_string(), None));
        let half = row(ImportCheck::Ok, false, true);
        assert_eq!(verdict(&half).2.as_deref(), Some("خروج ارسال می‌شود"));
        let mut edit = half.clone();
        edit.send_out_why = ImportCheck::PendingOther;
        assert_eq!(verdict(&edit).0, "pending");
        let note = row(ImportCheck::Future, false, false);
        assert!(
            verdict(&note)
                .2
                .is_some_and(|m| m.starts_with("فقط یادداشت"))
        );
        let mut bad = row(ImportCheck::BadDate, false, false);
        bad.check = ImportCheck::BadDate;
        assert_eq!(
            verdict(&bad),
            ("deficit", "تاریخ نامعتبر".to_string(), None)
        );
        bad.unread = Some("۱۲ مهر".into());
        assert_eq!(verdict(&bad).2.as_deref(), Some("در فایل: «۱۲ مهر»"));
        let mut had = row(ImportCheck::InSystem, false, false);
        had.check = ImportCheck::InSystem;
        assert_eq!(verdict(&had).0, "idle");
    }
}
