mod island;
pub use island::Rect;
use island::{Island, Save};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};

pub const BUILD: u8 = 1;
pub const CONTAINERS: u8 = 2;
pub const USE: u8 = 4;
pub const ALL: u8 = 7;
#[derive(Clone, Serialize, Deserialize)]
pub struct Member {
    pub name: String,
    pub rights: u8,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Claim {
    #[serde(default)]
    pub clan: Option<u64>,
    pub owner: String,
    pub name: String,
    pub members: BTreeMap<String, Member>,
}
#[derive(Default, Clone)]
pub struct Registry {
    pub limit: usize,
    island: Island,
    entries: BTreeMap<String, BTreeMap<(i32, i32), Claim>>,
}
#[derive(Serialize, Deserialize)]
struct Record {
    dim: String,
    x: i32,
    z: i32,
    claim: Claim,
}
pub fn chunk([x, _, z]: [i32; 3]) -> (i32, i32) {
    (x >> 4, z >> 4)
}
fn key(id: u128) -> String {
    format!("{id:032x}")
}
impl Claim {
    pub fn owns(&self, id: u128) -> bool {
        self.owner == key(id)
    }
    pub fn allows(&self, id: u128, right: u8) -> bool {
        self.owns(id)
            || self
                .members
                .get(&key(id))
                .is_some_and(|m| m.rights & right == right)
    }
}
impl Registry {
    pub fn get(&self, dim: &str, pos: [i32; 3]) -> Option<&Claim> {
        if self.inside(dim, pos)
            && let Some(p) = self.island.plots.iter().find(|p| p.area.contains(pos))
        {
            return Some(&p.claim);
        }
        self.entries.get(dim)?.get(&chunk(pos))
    }
    pub fn denies(&self, dim: &str, pos: [i32; 3], id: u128, right: u8) -> bool {
        self.get(dim, pos).is_some_and(|c| !c.allows(id, right))
    }
    pub fn crosses_into(&self, dim: &str, from: [i32; 3], to: [i32; 3]) -> bool {
        let Some(target) = self.get(dim, to) else {
            return false;
        };
        self.get(dim, from)
            .is_none_or(|source| source.owner != target.owner)
    }
    pub fn count(&self, id: u128) -> usize {
        let k = key(id);
        self.entries
            .values()
            .flat_map(|d| d.values())
            .chain(self.island.plots.iter().map(|p| &p.claim))
            .filter(|c| c.owner == k)
            .count()
    }
    pub fn claim(
        &mut self,
        dim: &str,
        pos: [i32; 3],
        id: u128,
        name: &str,
    ) -> Result<(), &'static str> {
        if self.zone().is_some() {
            return Err("Usa un bloque de parcela dentro de la isla.");
        }
        if self.get(dim, pos).is_some() {
            return Err("El terreno ya tiene dueño.");
        }
        if self.count(id) >= self.limit {
            return Err("Alcanzaste el límite de terrenos.");
        }
        self.entries.entry(dim.into()).or_default().insert(
            chunk(pos),
            Claim {
                owner: key(id),
                clan: None,
                name: name.into(),
                members: BTreeMap::new(),
            },
        );
        Ok(())
    }
    pub fn share(
        &mut self,
        dim: &str,
        pos: [i32; 3],
        id: u128,
        group: Option<u64>,
    ) -> Result<(), &'static str> {
        let c = self
            .at_mut(dim, pos)
            .filter(|c| c.owns(id))
            .ok_or("Solo el dueño puede compartir este terreno.")?;
        c.clan = group;
        Ok(())
    }
    pub fn release(&mut self, dim: &str, pos: [i32; 3], id: u128) -> Result<(), &'static str> {
        if !self.get(dim, pos).is_some_and(|c| c.owns(id)) {
            return Err("Solo el dueño puede liberar este terreno.");
        }
        if self.inside(dim, pos)
            && let Some(i) = self.island.plots.iter().position(|p| p.area.contains(pos))
        {
            self.island.plots.remove(i);
            return Ok(());
        }
        self.entries.get_mut(dim).unwrap().remove(&chunk(pos));
        Ok(())
    }
    pub fn grant(
        &mut self,
        dim: &str,
        pos: [i32; 3],
        id: u128,
        other: Option<u128>,
        name: &str,
        rights: u8,
    ) -> Result<(), &'static str> {
        let c = self
            .at_mut(dim, pos)
            .filter(|c| c.owns(id))
            .ok_or("Solo el dueño puede cambiar permisos.")?;
        if rights == 0 {
            let n = c.members.len();
            c.members.retain(|k, m| {
                !m.name.eq_ignore_ascii_case(name) && other.is_none_or(|v| *k != key(v))
            });
            if n == c.members.len() {
                return Err("Ese jugador no tenía permisos.");
            }
        } else {
            let who = other
                .filter(|o| *o != id)
                .ok_or("Elige otro jugador conectado.")?;
            if rights > ALL {
                return Err("Permiso inválido.");
            }
            if c.members.len() >= 64 && !c.members.contains_key(&key(who)) {
                return Err("Máximo de 64 miembros por terreno.");
            }
            c.members.insert(
                key(who),
                Member {
                    name: name.into(),
                    rights,
                },
            );
        }
        Ok(())
    }
    pub fn load(root: &Path, limit: usize) -> io::Result<Self> {
        let mut result = Self {
            limit,
            ..Default::default()
        };
        if limit == 0 || root.as_os_str().is_empty() {
            return Ok(result);
        }
        let bytes = match std::fs::read(root.join("data/horizon/claims.json")) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(result),
            Err(e) => return Err(e),
        };
        let records = match serde_json::from_slice::<Save>(&bytes)? {
            Save::Legacy(v) => v,
            Save::Current { chunks, island } => {
                result.island = island;
                chunks
            }
        };
        for r in records {
            let valid = |s: &str| u128::from_str_radix(s, 16).is_ok_and(|v| key(v) == s);
            if !valid(&r.claim.owner)
                || r.claim
                    .members
                    .iter()
                    .any(|(k, m)| !valid(k) || !(1..=ALL).contains(&m.rights))
                || result
                    .entries
                    .entry(r.dim)
                    .or_default()
                    .insert((r.x, r.z), r.claim)
                    .is_some()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(result)
    }
    pub fn save(&self, root: &Path) -> io::Result<()> {
        if root.as_os_str().is_empty() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let dir = root.join("data/horizon");
        std::fs::create_dir_all(&dir)?;
        let records: Vec<_> = self
            .entries
            .iter()
            .flat_map(|(dim, d)| {
                d.iter().map(move |(&(x, z), claim)| Record {
                    dim: dim.clone(),
                    x,
                    z,
                    claim: claim.clone(),
                })
            })
            .collect();
        let tmp = dir.join("claims.json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&Save::Current {
                chunks: records,
                island: self.island.clone(),
            })?,
        )?;
        std::fs::rename(tmp, dir.join("claims.json"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const P: [i32; 3] = [-1, 65, -16];
    #[test]
    fn automated_boundary_depends_on_owner() {
        let mut r = Registry::load(Path::new(""), 3).unwrap();
        r.claim("a", [0, 0, 0], 1, "A").unwrap();
        r.claim("a", [16, 0, 0], 1, "A").unwrap();
        r.claim("a", [32, 0, 0], 2, "B").unwrap();
        assert!(r.crosses_into("a", [-1, 1, 0], [0, 1, 0]));
        assert!(!r.crosses_into("a", [15, 1, 0], [16, 1, 0]));
        assert!(r.crosses_into("a", [31, 1, 0], [32, 1, 0]));
        assert!(!r.crosses_into("a", [0, 1, 0], [-1, 1, 0]));
        assert!(!r.crosses_into("b", [-1, 1, 0], [0, 1, 0]));
    }
    #[test]
    fn boundaries_and_quota() {
        let mut r = Registry::load(Path::new(""), 1).unwrap();
        r.claim("world", P, 1, "A").unwrap();
        assert!(r.denies("world", [-16, -64, -1], 2, BUILD));
        for x in [-17, 0] {
            assert!(!r.denies("world", [x, 65, -1], 2, BUILD));
        }
        assert!(!r.denies("nether", P, 2, BUILD));
        assert!(r.claim("nether", P, 1, "A").is_err());
        assert!(r.claim("world", P, 2, "B").is_err());
        assert!(r.release("world", P, 2).is_err());
        r.release("world", P, 1).unwrap();
        assert!(r.claim("nether", P, 1, "A").is_ok());
    }
    #[test]
    fn independent_permissions_and_offline_revocation() {
        let mut r = Registry::load(Path::new(""), 2).unwrap();
        r.claim("world", P, 1, "A").unwrap();
        assert!(!r.denies("world", P, 1, ALL));
        assert!(r.grant("world", P, 2, Some(3), "C", ALL).is_err());
        for right in [BUILD, USE, CONTAINERS, BUILD | USE, ALL] {
            r.grant("world", P, 1, Some(2), "B", right).unwrap();
            for bit in [BUILD, USE, CONTAINERS] {
                assert_eq!(r.denies("world", P, 2, bit), right & bit == 0);
            }
        }
        r.grant("world", P, 1, None, "b", 0).unwrap();
        assert!(r.denies("world", P, 2, USE));
    }
    #[test]
    fn persistence_and_corruption() {
        let dir = std::env::temp_dir().join(format!(
            "horizon-claim-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut r = Registry::load(&dir, 16).unwrap();
        r.claim("world", P, u128::MAX, "Alex").unwrap();
        r.save(&dir).unwrap();
        let restored = Registry::load(&dir, 16).unwrap();
        assert_eq!(restored.count(u128::MAX), 1);
        assert!(restored.denies("world", P, 5, BUILD));
        assert!(Registry::load(&dir, 0).unwrap().get("world", P).is_none());
        let file = dir.join("data/horizon/claims.json");
        std::fs::write(&file, b"[").unwrap();
        assert!(Registry::load(&dir, 16).is_err());
        std::fs::remove_file(file).unwrap();
    }
}
