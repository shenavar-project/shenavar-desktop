//! A day's hours in a tube of glass lying on its side, right to left: the hours it was worked and its
//! leaves as colored liquid, and the core hours behind them. From 7 to 19, or further where the day goes
//! further. Each stretch runs out of its start and rocks once as it stops.

use domain::Minutes;
use leptos::prelude::*;

use crate::format::num;

/// One stretch of the day. `class` is its color: `presence`, `leave`, `penalty`, with `unapproved`
/// beside them while the system hasn't approved it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    pub from: Minutes,
    pub to: Minutes,
    pub class: &'static str,
    /// The pointer's tooltip.
    pub tip: String,
}

/// The whole hours the bar runs between: 7 and 19, or what the day needs.
pub fn reach(times: impl Iterator<Item = Minutes>) -> (i32, i32) {
    times.fold((7, 19), |(lo, hi), t| {
        (lo.min(t.0.div_euclid(60)), hi.max((t.0 + 59) / 60))
    })
}

/// The hours named under it: the even ones, not at its ends, no more than fit.
pub fn ticks(lo: i32, hi: i32) -> Vec<i32> {
    let step = if hi - lo > 18 { 4 } else { 2 };
    (lo + 1..hi).filter(|h| h % step == 0).collect()
}

#[component]
pub fn Axis(
    bars: Vec<Bar>,
    core: (Minutes, Minutes),
    /// The hours that count, when the rules limit them: the rest is hatched, with these tooltips.
    #[prop(default = None)]
    counts: Option<(Minutes, Minutes, String, String)>,
    /// Punches without a pair.
    #[prop(default = Vec::new())]
    lone: Vec<(Minutes, String)>,
    /// What it shows, in words.
    label: String,
    /// The hours a request asks for, drawn over the rest: they slide as they are typed.
    #[prop(optional)]
    asked: Option<Signal<Option<(Minutes, Minutes)>>>,
    /// The whole hours it runs between, when what is on it doesn't decide them alone.
    #[prop(optional)]
    ends: Option<(i32, i32)>,
) -> impl IntoView {
    let (lo, hi) = ends.unwrap_or_else(|| {
        reach(
            bars.iter()
                .flat_map(|b| [b.from, b.to])
                .chain(lone.iter().map(|l| l.0)),
        )
    });
    let width = f64::from((hi - lo) * 60);
    let at = move |m: Minutes| (f64::from(m.0 - lo * 60) / width * 100.0).clamp(0.0, 100.0);
    let place =
        move |a: Minutes, b: Minutes| format!("right: {:.2}%; width: {:.2}%", at(a), at(b) - at(a));
    let (start, end) = (Minutes(lo * 60), Minutes(hi * 60));
    view! {
        <div class="axis" role="img" aria-label=label>
            <div class="axis-t">
                <span class="core" style=place(core.0, core.1)></span>
                <span class="pipe">
                {counts.map(|(from, until, before, after)| view! {
                    {(from > start).then(|| view! { <span class="outside" style=place(start, from) title=before></span> })}
                    {(until < end).then(|| view! { <span class="outside" style=place(until, end) title=after></span> })}
                })}
                {bars.into_iter().enumerate().map(|(n, b)| view! {
                    <span class=format!("run {}", b.class) style=format!("{}; --i: {n}", place(b.from, b.to)) title=b.tip></span>
                }).collect_view()}
                {asked.map(|asked| {
                    // Where it was last stays while the field is being typed again.
                    let held = Memo::new(move |was: Option<&Option<(Minutes, Minutes)>>| {
                        asked.get().or_else(|| was.copied().flatten())
                    });
                    move || held.get().is_some().then(|| view! {
                        <span class="run asked" class:gone=move || asked.get().is_none()
                            style=move || held.get().map(|(a, b)| format!("{}; --i: 1", place(a, b)))></span>
                    })
                })}
                </span>
                {lone.into_iter().map(|(m, tip)| view! {
                    <span class="lone" style=format!("right: {:.2}%", at(m)) title=tip></span>
                }).collect_view()}
            </div>
            <div class="axis-h" aria-hidden="true">
                {ticks(lo, hi).into_iter().map(|h| view! {
                    <span style=format!("right: {:.2}%", at(Minutes(h * 60)))>{num(h)}</span>
                }).collect_view()}
            </div>
        </div>
    }
}

