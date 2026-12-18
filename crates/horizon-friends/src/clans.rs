//! World-owned membership. Session invitations never survive a server restart.
use crate::travel::valid_name;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::Path,
    time::Instant,
};
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Clone, Serialize, Deserialize)]
pub struct Member {
    pub name: String,
    pub rank: u8,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Clan {
    pub name: String,
    pub members: BTreeMap<String, Member>,
    pub banner: Option<String>,
    pub allies: BTreeSet<u64>,
    pub offers: BTreeSet<u64>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Book {
    next: u64,
    pub groups: BTreeMap<u64, Clan>,
    #[serde(skip)]
    pub limit: usize,
    #[serde(skip)]
    invites: HashMap<u128, (u64, Instant)>,
    #[serde(skip)]
    index: HashMap<u128, u64>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub roster: Vec<(String, u8)>,
    pub allies: Vec<String>,
    pub offers: Vec<String>,
    pub id: u64,
    pub name: String,
    pub rank: u8,
    pub count: usize,
    pub limit: usize,
    pub invite: Option<String>,
    pub banner: Option<String>,
    pub shared: bool,
    pub owner: bool,
}
impl View {
    pub fn valid(&self) -> bool {
        (self.name.is_empty() || valid_name(&self.name))
            && self.roster.len() <= 64
            && self
                .roster
                .iter()
                .all(|(n, r)| valid_name(n) && (1..=3).contains(r))
            && self.allies.len() <= 32
            && self.offers.len() <= 32
            && self
                .allies
                .iter()
                .chain(&self.offers)
                .all(|n| valid_name(n))
            && self.rank <= 3
            && self.limit <= 64
            && self.count <= 64
            && self.invite.as_ref().is_none_or(|s| valid_name(s))
            && self
                .banner
                .as_ref()
                .is_none_or(|s| s.len() <= 150 && !s.chars().any(char::is_control))
    }
}
fn key(u: u128) -> String {
    format!("{u:032x}")
}
impl Book {
    pub fn shared_access(&self, c: &crate::claims::Claim, user: u128) -> bool {
        c.clan.is_some_and(|group| {
            self.id(user) == Some(group)
                && u128::from_str_radix(&c.owner, 16)
                    .ok()
                    .and_then(|owner| self.id(owner))
                    == Some(group)
        })
    }

    pub fn load(root: &Path, limit: usize) -> io::Result<Self> {
        let mut book: Self = if limit == 0 || root.as_os_str().is_empty() {
            Self::default()
        } else {
            match fs::read(root.join("data/horizon/clans.json")) {
                Ok(bytes) => serde_json::from_slice(&bytes)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
                Err(e) => return Err(e),
            }
        };
        book.limit = limit;
        let mut names = BTreeSet::new();
        for (&id, c) in &book.groups {
            if id == 0
                || id > book.next
                || !valid_name(&c.name)
                || !names.insert(c.name.to_ascii_lowercase())
                || c.members.len() > 64
                || c.members.values().filter(|p| p.rank == 3).count() != 1
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            for (k, m) in &c.members {
                let u = u128::from_str_radix(k, 16).map_err(|_| io::ErrorKind::InvalidData)?;
                if key(u) != *k || !(1..=3).contains(&m.rank) || book.index.insert(u, id).is_some()
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
        }
        Ok(book)
    }
    pub fn save(&self, root: &Path) -> io::Result<()> {
        if root.as_os_str().is_empty() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let d = root.join("data/horizon");
        fs::create_dir_all(&d)?;
        let tmp = d.join("clans.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, d.join("clans.json"))
    }
    pub fn id(&self, u: u128) -> Option<u64> {
        self.index.get(&u).copied()
    }
    pub fn rank(&self, u: u128) -> u8 {
        self.id(u)
            .and_then(|id| self.groups.get(&id))
            .and_then(|g| g.members.get(&key(u)))
            .map_or(0, |m| m.rank)
    }
    pub fn invited(&self, u: u128) -> Option<u64> {
        self.invites
            .get(&u)
            .filter(|(id, t)| t.elapsed().as_secs() < 120 && self.groups.contains_key(id))
            .map(|v| v.0)
    }
    pub fn view(&self, u: u128) -> View {
        let mut v = View {
            limit: self.limit,
            ..Default::default()
        };
        if let Some(id) = self.id(u) {
            let c = &self.groups[&id];
            v.id = id;
            v.name = c.name.clone();
            v.rank = self.rank(u);
            v.count = c.members.len();
            v.banner = c.banner.clone();
            v.roster = c
                .members
                .values()
                .filter(|m| valid_name(&m.name))
                .map(|m| (m.name.clone(), m.rank))
                .collect();
            v.roster.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let names = |ids: &BTreeSet<u64>| {
                ids.iter()
                    .filter_map(|i| self.groups.get(i).map(|c| c.name.clone()))
                    .take(32)
                    .collect()
            };
            v.allies = names(&c.allies);
            v.offers = names(&c.offers);
        } else {
            v.invite = self.invited(u).map(|id| self.groups[&id].name.clone());
        }
        v
    }
    pub fn create(&mut self, u: u128, user: &str, name: &str) -> Result<()> {
        if self.limit == 0 || self.id(u).is_some() {
            return Err("Ya perteneces a un clan.");
        }
        if name.len() < 3 || !valid_name(name) {
            return Err("Usa de 3 a 16 letras ASCII, números, - o _.");
        }
        if self
            .groups
            .values()
            .any(|c| c.name.eq_ignore_ascii_case(name))
        {
            return Err("Ya existe ese clan.");
        }
        self.next = self
            .next
            .checked_add(1)
            .ok_or("No quedan identificadores.")?;
        self.groups.insert(
            self.next,
            Clan {
                name: name.into(),
                members: BTreeMap::from([(
                    key(u),
                    Member {
                        name: user.into(),
                        rank: 3,
                    },
                )]),
                banner: None,
                allies: BTreeSet::new(),
                offers: BTreeSet::new(),
            },
        );
        self.index.insert(u, self.next);
        self.invites.remove(&u);
        Ok(())
    }
    pub fn invite(&mut self, u: u128, other: u128) -> Result<()> {
        if self.rank(u) < 2 {
            return Err("Solo líderes y oficiales pueden invitar.");
        }
        let id = self.index[&u];
        if self.id(other).is_some() || self.groups[&id].members.len() >= self.limit {
            return Err("El jugador ya tiene clan o el clan está lleno.");
        }
        self.invites.retain(|_, (_, t)| t.elapsed().as_secs() < 120);
        if self.invited(other).is_some() {
            return Err("El jugador tiene una invitación pendiente.");
        }
        self.invites.insert(other, (id, Instant::now()));
        Ok(())
    }
    pub fn answer(&mut self, u: u128, user: &str, name: &str, accept: bool) -> Result<()> {
        let id = self
            .invited(u)
            .filter(|id| self.groups[id].name.eq_ignore_ascii_case(name))
            .ok_or("Invitación incorrecta o caducada.")?;
        if accept {
            if self.id(u).is_some() || self.groups[&id].members.len() >= self.limit {
                return Err("No se puede ingresar en este clan.");
            }
            self.groups.get_mut(&id).unwrap().members.insert(
                key(u),
                Member {
                    name: user.into(),
                    rank: 1,
                },
            );
            self.index.insert(u, id);
        }
        self.invites.remove(&u);
        Ok(())
    }
    pub fn manage(&mut self, u: u128, op: &str, name: &str) -> Result<()> {
        let id = self.id(u).ok_or("No perteneces a un clan.")?;
        let rank = self.rank(u);
        let c = self.groups.get_mut(&id).unwrap();
        if op == "disband" {
            if rank != 3 || !c.name.eq_ignore_ascii_case(name) {
                return Err("Confirma con /clan disband NOMBRE.");
            }
            self.groups.remove(&id);
            self.index.retain(|_, v| *v != id);
            for group in self.groups.values_mut() {
                group.allies.remove(&id);
                group.offers.remove(&id);
            }
            return Ok(());
        }
        let k = if op == "leave" {
            key(u)
        } else {
            c.members
                .iter()
                .find(|(_, m)| m.name.eq_ignore_ascii_case(name))
                .map(|(k, _)| k.clone())
                .ok_or("El jugador no pertenece al clan.")?
        };
        let target = c.members[&k].rank;
        match op {
            "leave" if rank < 3 => {}
            "kick" if rank >= 2 && rank > target => {}
            "promote" | "demote" | "transfer" if rank == 3 && target < 3 => {
                let new = match op {
                    "promote" => 2,
                    "demote" => 1,
                    _ => 3,
                };
                c.members.get_mut(&k).unwrap().rank = new;
                if new == 3 {
                    c.members.get_mut(&key(u)).unwrap().rank = 2;
                }
                return Ok(());
            }
            _ => {
                return Err(
                    "Rango insuficiente. El líder debe transferir el cargo o disolver el clan.",
                );
            }
        }
        c.members.remove(&k);
        self.index.remove(&u128::from_str_radix(&k, 16).unwrap());
        Ok(())
    }
    pub fn ally(&mut self, u: u128, name: &str, remove: bool) -> Result<&'static str> {
        if self.rank(u) != 3 {
            return Err("Solo el líder gestiona alianzas.");
        }
        let id = self.index[&u];
        let other = self
            .groups
            .iter()
            .find(|(k, c)| **k != id && c.name.eq_ignore_ascii_case(name))
            .map(|(&k, _)| k)
            .ok_or("Clan no disponible.")?;
        if remove {
            for (a, b) in [(id, other), (other, id)] {
                let c = self.groups.get_mut(&a).unwrap();
                c.allies.remove(&b);
                c.offers.remove(&b);
            }
            return Ok("Relación cancelada.");
        }
        if self.groups[&id].allies.contains(&other) {
            return Err("Ya son aliados.");
        }
        if self.groups.get_mut(&id).unwrap().offers.remove(&other) {
            self.groups.get_mut(&id).unwrap().allies.insert(other);
            self.groups.get_mut(&other).unwrap().allies.insert(id);
            Ok("Alianza confirmada.")
        } else {
            self.groups.get_mut(&other).unwrap().offers.insert(id);
            Ok("Propuesta enviada. El otro líder debe corresponder con /clan ally.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Book {
        let mut b = Book {
            limit: 3,
            ..Default::default()
        };
        b.create(1, "Ana", "Mina").unwrap();
        b
    }
    #[test]
    fn sharing_requires_owner_and_current_membership() {
        let mut b = base();
        b.invite(1, 2).unwrap();
        b.answer(2, "Leo", "Mina", true).unwrap();
        let mut land = crate::claims::Registry::load(Path::new(""), 16).unwrap();
        land.claim("a", [0; 3], 1, "Ana").unwrap();
        assert!(land.share("a", [0; 3], 2, b.id(2)).is_err());
        land.share("a", [0; 3], 1, b.id(1)).unwrap();
        let c = land.get("a", [0; 3]).unwrap();
        assert!(b.shared_access(c, 2));
        assert!(!b.shared_access(c, 3));
        b.manage(2, "leave", "").unwrap();
        assert!(!b.shared_access(c, 2));
        b.invite(1, 2).unwrap();
        b.answer(2, "Leo", "Mina", true).unwrap();
        b.manage(1, "transfer", "Leo").unwrap();
        b.manage(1, "leave", "").unwrap();
        assert!(!b.shared_access(c, 2));
    }
    #[test]
    fn names_and_membership_are_unique() {
        let mut b = base();
        assert!(b.create(2, "Leo", "MINA").is_err());
        assert!(b.create(1, "Ana", "Otro").is_err());
        assert!(b.create(2, "Leo", "a b").is_err());
        b.invite(1, 2).unwrap();
        assert!(b.answer(2, "Leo", "Otro", true).is_err());
        b.answer(2, "Leo", "mina", true).unwrap();
        assert_eq!(b.id(1), b.id(2));
        assert_eq!(b.rank(2), 1);
        assert!(b.invite(2, 3).is_err());
    }
    #[test]
    fn expired_and_capacity_are_checked_on_accept() {
        let mut b = base();
        b.limit = 2;
        b.invite(1, 2).unwrap();
        b.invite(1, 3).unwrap();
        b.invites.get_mut(&2).unwrap().1 -= std::time::Duration::from_secs(121);
        assert!(b.answer(2, "Leo", "Mina", true).is_err());
        b.invite(1, 2).unwrap();
        b.answer(3, "Sam", "Mina", true).unwrap();
        assert!(b.answer(2, "Leo", "Mina", true).is_err());
    }
    #[test]
    fn transfer_kick_and_disband() {
        let mut b = base();
        b.invite(1, 2).unwrap();
        b.answer(2, "Leo", "Mina", true).unwrap();
        assert!(b.manage(1, "leave", "").is_err());
        assert!(b.manage(2, "promote", "Leo").is_err());
        b.manage(1, "promote", "Leo").unwrap();
        assert!(b.manage(2, "kick", "Ana").is_err());
        b.manage(1, "transfer", "Leo").unwrap();
        assert_eq!(b.rank(2), 3);
        assert_eq!(b.rank(1), 2);
        b.manage(2, "kick", "Ana").unwrap();
        assert_eq!(b.id(1), None);
        let old = b.id(2);
        b.manage(2, "disband", "Mina").unwrap();
        b.create(2, "Leo", "Mina").unwrap();
        assert_ne!(b.id(2), old);
    }
    #[test]
    fn allies_require_both_leaders_and_never_merge() {
        let mut b = base();
        b.create(2, "Leo", "Pico").unwrap();
        b.ally(1, "Pico", false).unwrap();
        assert!(b.groups[&1].allies.is_empty());
        assert!(b.groups[&2].offers.contains(&1));
        b.ally(2, "Mina", false).unwrap();
        assert!(b.groups[&1].allies.contains(&2));
        assert_ne!(b.id(1), b.id(2));
        b.ally(1, "Pico", true).unwrap();
        assert!(b.groups[&2].allies.is_empty());
    }
    #[test]
    fn save_restores_roles_but_not_invites() {
        let path = std::env::temp_dir().join(format!(
            "clans-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut b = base();
        b.invite(1, u128::MAX).unwrap();
        b.answer(u128::MAX, "Leo", "Mina", true).unwrap();
        b.manage(1, "promote", "Leo").unwrap();
        b.invite(1, 3).unwrap();
        b.save(&path).unwrap();
        let r = Book::load(&path, 20).unwrap();
        assert_eq!(r.rank(u128::MAX), 2);
        assert_eq!(r.rank(1), 3);
        assert!(r.invited(3).is_none());
        assert!(Book::load(&path, 0).unwrap().id(1).is_none());
        fs::remove_file(path.join("data/horizon/clans.json")).unwrap();
    }
    #[test]
    fn voice_excludes_outsiders_and_revoked_members() {
        use crate::voice::{HELLO, Player, Relay, frame, microphone};
        let mut b = base();
        b.invite(1, 2).unwrap();
        b.answer(2, "Leo", "Mina", true).unwrap();
        let peers: Vec<_> = (1..=3)
            .map(|i| Player {
                conn: i,
                uuid: i as u128,
                dimension: if i == 2 { "nether" } else { "world" }.into(),
                position: [if i == 2 { 3000. } else { 0. }, 65., 0.],
                loaded: true,
            })
            .collect();
        let mut relay = Relay::default();
        let now = Instant::now();
        for c in 1..=3 {
            relay.receive(c, HELLO, &peers, true, now);
        }
        let send = |relay: &mut Relay, b: &Book, c, seq| {
            let mut msg = microphone(seq, &[7, 9]).unwrap();
            msg[1] = 5;
            msg.splice(2..2, 1u64.to_be_bytes());
            relay.receive_scoped(c, &msg, &peers, true, now, |u| b.id(u))
        };
        let out = send(&mut relay, &b, 1, 1);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, 2);
        assert_eq!(frame(&out[0].1), Some((1, 1, [0.; 3], &[7u8, 9][..])));
        assert!(send(&mut relay, &b, 3, 1).is_empty());
        b.manage(1, "kick", "Leo").unwrap();
        assert!(send(&mut relay, &b, 1, 2).is_empty());
        assert!(send(&mut relay, &b, 2, 2).is_empty());
        let out = relay.receive(1, &microphone(3, &[1]).unwrap(), &peers, true, now);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, 3);
    }
}
