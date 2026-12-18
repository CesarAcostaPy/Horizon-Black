//! Private graves share the player's save snapshot with their inventory.
//! No second save file or public container can hold a second copy.
use crate::{
    items::ItemStack,
    save::{item_from_nbt, item_to_nbt},
};
use horizon_world::nbt::Tag;
const KEY: &str = "horizon:graves_v1";
pub const REACH: f64 = 4.0;
#[derive(Clone, Debug)]
pub struct Site {
    pub index: usize,
    pub dim: String,
    pub pos: [i32; 3],
    pub stacks: usize,
}
impl Site {
    pub fn distance2(&self, dimension: &str, at: [f64; 3]) -> f64 {
        if self.dim != dimension || !at.iter().all(|v| v.is_finite()) {
            return f64::INFINITY;
        }
        self.pos
            .iter()
            .zip(at)
            .map(|(&a, b)| (a as f64 + 0.5 - b).powi(2))
            .sum()
    }
}
pub fn sites(saved: Option<&Tag>) -> Vec<Site> {
    let Some(Tag::List(entries)) = saved.and_then(|s| s.get(KEY)) else {
        return vec![];
    };
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, e)| {
            let Tag::String(dim) = e.get("dimension")? else {
                return None;
            };
            let Tag::IntArray(pos) = e.get("pos")? else {
                return None;
            };
            let Tag::List(items) = e.get("items")? else {
                return None;
            };
            if items.is_empty() {
                return None;
            }
            Some(Site {
                index,
                dim: dim.to_string().ok()?,
                pos: pos.as_slice().try_into().ok()?,
                stacks: items.len(),
            })
        })
        .collect()
}
pub fn nearest(saved: Option<&Tag>, dim: &str, at: [f64; 3]) -> Option<Site> {
    sites(saved)
        .into_iter()
        .rev()
        .min_by(|a, b| a.distance2(dim, at).total_cmp(&b.distance2(dim, at)))
}
/// If the list is full or a modded item cannot round-trip, retain vanilla drops.
pub fn deposit(
    saved: &mut Option<Tag>,
    dim: &str,
    pos: [i32; 3],
    items: &[ItemStack],
    limit: usize,
) -> bool {
    if items.is_empty() || limit == 0 || items.len() > 64 {
        return false;
    }
    let encoded: Vec<_> = items.iter().map(item_to_nbt).collect();
    if encoded
        .iter()
        .zip(items)
        .any(|(t, s)| item_from_nbt(t).as_ref() != Some(s))
    {
        return false;
    }
    let Tag::Compound(root) = saved.get_or_insert_with(|| Tag::Compound(Default::default())) else {
        return false;
    };
    let Tag::List(list) = root.entry(KEY.into()).or_insert_with(|| Tag::List(vec![])) else {
        return false;
    };
    if list.len() >= limit {
        return false;
    }
    list.push(Tag::compound([
        ("dimension", Tag::String(dim.into())),
        ("pos", Tag::IntArray(pos.to_vec())),
        ("items", Tag::List(encoded)),
    ]));
    true
}
pub fn recover(
    saved: &mut Option<Tag>,
    slots: &mut [Option<ItemStack>],
    dim: &str,
    at: [f64; 3],
) -> Result<(usize, usize), &'static str> {
    let site = nearest(saved.as_ref(), dim, at).ok_or("No tienes tumbas pendientes.")?;
    if site.distance2(dim, at) > REACH * REACH {
        return Err("Acércate a menos de 4 bloques de tu tumba.");
    }
    let Some(Tag::List(list)) = saved.as_mut().and_then(|s| s.get_mut(KEY)) else {
        return Err("No hay tumba.");
    };
    let Some(Tag::List(items)) = list[site.index].get_mut("items") else {
        return Err("Tumba ilegible.");
    };
    let n = slots
        .iter()
        .filter(|s| s.is_none())
        .count()
        .min(items.len());
    if n == 0 {
        return Err("Libera espacio en tu inventario.");
    }
    let decoded = items[..n]
        .iter()
        .map(item_from_nbt)
        .collect::<Option<Vec<_>>>()
        .ok_or("No se pudo leer el contenido de la tumba.")?;
    for (slot, item) in slots.iter_mut().filter(|s| s.is_none()).zip(decoded) {
        *slot = Some(item)
    }
    items.drain(..n);
    let left = items.len();
    if left == 0 {
        list.remove(site.index);
    }
    Ok((n, left))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stack() -> ItemStack {
        ItemStack::new("minecraft:stone", 32)
    }
    #[test]
    fn grave_partial_and_single_use() {
        let mut saved = None;
        let mut slots = vec![Some(stack()), None];
        assert!(deposit(
            &mut saved,
            "world",
            [0, 64, 0],
            &[stack(), stack()],
            1
        ));
        assert!(!deposit(&mut saved, "world", [0, 64, 0], &[stack()], 1));
        let p = [0., 64., 0.];
        assert!(recover(&mut saved, &mut slots, "other", p).is_err());
        assert!(recover(&mut saved, &mut slots, "world", [9., 64., 0.]).is_err());
        assert_eq!(recover(&mut saved, &mut slots, "world", p), Ok((1, 1)));
        assert!(recover(&mut saved, &mut slots, "world", p).is_err());
        slots[0] = None;
        assert_eq!(recover(&mut saved, &mut slots, "world", p), Ok((1, 0)));
        slots[0] = None;
        assert!(recover(&mut saved, &mut slots, "world", p).is_err());
        assert!(slots[0].is_none());
    }
    #[test]
    fn grave_nearest_and_fallback() {
        let mut saved = None;
        let mut bad = stack();
        bad.count = 300;
        assert!(!deposit(&mut saved, "world", [0; 3], &[bad], 2));
        assert!(!deposit(&mut saved, "world", [0; 3], &[stack()], 0));
        for x in [1, 20] {
            assert!(deposit(&mut saved, "world", [x, 64, 1], &[stack()], 2));
        }
        assert_eq!(
            nearest(saved.as_ref(), "world", [1., 64., 1.]).unwrap().pos[0],
            1
        );
        assert!(recover(&mut saved, &mut [None], "world", [f64::NAN; 3]).is_err());
    }
}
