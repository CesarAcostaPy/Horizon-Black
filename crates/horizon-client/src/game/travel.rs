use super::{Game, commands::Target, lan::LanHost};
use horizon_client::{lan::data::component_nbt, text::Text};
use horizon_friends::travel::{self, Menu, Point};
use horizon_protocol::packets::{configuration::CustomPayload, play};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

type User = (u32, u128);
struct Trip {
    point: Point,
    from: Point,
    start: Instant,
    delay: u64,
    owner: String,
}
#[derive(Default)]
pub(super) struct Travel {
    back: HashMap<User, Point>,
    requests: HashMap<User, (User, Instant)>,
    cleanup: Option<Instant>,
    cooldown: HashMap<u128, Instant>,
    trips: HashMap<User, Trip>,
    queries: HashMap<User, Instant>,
    clients: std::collections::HashSet<User>,
    pub query: Option<Instant>,
    pub grave_limit: usize,
    pub grave_notice: Option<String>,
}

pub(super) fn tell(host: &LanHost, c: u32, s: &str) {
    if let Some(g) = host.hub.guest(c) {
        g.send(&play::Clientbound::SystemChat(play::SystemChat {
            content: component_nbt(&Text::literal(s.to_owned()).component()),
            overlay: false,
        }));
    }
}
fn point(host: &LanHost, u: User) -> Option<Point> {
    let g = host.hub.guest(u.0)?;
    if g.uuid != u.1
        || !g.placed
        || !g.loaded
        || g.dead
        || g.vehicle.is_some()
        || g.spectator()
        || !g.position.iter().all(|x| x.is_finite())
    {
        return None;
    }
    let p = Point {
        dim: g.dimension.clone(),
        pos: g.position.map(|x| x.floor() as i32),
    };
    p.valid().then_some(p)
}
impl Game<'_> {
    pub(super) fn travel_menu(&mut self, host: &LanHost, c: u32, query: bool, msg: &str) {
        let Some(g) = host.hub.guest(c) else { return };
        let u = (c, g.uuid);
        if query {
            if self
                .travel
                .queries
                .get(&u)
                .is_some_and(|t| t.elapsed() < Duration::from_millis(800))
            {
                return;
            }
            self.travel.queries.insert(u, Instant::now());
            self.travel.clients.insert(u);
        }
        if !self.travel.clients.contains(&u) {
            return;
        }
        let (limit, enabled, _, _) = super::multiplayer::travel_policy();
        let mut m = Menu {
            shop: self.market.view(host, g),
            limit,
            travel: enabled,
            back: self.travel.back.contains_key(&u),
            message: msg.to_owned(),
            ..Default::default()
        };
        if let Some(site) =
            horizon_client::lan::graves::nearest(g.saved.as_ref(), &g.dimension, g.position)
        {
            m.grave = Some(travel::Grave {
                near: site.distance2(&g.dimension, g.position)
                    <= horizon_client::lan::graves::REACH.powi(2),
                dim: site.dim,
                pos: site.pos,
                stacks: site.stacks,
            });
        }
        if self.clans.limit > 0 {
            let mut v = self.clans.view(g.uuid);
            if let Some(cl) = self
                .claims
                .get(&g.dimension, g.position.map(|x| x.floor() as i32))
            {
                v.owner = cl.owns(g.uuid);
                v.shared = cl.clan == Some(v.id) && v.id != 0 && v.owner;
            }
            m.clan = Some(v);
        }
        if self.claims.limit > 0 && g.placed && g.loaded {
            let pos = g.position.map(|v| v.floor() as i32);
            let (x, z) = horizon_friends::claims::chunk(pos);
            let claim = self.claims.get(&g.dimension, pos);
            m.land = Some(travel::Land {
                island: Some(travel::IslandView {
                    admin: g.permission >= 3,
                    me: g.name.clone(),
                    size: self.claims.size(),
                    inside: self.claims.inside(&g.dimension,pos),
                    defined: self.claims.zone().is_some(),
                    started: self.visits.corners.contains_key(&g.uuid),
                    bounds: self.claims.bounds(&g.dimension,pos).map(|r|[r.x,r.z,r.end_x,r.end_z]),
                }),
                x,
                z,
                owner: claim.map(|cl| cl.name.clone()),
                mine: claim.is_some_and(|cl| cl.owns(g.uuid)),
                used: self.claims.count(g.uuid),
                limit: self.claims.limit,
            });
        }
        if limit > 0 {
            match travel::read(&self.world_root, u.1) {
                Ok(h) => m.homes = h.into_keys().collect(),
                Err(_) => {
                    m.limit = 0;
                    m.message = "No se pudieron leer los hogares.".into();
                }
            }
        }
        if enabled
            && let Some(&(from, t)) = self.travel.requests.get(&u)
            && t.elapsed().as_secs() < 60
            && let Some(other) = host.hub.guest(from.0).filter(|v| v.uuid == from.1)
        {
            m.requester = Some(other.name.clone());
        }
        if let Ok(data) = serde_json::to_vec(&m) {
            g.send(&play::Clientbound::CustomPayload(CustomPayload {
                channel: travel::CHANNEL.into(),
                data,
            }));
        }
    }

    pub(super) fn travel_command(&mut self, host: &mut LanHost, c: u32, command: &str) -> bool {
        let mut words = command.trim_start_matches('/').split_whitespace();
        let Some(cmd) = words.next() else {
            return false;
        };
        let home = matches!(cmd, "home" | "homes" | "sethome" | "delhome");
        if !home && !matches!(cmd, "tpa" | "tpaccept" | "tpdeny" | "back" | "spawn") {
            return false;
        }
        if !super::admin::permit(host, c, if home { self.policy.permissions.homes } else { self.policy.permissions.teleport }) {
            return true;
        }
        let (limit, enabled, delay, cooldown) = super::multiplayer::travel_policy();
        if (home && limit == 0) || (!home && !enabled) {
            return false;
        }
        let Some(g) = host.hub.guest(c) else {
            return true;
        };
        let u = (c, g.uuid);
        let name = g.name.clone();
        let arg = words.next();
        let result = (|| -> Result<String, &'static str> {
            if words.next().is_some()
                || arg.is_some_and(|s| !travel::valid_name(s))
                || (matches!(cmd, "homes" | "spawn" | "back") && arg.is_some())
            {
                return Err("Argumentos inválidos. Usa hasta 16 letras, números, - o _.");
            }
            let here = point(host, u).ok_or("Debes estar vivo y fuera de vehículos.")?;
            let mut user = u;
            let dest = match cmd {
                "homes" | "home" | "sethome" | "delhome" => {
                    let mut homes = travel::read(&self.world_root, u.1)
                        .map_err(|_| "Error al leer los hogares.")?;
                    let key = arg.unwrap_or("casa").to_ascii_lowercase();
                    if cmd == "homes" {
                        return Ok(if homes.is_empty() {
                            "No tienes hogares.".into()
                        } else {
                            format!(
                                "Hogares: {}",
                                homes.into_keys().collect::<Vec<_>>().join(", ")
                            )
                        });
                    }
                    if cmd == "home" {
                        homes.remove(&key).ok_or("Ese hogar no existe.")?
                    } else {
                        if cmd == "sethome" {
                            if homes.contains_key(&key) {
                                return Err(
                                    "Este nombre ya existe. Usa /delhome antes de reemplazarlo.",
                                );
                            }
                            if homes.len() >= limit {
                                return Err("Alcanzaste el límite de hogares.");
                            }
                            if self.dim.id() != here.dim
                                || self.safe_dismount_location(here.pos, true).is_none()
                            {
                                return Err("Elige una posición segura sobre suelo firme.");
                            }
                            homes.insert(key.clone(), here);
                        } else if homes.remove(&key).is_none() {
                            return Err("Ese hogar no existe.");
                        }
                        travel::write(&self.world_root, u.1, &homes)
                            .map_err(|_| "No se pudo guardar el cambio.")?;
                        return Ok(format!(
                            "Hogar {}: {key}",
                            if cmd == "sethome" {
                                "guardado"
                            } else {
                                "eliminado"
                            }
                        ));
                    }
                }
                "back" => self
                    .travel
                    .back
                    .get(&u)
                    .cloned()
                    .ok_or("No tienes un viaje anterior.")?,
                "spawn" => Point {
                    dim: self.level.spawn_dimension().to_string(),
                    pos: self.world_spawn_position().map(|x| x.floor() as i32),
                },
                "tpa" => {
                    let target = arg.ok_or("Usa /tpa jugador.")?;
                    let other = host
                        .hub
                        .guests
                        .iter()
                        .find(|p| p.conn != c && p.name.eq_ignore_ascii_case(target))
                        .ok_or("Jugador no disponible.")?;
                    let to = (other.conn, other.uuid);
                    if point(host, to).is_none_or(|p| p.dim != here.dim) {
                        return Err("Jugador no disponible en esta dimensión.");
                    }
                    if self.travel.requests.iter().any(|(k, (from, t))| {
                        (*k == to || *from == u) && t.elapsed().as_secs() < 60
                    }) {
                        return Err("Ya hay una solicitud pendiente.");
                    }
                    self.travel.requests.insert(to, (u, Instant::now()));
                    tell(
                        host,
                        to.0,
                        &format!("{name} quiere ir contigo. Usa /tpaccept o /tpdeny en 60 s."),
                    );
                    self.travel_menu(host, to.0, false, "");
                    return Ok("Solicitud enviada. Caduca en 60 s.".into());
                }
                "tpaccept" | "tpdeny" => {
                    let &(from, t) = self.travel.requests.get(&u).ok_or("No hay solicitudes.")?;
                    if t.elapsed().as_secs() >= 60
                        || host.hub.guest(from.0).is_none_or(|p| {
                            p.uuid != from.1 || arg.is_some_and(|s| !p.name.eq_ignore_ascii_case(s))
                        })
                    {
                        return Err("Solicitud caducada o jugador incorrecto.");
                    }
                    if cmd == "tpdeny" {
                        self.travel.requests.remove(&u);
                        tell(host, from.0, "Solicitud rechazada.");
                        return Ok("Solicitud rechazada.".into());
                    }
                    user = from;
                    here
                }
                _ => unreachable!(),
            };
            let from = point(host, user).ok_or("Jugador no disponible.")?;
            if dest.dim != from.dim || dest.dim != self.dim.id() {
                return Err("Solo puedes viajar en la misma dimensión.");
            }
            if self.travel.trips.contains_key(&user) {
                return Err("Ya hay un viaje en curso.");
            }
            if let Some(t) = self.travel.cooldown.get(&user.1)
                && t.elapsed().as_secs() < cooldown
            {
                return Ok(format!(
                    "Espera {} s para viajar.",
                    cooldown - t.elapsed().as_secs().min(cooldown)
                ));
            }
            if user != u {
                self.travel.requests.remove(&u);
            }
            let chunk = [dest.pos[0] >> 4, dest.pos[2] >> 4];
            let owner = format!("horizon:travel/{}", user.0);
            self.native_force_chunk(&owner, chunk, true);
            self.travel.trips.insert(
                user,
                Trip {
                    point: dest,
                    from,
                    start: Instant::now(),
                    delay,
                    owner,
                },
            );
            let text = format!("Viaje en {delay} s. No cambies de bloque.");
            if user != u {
                tell(host, user.0, &text);
                return Ok("Solicitud aceptada.".into());
            }
            Ok(text)
        })()
        .unwrap_or_else(str::to_owned);
        tell(host, c, &result);
        self.travel_menu(host, c, false, &result);
        true
    }

    pub(super) fn tick_travel(&mut self, host: &mut LanHost) {
        if self
            .travel
            .cleanup
            .is_none_or(|t| t.elapsed().as_secs() >= 1)
        {
            self.grave_particles(host);
            self.travel.cleanup = Some(Instant::now());
            let live = |u: &User| host.hub.guest(u.0).is_some_and(|g| g.uuid == u.1);
            self.travel
                .requests
                .retain(|u, (f, t)| live(u) && live(f) && t.elapsed().as_secs() < 60);
            self.travel
                .cooldown
                .retain(|_, t| t.elapsed().as_secs() < 3600);
            self.travel.queries.retain(|_, t| t.elapsed().as_secs() < 2);
            self.travel.clients.retain(live);
            self.travel.back.retain(|u, _| live(u));
        }
        if self.travel.trips.is_empty() {
            return;
        }
        for (u, t) in std::mem::take(&mut self.travel.trips) {
            if t.point.dim != self.dim.id() {
                self.travel.trips.insert(u, t);
                continue;
            }
            let [x, _, z] = t.point.pos;
            let elapsed = t.start.elapsed().as_secs();
            let same = point(host, u).as_ref() == Some(&t.from);
            let loaded = self.world.loaded(x, z);
            if same && elapsed < t.delay + 15 && (elapsed < t.delay || !loaded) {
                self.travel.trips.insert(u, t);
                continue;
            }
            let msg = if !same {
                "Viaje cancelado por movimiento o cambio de estado."
            } else if !loaded {
                "El destino no se pudo cargar."
            } else if let Some(at) = self.safe_dismount_location(t.point.pos, true)
                && self.border.contains(at.x, at.z)
                && self
                    .as_guest(host, u.0, |game| {
                        game.teleport_to(Target::Player, [at.x, at.y, at.z], None, false)
                    })
                    .is_some()
            {
                self.travel.back.insert(u, t.from);
                self.travel.cooldown.insert(u.1, Instant::now());
                "Viaje completado."
            } else {
                "Viaje cancelado. El destino no es seguro."
            };
            self.native_force_chunk(&t.owner, [x >> 4, z >> 4], false);
            if host.hub.guest(u.0).is_some_and(|g| g.uuid == u.1) {
                tell(host, u.0, msg);
                self.travel_menu(host, u.0, false, msg);
            }
        }
    }
}
