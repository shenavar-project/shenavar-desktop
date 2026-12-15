//! Drawings that move (asked 1405/09/24: "add more animations and graphics"), the same as the
//! phone's (`lib/ui/art.dart` in the mobile repo): «همه‌چیز مرتب است»'s calendar page with its check,
//! and the tray of an empty list. CSS draws them in once (ui/style.css, `.art`); every animation is
//! an entrance whose end is the element's own style, so under reduced motion they stand finished.

use leptos::prelude::*;

/// A calendar page that pops in, a check drawn across it, three sparkles that twinkle once, in the
/// approved green.
#[component]
pub fn AllClear() -> impl IntoView {
    view! {
        <svg class="art art-clear" viewBox="0 0 120 120" aria-hidden="true">
            <g class="art-page">
                <rect class="art-fill" x="20" y="26" width="80" height="78" rx="16"></rect>
                <path class="art-band" d="M20 46V42a16 16 0 0 1 16-16h48a16 16 0 0 1 16 16v4z"></path>
                <rect class="art-line" x="20" y="26" width="80" height="78" rx="16"></rect>
                <path class="art-line art-rings" d="M44 18v16M76 18v16"></path>
            </g>
            <path class="art-check" pathLength="1" d="M42 72l13 13 25-27"></path>
            <path class="art-spark s1" d="M106 17Q106 28 117 28Q106 28 106 39Q106 28 95 28Q106 28 106 17z"></path>
            <path class="art-spark s2" d="M11 52Q11 60 19 60Q11 60 11 68Q11 60 3 60Q11 60 11 52z"></path>
            <path class="art-spark s3" d="M105 91Q105 98 112 98Q105 98 105 105Q105 98 98 98Q105 98 105 91z"></path>
        </svg>
    }
}

/// A ring of small dots flying out of a badge once, when every request arrived (in a `.badge-ok`).
pub fn burst() -> impl IntoView {
    view! {
        <span class="burst" aria-hidden="true">
            {(0..10)
                .map(|i| view! { <i style=format!("--a: {}deg", i * 36 + if i % 2 == 1 { 11 } else { 0 })></i> })
                .collect_view()}
        </span>
    }
}

/// An empty list: a tray, and a sheet that drops into it, in the accent.
#[component]
pub fn Tray() -> impl IntoView {
    view! {
        <svg class="art art-tray" viewBox="0 0 120 120" aria-hidden="true">
            <g class="art-sheet">
                <rect class="art-paper" x="44" y="24" width="32" height="56" rx="6"></rect>
                <path class="art-ink" d="M52 38h16M52 48h16M52 58h10"></path>
            </g>
            <g class="art-box">
                <path class="art-fill" d="M16 74H40L46 84H74L80 74H104L98 100Q97 104 92 104H28Q23 104 22 100z"></path>
                <path class="art-line" d="M16 74H40L46 84H74L80 74H104L98 100Q97 104 92 104H28Q23 104 22 100z"></path>
            </g>
        </svg>
    }
}
