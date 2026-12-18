//! Shared pixel microphone for the HUD and depth-tested player indicators.
use horizon_platform::hud::{self, Canvas, Corner, Layer};
use std::sync::Mutex;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Status {
    #[default]
    Off,
    Waiting,
    Muted,
    Ready,
    Speaking,
    Error,
}
#[derive(Clone, Copy, Default)]
struct View {
    connected: bool,
    open: bool,
    status: Status,
}
static VIEW: Mutex<View> = Mutex::new(View {
    connected: false,
    open: false,
    status: Status::Off,
});
struct Microphone;
static MICROPHONE: Microphone = Microphone;
pub fn register() {
    let _ = hud::register(&MICROPHONE);
}
pub fn set(connected: bool, open: bool, status: Status) {
    *VIEW.lock().unwrap() = View {
        connected,
        open,
        status,
    };
}
pub fn pixels(muted: bool, speaking: bool) -> Vec<([f32; 4], u32)> {
    let color = if speaking { 0xff69e675 } else { 0xffe8e8e8 };
    let mut out = vec![
        ([4.0, 0.0, 5.0, 9.0], 0xff151515),
        ([3.0, 1.0, 7.0, 7.0], 0xff151515),
        ([5.0, 1.0, 3.0, 6.0], color),
        ([2.0, 5.0, 1.0, 5.0], color),
        ([10.0, 5.0, 1.0, 5.0], color),
        ([3.0, 10.0, 7.0, 1.0], color),
        ([6.0, 11.0, 1.0, 2.0], color),
        ([4.0, 13.0, 5.0, 1.0], color),
    ];
    if muted {
        for i in 0..12 {
            out.push(([i as f32, 12.0 - i as f32, 2.0, 2.0], 0xffee5555));
        }
    } else if speaking {
        out.extend([
            ([13.0, 3.0, 1.0, 6.0], color),
            ([15.0, 1.0, 1.0, 10.0], color),
        ]);
    }
    out
}
impl Layer for Microphone {
    fn draw(&self, canvas: &mut dyn Canvas) {
        let view = *VIEW.lock().unwrap();
        if !view.connected {
            return;
        }
        let key = match view.status {
            Status::Off => "horizon.voice.input.hud.off",
            Status::Muted => "horizon.voice.input.hud.muted",
            Status::Waiting => "horizon.voice.input.hud.waiting",
            Status::Error => "horizon.voice.input.hud.error",
            Status::Speaking => "horizon.voice.input.hud.speaking",
            Status::Ready if view.open => "horizon.voice.input.hud.ready.open",
            Status::Ready => "horizon.voice.input.hud.ready.ptt",
        };
        let label = canvas.tr(key);
        let label = if super::panel::voice_group() != 0 {
            format!("Clan · {label}")
        } else {
            label.to_string()
        };
        let width = canvas.text_width(&label) + 28.0;
        let Some((x, y)) = canvas.place(Corner::BottomLeft, width, 22.0) else {
            return;
        };
        canvas.fill(x, y, width, 22.0, 0x99000000);
        for (rect, mut color) in pixels(
            matches!(view.status, Status::Off | Status::Muted | Status::Error),
            view.status == Status::Speaking,
        ) {
            if view.status == Status::Off {
                color = 0xff777777;
            }
            if view.status == Status::Waiting {
                color = 0xffffc75a;
            }
            canvas.fill(
                x + 4.0 + rect[0],
                y + 4.0 + rect[1],
                rect[2],
                rect[3],
                color,
            );
        }
        canvas.text(x + 24.0, y + 7.0, &label, 0xffeeeeee, true);
    }
}
