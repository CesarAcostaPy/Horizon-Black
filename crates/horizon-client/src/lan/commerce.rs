//! Server-side item transactions. No escrow: a quote references a stack in its original slot.
//! Validate both deliveries against private snapshots before mutating either inventory.
use crate::items::ItemStack;
use std::time::Instant;
type Slot = Option<ItemStack>;
pub type Result<T> = std::result::Result<T, &'static str>;
pub const MAX_PRICE: u32 = 2304;
fn plain(s: &ItemStack) -> bool {
    &*s.item == "minecraft:emerald"
        && s.extra.is_none()
        && s.damage == 0
        && (1..=64).contains(&s.count)
}
pub fn balance(inv: &[Slot]) -> u32 {
    inv.iter()
        .flatten()
        .filter(|s| plain(s))
        .map(|s| s.count)
        .sum()
}
pub fn price(value: &str) -> Result<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_PRICE).contains(n))
        .ok_or("Elige entre 1 y 2304 esmeraldas.")
}
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Stack(usize, ItemStack),
    Money(u32),
}
impl Offer {
    pub fn held(inv: &[Slot], index: usize) -> Result<Self> {
        let s = inv
            .get(index)
            .and_then(Option::as_ref)
            .filter(|s| s.count > 0 && s.count <= 99 && &*s.item != "minecraft:air")
            .ok_or("Sostén una pila en la mano principal.")?;
        Ok(Self::Stack(index, s.clone()))
    }
    pub fn available(&self, inv: &[Slot]) -> bool {
        match self {
            Self::Stack(i, s) => inv.get(*i).and_then(Option::as_ref) == Some(s),
            Self::Money(n) => (1..=MAX_PRICE).contains(n) && balance(inv) >= *n,
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::Money(n) => format!("{n} esmeraldas"),
            Self::Stack(_, s) => {
                let mut label =
                    format!("{} × {}", s.count, s.item.trim_start_matches("minecraft:"));
                if s.damage > 0 {
                    label.push_str(&format!(" · daño {}", s.damage));
                }
                for (k, v) in s
                    .enchantments()
                    .iter()
                    .chain(s.stored_enchantments())
                    .take(4)
                {
                    label.push_str(&format!(" · {} {v}", k.trim_start_matches("minecraft:")));
                }
                if s.extra.is_some() {
                    label.push_str(" · +datos");
                }
                label
                    .chars()
                    .filter(|c| !c.is_control() && *c != '§')
                    .take(120)
                    .collect()
            }
        }
    }
    fn take(&self, inv: &mut [Slot]) -> Result<()> {
        if !self.available(inv) {
            return Err("La oferta cambió o faltan esmeraldas.");
        }
        match self {
            Self::Stack(i, _) => inv[*i] = None,
            Self::Money(n) => {
                let mut left = *n;
                for slot in inv.iter_mut() {
                    if let Some(s) = slot
                        && plain(s)
                    {
                        let removed = left.min(s.count);
                        left -= removed;
                        s.count -= removed;
                        if s.count == 0 {
                            *slot = None
                        }
                        if left == 0 {
                            break;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn give(&self, inv: &mut [Slot]) -> Result<()> {
        match self {
            Self::Stack(_, s) => {
                if plain(s) {
                    return Self::Money(s.count).give(inv);
                }
                let slot = inv
                    .iter_mut()
                    .find(|v| v.is_none())
                    .ok_or("Falta una ranura libre. No hubo cambios.")?;
                *slot = Some(s.clone());
            }
            Self::Money(n) => {
                let mut left = *n;
                for s in inv.iter_mut().flatten().filter(|s| plain(s)) {
                    let add = left.min(64 - s.count);
                    left -= add;
                    s.count += add;
                    if left == 0 {
                        return Ok(());
                    }
                }
                for slot in inv.iter_mut().filter(|s| s.is_none()) {
                    let add = left.min(64);
                    left -= add;
                    *slot = Some(ItemStack::new("minecraft:emerald", add));
                    if left == 0 {
                        return Ok(());
                    }
                }
                return Err("No hay espacio para recibir las esmeraldas.");
            }
        }
        Ok(())
    }
}
pub fn exchange(
    a: &mut [Slot],
    b: &mut [Slot],
    first: &Offer,
    second: Option<&Offer>,
) -> Result<()> {
    let (mut x, mut y) = (a.to_vec(), b.to_vec());
    first.take(&mut x)?;
    if let Some(s) = second {
        s.take(&mut y)?;
        s.give(&mut x)?;
    }
    first.give(&mut y)?;
    a.swap_with_slice(&mut x);
    b.swap_with_slice(&mut y);
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct User(pub u32, pub u128);
#[derive(Clone)]
pub struct Deal {
    pub users: [User; 2],
    pub offers: [Option<Offer>; 2],
    pub confirmed: [bool; 2],
    pub revision: u64,
    pub start: Instant,
}
impl Deal {
    pub fn new(users: [User; 2], revision: u64) -> Self {
        Self {
            users,
            offers: [None, None],
            confirmed: [false; 2],
            revision,
            start: Instant::now(),
        }
    }
    pub fn side(&self, user: User) -> Result<usize> {
        self.users
            .iter()
            .position(|u| *u == user)
            .ok_or("No participas en este intercambio.")
    }
    pub fn update(&mut self, user: User, offer: Offer, revision: u64) -> Result<()> {
        let i = self.side(user)?;
        self.offers[i] = Some(offer);
        self.confirmed = [false; 2];
        self.revision = revision;
        Ok(())
    }
    pub fn confirm(&mut self, user: User, revision: u64) -> Result<bool> {
        let i = self.side(user)?;
        if self.revision != revision {
            return Err("La oferta cambió. Revisa las dos ofertas.");
        }
        if self.offers.iter().any(Option::is_none) {
            return Err("Faltan ofertas.");
        }
        self.confirmed[i] = true;
        Ok(self.confirmed == [true, true])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn coin(n: u32) -> Slot {
        Some(ItemStack::new("minecraft:emerald", n))
    }
    #[test]
    fn transfer_conserves_and_merges() {
        let mut a = [coin(40), coin(20)];
        let mut b = [coin(60), None];
        exchange(&mut a, &mut b, &Offer::Money(45), None).unwrap();
        assert_eq!(balance(&a), 15);
        assert_eq!(b, [coin(64), coin(41)]);
        assert!(price("0").is_err() && price("-3").is_err() && price("4294967296").is_err());
    }
    #[test]
    fn capacity_or_missing_funds_roll_back_both() {
        let mut a = [coin(50)];
        let mut b = [coin(64)];
        for n in [1, 51, 0] {
            assert!(exchange(&mut a, &mut b, &Offer::Money(n), None).is_err());
            assert_eq!(a, [coin(50)]);
            assert_eq!(b, [coin(64)]);
        }
    }
    #[test]
    fn metadata_and_stale_listings() {
        let mut pick = ItemStack::new("minecraft:diamond_pickaxe", 1);
        pick.damage = 30;
        pick.enchant("minecraft:fortune", 3);
        let mut a = [Some(pick.clone())];
        let mut b = [coin(20), None];
        let sale = Offer::held(&a, 0).unwrap();
        a[0].as_mut().unwrap().damage += 1;
        assert!(exchange(&mut a, &mut b, &sale, Some(&Offer::Money(12))).is_err());
        assert_eq!(balance(&b), 20);
        a[0] = Some(pick.clone());
        exchange(&mut a, &mut b, &sale, Some(&Offer::Money(12))).unwrap();
        assert_eq!(a, [coin(12)]);
        assert_eq!(b, [coin(8), Some(pick)]);
        assert!(exchange(&mut a, &mut b, &sale, Some(&Offer::Money(12))).is_err());
    }
    #[test]
    fn both_confirm_latest_revision() {
        let a = User(1, 11);
        let b = User(2, 22);
        let mut d = Deal::new([a, b], 1);
        assert!(d.confirm(a, 1).is_err());
        d.update(a, Offer::Money(5), 2).unwrap();
        d.update(b, Offer::Money(6), 3).unwrap();
        assert!(!d.confirm(a, 3).unwrap());
        assert!(!d.confirm(a, 3).unwrap());
        d.update(b, Offer::Money(2), 4).unwrap();
        assert!(d.confirm(a, 3).is_err());
        assert!(d.confirm(User(2, 20), 4).is_err());
        assert!(!d.confirm(b, 4).unwrap());
        assert!(d.confirm(a, 4).unwrap());
    }
    #[test]
    fn custom_emeralds_are_not_cash() {
        let mut item = coin(4).unwrap();
        item.enchant("minecraft:unbreaking", 1);
        assert_eq!(balance(&[Some(item), coin(3)]), 3);
    }
}
