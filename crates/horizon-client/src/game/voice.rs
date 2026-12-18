//! Native opt-in proximity voice, carried on the authenticated game connection.
use super::{Game, Screen, lan::LanHost};
use horizon_client::text::Text;
use horizon_friends::voice as horizon_voice;
use horizon_protocol::packets::{configuration::CustomPayload, play};
use horizon_voice::{CHANNEL, Config, FRAME, OpusDecoder, Player, RATE, Relay};
use std::{
    collections::HashMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

struct Speaker {
    decoder: OpusDecoder,
    last: Option<u32>,
    seen: Instant,
    speaking: Option<Instant>,
}
#[derive(Default)]
pub(super) struct Voice {
    config: Config,
    updated: Option<Instant>,
    server_enabled: bool,
    pub allowed: bool,
    hello: Option<Instant>,
    relay: Relay,
    speakers: HashMap<u128, Speaker>,
    seq: u32,
    tx: u64,
    rx: u64,
    #[cfg(feature = "audio")]
    capture: Option<horizon_voice::Capture>,
    failed: bool,
    error: Option<String>,
    test_frames: u8,
    last_test: Option<Instant>,
    test_encoder: Option<horizon_voice::OpusEncoder>,
}
impl Voice {
    fn reload(&mut self) {
        if self
            .updated
            .is_none_or(|t| t.elapsed() > Duration::from_secs(1))
        {
            self.config = Config::load(&horizon_client::logging::player_dir());
            self.server_enabled =
                horizon_voice::server_enabled(&horizon_client::logging::player_dir(), &self.config);
            let (enabled, range) =
                super::multiplayer::voice_policy(&horizon_client::logging::player_dir());
            self.server_enabled &= enabled;
            self.relay.range = range;
            self.updated = Some(Instant::now());
        }
    }
    fn save(&mut self) -> bool {
        self.updated = Some(Instant::now());
        self.config
            .save(&horizon_client::logging::player_dir())
            .is_ok()
    }
    fn stop(&mut self) {
        #[cfg(feature = "audio")]
        {
            self.capture = None;
        }
        self.speakers.clear();
        self.test_frames = 0;
        self.last_test = None;
    }
    pub(super) fn disconnect(&mut self) {
        horizon_voice::panel::reset();
        self.stop_session();
    }
    fn stop_session(&mut self) {
        self.stop();
        self.allowed = false;
        self.hello = None;
        self.failed = false;
        self.error = None;
    }
}
fn packet(data: Vec<u8>) -> play::Serverbound {
    play::Serverbound::CustomPayload(CustomPayload {
        channel: CHANNEL.into(),
        data,
    })
}
impl Game<'_> {
    fn voice_indicator(&self) -> horizon_voice::feedback::Status {
        use horizon_voice::feedback::Status;
        if !self.voice.config.enabled {
            return Status::Off;
        }
        if self.voice.config.mic_muted {
            return Status::Muted;
        }
        if !self.voice.allowed {
            return Status::Waiting;
        }
        if self.voice.failed {
            return Status::Error;
        }
        let mut speaking = self
            .voice
            .last_test
            .is_some_and(|t| t.elapsed() < Duration::from_millis(350));
        #[cfg(feature = "audio")]
        {
            speaking |= self.voice.capture.as_ref().is_some_and(|c| {
                c.talking.load(Ordering::Acquire) && c.speaking.load(Ordering::Acquire)
            });
        }
        if speaking {
            Status::Speaking
        } else {
            Status::Ready
        }
    }
    pub(super) fn voice_speaking(&self, uuid: u128) -> bool {
        self.voice.config.enabled
            && self.voice.allowed
            && self.voice.speakers.get(&uuid).is_some_and(|s| {
                s.speaking
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(350))
            })
    }
    pub(super) fn voice_world_icon(
        &self,
        o: glam::DVec3,
        out: &mut Vec<horizon_client::mesher::Vertex>,
    ) {
        use horizon_client::{hud::HudBatch, mesher::Vertex};
        let (yaw, pitch) = self.posed_rotation.unwrap_or_else(|| {
            if self.camera_type == super::perspective::CameraType::ThirdPersonFront {
                (self.yaw + 180.0, -self.pitch)
            } else {
                (self.yaw, self.pitch)
            }
        });
        let forward = glam::DVec3::from_array(super::view_vector(yaw, pitch));
        let right = forward.cross(glam::DVec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let mut batch = HudBatch::new([1, 1]);
        for (rect, color) in horizon_voice::feedback::pixels(false, true) {
            batch.fill(
                &self.gui.atlas,
                rect[0] - 8.0,
                rect[1],
                rect[2],
                rect[3],
                horizon_client::hud_layout::abgr(color),
            );
        }
        let origin = o + glam::DVec3::Y * 0.55;
        for quad in batch.vertices.as_chunks::<6>().0 {
            for v in [quad[5], quad[2], quad[1], quad[0]] {
                // Place the dark outline behind the foreground pixels, as name-tag
                // backgrounds do: equal-depth opaque quads otherwise hide the capsule.
                let behind = if v.color & 0x00ff_ffff == 0x0015_1515 {
                    forward * 0.002
                } else {
                    glam::DVec3::ZERO
                };
                out.push(Vertex {
                    pos: (origin + right * f64::from(v.pos[0]) * 0.025
                        - up * f64::from(v.pos[1]) * 0.025
                        + behind)
                        .as_vec3()
                        .to_array(),
                    uv: v.uv,
                    layer: 0,
                    color: v.color,
                    light: horizon_client::block_entity_render::vertex_light(0xff),
                    normal: [0; 4],
                    glint_uv: [0.0, 0.0],
                });
            }
        }
    }
    pub(super) fn open_voice_menu(&mut self, from_world_options: bool) {
        if let Some(index) = horizon_hooks::pages::engine::all()
            .iter()
            .position(|page| page.id() == horizon_voice::ui::ID)
        {
            self.voice_menu_sync();
            self.open_options_at(false, horizon_client::options_ui::Page::Added(index));
            self.options_to_world_options = from_world_options;
        }
    }
    pub(super) fn voice_menu_sync(&mut self) {
        use horizon_voice::panel::{self, Action};
        use horizon_voice::ui::{self, Change, Context};
        if let horizon_client::options_ui::Page::Added(index) = self.ui.options.page()
            && horizon_hooks::pages::engine::all()
                .get(index)
                .is_some_and(|p| p.id() == panel::ID)
        {
            self.voice.reload();
            if self.remote.is_some()
                && self
                    .travel
                    .query
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(4))
            {
                self.travel.query = Some(Instant::now());
                self.send(play::Serverbound::CustomPayload(CustomPayload {
                    channel: horizon_friends::travel::CHANNEL.into(),
                    data: vec![1],
                }));
            }
            let players = self
                .remote
                .as_ref()
                .map(|r| r.social_players())
                .unwrap_or_default();
            if let Some(action) = panel::take() {
                if let Action::Payment(ref name) = action {
                    self.pause = false;
                    self.open_chat(&format!("/pay {name} "), false);
                    return;
                }
                if let Action::Draft(prefix) = action {
                    self.pause = false;
                    self.open_chat(prefix, false);
                    return;
                }
                if let Action::Command(ref cmd) = action {
                    if matches!(cmd.as_str(), "/isla limites" | "/isla vista" | "/claiminfo") {
                        let line = if cmd == "/isla vista" {
                            self.pick()
                                .map(|h| format!("/isla vista {} {} {}", h.pos[0], h.pos[1], h.pos[2]))
                                .unwrap_or_else(|| cmd.clone())
                        } else {
                            cmd.clone()
                        };
                        self.pause = false;
                        let _ = self.execute_pause_action(0);
                        self.send_chat(&line);
                        return;
                    }
                    self.send_chat(cmd);
                    return;
                }
                if let Action::Voice(on) = action {
                    self.voice_chat(if on { "/hvoice on" } else { "/hvoice off" });
                    panel::update(players, &self.voice.config);
                    return;
                }
                if action == Action::Settings {
                    self.open_voice_menu(false);
                    return;
                }
                let id = match action {
                    Action::Mute(id, _) | Action::Volume(id, _) => id,
                    Action::Payment(_)
                    | Action::Voice(_)
                    | Action::Settings
                    | Action::Command(_)
                    | Action::Draft(_) => return,
                };
                if players.iter().any(|p| p.0 == id) {
                    let key = format!("{id:032x}");
                    let config = &mut self.voice.config;
                    match action {
                        Action::Mute(_, on) => {
                            config.muted.retain(|k| k != &key);
                            if on {
                                config.muted.push(key);
                            }
                        }
                        Action::Volume(_, 100) => {
                            config.player_volume.remove(&key);
                        }
                        Action::Volume(_, v) => {
                            config.player_volume.insert(key, v);
                        }
                        Action::Payment(_)
                        | Action::Voice(_)
                        | Action::Settings
                        | Action::Command(_)
                        | Action::Draft(_) => {}
                    }
                    self.audio.stop_live_audio("horizon.native.voice", Some(id));
                    self.voice.speakers.remove(&id);
                    if !self.voice.save() {
                        self.say_system_now(&Text::tr("horizon.voice.save_error", &[]));
                    }
                }
            }
            panel::update(players, &self.voice.config);
        }
        if let horizon_client::options_ui::Page::Added(index) = self.ui.options.page()
            && horizon_hooks::pages::engine::all()
                .get(index)
                .is_some_and(|p| p.id() == ui::ID)
        {
            horizon_voice::devices::refresh(false);
        }
        for change in ui::take_changes() {
            let command = match change {
                Change::Enabled(on) => format!("/hvoice {}", if on { "on" } else { "off" }),
                Change::Volume(value) => format!("/hvoice volume {value}"),
                Change::Server(on) if self.integrated.is_some() => {
                    format!("/hvoice host {}", if on { "on" } else { "off" })
                }
                Change::Server(_) => continue,
                Change::RefreshDevices => {
                    #[cfg(feature = "audio")]
                    {
                        self.voice.capture = None;
                    }
                    self.voice.failed = false;
                    self.voice.error = None;
                    horizon_voice::devices::refresh(true);
                    continue;
                }
                Change::InputDevice(name) => {
                    #[cfg(feature = "audio")]
                    {
                        self.voice.capture = None;
                    }
                    self.voice.config.input_device = name;
                    self.voice.failed = false;
                    self.voice.error = None;
                    if !self.voice.save() {
                        self.say_system_now(&Text::tr("horizon.voice.save_error", &[]));
                    }
                    continue;
                }
                Change::OpenMic(on) => format!("/hvoice mode {}", if on { "open" } else { "ptt" }),
                Change::NoiseSuppression(on) => {
                    format!("/hvoice noise {}", if on { "on" } else { "off" })
                }
                Change::MicMuted(on) => {
                    format!("/hvoice mic {}", if on { "mute" } else { "unmute" })
                }
            };
            self.voice_chat(&command);
        }
        self.voice.reload();
        ui::context(Context {
            enabled: self.voice.config.enabled,
            open_mic: self.voice.config.open_mic,
            noise_suppression: self.voice.config.noise_suppression,
            mic_muted: self.voice.config.mic_muted,
            input_device: self.voice.config.input_device.clone(),
            volume: self.voice.config.volume,
            host: self.integrated.is_some(),
            server_enabled: if self.integrated.is_some() {
                self.voice.config.server_enabled
            } else {
                self.voice.allowed
            },
            allowed: self.voice.allowed,
            connected: self.remote.is_some(),
            error: self.voice.error.clone(),
        });
    }

    pub(super) fn voice_status(&self) -> serde_json::Value {
        serde_json::json!({"enabled":self.voice.config.enabled,"server_allowed":self.voice.allowed,
            "tx":self.voice.tx,"rx":self.voice.rx,"speakers":self.voice.speakers.len(),"error":self.voice.error,
            "volume":self.voice.config.volume, "open_mic":self.voice.config.open_mic,
            "noise_suppression":self.voice.config.noise_suppression, "mic_muted":self.voice.config.mic_muted,
            "input_device":self.voice.config.input_device,
            "input_devices":horizon_voice::devices::snapshot().names,
            "microphone_status":format!("{:?}", self.voice_indicator()),
            "speaking_players": self.voice.speakers.iter().filter(|(_,s)| s.speaking.is_some_and(|t| t.elapsed()<Duration::from_millis(350))).map(|(id,_)|format!("{id:032x}")).collect::<Vec<_>>()})
    }
    pub(super) fn voice_tick(&mut self) {
        if !self.native_window() {
            return;
        }
        self.voice.reload();
        horizon_voice::feedback::set(
            self.remote.is_some() && self.is_multiplayer_server(),
            self.voice.config.open_mic,
            self.voice_indicator(),
        );
        if !self.voice.config.enabled || self.remote.is_none() {
            self.audio.stop_live_audio("horizon.native.voice", None);
            if self.voice.allowed {
                self.send(packet(horizon_voice::LEAVE.to_vec()));
            }
            self.voice.stop_session();
            return;
        }
        if self
            .voice
            .hello
            .is_none_or(|t| t.elapsed() > Duration::from_secs(5))
        {
            self.send(packet(horizon_voice::HELLO.to_vec()));
            self.voice.hello = Some(Instant::now());
        }
        if !self.voice.allowed {
            self.voice.stop();
            return;
        }
        let talking = self.voice.config.can_transmit(
            self.screen == Screen::Playing,
            self.player
                .as_ref()
                .is_some_and(|p| p.health.health() > 0.0),
            self.physical_keys.contains(&winit::keyboard::KeyCode::KeyV),
            self.voice.allowed,
        );
        let mut output = Vec::new();
        #[cfg(feature = "audio")]
        {
            if self.voice.config.mic_muted {
                self.voice.capture = None;
            }
            if self.voice.capture.is_none()
                && !self.voice.config.mic_muted
                && !self.voice.failed
                && std::env::var_os("HORIZON_NO_AUDIO").is_none()
            {
                self.voice.capture = Some(horizon_voice::Capture::start(
                    self.voice.config.input_device.clone(),
                ));
            }
            if let Some(capture) = &self.voice.capture {
                capture
                    .open_mic
                    .store(self.voice.config.open_mic, Ordering::Release);
                capture
                    .noise_suppression
                    .store(self.voice.config.noise_suppression, Ordering::Release);
                capture.talking.store(talking, Ordering::Release);
                for result in capture.packets.try_iter().take(4) {
                    match result {
                        Ok(bytes) if talking => output.push(bytes),
                        Ok(_) => {}
                        Err(error) => {
                            self.voice.failed = true;
                            self.voice.error = Some(error);
                        }
                    }
                }
            }
            if self.voice.failed {
                self.voice.capture = None;
            }
        }
        #[cfg(not(feature = "audio"))]
        let _ = talking;
        // Explicit, bounded diagnostic. Never captures a microphone or records audio.
        if self.voice.test_frames > 0 && !self.voice.config.mic_muted {
            self.voice.last_test = Some(Instant::now());
            self.voice.test_frames -= 1;
            if self.voice.test_encoder.is_none() {
                self.voice.test_encoder = horizon_voice::encoder().ok();
            }
            if let Some(encoder) = &mut self.voice.test_encoder {
                let mut samples = [0.0; FRAME];
                for (i, sample) in samples.iter_mut().enumerate() {
                    *sample = (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.1;
                }
                if let Ok(bytes) = horizon_voice::encode(encoder, &samples) {
                    output.push(bytes);
                }
            }
        }
        for bytes in output {
            self.voice.seq = self.voice.seq.wrapping_add(1);
            if let Some(mut data) = horizon_voice::microphone(self.voice.seq, &bytes) {
                let clan = horizon_voice::panel::voice_group();
                if clan != 0 {
                    data[1] = 5;
                    data.splice(2..2, clan.to_be_bytes());
                }
                self.send(packet(data));
                self.voice.tx += 1;
            }
        }
        self.voice
            .speakers
            .retain(|_, speaker| speaker.seen.elapsed() < Duration::from_secs(3));
    }
    pub(super) fn voice_received(&mut self, data: &[u8]) {
        if !self.voice.config.enabled {
            return;
        }
        if data.len() == 3 && data[..2] == [1, 1] {
            let allowed = data[2] == 1;
            if self.voice.allowed != allowed {
                self.voice.allowed = allowed;
                self.say_system_now(&Text::tr(
                    if allowed && self.voice.config.open_mic {
                        "horizon.voice.input.allowed.open"
                    } else if allowed {
                        "horizon.voice.allowed"
                    } else {
                        "horizon.voice.denied"
                    },
                    &[],
                ));
                if !allowed {
                    self.voice.stop();
                    self.audio.stop_live_audio("horizon.native.voice", None);
                }
            }
            return;
        }
        if !self.voice.allowed {
            return;
        }
        let Some((uuid, seq, position, opus)) = horizon_voice::frame(data) else {
            return;
        };
        if self
            .voice
            .config
            .muted
            .iter()
            .any(|id| id == &format!("{uuid:032x}"))
        {
            return;
        }
        if self.voice.speakers.len() >= 32 && !self.voice.speakers.contains_key(&uuid) {
            return;
        }
        let speaker = self.voice.speakers.entry(uuid).or_insert_with(|| Speaker {
            decoder: OpusDecoder::new(RATE, 1).expect("constant Opus configuration"),
            last: None,
            seen: Instant::now(),
            speaking: None,
        });
        if speaker
            .last
            .is_some_and(|last| seq.wrapping_sub(last) == 0 || seq.wrapping_sub(last) >= 1 << 31)
        {
            return;
        }
        let mut samples = [0.0; FRAME];
        let Ok(n) = speaker.decoder.decode(opus, FRAME, &mut samples) else {
            return;
        };
        speaker.last = Some(seq);
        speaker.seen = Instant::now();
        if samples[..n].iter().map(|x| x * x).sum::<f32>() / n.max(1) as f32 > 0.000025 {
            speaker.speaking = Some(Instant::now());
        }
        let gain = f32::from(
            self.voice
                .config
                .player_volume
                .get(&format!("{uuid:032x}"))
                .copied()
                .unwrap_or(100)
                .min(200),
        ) / 100.0;
        for sample in &mut samples[..n] {
            *sample = if sample.is_finite() {
                (*sample * self.voice.config.volume * gain).clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        self.voice.rx += 1;
        self.audio.push_live_audio(
            "horizon.native.voice",
            uuid,
            &samples[..n],
            RATE as u32,
            if data[1] == 6 { None } else { Some(position) },
        );
    }
    pub(super) fn guest_voice(&mut self, host: &mut LanHost, conn: u32, data: &[u8]) {
        self.voice.reload();
        let allowed = self.voice.server_enabled;
        let players: Vec<_> = host
            .hub
            .guests
            .iter()
            .map(|g| Player {
                conn: g.conn,
                uuid: g.uuid,
                position: g.position,
                dimension: g.dimension.clone(),
                loaded: g.loaded,
            })
            .collect();
        for (recipient, data) in
            self.voice
                .relay
                .receive_scoped(conn, data, &players, allowed, Instant::now(), |u| {
                    self.clans.id(u)
                })
        {
            if let Some(guest) = host.hub.guest(recipient)
                && guest.sender.pending.load(Ordering::Relaxed) < 64 * 1024
            {
                guest.send(&play::Clientbound::CustomPayload(CustomPayload {
                    channel: CHANNEL.into(),
                    data,
                }));
            }
        }
    }
    /// Local commands never reach a remote Java server or its command namespace.
    pub(super) fn voice_chat(&mut self, message: &str) -> bool {
        let Some(args) = message
            .strip_prefix("/hvoice")
            .filter(|v| v.is_empty() || v.starts_with(' '))
        else {
            return false;
        };
        self.voice.reload();
        let words: Vec<_> = args.split_whitespace().collect();
        let mut key = "horizon.voice.help";
        let mut save = false;
        match words.as_slice() {
            ["on"] => {
                self.voice.config.enabled = true;
                self.voice.failed = false;
                self.voice.error = None;
                self.voice.hello = None;
                save = true;
                key = if self.voice.config.open_mic {
                    "horizon.voice.input.enabled.open"
                } else {
                    "horizon.voice.enabled"
                };
            }
            ["off"] => {
                self.send(packet(horizon_voice::LEAVE.to_vec()));
                self.voice.config.enabled = false;
                self.voice.stop_session();
                self.audio.stop_live_audio("horizon.native.voice", None);
                save = true;
                key = "horizon.voice.disabled";
            }
            ["host", value] if (*value == "on" || *value == "off") && self.integrated.is_some() => {
                self.voice.config.server_enabled = *value == "on";
                save = true;
                key = if *value == "on" {
                    "horizon.voice.host_on"
                } else {
                    "horizon.voice.host_off"
                };
            }
            ["mode", value] if *value == "open" || *value == "ptt" => {
                self.voice.config.open_mic = *value == "open";
                save = true;
                key = "horizon.voice.saved";
            }
            ["noise", value] if *value == "on" || *value == "off" => {
                self.voice.config.noise_suppression = *value == "on";
                save = true;
                key = "horizon.voice.saved";
            }
            ["mic", value] if *value == "mute" || *value == "unmute" => {
                self.voice.config.mic_muted = *value == "mute";
                if !self.voice.config.mic_muted {
                    self.voice.failed = false;
                    self.voice.error = None;
                }
                if self.voice.config.mic_muted {
                    self.voice.test_frames = 0;
                    self.voice.last_test = None;
                    #[cfg(feature = "audio")]
                    {
                        self.voice.capture = None;
                    }
                }
                save = true;
                key = "horizon.voice.saved";
            }
            ["volume", value] => {
                if let Ok(value) = value.parse::<u16>()
                    && value <= 200
                {
                    self.voice.config.volume = f32::from(value) / 100.0;
                    save = true;
                    key = "horizon.voice.saved";
                }
            }
            [action, name] if *action == "mute" || *action == "unmute" => {
                let uuid = self.remote_tab_players().and_then(|(p, _, _)| {
                    p.into_iter()
                        .find(|p| p.name.eq_ignore_ascii_case(name))
                        .map(|p| p.uuid)
                });
                if let Some(uuid) = uuid {
                    let id = format!("{uuid:032x}");
                    self.voice.config.muted.retain(|v| v != &id);
                    if *action == "mute" {
                        self.voice.config.muted.push(id);
                    }
                    self.audio
                        .stop_live_audio("horizon.native.voice", Some(uuid));
                    self.voice.speakers.remove(&uuid);
                    save = true;
                    key = "horizon.voice.saved";
                }
            }
            ["test-tone"]
                if self.voice.config.enabled
                    && self.voice.allowed
                    && !self.voice.config.mic_muted =>
            {
                self.voice.test_frames = 10;
                key = "horizon.voice.test";
            }
            ["status"] => {
                let status = self.voice_status().to_string();
                self.say_system_now(&Text::translate(
                    "horizon.voice.status",
                    &[Text::literal(status)],
                ));
                return true;
            }
            _ => {}
        }
        if save && !self.voice.save() {
            key = "horizon.voice.save_error";
        }
        self.say_system_now(&Text::tr(key, &[]));
        true
    }
}
