//! A compact dashboard for the multiplayer entry page. The same geometry drives
//! mouse hit testing, focus navigation, narration and painting.
use super::*;
use horizon_hooks::pages::Row as Entry;

pub(super) const MINT: u32 = 0xff68e7bd;
pub(super) const INK: u32 = 0xff101b25;
pub(super) const PALETTE: [u32; 6] = [
    0xff74d7ff, 0xffffbd70, 0xff70e5aa, 0xffbfa3ff, 0xff64e1dc, 0xffff9486,
];
const CAPTIONS: [&str; 6] = ["people", "guild", "trade", "plot", "trip", "house"];
// Nine-pixel silhouettes: microphone, people, banner, gem, shield, compass, cottage.
const ART: [[u16; 9]; 7] = [
    [56, 56, 56, 186, 186, 130, 124, 16, 56],
    [96, 246, 111, 6, 240, 510, 511, 507, 0],
    [511, 130, 170, 186, 170, 130, 198, 108, 56],
    [124, 170, 273, 511, 170, 84, 40, 16, 0],
    [56, 254, 443, 443, 443, 254, 108, 56, 16],
    [56, 198, 269, 282, 313, 177, 353, 198, 56],
    [16, 56, 124, 254, 511, 130, 186, 186, 186],
];

pub(super) struct Hub {
    pub widgets: Vec<Widget>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    voice: bool,
    hint: Text,
    notice: Text,
}

