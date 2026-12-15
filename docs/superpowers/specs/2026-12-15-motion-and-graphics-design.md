# More motion and drawings (1.0.1)

Asked 1405/09/24: "for the both platforms, add more animations and graphics if you can", before releasing
1.0.1. The phone's half (and its iPhone update notice) is in the mobile repo
(`docs/specs/2026-12-15-iphone-notice-motion-graphics-design.md`); the drawings are the same on both.

The app already moves a lot (page-in, the cells' wave, the ring's sweep, counting figures, the send pill). What
is still plain:

1. **Drawn «همه‌چیز مرتب است»** (`art::AllClear`, the issues page): a calendar page that pops in, a check
   drawn across it (`draw`) and three sparkles that twinkle once, in the approved green. Replaces the round
   check icon.
2. **Drawn empty lists** (`art::Tray`): the requests page's «این دوره مرخصی نداری.», «… مجوز اضافه‌کار
   نداری.» and «… ورود یا خروج دستی نفرستاده‌ای.» show a small tray a sheet drops into, above the line.
3. **The sync button turns** while syncing: its arrows spin (`spin`), and stop when it ends.
4. **A burst when everything arrived**: the send pill's check sends out a ring of small dots once.

Entrance animations use fill `backwards` (ui/CLAUDE.md: WebKitGTK flashes a finished `both`); every new
keyframe is in the `prefers-reduced-motion` block, where the drawings show their end and nothing turns.
