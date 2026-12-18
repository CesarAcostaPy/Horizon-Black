use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

pub const CHANNEL: &str = "horizon:travel";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub dim: String,
    pub pos: [i32; 3],
}
impl Point {
    pub fn valid(&self) -> bool {
        let [x, y, z] = self.pos;
        x.unsigned_abs() < 30_000_000
            && z.unsigned_abs() < 30_000_000
            && (-2048..=2048).contains(&y)
    }
}
pub fn valid_name(s: &str) -> bool {
    (1..=16).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Land {
    #[serde(default)]
    pub island: Option<IslandView>,

    pub x: i32,
    pub z: i32,
    pub owner: Option<String>,
    pub mine: bool,
    pub used: usize,
    pub limit: usize,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct IslandView {
    pub admin: bool,
    pub me: String,
    pub size: i32,
    pub inside: bool,
    pub defined: bool,
    pub started: bool,
    pub bounds: Option<[i32;4]>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Grave {
    pub dim: String,
    pub pos: [i32; 3],
    pub stacks: usize,
    pub near: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Listing {
    pub id: u64,
    pub owner: String,
    pub mine: bool,
    pub price: u32,
    pub item: String,
    pub page: usize,
    pub total: usize,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct TradeView {
    pub revision: u64,
    pub name: String,
    pub mine: Option<String>,
    pub theirs: Option<String>,
    pub confirmed: bool,
    pub accepted: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Shop {
    pub balance: u32,
    pub selling: bool,
    pub sale: Option<Listing>,
    pub deal: Option<TradeView>,
}
impl Shop {
    fn valid(&self) -> bool {
        let safe =
            |s: &String| s.chars().count() <= 120 && !s.chars().any(|c| c.is_control() || c == '§');
        self.balance <= 2304
            && self.sale.as_ref().is_none_or(|v| {
                valid_name(&v.owner)
                    && safe(&v.item)
                    && v.id > 0
                    && (1..=2304).contains(&v.price)
                    && v.page > 0
                    && v.page <= v.total
            })
            && self.deal.as_ref().is_none_or(|d| {
                valid_name(&d.name)
                    && d.revision > 0
                    && d.mine.as_ref().is_none_or(safe)
                    && d.theirs.as_ref().is_none_or(safe)
            })
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Menu {
    #[serde(default)]
    pub shop: Option<Shop>,
    #[serde(default)]
    pub clan: Option<crate::clans::View>,
    #[serde(default)]
    pub grave: Option<Grave>,
    #[serde(default)]
    pub land: Option<Land>,
    pub homes: Vec<String>,
    pub limit: usize,
    pub travel: bool,
    pub requester: Option<String>,
    pub back: bool,
    pub message: String,
}
impl Menu {
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() > 8192 {
            return None;
        }
        let m: Self = serde_json::from_slice(data).ok()?;
        if m.shop.as_ref().is_some_and(|s| !s.valid()) {
            return None;
        }
        if m.clan.as_ref().is_some_and(|v| !v.valid()) {
            return None;
        }
        if m.grave.as_ref().is_some_and(|g| {
            g.dim.len() > 64
                || !g
                    .dim
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b":_-./".contains(&c))
                || !(1..=64).contains(&g.stacks)
        }) {
            return None;
        }
        (m.land.as_ref().is_none_or(|l| {
            l.limit <= 256 && l.island.as_ref().is_none_or(|v| (1..=256).contains(&v.size) && valid_name(&v.me))
                && l.owner
                    .as_ref()
                    .is_none_or(|n| n.len() <= 64 && !n.chars().any(char::is_control))
        }) && m.limit <= 16
            && m.homes.len() <= 16
            && m.homes.iter().all(|s| valid_name(s))
            && m.requester.as_ref().is_none_or(|s| valid_name(s))
            && m.message.chars().count() <= 160)
            .then_some(m)
    }
}
pub type Homes = BTreeMap<String, Point>;
fn file(root: &Path, id: u128) -> io::Result<std::path::PathBuf> {
    if root.as_os_str().is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(root
        .join("data/horizon/homes")
        .join(format!("{id:032x}.json")))
}
pub fn read(root: &Path, id: u128) -> io::Result<Homes> {
    let bytes = match fs::read(file(root, id)?) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Homes::new()),
        Err(e) => return Err(e),
    };
    let h: Homes = serde_json::from_slice(&bytes)?;
    if h.len() > 16 || h.iter().any(|(k, p)| !valid_name(k) || !p.valid()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(h)
}
pub fn write(root: &Path, id: u128, h: &Homes) -> io::Result<()> {
    let p = file(root, id)?;
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(h)?)?;
    fs::rename(tmp, p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_and_persistent() {
        let dir = std::env::temp_dir().join(format!("horizon-home-test-{}", std::process::id()));
        let mut h = Homes::new();
        h.insert(
            "mina".into(),
            Point {
                dim: "minecraft:overworld".into(),
                pos: [-4, 64, 10],
            },
        );
        write(&dir, 1, &h).unwrap();
        assert_eq!(read(&dir, 1).unwrap(), h);
        assert!(read(&dir, 2).unwrap().is_empty());
        assert!(read(&dir.join("other"), 1).unwrap().is_empty());
        write(&dir, 1, &Homes::new()).unwrap();
        assert!(read(&dir, 1).unwrap().is_empty());
        fs::remove_file(file(&dir, 1).unwrap()).unwrap();
    }
    #[test]
    fn rejects_invalid_menu() {
        for name in ["", "../x", "a b", "a\n/tp", "01234567890123456"] {
            assert!(!valid_name(name));
        }
        let m = Menu {
            homes: vec!["x /op".into()],
            ..Default::default()
        };
        assert!(Menu::decode(&serde_json::to_vec(&m).unwrap()).is_none());
        assert!(Menu::decode(&[0; 8193]).is_none());
    }
}
