use super::multiplayer::{INK, MINT, PALETTE, icon, line};
use super::*;
use horizon_hooks::pages::Row as Entry;

pub(super) struct Detail {
    rows: Vec<Entry>,
    title: &'static str,
    symbol: usize,
    accent: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Detail {
    pub fn read(page: Page, w: f32, h: f32) -> Option<Self> {
        let Page::Added(id) = page else { return None };
        let p = horizon_hooks::pages::engine::all().get(id)?;
        if !matches!(p.id(), "horizon.multiplayer" | "horizon.voice") {
            return None;
        }
        let mut rows = vec![];
        p.rows(&mut rows);
        let (title, symbol, accent) = Self::section(&rows)?;
        let width = (w - 16.).min(420.).floor();
        let height = (h - 10.).min(282.).floor();
        Some(Self {
            rows,
            title,
            symbol,
            accent,
            x: ((w - width) / 2.).floor(),
            y: ((h - height) / 2.).floor(),
            w: width,
            h: height,
        })
    }

    fn section(rows: &[Entry]) -> Option<(&'static str, usize, u32)> {
        if matches!(
            rows.first(),
            Some(Entry::Heading("horizon.voice.menu.personal"))
        ) {
            return Some(("horizon.mp.audio", 0, MINT));
        }
        if !matches!(
            rows.first(),
            Some(Entry::Button {
                label: "horizon.find.back_admin"
                    | "horizon.land.return"
                    | "horizon.clan.return"
                    | "horizon.plot.return",
                ..
            })
        ) {
            return None;
        }
        rows.iter().find_map(|r| match r {
            Entry::Heading("horizon.find.title") => Some(("horizon.find.title", 1, PALETTE[3])),
            Entry::Heading("horizon.mp.players") => Some(("horizon.mp.players", 1, PALETTE[0])),
            Entry::Heading("horizon.clan.title" | "horizon.clan.allies") => {
                Some(("horizon.clan.title", 2, PALETTE[1]))
            }
            Entry::Heading("horizon.shop.balance") => Some(("horizon.shop.title", 3, PALETTE[2])),
            Entry::Heading("horizon.plot.admin") => Some(("horizon.plot.admin", 4, PALETTE[3])),
            Entry::Heading("horizon.land.title") => Some(("horizon.land.title", 4, PALETTE[3])),
            Entry::Heading("horizon.mp.travel") => Some(("horizon.mp.travel", 5, PALETTE[4])),
            Entry::Heading("horizon.mp.homes") => Some(("horizon.mp.homes", 6, PALETTE[5])),
            Entry::Heading("horizon.graves.title") => Some(("horizon.graves.title", 4, 0xff98aec7)),
            _ => None,
        })
    }

    pub fn layout(&self, state: &mut OptionsUi, s: &Settings) -> (Vec<Widget>, f32, f32, f32) {
        let searching = self.title == "horizon.find.title";
        if state.player_search != searching {
            state.player_search = searching;
            state.scroll = 0.;
            state.settings_search.set_value("");
            state.settings_search.focused = searching;
            state.focus = searching.then_some(FocusId::Search);
        }
        if searching {
            state.settings_search.x = self.x + 10.;
            state.settings_search.y = self.y + 35.;
        }
        let query = state.settings_search.value.trim().to_ascii_lowercase();
        let (top, bottom) = (
            self.y + if searching { 56. } else { 34. },
            self.y + self.h - 34.,
        );
        let x = self.x + 10.;
        let width = self.w - 20.;
        let half = ((width - 6.) / 2.).floor();
        let mut out = vec![];
        let mut bands = ListRows::default();
        let mut y = top + 2.;
        let guide = self.rows.iter().find_map(|row| match row {
            Entry::Heading("horizon.mp.empty") if self.symbol == 1 => Some("players"),
            Entry::Heading("horizon.mp.empty") if self.symbol == 5 => Some("travel"),
            Entry::Button {
                label: "horizon.clan.create",
                ..
            } => Some("clan"),
            Entry::Button {
                label: "horizon.mp.go",
                active: false,
                ..
            } => Some("home"),
            Entry::Button {
                label: "horizon.land.claim",
                active: true,
                ..
            } => Some("land"),
            _ => None,
        });
        if let Some(key) = guide {
            bands.begin(&out, y);
            out.push(Widget {
                x,
                y,
                w: width,
                h: 48.,
                list: true,
                row: 0,
                kind: WKind::Text {
                    text: tr(&format!("horizon.guide.{key}")),
                    color: self.accent,
                    centered: true,
                },
            });
            y += 55.;
            bands.end(&mut out, y);
        }
        let mut back = None;
        for (i, row) in state.list_rows(s).into_iter().enumerate() {
            if i == 0
                && self.symbol != 0
                && let Row::Buttons(mut a, None) = row
            {
                a.x = x;
                a.y = bottom + 7.;
                a.w = width - 100.;
                back = Some(a);
                continue;
            }
            if matches!(&row,Row::Heading(key) if key==self.title || (guide.is_some() && key=="horizon.mp.empty"))
            {
                continue;
            }
            let mut row = row;
            if searching
                && let Row::Buttons(a, _) = &mut row
                && let WKind::Button {
                    label,
                    act: Act::PageRow(_, r),
                    ..
                } = &mut a.kind
                && let Some(Entry::Cycle {
                    value: horizon_hooks::pages::Label::Value(name),
                    ..
                }) = self.rows.get(*r)
            {
                if !name.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                *label = Text::literal(name.clone());
            }
            bands.begin(&out, y);
            match row {
                Row::Buttons(mut a, b) => {
                    a.x = x;
                    a.y = y;
                    a.w = if b.is_some() { half } else { width };
                    out.push(a);
                    if let Some(mut b) = b {
                        b.x = x + half + 6.;
                        b.y = y;
                        b.w = half;
                        out.push(b);
                    }
                    y += 25.;
                }
                Row::Big(opt) => {
                    out.push(option_widget(s, opt, x, y, width));
                    y += 25.;
                }
                Row::Heading(_) | Row::Note(_) => {
                    let (text, color) = match row {
                        Row::Heading(k) => (tr(&k), self.accent),
                        Row::Note(v) => (Text::literal(v), 0xffc2d1de),
                        _ => unreachable!(),
                    };
                    out.push(Widget {
                        x,
                        y: y + 3.,
                        w: width,
                        h: 10.,
                        kind: WKind::Text {
                            text,
                            color,
                            centered: false,
                        },
                        list: true,
                        row: 0,
                    });
                    y += 17.;
                }
                _ => continue,
            }
            bands.end(&mut out, y);
        }
        if searching && out.is_empty() {
            bands.begin(&out, y);
            out.push(Widget {
                x,
                y: y + 6.,
                w: width,
                h: 10.,
                kind: WKind::Text {
                    text: tr("horizon.find.none"),
                    color: self.accent,
                    centered: false,
                },
                list: true,
                row: 0,
            });
            y += 22.;
            bands.end(&mut out, y);
        }
        let content = y - top;
        state.clamp_scroll(top, bottom, content);
        for wd in &mut out {
            wd.list = true;
            wd.y -= state.scroll;
        }
        state.row_bands = bands
            .bands
            .into_iter()
            .map(|v| v.map(|y| y - state.scroll))
            .collect();
        if let Some(back) = back {
            out.push(back);
        }
        out.push(button(
            x + width - 94.,
            bottom + 7.,
            94.,
            tr("gui.done"),
            Act::Done,
        ));
        (out, top, bottom, content)
    }

    pub fn frame(&self, b: &mut HudBatch, a: &HudAtlas) {
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        b.fill(a, x - 2., y + 3., w + 4., h, 0x77000000);
        b.fill(a, x, y, w, h, 0xf5101923);
        b.fill(a, x, y, w, 2., self.accent);
        b.fill(a, x + 10., y + 6., 24., 24., INK);
        icon(b, a, self.symbol, x + 13., y + 9., self.accent);
        line(b, a, &tr(self.title), x + 41., y + 14., w - 124., u32::MAX);
        let brand = Text::literal("H O R I Z O N");
        b.text_styled(
            a,
            &brand,
            x + w - a.font.width_text(&brand) - 10.,
            y + 14.,
            self.accent,
            false,
        );
        b.fill(a, x + 10., y + h - 33., w - 20., 1., 0xff334755);
    }

    pub fn paint(
        &self,
        b: &mut HudBatch,
        a: &HudAtlas,
        wd: &Widget,
        hot: bool,
        slider: Option<f32>,
    ) {
        use crate::widgets::{self, Narratable};
        let (x, y, w, h) = (wd.x, wd.y, wd.w, wd.h);
        let rect = [x, y, w, h];
        let (label, active, entry) = match &wd.kind {
            WKind::Text {
                text,
                centered: true,
                ..
            } => {
                b.fill(a, x, y, w, h, 0xff1c2c3a);
                b.fill(a, x, y, 2., h, self.accent);
                b.fill(a, x + 10., y + 8., 32., 32., INK);
                icon(b, a, self.symbol, x + 17., y + 15., self.accent);
                let lines = a.font.split(text, w - 62.);
                let count = lines.len().min(3);
                let first = y + ((h - count as f32 * 12.) / 2.).floor() + 2.;
                for (i, t) in lines.iter().take(count).enumerate() {
                    line(
                        b,
                        a,
                        t,
                        x + 52.,
                        first + i as f32 * 12.,
                        w - 62.,
                        0xffdee9f5,
                    );
                }
                return;
            }
            WKind::Text { text, color, .. } => {
                if *color == self.accent {
                    b.fill(a, x, y, 2., 9., self.accent);
                }
                line(b, a, text, x + 6., y, w - 10., *color);
                return;
            }
            WKind::Button { label, active, act } => {
                let entry = match act {
                    Act::PageRow(_, i) => self.rows.get(*i),
                    Act::Done => {
                        widgets::declare_action(widgets::Action::Done, rect, true);
                        None
                    }
                    _ => None,
                };
                widgets::record(&label.plain(), rect, *active);
                widgets::widget_cursor(hot, *active);
                widgets::narratable(|| {
                    Narratable::button(label.plain(), rect, *active).hovered(hot)
                });
                (label, *active, entry)
            }
            WKind::Slider { label, .. } => {
                let kind = widgets::Kind::Slider {
                    value: slider.unwrap_or_default(),
                    track: [x + 4., w - 8.],
                };
                widgets::record_as(&label.plain(), rect, true, kind);
                widgets::target_as(rect, kind);
                widgets::slider_cursor(hot, true, false);
                widgets::narratable(|| Narratable::slider(label.plain(), rect, true).hovered(hot));
                (label, true, None)
            }
            _ => return,
        };
        let accent = if active { self.accent } else { 0xff738291 };
        let fg = if !active {
            0xff8794a0
        } else if !wd.list {
            accent
        } else {
            0xfff2f7ff
        };
        b.fill(
            a,
            x,
            y,
            w,
            h,
            if hot && active { accent } else { 0xff273948 },
        );
        b.fill(
            a,
            x + 1.,
            y + 1.,
            w - 2.,
            h - 2.,
            if hot && active {
                0xff304759
            } else if active {
                0xff1c2c3a
            } else {
                0xff16212c
            },
        );
        if let Some(value) = slider {
            let pos = (value.clamp(0., 1.) * (w - 8.)).round();
            line(b, a, label, x + 8., y + 3., w - 16., fg);
            b.fill(a, x + 4., y + 15., w - 8., 2., INK);
            b.fill(a, x + 4., y + 15., pos, 2., accent);
            b.fill(a, x + 2. + pos, y + 13., 4., 6., accent);
        } else if let Some(Entry::Toggle { label, on }) = entry {
            line(b, a, &tr(label), x + 8., y + 6., w - 44., fg);
            b.fill(
                a,
                x + w - 30.,
                y + 5.,
                22.,
                10.,
                if *on { accent } else { 0xff566878 },
            );
            b.fill(
                a,
                x + w - if *on { 17. } else { 29. },
                y + 6.,
                8.,
                8.,
                if *on { INK } else { u32::MAX },
            );
        } else {
            let cycle =
                self.title != "horizon.find.title" && matches!(entry, Some(Entry::Cycle { .. }));
            if cycle {
                for i in 0..5 {
                    b.fill(
                        a,
                        x + w - 14. + i as f32,
                        y + 8. + i.min(4 - i) as f32,
                        1.,
                        2.,
                        accent,
                    );
                }
            } else if wd.list {
                b.fill(a, x, y, 2., h, accent);
            }
            let room = w - if cycle { 28. } else { 16. };
            let left = if wd.list {
                x + 8.
            } else {
                x + ((w - a.font.width_text(label)) / 2.).floor().max(8.)
            };
            line(b, a, label, left, y + 6., room, fg);
        }
    }
}
