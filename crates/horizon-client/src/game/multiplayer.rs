#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Modules {
    permissions: horizon_friends::governance::Permissions,
    sleep: horizon_friends::governance::Sleep,
    economy: EconomyPolicy,
    clans: ClanPolicy,
    graves: GravePolicy,
    claims: ClaimPolicy,
    voice: VoicePolicy,
    homes: Homes,
    teleport: Teleport,
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct VoicePolicy {
    enabled: Option<bool>,
    range: Option<u8>,
}

/// A missing file preserves legacy permissions. Malformed policy never enables voice.
pub(super) fn voice_policy(root: &std::path::Path) -> (bool, Option<u8>) {
    let raw = match std::fs::read_to_string(root.join("multiplayer.toml")) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (true, None),
        Err(_) => return (false, None),
    };
    let Ok(policy) = toml::from_str::<Modules>(&raw) else {
        return (false, None);
    };
    let voice = policy.voice;
    if voice.range.is_some_and(|r| !(1..=48).contains(&r)) {
        return (false, None);
    }
    (voice.enabled.unwrap_or(true), voice.range)
}
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Homes {
    enabled: Option<bool>,
    max_homes: Option<usize>,
}
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Teleport {
    enabled: Option<bool>,
    warmup: Option<u64>,
    cooldown: Option<u64>,
}
pub(super) fn travel_policy() -> (usize, bool, u64, u64) {
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    let policy: Modules = match std::fs::read_to_string(path) {
        Ok(s) => match toml::from_str(&s) {
            Ok(m) => m,
            Err(_) => return (0, false, 0, 0),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Modules::default(),
        Err(_) => return (0, false, 0, 0),
    };
    let t = policy.teleport;
    (
        if policy.homes.enabled.unwrap_or(true) {
            policy.homes.max_homes.unwrap_or(3).clamp(1, 16)
        } else {
            0
        },
        t.enabled.unwrap_or(true),
        t.warmup.unwrap_or(5).min(60),
        t.cooldown.unwrap_or(60).min(3600),
    )
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ClaimPolicy {
    enabled: Option<bool>,
    max_chunks: Option<usize>,
}
pub(super) fn claim_limit() -> usize {
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    let config = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| toml::from_str::<Modules>(&s).ok())
        .unwrap_or_default()
        .claims;
    if config.enabled.unwrap_or(true) {
        config.max_chunks.unwrap_or(16).clamp(1, 256)
    } else {
        0
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GravePolicy {
    enabled: Option<bool>,
    max_graves: Option<usize>,
}
pub(super) fn grave_limit() -> usize {
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    let policy = match std::fs::read_to_string(path) {
        Ok(s) => match toml::from_str::<Modules>(&s) {
            Ok(m) => m.graves,
            Err(_) => return 0,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => GravePolicy::default(),
        Err(_) => return 0,
    };
    if policy.enabled.unwrap_or(true) {
        policy.max_graves.unwrap_or(8).clamp(1, 16)
    } else {
        0
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ClanPolicy {
    enabled: Option<bool>,
    max_members: Option<usize>,
}
pub(super) fn clan_limit() -> usize {
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    let policy = match std::fs::read_to_string(path) {
        Ok(s) => match toml::from_str::<Modules>(&s) {
            Ok(m) => m.clans,
            Err(_) => return 0,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ClanPolicy::default(),
        Err(_) => return 0,
    };
    if policy.enabled.unwrap_or(true) {
        policy.max_members.unwrap_or(20).clamp(2, 64)
    } else {
        0
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EconomyPolicy {
    enabled: Option<bool>,
}
pub(super) fn economy_enabled() -> bool {
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    match std::fs::read_to_string(path) {
        Ok(s) => toml::from_str::<Modules>(&s).is_ok_and(|m| m.economy.enabled.unwrap_or(true)),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

pub(super) fn policy() -> horizon_friends::governance::Policy {
    use horizon_friends::governance::Policy;
    let path = horizon_client::logging::player_dir().join("multiplayer.toml");
    match std::fs::read_to_string(path) {
        Ok(raw) => match toml::from_str::<Modules>(&raw) {
            Ok(m) => Policy { permissions: m.permissions, sleep: m.sleep },
            Err(_) => Policy::closed(),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Policy::default(),
        Err(_) => Policy::closed(),
    }
}
