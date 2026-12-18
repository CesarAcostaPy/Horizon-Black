use horizon_platform::pages::{Act, Label, Page, Place, Row};
use std::sync::Mutex;
pub const ID: &str = "horizon.multiplayer";
pub struct Panel;
pub static PANEL: Panel = Panel;
#[derive(Default)]
struct State {
    players: Vec<(u128, String)>,
    selected: Option<u128>,
    muted: bool,
    volume: u16,
    menu: Option<crate::travel::Menu>,
    index: usize,
    confirm: Option<(String, std::time::Instant)>,
    pending: Option<Action>,
}
#[derive(Debug, PartialEq)]
pub enum Action {
    Settings,
    Command(String),
    Mute(u128, bool),
    Volume(u128, u16),
}
static STATE: Mutex<State> = Mutex::new(State {
    players: Vec::new(),
    selected: None,
    muted: false,
    volume: 100,
    menu: None,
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
        s.menu = Some(m);
    }
}
pub fn take() -> Option<Action> {
    STATE.lock().unwrap().pending.take()
}
pub fn reset() {
    *STATE.lock().unwrap() = State::default();
}
pub fn update(mut players: Vec<(u128, String)>, config: &super::Config) {
    players.sort_unstable_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut s = STATE.lock().unwrap();
    s.players = players;
    if !s.players.iter().any(|p| Some(p.0) == s.selected) {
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
impl State {
    fn act(&mut self, row: usize, act: Act) {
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
        rows.push(Row::button("horizon.voice.menu.title"));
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
            rows.extend([Row::Space(0), Row::Space(0), Row::Space(0)]);
        }
        let Some(m) = &s.menu else { return };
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
        } else {
            rows.extend((0..7).map(|_| Row::Space(0)));
        }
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
        if !m.message.is_empty() {
            rows.push(Row::Note(m.message.clone()));
        }
    }
    fn act(&self, row: usize, act: Act) {
        STATE.lock().unwrap().act(row, act);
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
