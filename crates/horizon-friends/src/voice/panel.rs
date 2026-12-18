use horizon_platform::pages::{Act, Label, Page, Place, Row};
use std::sync::Mutex;
pub const ID: &str = "horizon.multiplayer";
// Keep the server modules available while the pause menu is limited to audio.
const COMPACT: bool = true;
pub struct Panel;
pub static PANEL: Panel = Panel;
#[derive(Default, Copy, Clone, PartialEq)]
enum Section {
    #[default]
    Main,
    Players,
    Travel,
    Homes,
    Grave,
}
#[derive(Default)]
struct State {
    admin: bool,
    size: Option<i32>,
    picker: Option<Vec<(Option<u128>, String)>>,
    recipient: Option<u128>,
    section: Section,
    voice: bool,
    hint: &'static str,
    players: Vec<(u128, String)>,
    selected: Option<u128>,
    muted: bool,
    volume: u16,
    menu: Option<crate::travel::Menu>,
    shop: bool,
    purchase: Option<(u64, std::time::Instant)>,
    roster: bool,
    clan: bool,
    land: bool,
    release: Option<(i32, i32, std::time::Instant)>,
    permission: usize,
    index: usize,
    confirm: Option<(String, std::time::Instant)>,
    pending: Option<Action>,
}
#[derive(Debug, PartialEq)]
pub enum Action {
    Settings,
    Voice(bool),
    Command(String),
    Payment(String),
    Draft(&'static str),
    Mute(u128, bool),
    Volume(u128, u16),
}
static STATE: Mutex<State> = Mutex::new(State {
    admin: false,
    size: None,
    picker: None,
    recipient: None,
    section: Section::Main,
    voice: false,
    hint: "horizon.voice.menu.off",
    players: Vec::new(),
    selected: None,
    muted: false,
    volume: 100,
    menu: None,
    shop: false,
    purchase: None,
    roster: false,
    clan: false,
    land: false,
    release: None,
    permission: 0,
    index: 0,
    confirm: None,
    pending: None,
});
pub fn receive(data: &[u8]) {
    if let Some(mut m) = crate::travel::Menu::decode(data) {
        let mut s = STATE.lock().unwrap();
        if let Some(old) = s.menu.as_ref() {
            if m.message.is_empty() {
                m.message = old.message.clone();
            }
            if old.homes != m.homes {
                s.index = 0;
                s.confirm = None;
            }
        }
        if !m
            .land
            .as_ref()
            .and_then(|l| l.island.as_ref())
            .is_some_and(|v| v.admin)
        {
            s.admin = false;
        }
        if !m.land.as_ref().is_some_and(|l| {
            if s.admin {
                l.island.as_ref().is_some_and(|v| v.admin)
            } else {
                l.mine
            }
        }) {
            s.picker = None;
        }
        if m.land.is_none() {
            s.land = false;
        }
        if !m
            .land
            .as_ref()
            .is_some_and(|l| l.mine && s.release.is_some_and(|(x, z, _)| (l.x, l.z) == (x, z)))
        {
            s.release = None;
        }
        if m.clan.is_none() {
            s.clan = false;
        }
        if m.shop.is_none() {
            s.shop = false;
        }
        if m.shop.as_ref().and_then(|v| v.sale.as_ref()).map(|v| v.id) != s.purchase.map(|v| v.0) {
            s.purchase = None;
        }
        s.menu = Some(m);
    }
}
pub fn take() -> Option<Action> {
    STATE.lock().unwrap().pending.take()
}
pub fn reset() {
    set_group(0);
    *STATE.lock().unwrap() = State::default();
}
pub fn update(mut players: Vec<(u128, String)>, config: &super::Config) {
    players.sort_unstable_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut s = STATE.lock().unwrap();
    s.voice = config.enabled;
    s.hint = if !config.enabled {
        "horizon.mp.enable_hint"
    } else if config.mic_muted {
        "horizon.voice.input.hud.muted"
    } else if config.open_mic {
        "horizon.voice.input.hint.open"
    } else {
        "horizon.voice.input.hint.ptt"
    };
    s.players = players;
    if s.picker.is_some() {
        let mut picker = s.picker.take().unwrap();
        // Keep a stable action id for each name while the list changes.
        let mut known: std::collections::HashSet<_> = picker.iter().map(|p| p.0).collect();
        for (id, name) in &s.players {
            if known.insert(Some(*id)) {
                picker.push((Some(*id), name.clone()));
            }
        }
        s.picker = Some(picker);
    }
    if !s.land && !s.players.iter().any(|p| Some(p.0) == s.selected) {
        s.selected = s.players.first().map(|p| p.0);
    }
    if let Some(id) = s.selected {
        let key = format!("{id:032x}");
        s.muted = config.muted.contains(&key);
        s.volume = config
            .player_volume
            .get(&key)
            .copied()
            .unwrap_or(100)
            .min(200);
    }
}
const PRESETS: [(&str, &str); 5] = [
    ("use", "horizon.land.use"),
    ("containers", "horizon.land.storage"),
    ("build", "horizon.land.build"),
    ("all", "horizon.land.all"),
    ("use,containers", "horizon.plot.both"),
];
impl State {
    fn open_picker(&mut self, me: Option<String>) {
        let mut names: Vec<_> = self
            .players
            .iter()
            .filter(|(_, n)| crate::travel::valid_name(n))
            .map(|(id, n)| (Some(*id), n.clone()))
            .collect();
        names.sort_by_cached_key(|p| p.1.to_ascii_lowercase());
        if let Some(name) = me {
            names.insert(0, (None, name));
        }
        self.picker = Some(names);
    }
    fn land_act(&mut self, row: usize, act: Act) {
        if let Some(entries) = &self.picker {
            if !matches!(act, Act::Press | Act::PressBack) {
                return;
            }
            if row == 0 {
                self.picker = None;
                return;
            }
            let Some((id, name)) = row.checked_sub(2).and_then(|i| entries.get(i)) else {
                return;
            };
            if id.is_some_and(|v| !self.players.iter().any(|p| p.0 == v && p.1 == *name)) {
                return;
            }
            if self.admin {
                self.recipient = *id;
            } else {
                self.selected = *id;
            }
            self.picker = None;
            return;
        }
        if self.admin {
            return self.admin_act(row, act);
        }
        if !matches!(act, Act::Press | Act::PressBack) {
            return;
        }
        let Some(l) = self.menu.as_ref().and_then(|m| m.land.as_ref()) else {
            return;
        };
        let confirm = self.release.take();
        let cmd = match row {
            0 => {
                self.land = false;
                None
            }
            3 if l.owner.is_some() => Some("/isla limites".into()),
            10 if l.island.as_ref().is_some_and(|v| v.admin) => {
                self.admin = true;
                self.size = None;
                self.recipient = None;
                None
            }
            4 if l.mine => {
                if confirm
                    .is_some_and(|(x, z, t)| (x, z) == (l.x, l.z) && t.elapsed().as_secs() < 5)
                {
                    Some(format!("/unclaim {} {}", l.x, l.z))
                } else {
                    self.release = Some((l.x, l.z, std::time::Instant::now()));
                    None
                }
            }
            4 if l.owner.is_none() && l.used < l.limit => Some("/isla vista".into()),
            5 if l.mine => {
                self.open_picker(None);
                None
            }
            6 if l.mine => {
                self.permission = (self.permission
                    + if act == Act::Press {
                        1
                    } else {
                        PRESETS.len() - 1
                    })
                    % PRESETS.len();
                None
            }
            7 | 8 if l.mine => self
                .players
                .iter()
                .find(|p| Some(p.0) == self.selected && crate::travel::valid_name(&p.1))
                .map(|p| {
                    if row == 7 {
                        format!("/trust {} {}", p.1, PRESETS[self.permission].0)
                    } else {
                        format!("/untrust {}", p.1)
                    }
                }),
            9 if l.mine => Some("/claiminfo".into()),
            _ => None,
        };
        if let Some(c) = cmd {
            self.pending = Some(Action::Command(c));
        }
    }
    fn land_rows(&self, rows: &mut Vec<Row>, m: &crate::travel::Menu, l: &crate::travel::Land) {
        if let Some(entries) = &self.picker {
            rows.push(Row::button(if self.admin {
                "horizon.find.back_admin"
            } else {
                "horizon.plot.return"
            }));
            rows.push(Row::Heading("horizon.find.title"));
            let online: std::collections::HashSet<_> = self.players.iter().map(|p| p.0).collect();
            for (id, name) in entries {
                if id.is_some_and(|v| !online.contains(&v)) {
                    rows.push(Row::Space(0));
                    continue;
                }
                rows.push(Row::Cycle {
                    label: "horizon.mp.player",
                    value: Label::Value(name.clone()),
                });
            }
            return;
        }
        if self.admin
            && let Some(v) = l.island.as_ref().filter(|v| v.admin)
        {
            return self.admin_rows(rows, m, v);
        }
        rows.push(Row::button("horizon.land.return"));
        rows.push(Row::Heading("horizon.land.title"));
        if let Some([x, z, a, b]) = l.island.as_ref().and_then(|v| v.bounds) {
            rows.push(Row::Note(format!(
                "{} · X {x}…{a} · Z {z}…{b} · {}/{}",
                l.owner.as_deref().unwrap_or("—"),
                l.used,
                l.limit
            )));
        } else {
            rows.push(Row::Heading(match l.island.as_ref() {
                Some(v) if v.inside => "horizon.plot.free",
                Some(v) if v.defined => "horizon.plot.outside",
                _ => "horizon.plot.unset",
            }));
        }
        rows.push(
            Row::button("horizon.land.border")
                .half()
                .active(l.owner.is_some()),
        );
        let label = if l.mine {
            if self
                .release
                .is_some_and(|(_, _, t)| t.elapsed().as_secs() < 5)
            {
                "horizon.land.confirm"
            } else {
                "horizon.land.release"
            }
        } else if l.owner.is_some() {
            "horizon.land.taken"
        } else {
            "horizon.plot.preview"
        };
        rows.push(Row::button(label).half().active(
            l.mine
                || (l.owner.is_none()
                    && l.used < l.limit
                    && l.island.as_ref().is_some_and(|v| v.inside)),
        ));
        if l.mine {
            let player = self.players.iter().find(|p| Some(p.0) == self.selected);
            rows.push(Row::Cycle {
                label: "horizon.find.choose",
                value: Label::Value(player.map_or("—", |p| p.1.as_str()).into()),
            });
            rows.push(Row::Cycle {
                label: "horizon.land.permission",
                value: Label::Key(PRESETS[self.permission].1),
            });
            rows.push(
                Row::button("horizon.land.grant")
                    .half()
                    .active(player.is_some()),
            );
            rows.push(
                Row::button("horizon.land.revoke")
                    .half()
                    .active(player.is_some()),
            );
            rows.push(Row::button("horizon.land.list"));
        } else {
            rows.extend((0..5).map(|_| Row::Space(0)));
        }
        if l.island.as_ref().is_some_and(|v| v.admin) {
            rows.push(Row::button("horizon.plot.admin"));
        }
        if l.owner.is_none() {
            rows.push(Row::Heading("horizon.plot.hint"));
            rows.push(Row::Heading("horizon.plot.center"));
        }
        if !m.message.is_empty() {
            rows.push(Row::Note(m.message.clone()));
        }
    }

