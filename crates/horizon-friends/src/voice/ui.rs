//! A registered Minecraft-style page. Gameplay supplies the local player's context.
use horizon_platform::pages::{self, Act, Label, Page, Place, Row};
use std::sync::{LazyLock, Mutex};

pub const ID: &str = "horizon.voice";
#[derive(Clone, Default)]
pub struct Context {
    pub enabled: bool,
    pub open_mic: bool,
    pub noise_suppression: bool,
    pub mic_muted: bool,
    pub input_device: Option<String>,
    pub volume: f32,
    pub host: bool,
    pub server_enabled: bool,
    pub allowed: bool,
    pub connected: bool,
    pub error: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Enabled(bool),
    OpenMic(bool),
    NoiseSuppression(bool),
    MicMuted(bool),
    InputDevice(Option<String>),
    RefreshDevices,
    Volume(u16),
    Server(bool),
}
#[derive(Default)]
struct State {
    context: Context,
    pending: Vec<Change>,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
struct VoicePage;
static PAGE: VoicePage = VoicePage;

pub fn register() {
    let _ = pages::register(&PAGE);
    let _ = pages::register(&super::panel::PANEL);
    let _ = horizon_platform::lang::register(&[
        ("en_us", include_str!("../../assets/voice/en_us.json")),
        ("es_es", include_str!("../../assets/voice/es_es.json")),
    ]);
    super::feedback::register();
}
pub fn context(context: Context) {
    STATE.lock().unwrap().context = context;
}
pub fn take_changes() -> Vec<Change> {
    std::mem::take(&mut STATE.lock().unwrap().pending)
}
impl Page for VoicePage {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> &'static str {
        "horizon.voice.menu.title"
    }
    fn place(&self) -> Place {
        Place::HorizonSettings
    }
    fn rows(&self, rows: &mut Vec<Row>) {
        let state = STATE.lock().unwrap();
        let c = &state.context;
        rows.push(Row::Heading("horizon.voice.menu.personal"));
        rows.push(Row::Toggle {
            label: "horizon.voice.menu.enabled",
            on: c.enabled,
        });
        rows.push(Row::Slider {
            label: "horizon.voice.menu.volume",
            value: c.volume / 2.0,
            text: Label::Value(format!("{}%", (c.volume * 100.0).round() as u16)),
        });
        rows.push(Row::Cycle {
            label: "horizon.voice.input.mode",
            value: Label::Key(if c.open_mic {
                "horizon.voice.input.open"
            } else {
                "horizon.voice.input.ptt"
            }),
        });
        rows.push(Row::Toggle {
            label: "horizon.voice.input.noise",
            on: c.noise_suppression,
        });
        rows.push(Row::Toggle {
            label: "horizon.voice.input.mute",
            on: c.mic_muted,
        });
        let devices = super::devices::snapshot();
        rows.push(Row::Cycle {
            label: "horizon.voice.input.device",
            value: match &c.input_device {
                Some(name) => Label::Value(name.clone()),
                None => Label::Key("horizon.voice.input.device.default"),
            },
        });
        rows.push(Row::button("horizon.voice.input.device.refresh").active(!devices.scanning));
        rows.push(Row::Heading(if c.open_mic {
            "horizon.voice.input.hint.open"
        } else {
            "horizon.voice.input.hint.ptt"
        }));
        rows.push(Row::Heading(if !c.connected {
            "horizon.voice.menu.disconnected"
        } else if !c.enabled {
            "horizon.voice.menu.off"
        } else if c.allowed {
            "horizon.voice.menu.ready"
        } else {
            "horizon.voice.menu.waiting"
        }));
        rows.push(Row::Heading("horizon.voice.menu.server"));
        rows.push(
            Row::button(if c.server_enabled {
                "horizon.voice.menu.server_on"
            } else {
                "horizon.voice.menu.server_off"
            })
            .active(c.host),
        );
        rows.push(Row::Heading(if c.host {
            "horizon.voice.menu.host"
        } else {
            "horizon.voice.menu.guest"
        }));
        if c.input_device
            .as_ref()
            .is_some_and(|name| !devices.scanning && !devices.names.contains(name))
        {
            rows.push(Row::Heading("horizon.voice.input.device.missing"));
        }
        if let Some(error) = &devices.error {
            rows.push(Row::Note(error.clone()));
        }
        if let Some(error) = &c.error {
            rows.push(Row::Note(error.clone()));
        }
    }
    fn tooltip(&self, row: usize) -> Option<Label> {
        if row != 6 {
            return None;
        }
        let state = STATE.lock().unwrap();
        Some(match &state.context.input_device {
            Some(name) => Label::Value(name.clone()),
            None => Label::Key("horizon.voice.input.device.help"),
        })
    }
    fn act(&self, row: usize, act: Act) {
        let mut state = STATE.lock().unwrap();
        let change = change(&state.context, row, &act);
        if let Some(change) = change {
            match change {
                Change::Enabled(on) => state.context.enabled = on,
                Change::OpenMic(on) => state.context.open_mic = on,
                Change::NoiseSuppression(on) => state.context.noise_suppression = on,
                Change::MicMuted(on) => state.context.mic_muted = on,
                Change::InputDevice(ref name) => state.context.input_device = name.clone(),
                Change::RefreshDevices => {}
                Change::Volume(value) => state.context.volume = f32::from(value) / 100.0,
                Change::Server(on) => state.context.server_enabled = on,
            }
            // Keep just the newest slider sample and bound the queue between draws.
            state
                .pending
                .retain(|old| std::mem::discriminant(old) != std::mem::discriminant(&change));
            state.pending.push(change);
        }
    }
}
fn change(context: &Context, row: usize, act: &Act) -> Option<Change> {
    match (row, act) {
        (1, Act::Press | Act::PressBack) => Some(Change::Enabled(!context.enabled)),
        (2, Act::Slide(value)) if value.is_finite() => Some(Change::Volume(
            (value.clamp(0.0, 1.0) * 200.0).round() as u16,
        )),
        (11, Act::Press | Act::PressBack) if context.host => {
            Some(Change::Server(!context.server_enabled))
        }
        (3, Act::Press | Act::PressBack) => Some(Change::OpenMic(!context.open_mic)),
        (4, Act::Press | Act::PressBack) => {
            Some(Change::NoiseSuppression(!context.noise_suppression))
        }
        (5, Act::Press | Act::PressBack) => Some(Change::MicMuted(!context.mic_muted)),
        (6, Act::Press | Act::PressBack) => Some(Change::InputDevice(super::devices::next(
            &super::devices::snapshot().names,
            context.input_device.as_deref(),
            *act == Act::PressBack,
        ))),
        (7, Act::Press | Act::PressBack) => Some(Change::RefreshDevices),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guests_cannot_change_server_permission_even_with_a_direct_action() {
        let mut c = Context::default();
        assert_eq!(change(&c, 11, &Act::Press), None);
        assert_eq!(change(&c, 1, &Act::Press), Some(Change::Enabled(true)));
        c.host = true;
        assert_eq!(change(&c, 11, &Act::Press), Some(Change::Server(true)));
        assert_eq!(change(&c, 2, &Act::Slide(9.0)), Some(Change::Volume(200)));
        assert_eq!(change(&c, 2, &Act::Slide(f32::NAN)), None);
    }
}