/// The axis of a day being tried (`/simulator`): the same tube, but its stretches slide and stretch as
/// the hours change instead of running in again, and so does the scale.
#[component]
pub fn LiveAxis(
    bars: Memo<Vec<Bar>>,
    core: Memo<(Minutes, Minutes)>,
    label: &'static str,
) -> impl IntoView {
    let ends = Memo::new(move |_| {
        let core = core.get();
        bars.with(|b| {
            reach(
                b.iter()
                    .flat_map(|b| [b.from, b.to])
                    .chain([core.0, core.1]),
            )
        })
    });
    let place = move |a: Minutes, b: Minutes| {
        let (lo, hi) = ends.get();
        let at = |m: Minutes| {
            (f64::from(m.0 - lo * 60) / f64::from((hi - lo) * 60) * 100.0).clamp(0.0, 100.0)
        };
        format!(
            "right: {:.2}%; width: {:.2}%",
            at(a),
            (at(b) - at(a)).max(0.0)
        )
    };
    // The second leave stays the second leave while its hours change.
    let keys = Memo::new(move |_| bars.with(|b| keyed(b)));
    view! {
        <div class="axis live" role="img" aria-label=label>
            <div class="axis-t">
                <span class="core" style=move || { let c = core.get(); place(c.0, c.1) }></span>
                <span class="pipe">
                    <For each=move || keys.get() key=|k| *k let((class, n))>
                        {
                            let held = Memo::new(move |was: Option<&Option<(Minutes, Minutes)>>| {
                                bars.with(|b| b.iter().filter(|b| b.class == class).nth(n).map(|b| (b.from, b.to)))
                                    .or_else(|| was.copied().flatten())
                            });
                            view! {
                                <span class=format!("run {class}")
                                    style=move || held.get().map(|(a, b)| format!("{}; --i: {n}", place(a, b)))></span>
                            }
                        }
                    </For>
                </span>
            </div>
            <div class="axis-h" aria-hidden="true">
                <For each=move || { let (lo, hi) = ends.get(); ticks(lo, hi) } key=|h| *h let:h>
                    <span style=move || place(Minutes(h * 60), Minutes(h * 60))>{num(h)}</span>
                </For>
            </div>
        </div>
    }
}

/// Each stretch by its color and its place among its own.
fn keyed(bars: &[Bar]) -> Vec<(&'static str, usize)> {
    let nth = |i: usize| {
        bars[..i]
            .iter()
            .filter(|b| b.class == bars[i].class)
            .count()
    };
    (0..bars.len()).map(|i| (bars[i].class, nth(i))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reaches_as_far_as_the_day() {
        assert_eq!(reach([].into_iter()), (7, 19));
        assert_eq!(
            reach([Minutes::hm(8, 0), Minutes::hm(17, 0)].into_iter()),
            (7, 19)
        );
        assert_eq!(
            reach([Minutes::hm(6, 40), Minutes::hm(21, 5)].into_iter()),
            (6, 22)
        );
        assert_eq!(reach([Minutes::hm(21, 0)].into_iter()), (7, 21));
    }

    #[test]
    fn it_names_the_even_hours() {
        assert_eq!(ticks(7, 19), [8, 10, 12, 14, 16, 18]);
        assert_eq!(ticks(0, 24), [4, 8, 12, 16, 20]);
    }

    #[test]
    fn a_stretch_keeps_its_place_among_its_own() {
        let bar = |class| Bar {
            from: Minutes::hm(8, 0),
            to: Minutes::hm(9, 0),
            class,
            tip: String::new(),
        };
        let all = [bar("presence"), bar("leave"), bar("presence")];
        assert_eq!(
            keyed(&all),
            [("presence", 0), ("leave", 0), ("presence", 1)]
        );
        assert_eq!(keyed(&all[1..]), [("leave", 0), ("presence", 0)]);
    }
}
