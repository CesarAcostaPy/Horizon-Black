//! Opt-in Horizon voice. Independent protocol; no Simple Voice Chat source.
pub mod devices;
pub mod feedback;
pub mod panel;
#[cfg(feature = "audio")]
pub mod processing;
pub mod ui;
pub use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};
#[cfg(feature = "audio")]
mod capture;
#[cfg(feature = "audio")]
pub use capture::Capture;

pub const CHANNEL: &str = "horizon:voice";
pub const RATE: i32 = 16_000;
pub const FRAME: usize = 320;
pub const MAX_OPUS: usize = 512;
pub const RANGE: f64 = 48.0;
pub const HELLO: &[u8] = &[1, 0];
pub const LEAVE: &[u8] = &[1, 4];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub open_mic: bool,
    pub noise_suppression: bool,
    pub mic_muted: bool,
    pub server_enabled: bool,
    pub volume: f32,
    pub muted: Vec<String>,
    pub player_volume: HashMap<String, u16>,
    pub input_device: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            open_mic: false,
            noise_suppression: true,
            mic_muted: false,
            server_enabled: false,
            volume: 1.0,
            muted: Vec::new(),
            player_volume: HashMap::new(),
            input_device: None,
        }
    }
}
impl Config {
    pub fn can_transmit(&self, playing: bool, alive: bool, held: bool, allowed: bool) -> bool {
        self.enabled && allowed && !self.mic_muted && playing && alive && (self.open_mic || held)
    }
    pub fn load(root: &Path) -> Self {
        let mut config: Self = std::fs::read(root.join("horizon-voice.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        config.volume = if config.volume.is_finite() {
            config.volume.clamp(0.0, 2.0)
        } else {
            1.0
        };
        config.muted.truncate(256);
        config
    }
    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        std::fs::write(
            root.join("horizon-voice.json"),
            serde_json::to_vec_pretty(self)?,
        )
    }
}
pub fn server_enabled(root: &Path, config: &Config) -> bool {
    let property = std::fs::read_to_string(root.join("server.properties"))
        .ok()
        .and_then(|v| {
            v.lines()
                .filter_map(|line| line.split_once('='))
                .filter(|(k, _)| k.trim() == "horizon-voice-chat")
                .map(|(_, value)| value.trim().eq_ignore_ascii_case("true"))
                .next_back()
        });
    property.unwrap_or(config.server_enabled)
}

