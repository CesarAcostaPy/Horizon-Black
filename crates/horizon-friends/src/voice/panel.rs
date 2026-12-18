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
    pending: Option<Action>,
}
#[derive(Debug, PartialEq)]
pub enum Action {
    Settings,
    Mute(u128, bool),
    Volume(u128, u16),
}
static STATE: Mutex<State> = Mutex::new(State {
    players: Vec::new(),
    selected: None,
    muted: false,
    volume: 100,
    pending: None,
});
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
