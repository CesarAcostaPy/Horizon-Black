//! Enumerates names without opening any recording stream. WASAPI enumeration stays off the UI thread.
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct List {
    pub names: Vec<String>,
    pub scanning: bool,
    pub error: Option<String>,
}
#[derive(Default)]
struct Cache {
    list: List,
    refreshed: Option<Instant>,
}
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

pub fn snapshot() -> List {
    CACHE.lock().unwrap().list.clone()
}
pub fn refresh(force: bool) {
    let mut cache = CACHE.lock().unwrap();
    if cache.list.scanning
        || (!force
            && cache
                .refreshed
                .is_some_and(|t| t.elapsed() < Duration::from_secs(3)))
    {
        return;
    }
    cache.list.scanning = true;
    cache.refreshed = Some(Instant::now());
    drop(cache);
    if let Err(error) = std::thread::Builder::new()
        .name("Horizon microphones".into())
        .spawn(|| {
            let result = enumerate();
            let mut cache = CACHE.lock().unwrap();
            cache.list.scanning = false;
            match result {
                Ok(names) => {
                    cache.list.names = names;
                    cache.list.error = None;
                }
                Err(error) => cache.list.error = Some(error),
            }
        })
    {
        let mut cache = CACHE.lock().unwrap();
        cache.list.scanning = false;
        cache.list.error = Some(error.to_string());
    }
}
#[cfg(feature = "audio")]
fn enumerate() -> Result<Vec<String>, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let mut names: Vec<_> = cpal::default_host()
        .input_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| device.name().ok())
        .filter(|name| !name.is_empty())
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}
#[cfg(not(feature = "audio"))]
fn enumerate() -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

/// Default is always a choice. Missing selections are preserved until the player changes them.
pub fn next(names: &[String], selected: Option<&str>, backwards: bool) -> Option<String> {
    let current = match selected {
        None => 0,
        Some(name) => names.iter().position(|n| n == name)? + 1,
    };
    let len = names.len() + 1;
    let index = if backwards {
        (current + len - 1) % len
    } else {
        (current + 1) % len
    };
    index.checked_sub(1).map(|i| names[i].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_cycles_default_and_devices_in_both_directions() {
        let names = vec!["Headset".into(), "USB microphone".into()];
        assert_eq!(next(&names, None, false).as_deref(), Some("Headset"));
        assert_eq!(
            next(&names, Some("Headset"), false).as_deref(),
            Some("USB microphone")
        );
        assert_eq!(next(&names, Some("USB microphone"), false), None);
        assert_eq!(next(&names, None, true).as_deref(), Some("USB microphone"));
        assert_eq!(next(&names, Some("Headset"), true), None);
    }
    #[test]
    fn disconnected_or_absent_inputs_can_return_to_the_default() {
        assert_eq!(next(&[], None, false), None);
        assert_eq!(next(&["USB".into()], Some("Unplugged"), false), None);
    }
}
