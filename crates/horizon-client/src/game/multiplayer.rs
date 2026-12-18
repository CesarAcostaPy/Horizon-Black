#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Modules {
    voice: VoicePolicy,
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
