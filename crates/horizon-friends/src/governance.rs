use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    pub homes: u8,
    pub teleport: u8,
    pub claims: u8,
    pub graves: u8,
    pub clans: u8,
    pub economy: u8,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sleep {
    pub percentage: Option<u8>,
}

#[derive(Default)]
pub struct Policy {
    pub permissions: Permissions,
    pub sleep: Sleep,
}

impl Policy {
    pub fn closed() -> Self {
        Self {
            permissions: Permissions {
                homes: 255,
                teleport: 255,
                claims: 255,
                graves: 255,
                clans: 255,
                economy: 255,
            },
            sleep: Sleep::default(),
        }
    }
    pub fn percentage(&self, rule: i32) -> i32 {
        self.sleep
            .percentage
            .filter(|n| (1..=100).contains(n))
            .map(i32::from)
            .unwrap_or(rule)
    }
}

pub fn allowed(level: u8, minimum: u8) -> bool {
    minimum <= 4 && level >= minimum
}

pub fn can_kick(level: u8, target: u8) -> bool {
    level >= 3 && target < level
}

pub fn needed(active: i64, percentage: i32) -> i64 {
    ((active * i64::from(percentage.max(0)) + 99) / 100).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounds_up_and_requires_a_sleeper() {
        assert_eq!(needed(3, 50), 2);
        assert_eq!(needed(4, 50), 2);
        assert_eq!(needed(0, 0), 1);
        assert_eq!(needed(3, 101), 4);
    }
    #[test]
    fn respects_world_rule_without_valid_override() {
        let mut p = Policy::default();
        for value in [None, Some(0), Some(101)] {
            p.sleep.percentage = value;
            assert_eq!(p.percentage(110), 110);
        }
        p.sleep.percentage = Some(50);
        assert_eq!(p.percentage(100), 50);
    }
    #[test]
    fn malformed_permissions_do_not_grant_access() {
        assert!(allowed(0, Permissions::default().homes));
        assert!(!allowed(1, 2));
        assert!(allowed(2, 2));
        assert!(!allowed(4, Policy::closed().permissions.economy));
        assert!(serde_json::from_str::<Permissions>(r#"{"home":2}"#).is_err());
    }
    #[test]
    fn kick_requires_strict_hierarchy() {
        assert!(!can_kick(2, 0));
        assert!(!can_kick(3, 3));
        assert!(!can_kick(3, 4));
        assert!(can_kick(3, 2));
    }
}