impl Hub {
    pub fn read(page: Page, w: f32, h: f32) -> Option<Self> {
        let Page::Added(id) = page else { return None };
        if pages::title(id) != "horizon.mp.title" || w < 300. || h < 222. {
            return None;
        }
        let mut rows = Vec::new();
        horizon_hooks::pages::engine::all().get(id)?.rows(&mut rows);
        Self::from_rows(id, w, h, &rows)
    }
    fn from_rows(id: usize, w: f32, h: f32, rows: &[Entry]) -> Option<Self> {
        let Entry::Toggle {
            label: "horizon.voice.menu.enabled",
            on,
        } = rows.first()?
        else {
            return None;
        };
        let Entry::Heading(hint) = rows.get(2)? else {
            return None;
        };
        let plots = matches!(
            rows.get(3),
            Some(Entry::Button {
                label: "horizon.land.title",
                ..
            })
        );
        if (rows.len() == 3 || plots)
            && matches!(
                rows[1],
                Entry::Button {
                    label: "horizon.mp.audio",
                    ..
                }
            )
        {
            let width = (w - 16.).min(310.).floor();
            let height = if plots { 180. } else { 133. };
            let x = ((w - width) / 2.).floor();
            let y = ((h - height) / 2.).floor();
            let mut voice = button(
                x + 8.,
                y + 25.,
                width - 16.,
                generic("horizon.voice.menu.enabled", on_off(*on)),
                Act::PageRow(id, 0),
            );
            voice.h = 38.;
            let mut audio = button(
                x + 8.,
                y + 69.,
                width - 16.,
                tr("horizon.mp.audio"),
                Act::PageRow(id, 1),
            );
            audio.row = 1;
            audio.h = 30.;
            let mut widgets = vec![voice, audio];
            if let Some(Entry::Button {
                label: "horizon.land.title",
                active,
                ..
            }) = rows.get(3)
            {
                let mut plot = button(
                    x + 8.,
                    y + 105.,
                    width - 16.,
                    tr("horizon.land.title"),
                    Act::PageRow(id, 3),
                );
                plot.h = 40.;
                plot.row = 7;
                widgets.push(if *active { plot } else { inactive(plot) });
            }
            let done = button(
                x + width - 96.,
                y + height - 28.,
                88.,
                tr("gui.done"),
                Act::Done,
            );
            widgets.push(done);
            return Some(Self {
                widgets,
                x,
                y,
                width,
                height,
                voice: *on,
                hint: tr(hint),
                notice: Text::empty(),
            });
        }
        let width = (w - 16.).min(420.).floor();
        let height = (h - 10.).min(282.).floor();
        let x = ((w - width) / 2.).floor();
        let y = ((h - height) / 2.).floor();
        let half = ((width - 22.) / 2.).floor();
        let card = ((height - 112.) / 3.).floor();
        let mut widgets = Vec::new();
        let mut add = |r: usize, l: f32, t: f32, bw: f32, bh: f32| {
            let (label, active) = match &rows[r] {
                Entry::Button { label, active, .. } => (tr(label), *active),
                Entry::Toggle { label, on } => (generic(label, on_off(*on)), true),
                _ => return,
            };
            let mut wd = button(x + l, y + t, bw, label, Act::PageRow(id, r));
            wd.h = bh;
            wd.row = r;
            widgets.push(if active { wd } else { inactive(wd) });
        };
        rows.get(9)?;
        add(0, 8., 24., half, 33.);
        add(1, 14. + half, 24., half, 33.);
        for i in 0..6 {
            add(
                i + 4,
                8. + (i % 2) as f32 * (half + 6.),
                63. + (i / 2) as f32 * (card + 4.),
                half,
                card,
            );
        }
        let grave = matches!(
            rows.get(10),
            Some(Entry::Button {
                label: "horizon.graves.title",
                ..
            })
        );
        if grave {
            add(10, 8., height - 25., half, 19.);
        }
        let mut done = button(
            x + width - 96.,
            y + height - 25.,
            88.,
            tr("gui.done"),
            Act::Done,
        );
        done.h = 19.;
        widgets.push(done);
        let mut notice = Text::empty();
        for entry in &rows[10..] {
            match entry {
                Entry::Note(s) if s.starts_with("TPA · ") => {
                    notice = Text::literal(s.clone())
                        .append("  ·  ")
                        .append(tr("horizon.mp.request_hint"));
                    break;
                }
                Entry::Note(s) => notice = Text::literal(s.clone()),
                Entry::Heading(k) => notice = tr(k),
                _ => {}
            }
        }
        Some(Self {
            widgets,
            x,
            y,
            width,
            height,
            voice: *on,
            hint: tr(hint),
            notice,
        })
    }
    pub fn paint(&self, ui_state: &OptionsUi, b: &mut HudBatch, a: &HudAtlas, cursor: (f32, f32)) {
        let (x, y, w, h) = (self.x, self.y, self.width, self.height);
        b.fill(a, x - 2., y + 3., w + 4., h, 0x77000000);
        b.fill(a, x, y, w, h, 0xf5101923);
        b.fill(a, x, y, w, 2., MINT);
        b.text_styled(a, &tr("horizon.mp.title"), x + 10., y + 9., u32::MAX, true);
        let brand = Text::literal("H O R I Z O N");
        b.text_styled(
            a,
            &brand,
            x + w - a.font.width_text(&brand) - 10.,
            y + 9.,
            MINT,
            false,
        );
        line(b, a, &self.notice, x + 9., y + h - 37., w - 18., 0xffc2d1de);
        for (index, wd) in self.widgets.iter().enumerate() {
            let WKind::Button { label, active, act } = &wd.kind else {
                continue;
            };
            let (l, t, r, d) = (wd.x, wd.y, wd.w, wd.h);
            let rect = [l, t, r, d];
            let hot = *active
                && (ui::hovered(cursor, l, t, r, d)
                    || ui_state
                        .focus
                        .as_ref()
                        .is_some_and(|f| matches_focus(f, index, wd)));
            let done = matches!(act, Act::Done);
            if done {
                crate::widgets::declare_action(crate::widgets::Action::Done, rect, true);
            }
            crate::widgets::narratable(|| {
                crate::widgets::Narratable::button(label.plain(), rect, *active)
            });
            let tile = (4..10).contains(&wd.row);
            let color = if !active {
                0xff71808c
            } else if tile {
                PALETTE[wd.row - 4]
            } else {
                MINT
            };
            let fg = if *active { 0xfff2f7ff } else { 0xff9daab4 };
            b.fill(a, l, t, r, d, if hot { color } else { 0xff233343 });
            b.fill(
                a,
                l + 1.,
                t + 1.,
                r - 2.,
                d - 2.,
                if hot {
                    0xff304759
                } else if !active {
                    0xff16212c
                } else {
                    0xff1c2c3a
                },
            );
            let mid = t + (d / 2.).floor();
            if done || wd.row == 10 {
                let tx = l + ((r - a.font.width_text(label)) / 2.).floor().max(3.);
                line(
                    b,
                    a,
                    label,
                    tx,
                    mid - 4.,
                    r - 6.,
                    if done { MINT } else { 0xffffc17c },
                );
            } else if tile {
                b.fill(a, l, t, 2., d, color);
                b.fill(a, l + 7., mid - 12., 24., 24., INK);
                icon(b, a, wd.row - 3, l + 10., mid - 9., color);
                line(b, a, label, l + 36., mid - 10., r - 39., fg);
                let desc = if *active {
                    tr(&format!("horizon.cards.{}", CAPTIONS[wd.row - 4]))
                } else {
                    tr("horizon.cards.locked")
                };
                line(
                    b,
                    a,
                    &desc,
                    l + 36.,
                    mid + 3.,
                    r - 39.,
                    if hot { color } else { 0xffa6b9c9 },
                );
            } else if wd.row == 0 {
                icon(
                    b,
                    a,
                    0,
                    l + 6.,
                    mid - 9.,
                    if self.voice { MINT } else { 0xff9cabb7 },
                );
                line(
                    b,
                    a,
                    &tr("horizon.voice.menu.enabled"),
                    l + 28.,
                    mid - 10.,
                    r - 60.,
                    fg,
                );
                line(b, a, &self.hint, l + 28., mid + 3., r - 32., 0xffb9cad6);
                b.fill(
                    a,
                    l + r - 28.,
                    mid - 10.,
                    22.,
                    10.,
                    if self.voice { MINT } else { 0xff566878 },
                );
                b.fill(
                    a,
                    l + r - if self.voice { 15. } else { 27. },
                    mid - 9.,
                    8.,
                    8.,
                    if self.voice { INK } else { u32::MAX },
                );
            } else {
                for (i, offset) in [3., 10., 6.].into_iter().enumerate() {
                    let sy = mid - 7. + i as f32 * 6.;
                    b.fill(a, l + 8., sy, 18., 2., MINT);
                    b.fill(a, l + 8. + offset, sy - 2., 4., 6., MINT);
                }
                line(b, a, label, l + 32., mid - 4., r - 36., fg);
            }
        }
    }
}
pub(super) fn icon(b: &mut HudBatch, a: &HudAtlas, id: usize, x: f32, y: f32, color: u32) {
    for (row, bits) in ART[id].iter().enumerate() {
        for col in 0..9 {
            if bits & (256 >> col) != 0 {
                b.fill(a, x + col as f32 * 2., y + row as f32 * 2., 2., 2., color);
            }
        }
    }
}
pub(super) fn line(b: &mut HudBatch, a: &HudAtlas, t: &Text, x: f32, y: f32, w: f32, color: u32) {
    if t.is_empty() {
        return;
    }
    if a.font.width_text(t) <= w {
        b.text_styled(a, t, x, y, color, false);
    } else {
        let mut s = t.plain();
        while !s.is_empty() && a.font.width(&s) + a.font.width("...") > w {
            s.pop();
        }
        b.text_styled(a, &Text::literal(format!("{s}...")), x, y, color, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_targets_fit_without_overlap() {
        let mut rows = vec![
            Entry::Toggle {
                label: "horizon.voice.menu.enabled",
                on: true,
            },
            Entry::button("horizon.mp.audio"),
            Entry::Heading("horizon.voice.input.hint.ptt"),
            Entry::Heading("horizon.mp.social"),
        ];
        for i in 0..6 {
            rows.push(Entry::button("horizon.mp.travel").active(i != 2));
        }
        rows.push(Entry::button("horizon.graves.title"));
        for (w, h) in [(300., 222.), (320., 240.), (480., 270.), (960., 540.)] {
            let compact = Hub::from_rows(2, w, h, &rows[..3]).unwrap();
            assert_eq!(compact.widgets.len(), 3);
            assert!(compact.widgets[0].y + compact.widgets[0].h < compact.widgets[1].y);
            assert!(compact.widgets[1].y + compact.widgets[1].h < compact.widgets[2].y);
            let hub = Hub::from_rows(2, w, h, &rows).unwrap();
            assert_eq!(hub.widgets.len(), 10);
            assert!(matches!(
                hub.widgets[4].kind,
                WKind::Button {
                    active: false,
                    act: Act::PageRow(2, 6),
                    ..
                }
            ));
            for (i, a) in hub.widgets.iter().enumerate() {
                assert!(a.x >= 0. && a.y >= 0. && a.x + a.w <= w && a.y + a.h <= h);
                for b in &hub.widgets[..i] {
                    assert!(
                        a.x + a.w <= b.x
                            || b.x + b.w <= a.x
                            || a.y + a.h <= b.y
                            || b.y + b.h <= a.y
                    );
                }
            }
        }
        rows[0] = Entry::button("horizon.land.return");
        assert!(Hub::from_rows(2, 480., 270., &rows).is_none());
    }
}