    fn navigate(&mut self, row: usize, act: Act) {
        if self.shop || self.clan || self.land {
            return self.act(row, act);
        }
        let press = matches!(act, Act::Press | Act::PressBack);
        if row == 0 && press && self.section != Section::Main {
            self.section = Section::Main;
            self.confirm = None;
            return;
        }
        let m = self.menu.as_ref();
        let extra = usize::from(m.is_some_and(|m| m.shop.is_some()));
        match (self.section, row) {
            (Section::Main, _) if !press => {}
            (Section::Main, 0) => self.pending = Some(Action::Voice(!self.voice)),
            (Section::Main, 1) => self.pending = Some(Action::Settings),
            (Section::Main, 4) => self.section = Section::Players,
            (Section::Main, 5) => self.act(5, act),
            (Section::Main, 6) if extra == 1 => self.act(6, act),
            (Section::Main, 7) => self.act(1, act),
            (Section::Main, 8) if m.is_some_and(|m| m.travel) => self.section = Section::Travel,
            (Section::Main, 9) if m.is_some_and(|m| m.limit > 0) => self.section = Section::Homes,
            (Section::Main, 10) if m.is_some_and(|m| m.grave.is_some()) => {
                self.section = Section::Grave
            }
            (Section::Players, 2..=4) => self.act(row, act),
            (Section::Travel, 1) => self.act(2, act),
            (Section::Travel, 2..=8) => self.act(row + 4 + extra, act),
            (Section::Homes, 2..=5) => self.act(row + 12 + extra, act),
            (Section::Grave, 3..=4) => self.act(row + 17 + extra, act),
            _ => {}
        }
    }
    fn act(&mut self, row: usize, act: Act) {
        if self.shop {
            return self.shop_act(row, act);
        }
        if self.clan {
            return self.clan_act(row, act);
        }
        if self.land {
            return self.land_act(row, act);
        }
        let commerce = self.menu.as_ref().is_some_and(|m| m.shop.is_some());
        if commerce && row == 6 && matches!(act, Act::Press | Act::PressBack) {
            self.shop = true;
            self.purchase = None;
            return;
        }
        let row = if commerce && row > 6 { row - 1 } else { row };
        if row == 5
            && self.menu.as_ref().is_some_and(|m| m.clan.is_some())
            && matches!(act, Act::Press | Act::PressBack)
        {
            self.roster = false;
            self.clan = true;
            return;
        }
        if row == 1
            && self.menu.as_ref().is_some_and(|m| m.land.is_some())
            && matches!(act, Act::Press | Act::PressBack)
        {
            self.land = true;
            self.permission = 0;
            self.release = None;
            return;
        }
        if row == 0 && matches!(act, Act::Press | Act::PressBack) {
            self.pending = Some(Action::Settings);
            return;
        }
        if row >= 6 && matches!(act, Act::Press | Act::PressBack) {
            let Some(m) = self.menu.as_ref() else { return };
            let h = m.homes.get(self.index);
            let confirm = self.confirm.take();
            let command = match row {
                6 if m.travel => self
                    .players
                    .iter()
                    .find(|p| Some(p.0) == self.selected && crate::travel::valid_name(&p.1))
                    .map(|p| format!("/tpa {}", p.1)),
                8 if m.travel => Some("/spawn".into()),
                9 if m.travel && m.back => Some("/back".into()),
                11 | 12 if m.travel => m
                    .requester
                    .as_ref()
                    .map(|n| format!("/{} {n}", if row == 11 { "tpaccept" } else { "tpdeny" })),
                20 if m.grave.as_ref().is_some_and(|g| g.near) => Some("/recover".into()),
                21 if m.grave.is_some() => Some("/graves".into()),
                14 if m.limit > 0 && !m.homes.is_empty() => {
                    let n = m.homes.len();
                    self.index = (self.index + if act == Act::Press { 1 } else { n - 1 }) % n;
                    None
                }
                15 if m.limit > 0 => h.map(|n| format!("/home {n}")),
                16 if m.limit > 0 => {
                    if let Some(n) = h {
                        if confirm
                            .as_ref()
                            .is_some_and(|(name, t)| name == n && t.elapsed().as_secs() < 5)
                        {
                            Some(format!("/delhome {n}"))
                        } else {
                            self.confirm = Some((n.clone(), std::time::Instant::now()));
                            None
                        }
                    } else {
                        None
                    }
                }
                17 if m.homes.len() < m.limit => (1..=16)
                    .map(|i| {
                        if i == 1 {
                            "casa".to_owned()
                        } else {
                            format!("casa{i}")
                        }
                    })
                    .find(|n| !m.homes.contains(n))
                    .map(|n| format!("/sethome {n}")),
                _ => None,
            };
            if let Some(cmd) = command {
                self.pending = Some(Action::Command(cmd));
            }
            return;
        }
        let Some(id) = self.selected else { return };
        match (row, act) {
            (2, dir @ (Act::Press | Act::PressBack)) => {
                let Some(i) = self.players.iter().position(|p| p.0 == id) else {
                    return;
                };
                let n = self.players.len();
                self.selected =
                    Some(self.players[(i + if dir == Act::Press { 1 } else { n - 1 }) % n].0);
            }
            (3, Act::Slide(x)) if x.is_finite() => {
                self.pending = Some(Action::Volume(id, (x.clamp(0., 1.) * 200.).round() as u16))
            }
            (4, Act::Press | Act::PressBack) => self.pending = Some(Action::Mute(id, !self.muted)),
            _ => {}
        }
    }
}
impl Page for Panel {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> &'static str {
        "horizon.mp.title"
    }
    fn place(&self) -> Place {
        Place::Pause
    }
    fn rows(&self, rows: &mut Vec<Row>) {
        let s = STATE.lock().unwrap();
        if s.shop
            && let Some(m) = s.menu.as_ref()
            && let Some(v) = m.shop.as_ref()
        {
            s.shop_rows(rows, m, v);
            return;
        }
        if s.clan
            && let Some(v) = s.menu.as_ref().and_then(|m| m.clan.as_ref())
        {
            s.clan_rows(rows, v);
            return;
        }

        if s.land
            && let Some(m) = &s.menu
            && let Some(l) = &m.land
        {
            s.land_rows(rows, m, l);
            return;
        }
        if s.section != Section::Main {
            rows.push(Row::button("horizon.land.return"));
        }
        let menu = s.menu.as_ref();
        match s.section {
            Section::Main => {
                rows.push(Row::Toggle {
                    label: "horizon.voice.menu.enabled",
                    on: s.voice,
                });
                rows.push(Row::button("horizon.mp.audio"));
                rows.push(Row::Heading(s.hint));
                if COMPACT {
                    rows.push(Row::button("horizon.land.title").active(
                        menu.is_some_and(|m| m.land.as_ref().is_some_and(|l| l.island.is_some())),
                    ));
                    return;
                }
                rows.push(Row::Heading("horizon.mp.social"));
                rows.push(Row::button("horizon.mp.players").half());
                rows.push(
                    Row::button("horizon.clan.title")
                        .half()
                        .active(menu.is_some_and(|m| m.clan.is_some())),
                );
                rows.push(
                    Row::button("horizon.shop.title")
                        .half()
                        .active(menu.is_some_and(|m| m.shop.is_some())),
                );
                rows.push(
                    Row::button("horizon.land.title")
                        .half()
                        .active(menu.is_some_and(|m| m.land.is_some())),
                );
                rows.push(
                    Row::button("horizon.mp.travel")
                        .half()
                        .active(menu.is_some_and(|m| m.travel)),
                );
                rows.push(
                    Row::button("horizon.mp.homes")
                        .half()
                        .active(menu.is_some_and(|m| m.limit > 0)),
                );
                if menu.is_some_and(|m| m.grave.is_some()) {
                    rows.push(Row::button("horizon.graves.title"));
                }
                if menu.is_none() {
                    rows.push(Row::Heading("horizon.mp.server_hint"));
                }
                if let Some(n) = menu.and_then(|m| m.requester.as_ref()) {
                    rows.push(Row::Note(format!("TPA · {n}")));
                    rows.push(Row::Heading("horizon.mp.request_hint"));
                }
            }
            Section::Players => {
                rows.push(Row::Heading("horizon.mp.players"));
                if let Some((i, (_, name))) = s
                    .players
                    .iter()
                    .enumerate()
                    .find(|(_, p)| Some(p.0) == s.selected)
                {
                    rows.push(Row::Cycle {
                        label: "horizon.mp.player",
                        value: Label::Value(format!("{} ({}/{})", name, i + 1, s.players.len())),
                    });
                    rows.push(Row::Slider {
                        label: "horizon.mp.volume",
                        value: f32::from(s.volume) / 200.,
                        text: Label::Value(format!("{}%", s.volume)),
                    });
                    rows.push(Row::Toggle {
                        label: "horizon.mp.mute",
                        on: s.muted,
                    });
                    rows.push(Row::Heading("horizon.mp.hint"));
                } else {
                    rows.push(Row::Heading("horizon.mp.empty"));
                }
            }
            Section::Travel => {
                let Some(m) = menu else { return };
                if let Some((_, name)) = s.players.iter().find(|p| Some(p.0) == s.selected) {
                    rows.push(Row::Cycle {
                        label: "horizon.mp.player",
                        value: Label::Value(name.clone()),
                    });
                } else {
                    rows.push(Row::Heading("horizon.mp.empty"));
                }
                if m.travel {
                    rows.push(Row::button("horizon.mp.tpa").active(s.selected.is_some()));
                    rows.push(Row::Heading("horizon.mp.travel"));
                    rows.push(Row::button("horizon.mp.spawn").half());
                    rows.push(Row::button("horizon.mp.back").half().active(m.back));
                    if let Some(n) = &m.requester {
                        rows.push(Row::Note(format!("TPA · {n}")));
                        rows.push(Row::button("horizon.mp.accept").half());
                        rows.push(Row::button("horizon.mp.deny").half());
                    } else {
                        rows.extend([Row::Space(0), Row::Space(0), Row::Space(0)]);
                    }
                }
            }
            Section::Homes => {
                let Some(m) = menu else { return };
                if m.limit > 0 {
                    rows.push(Row::Heading("horizon.mp.homes"));
                    let h = m.homes.get(s.index);
                    rows.push(Row::Cycle {
                        label: "horizon.mp.home",
                        value: Label::Value(format!(
                            "{} ({}/{})",
                            h.map_or("—", String::as_str),
                            m.homes.len(),
                            m.limit
                        )),
                    });
                    rows.push(Row::button("horizon.mp.go").half().active(h.is_some()));
                    rows.push(
                        Row::button(
                            if s.confirm
                                .as_ref()
                                .is_some_and(|(_, t)| t.elapsed().as_secs() < 5)
                            {
                                "horizon.mp.confirm"
                            } else {
                                "horizon.mp.delete"
                            },
                        )
                        .half()
                        .active(h.is_some()),
                    );
                    rows.push(Row::button("horizon.mp.save").active(m.homes.len() < m.limit));
                }
            }
            Section::Grave => {
                let Some(m) = menu else { return };
                if let Some(g) = &m.grave {
                    let [x, y, z] = g.pos;
                    rows.push(Row::Heading("horizon.graves.title"));
                    rows.push(Row::Note(format!(
                        "{} · {x}, {y}, {z} · ×{}",
                        g.dim.strip_prefix("minecraft:").unwrap_or(&g.dim),
                        g.stacks
                    )));
                    rows.push(Row::button("horizon.graves.recover").half().active(g.near));
                    rows.push(Row::button("horizon.graves.list").half());
                    if !g.near {
                        rows.push(Row::Heading("horizon.graves.hint"));
                    }
                }
            }
        }
        let Some(m) = menu else { return };
        if !m.message.is_empty() {
            rows.push(Row::Note(m.message.clone()));
        }
    }
    fn act(&self, row: usize, act: Act) {
        let mut s = STATE.lock().unwrap();
        if COMPACT && !s.land && row == 3 {
            if s.menu
                .as_ref()
                .and_then(|m| m.land.as_ref())
                .is_some_and(|l| l.island.is_some())
            {
                s.act(1, act);
            }
        } else if !COMPACT || s.land || row < 2 {
            s.navigate(row, act);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_wraps_and_actions_target_uuid() {
        let mut s = State {
            players: vec![(1, "A".into()), (2, "B".into())],
            selected: Some(1),
            ..Default::default()
        };
        s.act(2, Act::PressBack);
        s.act(4, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Mute(2, true)));
        s.act(2, Act::Press);
        s.act(3, Act::Slide(3.));
        assert_eq!(s.pending.take(), Some(Action::Volume(1, 200)));
        s.act(3, Act::Slide(f32::NAN));
        assert!(s.pending.is_none());
    }
}

#[cfg(test)]
mod travel_tests {
    use super::*;
    #[test]
    fn home_buttons_require_confirmation_and_follow_selection() {
        let mut s = State {
            menu: Some(crate::travel::Menu {
                limit: 3,
                homes: vec!["base".into(), "mina".into()],
                ..Default::default()
            }),
            ..Default::default()
        };
        s.act(16, Act::Press);
        assert!(s.pending.is_none());
        s.act(14, Act::Press);
        s.act(16, Act::Press);
        assert!(s.pending.is_none());
        s.act(16, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/delhome mina".into()))
        );
        s.act(17, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/sethome casa".into()))
        );
        s.act(15, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Command("/home mina".into())));
    }
    #[test]
    fn only_answer_visible_request() {
        let mut s = State {
            menu: Some(crate::travel::Menu {
                travel: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.act(11, Act::Press);
        assert!(s.pending.is_none());
        s.menu.as_mut().unwrap().requester = Some("Alex".into());
        s.act(12, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/tpdeny Alex".into()))
        );
    }
}

#[cfg(test)]
mod claim_tests {
    use super::*;
    use crate::travel::{Land, Menu};
    fn panel(mine: bool) -> State {
        State {
            land: true,
            players: vec![(2, "Alex".into())],
            selected: Some(2),
            menu: Some(Menu {
                land: Some(Land {
                    island: None,
                    x: -1,
                    z: 2,
                    mine,
                    owner: Some("Owner".into()),
                    limit: 16,
                    used: 1,
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn confirm_release_checks_coordinates() {
        let mut s = panel(true);
        s.act(4, Act::Press);
        assert!(s.pending.is_none());
        s.menu.as_mut().unwrap().land.as_mut().unwrap().x = 1;
        s.act(4, Act::Press);
        assert!(s.pending.is_none());
        s.act(4, Act::Press);
        assert_eq!(s.pending, Some(Action::Command("/unclaim 1 2".into())));
    }
    #[test]
    fn visitors_cannot_grant_or_release() {
        let mut s = panel(false);
        for i in [4, 4, 7, 8] {
            s.act(i, Act::Press);
            assert!(s.pending.is_none());
        }
    }
    #[test]
    fn grants_only_selected_permission() {
        let mut s = panel(true);
        s.act(6, Act::Press);
        s.act(7, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/trust Alex containers".into()))
        );
        s.act(8, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/untrust Alex".into()))
        );
    }
}

#[cfg(test)]
mod grave_tests {
    use super::*;
    use crate::travel::{Grave, Menu};

    #[test]
    fn grave_actions_follow_server_range_and_availability() {
        let mut state = State::default();
        state.act(20, Act::Press);
        assert!(state.pending.is_none());
        state.menu = Some(Menu {
            grave: Some(Grave {
                dim: "minecraft:overworld".into(),
                pos: [1, 64, 2],
                stacks: 1,
                near: false,
            }),
            ..Default::default()
        });
        state.act(20, Act::Press);
        assert!(state.pending.is_none());
        state.act(21, Act::Press);
        assert_eq!(
            state.pending.take(),
            Some(Action::Command("/graves".into()))
        );
        state.menu.as_mut().unwrap().grave.as_mut().unwrap().near = true;
        state.act(20, Act::Press);
        assert_eq!(
            state.pending.take(),
            Some(Action::Command("/recover".into()))
        );
    }
}

static VOICE_GROUP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn voice_group() -> u64 {
    VOICE_GROUP.load(std::sync::atomic::Ordering::Relaxed)
}
fn set_group(id: u64) {
    VOICE_GROUP.store(id, std::sync::atomic::Ordering::Relaxed)
}
impl State {
    fn clan_rows(&self, rows: &mut Vec<Row>, v: &crate::clans::View) {
        if self.roster && v.id != 0 {
            rows.push(Row::button("horizon.clan.return"));
            rows.push(Row::Heading("horizon.clan.allies"));
            rows.push(Row::button("horizon.clan.ally").half().active(v.rank == 3));
            rows.push(
                Row::button("horizon.clan.unally")
                    .half()
                    .active(v.rank == 3),
            );
            for name in &v.allies {
                rows.push(Row::Note(name.clone()));
            }
            if !v.offers.is_empty() {
                rows.push(Row::Heading("horizon.clan.pending"));
                for name in &v.offers {
                    rows.push(Row::Note(name.clone()));
                }
            }
            rows.push(Row::Heading("horizon.clan.members"));
            for (name, rank) in &v.roster {
                rows.push(Row::Note(format!(
                    "{}  {}",
                    match rank {
                        3 => "★★",
                        2 => "★",
                        _ => "·",
                    },
                    name
                )));
            }
            return;
        }
        rows.push(Row::button("horizon.land.return"));
        rows.push(Row::Heading("horizon.clan.title"));
        if v.id == 0 {
            rows.push(Row::button("horizon.clan.create"));
            if let Some(name) = &v.invite {
                rows.push(Row::Note(name.clone()));
                rows.push(Row::button("horizon.mp.accept").half());
                rows.push(Row::button("horizon.mp.deny").half());
            } else {
                rows.extend((0..3).map(|_| Row::Space(0)));
            }
        } else {
            rows.push(Row::Note(format!("{} · {}/{}", v.name, v.count, v.limit)));
            rows.push(Row::Heading(match v.rank {
                3 => "horizon.clan.leader",
                2 => "horizon.clan.officer",
                _ => "horizon.clan.member",
            }));
            rows.push(Row::button("horizon.clan.info").half());
            rows.push(
                Row::button("horizon.clan.banner")
                    .half()
                    .active(v.rank == 3),
            );
        }
        if v.id != 0 || voice_group() != 0 {
            rows.push(Row::Toggle {
                label: "horizon.clan.voice",
                on: voice_group() != 0,
            });
        } else {
            rows.push(Row::Space(0));
        }
        if v.id != 0 {
            if v.owner {
                rows.push(Row::Toggle {
                    label: "horizon.clan.share",
                    on: v.shared,
                });
            } else {
                rows.push(Row::Space(0));
            }
            let player = self.players.iter().find(|p| Some(p.0) == self.selected);
            rows.push(Row::Cycle {
                label: "horizon.mp.player",
                value: Label::Value(player.map_or("—", |p| p.1.as_str()).into()),
            });
            rows.push(Row::button("horizon.clan.invite").active(v.rank >= 2 && player.is_some()));
            rows.push(
                Row::button("horizon.clan.promote")
                    .half()
                    .active(v.rank == 3 && player.is_some()),
            );
            rows.push(
                Row::button("horizon.clan.demote")
                    .half()
                    .active(v.rank == 3 && player.is_some()),
            );
            rows.push(Row::button("horizon.clan.chat"));
            if let Some(b) = &v.banner {
                rows.push(Row::Note(b.clone()));
            }
        }
        if let Some(m) = &self.menu
            && !m.message.is_empty()
        {
            rows.push(Row::Note(m.message.clone()));
        }
    }
    fn clan_act(&mut self, row: usize, act: Act) {
        if !matches!(act, Act::Press | Act::PressBack) {
            return;
        }
        if self.roster
            && self
                .menu
                .as_ref()
                .and_then(|m| m.clan.as_ref())
                .is_some_and(|v| v.id != 0)
        {
            if row == 0 {
                self.roster = false;
            }
            if matches!(row, 2 | 3)
                && self
                    .menu
                    .as_ref()
                    .and_then(|m| m.clan.as_ref())
                    .is_some_and(|v| v.rank == 3)
            {
                self.pending = Some(Action::Draft(if row == 2 {
                    "/clan ally "
                } else {
                    "/clan unally "
                }));
            }
            return;
        }
        if row == 0 {
            self.clan = false;
            return;
        }
        let Some(v) = self.menu.as_ref().and_then(|m| m.clan.as_ref()) else {
            return;
        };
        let cmd = match row {
            2 if v.id == 0 => {
                self.pending = Some(Action::Draft("/clan create "));
                return;
            }
            12 if v.id != 0 => {
                self.pending = Some(Action::Draft("/cc "));
                return;
            }
            4 | 5 if v.id == 0 => v
                .invite
                .as_ref()
                .map(|s| format!("/clan {} {s}", if row == 4 { "accept" } else { "deny" })),
            4 => {
                self.roster = true;
                None
            }
            5 if v.rank == 3 => Some("/clan banner".into()),
            6 => {
                set_group(if voice_group() == 0 { v.id } else { 0 });
                None
            }
            7 if v.owner && v.id != 0 => Some(format!(
                "/clan share {}",
                if v.shared { "off" } else { "on" }
            )),
            8 if !self.players.is_empty() => {
                let n = self.players.len();
                let i = self
                    .players
                    .iter()
                    .position(|p| Some(p.0) == self.selected)
                    .unwrap_or(0);
                self.selected =
                    Some(self.players[(i + if act == Act::Press { 1 } else { n - 1 }) % n].0);
                None
            }
            9..=11 if v.rank >= 2 && (row == 9 || v.rank == 3) => self
                .players
                .iter()
                .find(|p| Some(p.0) == self.selected && crate::travel::valid_name(&p.1))
                .map(|p| format!("/clan {} {}", ["invite", "promote", "demote"][row - 9], p.1)),
            _ => None,
        };
        if let Some(c) = cmd {
            self.pending = Some(Action::Command(c));
        }
    }
}

#[cfg(test)]
mod clan_tests {
    use super::*;
    #[test]
    fn menu_rank_and_group_guard_the_actions() {
        let mut s = State {
            menu: Some(crate::travel::Menu {
                clan: Some(crate::clans::View {
                    id: 3,
                    name: "Mina".into(),
                    rank: 1,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            players: vec![(2, "Leo".into())],
            selected: Some(2),
            ..Default::default()
        };
        s.act(5, Act::Press);
        assert!(s.clan);
        for row in [7, 9, 10, 11] {
            s.act(row, Act::Press);
            assert!(s.pending.is_none());
        }
        s.act(12, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Draft("/cc ")));
        s.menu.as_mut().unwrap().clan.as_mut().unwrap().rank = 3;
        s.act(9, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/clan invite Leo".into()))
        );
        s.act(4, Act::Press);
        assert!(s.roster);
        s.act(2, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Draft("/clan ally ")));
    }
}

impl State {
    fn shop_rows(&self, rows: &mut Vec<Row>, m: &crate::travel::Menu, v: &crate::travel::Shop) {
        rows.push(Row::button("horizon.land.return"));
        rows.push(Row::Heading("horizon.shop.balance"));
        rows.push(Row::Note(format!("◆ {}", v.balance)));
        if let Some(d) = &v.deal {
            rows.push(Row::Note(format!("{} · #{}", d.name, d.revision)));
            rows.push(Row::Heading("horizon.shop.give"));
            rows.push(Row::text(d.mine.as_deref().unwrap_or("—")));
            rows.push(Row::Heading("horizon.shop.receive"));
            rows.push(Row::text(d.theirs.as_deref().unwrap_or("—")));
            rows.push(Row::Heading(if d.accepted {
                "horizon.shop.accepted"
            } else {
                "horizon.shop.waiting"
            }));
            rows.push(Row::button("horizon.shop.held").half());
            rows.push(Row::button("horizon.shop.money").half());
            rows.push(
                Row::button(if d.confirmed {
                    "horizon.shop.done"
                } else {
                    "horizon.shop.confirm"
                })
                .active(!d.confirmed && d.mine.is_some() && d.theirs.is_some())
                .half(),
            );
            rows.push(Row::button("horizon.shop.cancel").half());
        } else {
            let player = self.players.iter().find(|p| Some(p.0) == self.selected);
            rows.push(Row::Cycle {
                label: "horizon.mp.player",
                value: Label::Value(player.map_or("—", |p| p.1.as_str()).into()),
            });
            rows.push(
                Row::button("horizon.shop.trade")
                    .half()
                    .active(player.is_some() && !v.selling),
            );
            rows.push(
                Row::button("horizon.shop.pay")
                    .half()
                    .active(player.is_some() && v.balance > 0),
            );
            rows.push(Row::Heading("horizon.shop.market"));
            rows.push(Row::button(if v.selling {
                "horizon.shop.remove"
            } else {
                "horizon.shop.sell"
            }));
            if let Some(s) = &v.sale {
                rows.push(Row::Note(format!(
                    "{} / {}   ·   #{}   ·   {}",
                    s.page, s.total, s.id, s.owner
                )));
                rows.push(Row::text(&s.item));
                rows.push(Row::Heading("horizon.shop.price"));
                rows.push(Row::Note(format!("◆ {}", s.price)));
                rows.push(Row::button("horizon.shop.prev").half().active(s.total > 1));
                rows.push(Row::button("horizon.shop.next").half().active(s.total > 1));
                let check = self
                    .purchase
                    .is_some_and(|(id, t)| id == s.id && t.elapsed().as_secs() < 5);
                rows.push(
                    Row::button(if check {
                        "horizon.shop.verify"
                    } else {
                        "horizon.shop.buy"
                    })
                    .active(!s.mine && v.balance >= s.price),
                );
            } else {
                rows.push(Row::Heading("horizon.shop.empty"))
            }
        }
        if !m.message.is_empty() {
            rows.push(Row::text(&m.message));
        }
    }
    fn shop_act(&mut self, row: usize, act: Act) {
        if !matches!(act, Act::Press | Act::PressBack) {
            return;
        }
        let previous = self.purchase.take();
        if row == 0 {
            self.shop = false;
            return;
        }
        let Some(v) = self.menu.as_ref().and_then(|m| m.shop.as_ref()) else {
            return;
        };
        self.pending = if let Some(d) = &v.deal {
            match row {
                9 => Some(Action::Command("/offer".into())),
                10 => Some(Action::Draft("/offer ")),
                11 if !d.confirmed && d.mine.is_some() && d.theirs.is_some() => {
                    Some(Action::Command(format!("/confirm {}", d.revision)))
                }
                12 => Some(Action::Command("/canceltrade".into())),
                _ => None,
            }
        } else {
            let user = self
                .players
                .iter()
                .find(|p| Some(p.0) == self.selected && crate::travel::valid_name(&p.1));
            match row {
                3 if !self.players.is_empty() => {
                    let n = self.players.len();
                    let i = self
                        .players
                        .iter()
                        .position(|p| Some(p.0) == self.selected)
                        .unwrap_or(0);
                    self.selected =
                        Some(self.players[(i + if act == Act::Press { 1 } else { n - 1 }) % n].0);
                    None
                }
                4 if !v.selling => user.map(|p| Action::Command(format!("/trade {}", p.1))),
                5 if v.balance > 0 => user.map(|p| Action::Payment(p.1.clone())),
                7 if v.selling => Some(Action::Command("/unsell".into())),
                7 => Some(Action::Draft("/sell ")),
                12 => Some(Action::Command("/market prev".into())),
                13 => Some(Action::Command("/market next".into())),
                14 => {
                    let Some(s) = v.sale.as_ref().filter(|s| !s.mine && v.balance >= s.price)
                    else {
                        return;
                    };
                    if previous.is_some_and(|(id, t)| id == s.id && t.elapsed().as_secs() < 5) {
                        Some(Action::Command(format!("/buy {}", s.id)))
                    } else {
                        self.purchase = Some((s.id, std::time::Instant::now()));
                        None
                    }
                }
                _ => None,
            }
        };
    }
}

#[cfg(test)]
mod shop_tests {
    use super::*;
    use crate::travel::{Listing, Menu, Shop, TradeView};
    fn shop() -> State {
        State {
            shop: true,
            menu: Some(Menu {
                shop: Some(Shop {
                    balance: 20,
                    sale: Some(Listing {
                        id: 7,
                        price: 15,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn buying_requires_two_clicks_on_the_same_listing() {
        let mut s = shop();
        s.act(14, Act::Press);
        assert!(s.pending.is_none());
        s.menu
            .as_mut()
            .unwrap()
            .shop
            .as_mut()
            .unwrap()
            .sale
            .as_mut()
            .unwrap()
            .id = 8;
        s.act(14, Act::Press);
        assert!(s.pending.is_none());
        s.act(14, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Command("/buy 8".into())));
        s.menu.as_mut().unwrap().shop.as_mut().unwrap().balance = 0;
        s.act(14, Act::Press);
        s.act(14, Act::Press);
        assert!(s.pending.is_none());
    }
    #[test]
    fn trade_needs_both_offers_and_uses_the_visible_revision() {
        let mut s = shop();
        s.menu.as_mut().unwrap().shop.as_mut().unwrap().deal = Some(TradeView {
            revision: 14,
            mine: Some("stone".into()),
            ..Default::default()
        });
        s.act(11, Act::Press);
        assert!(s.pending.is_none());
        s.menu
            .as_mut()
            .unwrap()
            .shop
            .as_mut()
            .unwrap()
            .deal
            .as_mut()
            .unwrap()
            .theirs = Some("coal".into());
        s.act(11, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/confirm 14".into()))
        );
    }
    #[test]
    fn extra_button_preserves_home_and_grave_actions() {
        let mut s = shop();
        s.shop = false;
        s.menu.as_mut().unwrap().limit = 3;
        s.act(18, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/sethome casa".into()))
        );
        s.act(6, Act::Press);
        assert!(s.shop);
        s.act(0, Act::Press);
        assert!(!s.shop);
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    #[test]
    fn switches_voice_and_opens_settings_without_server() {
        let mut s = State::default();
        s.navigate(0, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Voice(true)));
        s.navigate(1, Act::Press);
        assert_eq!(s.pending.take(), Some(Action::Settings));
        s.navigate(6, Act::Press);
        assert!(s.pending.is_none());
    }
    #[test]
    fn sections_route_actions_with_or_without_shop() {
        for enabled in [false, true] {
            let mut s = State {
                menu: Some(crate::travel::Menu {
                    travel: true,
                    limit: 3,
                    shop: enabled.then(Default::default),
                    ..Default::default()
                }),
                ..Default::default()
            };
            s.navigate(9, Act::Press);
            s.navigate(5, Act::Press);
            assert_eq!(
                s.pending.take(),
                Some(Action::Command("/sethome casa".into()))
            );
            s.navigate(0, Act::Press);
            s.navigate(8, Act::Press);
            s.navigate(4, Act::Press);
            assert_eq!(s.pending.take(), Some(Action::Command("/spawn".into())));
        }
    }
}

impl State {
    fn target_name<'a>(&'a self, v: &'a crate::travel::IslandView) -> Option<&'a str> {
        let name = match self.recipient {
            None => v.me.as_str(),
            Some(id) => self.players.iter().find(|p| p.0 == id)?.1.as_str(),
        };
        crate::travel::valid_name(name).then_some(name)
    }
    fn admin_rows(
        &self,
        rows: &mut Vec<Row>,
        m: &crate::travel::Menu,
        v: &crate::travel::IslandView,
    ) {
        let n = self.size.unwrap_or(v.size);
        rows.push(Row::button("horizon.plot.return"));
        rows.push(Row::Heading("horizon.plot.admin"));
        rows.push(Row::Heading(if v.started {
            "horizon.plot.next"
        } else {
            "horizon.plot.first"
        }));
        rows.push(Row::button("horizon.plot.start").half());
        rows.push(Row::button("horizon.plot.finish").half().active(v.started));
        rows.push(Row::Slider {
            label: "horizon.plot.size",
            value: (n - 1) as f32 / 255.,
            text: Label::Value(format!("{n} × {n}")),
        });
        rows.push(Row::button("horizon.plot.default").active(n != v.size));
        let target = self.target_name(v);
        rows.push(Row::Cycle {
            label: "horizon.find.recipient",
            value: Label::Value(target.unwrap_or("—").into()),
        });
        rows.push(Row::button("horizon.plot.give").active(v.defined && target.is_some()));
        rows.push(Row::button("horizon.plot.info"));
        if !m.message.is_empty() {
            rows.push(Row::Note(m.message.clone()));
        }
    }
    fn admin_act(&mut self, row: usize, act: Act) {
        let Some(v) = self
            .menu
            .as_ref()
            .and_then(|m| m.land.as_ref())
            .and_then(|l| l.island.as_ref())
            .filter(|v| v.admin)
        else {
            return;
        };
        if let Act::Slide(x) = act {
            if row == 5 && x.is_finite() {
                self.size = Some(1 + (x.clamp(0., 1.) * 255.).round() as i32);
            }
            return;
        }
        if !matches!(act, Act::Press | Act::PressBack) {
            return;
        }
        let n = self.size.unwrap_or(v.size);
        let cmd = match row {
            0 => {
                self.admin = false;
                return;
            }
            3 => "/isla inicio".into(),
            4 if v.started => "/isla fin".into(),
            6 if n != v.size => format!("/isla tamano {n}"),
            7 => {
                self.open_picker(Some(v.me.clone()));
                return;
            }
            8 if v.defined => {
                let Some(name) = self.target_name(v) else {
                    return;
                };
                format!("/isla bloque {name} {n}")
            }
            9 => "/isla info".into(),
            _ => return,
        };
        self.pending = Some(Action::Command(cmd));
    }
}
#[cfg(test)]
mod plot_tests {
    use super::*;
    fn panel(admin: bool) -> State {
        State {
            land: true,
            menu: Some(crate::travel::Menu {
                land: Some(crate::travel::Land {
                    limit: 16,
                    island: Some(crate::travel::IslandView {
                        me: "Alex".into(),
                        size: 30,
                        admin,
                        inside: true,
                        defined: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn picker_preserves_identity_if_someone_leaves() {
        let mut s = panel(false);
        s.menu.as_mut().unwrap().land.as_mut().unwrap().mine = true;
        s.players = vec![(1, "Ana".into()), (2, "Luis".into())];
        s.navigate(5, Act::Press);
        s.players.remove(0);
        s.navigate(2, Act::Press);
        assert!(s.selected.is_none() && s.picker.is_some());
        s.navigate(3, Act::Press);
        assert_eq!(s.selected, Some(2));
        assert!(s.pending.is_none());
        s.navigate(7, Act::Press);
        assert_eq!(s.pending, Some(Action::Command("/trust Luis use".into())));
    }
    #[test]
    fn preview_never_claims() {
        let mut s = panel(false);
        s.navigate(10, Act::Press);
        assert!(!s.admin);
        s.navigate(4, Act::Press);
        assert_eq!(s.pending, Some(Action::Command("/isla vista".into())));
    }
    #[test]
    fn operator_can_select_size_and_recipient() {
        let mut s = panel(true);
        s.players.push((9, "Sol".into()));
        s.navigate(10, Act::Press);
        assert!(s.admin);
        s.navigate(5, Act::Slide(59. / 255.));
        s.navigate(7, Act::Press);
        s.navigate(3, Act::Press);
        assert!(s.pending.is_none());
        s.navigate(8, Act::Press);
        assert_eq!(
            s.pending.take(),
            Some(Action::Command("/isla bloque Sol 60".into()))
        );
        s.players.clear();
        s.navigate(8, Act::Press);
        assert!(s.pending.is_none());
    }
}
