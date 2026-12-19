use super::{Game, lan::LanHost, lan_pvp::Victim, travel::tell};
use horizon_client::items::ItemStack;
use horizon_friends::claims::{Rect, Registry};
use horizon_world::nbt::Tag;
use std::collections::HashMap;
const MARK: &str = "horizon_plot";
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Default)]
pub(super) struct Visits {
    outlines: HashMap<(u32, u128), (String, Rect, std::time::Instant)>,
    pub(super) corners: HashMap<u128, (String, [i32; 3])>,
    seen: HashMap<(u32, u128), bool>,
    last: Option<std::time::Instant>,
}
fn coords(p: [f64; 3]) -> [i32; 3] {
    p.map(|v| v.floor() as i32)
}
fn bounds(r: Rect) -> String {
    format!("X {} a {} · Z {} a {}", r.x, r.end_x, r.z, r.end_z)
}
fn ticket(s: &ItemStack) -> Option<i32> {
    if !matches!(&*s.item, "minecraft:stick" | "minecraft:grass_block") {
        return None;
    }
    match s.custom_data()?.get(&MARK.into())? {
        Tag::Int(v) => Some(*v),
        _ => None,
    }
}
impl Game<'_> {
    fn store_island(&mut self, next: Registry) -> Result<()> {
        next.save(&self.world_root)
            .map_err(|_| "No se pudo guardar la protección.")?;
        self.claims = next;
        Ok(())
    }
    pub(super) fn give_plot(
        &mut self,
        mut next: Registry,
        host: &mut LanHost,
        i: usize,
        n: i32,
        starter: bool,
    ) -> Result<()> {
        let g = &host.hub.guests[i];
        if !g.placed
            || !g.loaded
            || g.dead
            || g.spectator()
            || g.carried.is_some()
            || !super::lan_actions::guest_open_windows(host, g.conn).is_empty()
        {
            return Err("El jugador debe estar vivo y sin contenedores abiertos.");
        }
        let slot = g
            .inventory
            .iter()
            .take(36)
            .position(Option::is_none)
            .ok_or("Hace falta una ranura libre.")?;
        let serial = next.issue(g.uuid, n, starter)?;
        let mut stack = ItemStack::new("minecraft:stick", 1);
        stack
            .data_mut()
            .set_other("minecraft:enchantment_glint_override", Some(Tag::Byte(1)));
        let title = format!("Palo de protección {n} × {n} · {}", g.name);
        stack.data_mut().set_other(
            "minecraft:custom_name",
            Some(Tag::String(title.as_str().into())),
        );
        stack.data_mut().set_other(
            "minecraft:custom_data",
            Some(Tag::compound([(MARK, Tag::Int(serial))])),
        );
        self.store_island(next)?;
        let c = g.conn;
        host.hub.guests[i].inventory[slot] = Some(stack);
        host.hub.send_inventory(i);
        tell(
            host,
            c,
            &format!("Recibiste {title}. Haz clic derecho en el centro del terreno."),
        );
        Ok(())
    }
    pub(super) fn island_tick(&mut self, host: &mut LanHost) {
        if self.claims.zone().is_none()
            || self
                .visits
                .last
                .is_some_and(|t| t.elapsed().as_millis() < 250)
        {
            return;
        }
        self.visits.last = Some(std::time::Instant::now());
        self.visits
            .seen
            .retain(|&(c, id), _| host.hub.guest(c).is_some_and(|g| g.uuid == id));
        self.visits.outlines.retain(|&(c, id), (dim, area, at)| {
            let Some(g) = host.hub.guest(c) else {
                return false;
            };
            if g.uuid != id || g.dimension != *dim || at.elapsed().as_secs() >= 12 {
                return false;
            }
            super::claims::outline(host, c, coords(g.position), *area);
            true
        });
        for i in 0..host.hub.guests.len() {
            let g = &host.hub.guests[i];
            if !g.placed || !g.loaded || g.dead {
                continue;
            }
            let safe = self.claims.inside(&g.dimension, coords(g.position));
            let prev = self.visits.seen.insert((g.conn, g.uuid), safe);
            if prev != Some(safe) && (safe || prev.is_some()) {
                let message = if safe {
                    "Entraste en la zona segura. PvP desactivado."
                } else if self.ui.rules.bool("pvp") {
                    "Saliste de la zona segura. PvP permitido."
                } else {
                    "Saliste de la zona segura. PvP desactivado."
                };
                tell(host, g.conn, message);
                super::claims::say(host, g.conn, message, true);
            }
            if !g.spectator()
                && g.dimension == self.dim.id()
                && let Some(serial) = g
                    .inventory
                    .get(g.selected)
                    .and_then(Option::as_ref)
                    .and_then(ticket)
                && let Some(side) = self.claims.ticket_side(g.uuid, serial)
                && let Some(hit) = self.clip_ray(
                    [g.position[0], g.position[1] + g.eye_height(), g.position[2]],
                    super::view_vector(g.yaw, g.pitch),
                    if g.creative() { 5.0 } else { 4.5 },
                )
            {
                let mut center = hit.pos;
                center[1] += 1;
                let valid = self.prepare_plot(host, i, hit.pos, false).is_ok();
                super::claims::preview_outline(
                    host,
                    g.conn,
                    center,
                    Rect::square(center, side),
                    valid,
                );
            }
            if safe
                && !self.claims.received(g.uuid)
                && g.permission >= self.policy.permissions.claims
                && g.inventory.iter().take(36).any(Option::is_none)
            {
                let _ = self.give_plot(self.claims.clone(), host, i, self.claims.size(), true);
            }
        }
    }
    pub(super) fn island_command(&mut self, host: &mut LanHost, c: u32, line: &str) -> bool {
        let mut words = line.trim_start_matches('/').split_whitespace();
        if words.next() != Some("isla") {
            return false;
        }
        let args = words.collect::<Vec<_>>();
        let reply = (|| -> Result<String> {
            let g = host.hub.guest(c).ok_or("Jugador desconectado.")?;
            if self.claims.limit == 0 {
                return Err("Activa claims en multiplayer.toml.");
            }
            if !g.placed || !g.loaded {
                return Err("Espera a entrar al mundo.");
            }
            let dim = g.dimension.to_string();
            let pos = coords(g.position);
            let id = g.uuid;
            if args.is_empty() || args == ["info"] {
                return Ok(self.claims.zone().map_or_else(
                    || "Zona segura sin definir.".into(),
                    |(d, r)| {
                        format!(
                            "Zona segura · {d} · {} · lado inicial {} · {}",
                            bounds(r),
                            self.claims.size(),
                            if self.claims.inside(&dim, pos) {
                                "Dentro"
                            } else {
                                "Fuera"
                            }
                        )
                    },
                ));
            }
            if args == ["limites"] || args.first() == Some(&"vista") {
                if g.permission < self.policy.permissions.claims {
                    return Err("No tienes permiso para consultar parcelas.");
                }
                let area = if args == ["limites"] {
                    self.claims
                        .bounds(&dim, pos)
                        .ok_or("Entra en una parcela para ver sus límites.")?
                } else {
                    let ["vista", x, y, z] = args.as_slice() else {
                        return Err("Apunta al suelo con el palo de parcela en la mano.");
                    };
                    let parse = |s: &str| s.parse::<i32>().map_err(|_| "Coordenadas inválidas.");
                    let base = [parse(x)?, parse(y)?, parse(z)?];
                    if base[1] < self.world.shape.min_y
                        || base[1] >= self.world.shape.max_y() - 1
                        || base.iter().zip(pos).any(|(a, b)| a.abs_diff(b) > 8)
                    {
                        return Err("Acércate al centro de la parcela.");
                    }
                    let i = host
                        .hub
                        .guests
                        .iter()
                        .position(|p| p.conn == c)
                        .ok_or("Jugador desconectado.")?;
                    self.prepare_plot(host, i, base, false)?
                        .ok_or("Selecciona el palo de parcela en tu mano principal.")?
                        .0
                };
                self.visits
                    .outlines
                    .insert((c, id), (dim, area, std::time::Instant::now()));
                return Ok(format!(
                    "{} · {} · 12 s",
                    if args == ["limites"] {
                        "Parcela"
                    } else {
                        "Vista previa sin reclamar"
                    },
                    bounds(area)
                ));
            }
            if g.permission < 3 {
                return Err("Necesitas nivel de operador 3.");
            }
            let mut next = self.claims.clone();
            let msg = match args.as_slice() {
                ["inicio"] => {
                    self.visits.corners.insert(id, (dim, pos));
                    return Ok(
                        "Primera esquina marcada. Ve a la esquina opuesta y usa /isla fin.".into(),
                    );
                }
                ["fin"] => {
                    let (d, a) = self
                        .visits
                        .corners
                        .get(&id)
                        .ok_or("Marca la primera esquina con /isla inicio.")?;
                    if &dim != d {
                        return Err("Ambas esquinas deben estar en la misma dimensión.");
                    }
                    let r = Rect::between(*a, pos);
                    if r.x == r.end_x || r.z == r.end_z {
                        return Err("Marca dos esquinas opuestas con distinta X y Z.");
                    }
                    next.set_zone(&dim, r)?;
                    format!("Zona segura guardada · {}", bounds(r))
                }
                ["tamano", n] => {
                    let side = n.parse().map_err(|_| "Usa /isla tamano 30")?;
                    next.set_size(side)?;
                    format!("Próximas parcelas iniciales de {side} × {side}.")
                }
                ["palo" | "bloque", name, rest @ ..] if rest.len() <= 1 => {
                    let n = match rest.first() {
                        Some(s) => s.parse().map_err(|_| "Usa /isla palo Alex 60")?,
                        None => next.size(),
                    };
                    let i = host
                        .hub
                        .guests
                        .iter()
                        .position(|p| p.name.eq_ignore_ascii_case(name))
                        .ok_or("Jugador no conectado.")?;
                    self.give_plot(self.claims.clone(), host, i, n, false)?;
                    return Ok(format!("Palo de {n} × {n} entregado a {name}."));
                }
                _ => return Err("/isla inicio | fin | info | tamano 30 | palo Alex 60"),
            };
            self.store_island(next)?;
            if args == ["fin"] {
                self.visits.corners.remove(&id);
            }
            Ok(msg)
        })()
        .unwrap_or_else(str::to_owned);
        tell(host, c, &reply);
        self.travel_menu(host, c, false, &reply);
        true
    }
    pub(super) fn prepare_plot(
        &self,
        host: &LanHost,
        i: usize,
        base: [i32; 3],
        off: bool,
    ) -> Result<Option<(Rect, i32)>> {
        let g = &host.hub.guests[i];
        let stack = if off {
            g.offhand.as_ref()
        } else {
            g.inventory.get(g.selected).and_then(Option::as_ref)
        };
        let Some(serial) = stack.and_then(ticket) else {
            return Ok(None);
        };
        if !g.placed
            || !g.loaded
            || g.dead
            || g.spectator()
            || g.permission < self.policy.permissions.claims
            || g.dimension != self.dim.id()
        {
            return Err("No puedes reclamar aquí.");
        }
        if self
            .res
            .facts()
            .is_air(self.world.block(base[0], base[1], base[2]))
        {
            return Err("Apunta a un bloque del terreno.");
        }
        let r = self.claims.preview(&g.dimension, base, g.uuid, serial)?;
        if !self.border.contains(r.x as f64 + 0.5, r.z as f64 + 0.5)
            || !self
                .border
                .contains(r.end_x as f64 + 0.5, r.end_z as f64 + 0.5)
        {
            return Err("La parcela cruza el borde del mundo.");
        }
        if let Some([x, _, z]) = self.level.world_spawn
            && g.dimension == self.level.spawn_dimension()
            && host.hub.spawn_protection > 0
        {
            let radius = host.hub.spawn_protection as u32;
            if x.abs_diff(x.clamp(r.x, r.end_x))
                .max(z.abs_diff(z.clamp(r.z, r.end_z)))
                <= radius
            {
                return Err("La parcela invade la protección de aparición.");
            }
        }
        Ok(Some((r, serial)))
    }
    pub(super) fn finish_plot(
        &mut self,
        host: &mut LanHost,
        i: usize,
        pos: [i32; 3],
        serial: i32,
        off: bool,
    ) {
        let g = &host.hub.guests[i];
        let c = g.conn;
        let mut next = self.claims.clone();
        let Ok(area) = next.redeem(&g.dimension, pos, g.uuid, &g.name, serial) else {
            return;
        };
        if let Err(e) = self.store_island(next) {
            tell(host, c, e);
            return;
        }
        let g = &mut host.hub.guests[i];
        let slot = if off {
            Some(&mut g.offhand)
        } else {
            g.inventory.get_mut(g.selected)
        };
        if let Some(s) = slot
            && s.as_ref().and_then(ticket).is_some()
        {
            *s = None;
        }
        host.hub.send_inventory(i);
        let owner = &host.hub.guests[i];
        self.visits.outlines.insert(
            (c, owner.uuid),
            (owner.dimension.to_string(), area, std::time::Instant::now()),
        );
        super::claims::outline(host, c, pos, area);
        let msg = format!("Parcela protegida · {}", bounds(area));
        tell(host, c, &msg);
        self.travel_menu(host, c, false, &msg);
    }
    pub(super) fn island_peace(
        &self,
        host: &LanHost,
        attacker: Option<u32>,
        Victim::Guest(target): Victim,
    ) -> bool {
        let safe = |c| {
            host.hub
                .guest(c)
                .is_some_and(|g| self.claims.inside(&g.dimension, coords(g.position)))
        };
        safe(target) || attacker.is_some_and(safe)
    }
}