pub fn microphone(seq: u32, opus: &[u8]) -> Option<Vec<u8>> {
    if opus.is_empty() || opus.len() > MAX_OPUS {
        return None;
    }
    let mut data = vec![1, 2];
    data.extend(seq.to_be_bytes());
    data.extend(opus);
    Some(data)
}
pub fn frame(data: &[u8]) -> Option<(u128, u32, [f64; 3], &[u8])> {
    if data.len() < 47 || data.len() > 46 + MAX_OPUS || !(data[0] == 1 && matches!(data[1], 3 | 6))
    {
        return None;
    }
    let uuid = u128::from_be_bytes(data[2..18].try_into().ok()?);
    let seq = u32::from_be_bytes(data[18..22].try_into().ok()?);
    let mut pos = [0.0; 3];
    for (i, p) in pos.iter_mut().enumerate() {
        *p = f64::from_be_bytes(data[22 + i * 8..30 + i * 8].try_into().ok()?);
    }
    pos.iter()
        .all(|p| p.is_finite())
        .then_some((uuid, seq, pos, &data[46..]))
}
pub fn encoder() -> Result<OpusEncoder, String> {
    let mut encoder = OpusEncoder::new(RATE, 1, Application::Voip).map_err(|e| format!("{e:?}"))?;
    encoder.bitrate_bps = 24_000;
    Ok(encoder)
}
pub fn encode(encoder: &mut OpusEncoder, pcm: &[f32; FRAME]) -> Result<Vec<u8>, String> {
    let mut output = [0u8; MAX_OPUS];
    let n = encoder
        .encode(pcm, FRAME, &mut output)
        .map_err(|e| format!("{e:?}"))?;
    Ok(output[..n].to_vec())
}
#[derive(Clone)]
pub struct Player {
    pub conn: u32,
    pub uuid: u128,
    pub position: [f64; 3],
    pub dimension: String,
    pub loaded: bool,
}
struct Peer {
    last: Option<u32>,
    tokens: f64,
    updated: Instant,
    heard: Instant,
}
#[derive(Default)]
pub struct Relay {
    pub range: Option<u8>,
    peers: HashMap<u32, Peer>,
}
impl Relay {
    /// Server-owned identities/positions only; a frame cannot name its sender.
    pub fn receive(
        &mut self,
        conn: u32,
        data: &[u8],
        players: &[Player],
        allowed: bool,
        now: Instant,
    ) -> Vec<(u32, Vec<u8>)> {
        self.receive_scoped(conn, data, players, allowed, now, |_| None)
    }
    /// Clan frames carry the selected group id and are never downgraded to proximity.
    pub fn receive_scoped(
        &mut self,
        conn: u32,
        data: &[u8],
        players: &[Player],
        allowed: bool,
        now: Instant,
        group: impl Fn(u128) -> Option<u64>,
    ) -> Vec<(u32, Vec<u8>)> {
        self.peers.retain(|c, p| {
            players.iter().any(|g| g.conn == *c)
                && now.duration_since(p.heard) < Duration::from_secs(15)
        });
        if data == LEAVE {
            self.peers.remove(&conn);
            return vec![];
        }
        let Some(speaker) = players.iter().find(|p| p.conn == conn && p.loaded) else {
            return vec![];
        };
        if data == HELLO {
            if allowed {
                self.peers
                    .entry(conn)
                    .or_insert(Peer {
                        last: None,
                        tokens: 10.0,
                        updated: now,
                        heard: now,
                    })
                    .heard = now;
            } else {
                self.peers.remove(&conn);
            }
            return vec![(conn, vec![1, 1, u8::from(allowed)])];
        }
        if !allowed {
            self.peers.remove(&conn);
            return vec![(conn, vec![1, 1, 0])];
        }
        let clan = if data.starts_with(&[1, 5]) {
            if data.len() < 15 {
                return vec![];
            }
            let id = u64::from_be_bytes(data[2..10].try_into().unwrap());
            if group(speaker.uuid) != Some(id) {
                return vec![];
            }
            Some(id)
        } else {
            None
        };
        let offset = if clan.is_some() { 8 } else { 0 };
        if data.len() < 7 + offset
            || data.len() > 6 + offset + MAX_OPUS
            || (clan.is_none() && data[..2] != [1, 2])
        {
            return vec![];
        }
        let seq = u32::from_be_bytes(data[2 + offset..6 + offset].try_into().expect("bounded"));
        let Some(peer) = self.peers.get_mut(&conn) else {
            return vec![];
        };
        let tokens =
            (peer.tokens + now.duration_since(peer.updated).as_secs_f64() * 60.0).min(10.0);
        peer.updated = now;
        peer.tokens = tokens;
        if tokens < 1.0
            || peer.last.is_some_and(|last| {
                seq.wrapping_sub(last) == 0 || seq.wrapping_sub(last) >= 1 << 31
            })
        {
            return vec![];
        }
        peer.tokens -= 1.0;
        peer.last = Some(seq);
        peer.heard = now;
        if !speaker.position.iter().all(|v| v.is_finite()) {
            return vec![];
        }
        let mut output = vec![1, 3];
        output.extend(speaker.uuid.to_be_bytes());
        output.extend(seq.to_be_bytes());
        for coordinate in [
            speaker.position[0],
            speaker.position[1] + 1.62,
            speaker.position[2],
        ] {
            output.extend(coordinate.to_be_bytes());
        }
        if clan.is_some() {
            output[1] = 6;
            output[22..46].fill(0);
        }
        output.extend(&data[6 + offset..]);
        players
            .iter()
            .filter(|p| {
                p.conn != conn
                    && p.loaded
                    && self.peers.contains_key(&p.conn)
                    && if let Some(id) = clan {
                        group(p.uuid) == Some(id)
                    } else {
                        p.dimension == speaker.dimension
                            && p.position
                                .iter()
                                .zip(speaker.position)
                                .map(|(a, b)| (a - b).powi(2))
                                .sum::<f64>()
                                < self.range.map_or(RANGE, f64::from).powi(2)
                    }
            })
            .map(|p| (p.conn, output.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_server_denial_overrides_a_previous_json_opt_in() {
        let folder = std::env::temp_dir().join(format!(
            "horizon-voice-policy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&folder).unwrap();
        let config = Config {
            server_enabled: true,
            ..Config::default()
        };
        let file = folder.join("server.properties");
        std::fs::write(&file, "horizon-voice-chat=false\n").unwrap();
        assert!(!server_enabled(&folder, &config));
        std::fs::write(&file, "horizon-voice-chat=true\n").unwrap();
        assert!(server_enabled(&folder, &Config::default()));
        std::fs::remove_file(file).unwrap();
        assert!(server_enabled(&folder, &config));
        std::fs::remove_dir(folder).unwrap();
    }
    #[test]
    fn open_microphone_requires_opt_in_permission_and_a_live_game() {
        let mut c: Config = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(!c.open_mic && c.noise_suppression && !c.mic_muted);
        assert!(!c.can_transmit(true, true, false, true));
        assert!(c.can_transmit(true, true, true, true));
        c.open_mic = true;
        assert!(c.can_transmit(true, true, false, true));
        assert!(!c.can_transmit(false, true, true, true));
        assert!(!c.can_transmit(true, false, true, true));
        assert!(!c.can_transmit(true, true, true, false));
        c.mic_muted = true;
        assert!(!c.can_transmit(true, true, true, true));
        c.mic_muted = false;
        c.enabled = false;
        assert!(!c.can_transmit(true, true, true, true));
    }
    fn player(conn: u32, x: f64, dimension: &str) -> Player {
        Player {
            conn,
            uuid: u128::from(conn),
            position: [x, 64.0, 0.0],
            dimension: dimension.into(),
            loaded: true,
        }
    }
    #[test]
    fn relay_requires_permission_opt_in_same_world_and_range() {
        let now = Instant::now();
        let players = vec![
            player(1, 0.0, "a"),
            player(2, 3.0, "a"),
            player(3, 60.0, "a"),
            player(4, 0.0, "b"),
        ];
        let mut relay = Relay::default();
        assert_eq!(
            relay.receive(1, HELLO, &players, false, now)[0].1,
            [1, 1, 0]
        );
        let packet = microphone(1, &[7]).unwrap();
        assert!(relay.receive(1, &packet, &players, true, now).is_empty());
        for p in &players {
            relay.receive(p.conn, HELLO, &players, true, now);
        }
        let out = relay.receive(1, &packet, &players, true, now);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, 2);
        let (who, _, position, _) = frame(&out[0].1).unwrap();
        assert_eq!(who, 1);
        assert_eq!(position, [0.0, 65.62, 0.0]);
        assert!(relay.receive(1, &packet, &players, true, now).is_empty());
        relay.range = Some(2);
        assert!(
            relay
                .receive(1, &microphone(2, &[7]).unwrap(), &players, true, now)
                .is_empty()
        );
        relay.range = None;
        relay.receive(2, LEAVE, &players, true, now);
        assert!(
            relay
                .receive(1, &microphone(2, &[7]).unwrap(), &players, true, now)
                .is_empty()
        );
    }
    #[test]
    fn bounded_packets_and_rate_limit() {
        assert!(frame(&[1, 3]).is_none());
        assert!(microphone(0, &vec![0; MAX_OPUS + 1]).is_none());
        let now = Instant::now();
        let players = vec![player(1, 0.0, "a"), player(2, 1.0, "a")];
        let mut relay = Relay::default();
        for p in &players {
            relay.receive(p.conn, HELLO, &players, true, now);
        }
        let sent = (0..100)
            .filter(|i| {
                !relay
                    .receive(1, &microphone(*i, &[1]).unwrap(), &players, true, now)
                    .is_empty()
            })
            .count();
        assert_eq!(sent, 10);
    }
    #[test]
    fn opus_roundtrip_is_mono_twenty_ms() {
        let mut encoder = encoder().unwrap();
        let mut pcm = [0.0; FRAME];
        for (i, p) in pcm.iter_mut().enumerate() {
            *p = (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.1;
        }
        let packet = encode(&mut encoder, &pcm).unwrap();
        assert!(packet.len() <= MAX_OPUS);
        let mut decoder = OpusDecoder::new(RATE, 1).unwrap();
        let mut output = [0.0; FRAME];
        assert_eq!(decoder.decode(&packet, FRAME, &mut output).unwrap(), FRAME);
        assert!(output.iter().all(|p| p.is_finite()));
    }
}
