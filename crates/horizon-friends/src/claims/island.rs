use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub z: i32,
    pub end_x: i32,
    pub end_z: i32,
}
impl Rect {
    pub fn between([x, _, z]: [i32; 3], [a, _, b]: [i32; 3]) -> Self {
        Self {
            x: x.min(a),
            z: z.min(b),
            end_x: x.max(a),
            end_z: z.max(b),
        }
    }
    pub fn square([x, _, z]: [i32; 3], side: i32) -> Self {
        let (x, z) = (x - side / 2, z - side / 2);
        Self {
            x,
            z,
            end_x: x + side - 1,
            end_z: z + side - 1,
        }
    }
    pub fn contains(self, [x, _, z]: [i32; 3]) -> bool {
        (self.x..=self.end_x).contains(&x) && (self.z..=self.end_z).contains(&z)
    }
    fn covers(self, r: Self) -> bool {
        self.contains([r.x, 0, r.z]) && self.contains([r.end_x, 0, r.end_z])
    }
    fn overlaps(self, r: Self) -> bool {
        self.x <= r.end_x && r.x <= self.end_x && self.z <= r.end_z && r.z <= self.end_z
    }
    pub fn chunk([x, _, z]: [i32; 3]) -> Self {
        let (x, z) = (x & !15, z & !15);
        Self {
            x,
            z,
            end_x: x + 15,
            end_z: z + 15,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Plot {
    pub area: Rect,
    pub claim: Claim,
}
#[derive(Clone, Serialize, Deserialize)]
struct Ticket {
    owner: String,
    side: i32,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Island {
    zone: Option<(String, Rect)>,
    size: Option<i32>,
    issued: std::collections::BTreeSet<String>,
    serial: i32,
    tickets: BTreeMap<i32, Ticket>,
    pub plots: Vec<Plot>,
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Save {
    Legacy(Vec<Record>),
    Current { chunks: Vec<Record>, island: Island },
}
impl Registry {
    pub fn zone(&self) -> Option<(&str, Rect)> {
        self.island.zone.as_ref().map(|(d, r)| (d.as_str(), *r))
    }
    pub fn inside(&self, dim: &str, pos: [i32; 3]) -> bool {
        self.zone()
            .is_some_and(|(d, r)| dim == d && r.contains(pos))
    }
    pub fn set_zone(&mut self, dim: &str, area: Rect) -> Result<(), &'static str> {
        if self
            .island
            .plots
            .iter()
            .any(|p| !area.covers(p.area) || self.zone().is_none_or(|(d, _)| d != dim))
        {
            return Err("La zona debe incluir todas las parcelas existentes.");
        }
        self.island.zone = Some((dim.into(), area));
        Ok(())
    }
    pub fn size(&self) -> i32 {
        self.island.size.unwrap_or(30)
    }
    pub fn set_size(&mut self, n: i32) -> Result<(), &'static str> {
        if !(1..=256).contains(&n) {
            return Err("El lado debe medir entre 1 y 256 bloques.");
        }
        self.island.size = Some(n);
        Ok(())
    }
    pub fn received(&self, id: u128) -> bool {
        self.island.issued.contains(&key(id))
    }
    pub fn issue(&mut self, id: u128, n: i32, starter: bool) -> Result<i32, &'static str> {
        if !(1..=256).contains(&n) {
            return Err("El lado debe medir entre 1 y 256 bloques.");
        }
        if self.zone().is_none() {
            return Err("Primero marca la isla.");
        }
        if starter && self.received(id) {
            return Err("Ya recibiste el palo inicial.");
        }
        let serial = self
            .island
            .serial
            .checked_add(1)
            .ok_or("Límite de palos alcanzado.")?;
        self.island.serial = serial;
        if starter {
            self.island.issued.insert(key(id));
        }
        self.island.tickets.insert(
            serial,
            Ticket {
                owner: key(id),
                side: n,
            },
        );
        Ok(serial)
    }
    pub fn bounds(&self, dim: &str, pos: [i32; 3]) -> Option<Rect> {
        if self.inside(dim, pos)
            && let Some(p) = self.island.plots.iter().find(|p| p.area.contains(pos))
        {
            return Some(p.area);
        }
        self.entries
            .get(dim)?
            .get(&chunk(pos))
            .map(|_| Rect::chunk(pos))
    }
    pub fn plot_side(&self, dim: &str, pos: [i32; 3]) -> Option<i32> {
        if !self.inside(dim, pos) {
            return None;
        }
        let r = self
            .island
            .plots
            .iter()
            .find(|p| p.area.contains(pos))?
            .area;
        Some(r.end_x - r.x + 1)
    }
    pub fn ticket_side(&self, id: u128, serial: i32) -> Option<i32> {
        self.island
            .tickets
            .get(&serial)
            .filter(|t| t.owner == key(id))
            .map(|t| t.side)
    }
    pub fn preview(
        &self,
        dim: &str,
        pos: [i32; 3],
        id: u128,
        serial: i32,
    ) -> Result<Rect, &'static str> {
        let side = self
            .ticket_side(id, serial)
            .ok_or("Palo ya usado o asignado a otro jugador.")?;
        let r = Rect::square(pos, side);
        if !self.zone().is_some_and(|(d, z)| dim == d && z.covers(r)) {
            return Err("La parcela entera debe quedar dentro de la isla.");
        }
        if self.count(id) >= self.limit {
            return Err("Alcanzaste el límite de parcelas.");
        }
        if self.island.plots.iter().any(|p| r.overlaps(p.area))
            || self.entries.get(dim).is_some_and(|map| {
                map.keys().any(|&(x, z)| {
                    (r.x >> 4..=r.end_x >> 4).contains(&x) && (r.z >> 4..=r.end_z >> 4).contains(&z)
                })
            })
        {
            return Err("La parcela se cruza con un terreno protegido.");
        }
        Ok(r)
    }
    pub fn redeem(
        &mut self,
        dim: &str,
        pos: [i32; 3],
        id: u128,
        name: &str,
        serial: i32,
    ) -> Result<Rect, &'static str> {
        let r = self.preview(dim, pos, id, serial)?;
        self.island.plots.push(Plot {
            area: r,
            claim: Claim {
                owner: key(id),
                name: name.into(),
                clan: None,
                members: BTreeMap::new(),
            },
        });
        self.island.tickets.remove(&serial);
        Ok(r)
    }
    pub(super) fn at_mut(&mut self, dim: &str, pos: [i32; 3]) -> Option<&mut Claim> {
        if self.inside(dim, pos)
            && let Some(p) = self.island.plots.iter_mut().find(|p| p.area.contains(pos))
        {
            return Some(&mut p.claim);
        }
        self.entries.get_mut(dim)?.get_mut(&chunk(pos))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_and_refund_preserve_size_and_ownership() {
        let mut r = Registry {
            limit: 2,
            ..Default::default()
        };
        r.set_zone("w", Rect::between([-100; 3], [100; 3])).unwrap();
        let n = r.issue(1, 45, true).unwrap();
        let area = r.preview("w", [0; 3], 1, n).unwrap();
        assert_eq!(r.count(1), 0);
        assert_eq!(r.redeem("w", [0; 3], 1, "a", n).unwrap(), area);
        assert_eq!(r.ticket_side(1, n), None);
        let side = r.plot_side("w", [1; 3]).unwrap();
        assert_eq!(side, 45);
        assert!(r.release("w", [1; 3], 2).is_err());
        r.release("w", [1; 3], 1).unwrap();
        let refund = r.issue(1, side, false).unwrap();
        assert_ne!(refund, n);
        assert_eq!(r.ticket_side(2, refund), None);
        assert!(r.release("w", [1; 3], 1).is_err());
        assert_eq!(r.redeem("w", [0; 3], 1, "a", refund).unwrap(), area);
    }
    #[test]
    fn exact_bounds_one_use_and_permissions() {
        let mut r = Registry {
            limit: 4,
            ..Default::default()
        };
        r.set_zone("w", Rect::between([50, 0, 50], [-50, 0, -50]))
            .unwrap();
        assert!(!r.inside("nether", [0; 3]));
        assert!(!r.denies("w", [20; 3], 12, BUILD));
        let n = r.issue(1, 30, true).unwrap();
        assert!(r.issue(1, 30, true).is_err());
        assert!(r.redeem("w", [0; 3], 2, "b", n).is_err());
        assert!(r.redeem("w", [-36, 0, 0], 1, "a", n).is_err());
        let area = r.redeem("w", [0; 3], 1, "a", n).unwrap();
        assert_eq!(
            area,
            Rect {
                x: -15,
                z: -15,
                end_x: 14,
                end_z: 14
            }
        );
        assert!(r.redeem("w", [30, 0, 0], 1, "a", n).is_err());
        let t = r.issue(2, 30, true).unwrap();
        assert!(r.redeem("w", [29, 0, 0], 2, "b", t).is_err());
        r.redeem("w", [30, 0, 0], 2, "b", t).unwrap();
        r.grant("w", [-15, 80, 14], 1, Some(2), "b", USE | CONTAINERS)
            .unwrap();
        assert!(r.denies("w", [14, -60, -15], 2, BUILD));
        assert!(!r.denies("w", [14, -60, -15], 2, USE | CONTAINERS));
        assert!(r.set_zone("w", area).is_err());
        r.release("w", [0; 3], 1).unwrap();
        assert!(r.get("w", [0; 3]).is_none());
    }
    #[test]
    fn old_claims_survive_and_block_overlap() {
        let mut r = Registry {
            limit: 8,
            ..Default::default()
        };
        r.claim("w", [0; 3], 1, "a").unwrap();
        r.set_zone("w", Rect::between([-100; 3], [100; 3])).unwrap();
        let n = r.issue(2, 60, true).unwrap();
        assert!(r.redeem("w", [45, 0, 45], 2, "b", n).is_err());
        r.redeem("w", [46, 0, 46], 2, "b", n).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "island-test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        r.save(&dir).unwrap();
        let saved = Registry::load(&dir, 8).unwrap();
        assert!(saved.get("w", [0; 3]).unwrap().owns(1));
        assert!(saved.get("w", [16; 3]).unwrap().owns(2));
        assert!(saved.received(2));
    }
}
