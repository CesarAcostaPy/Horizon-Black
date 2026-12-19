use super::{Game, lan::LanHost};
use horizon_client::{lan::data::component_nbt, text::Text};
use horizon_friends::claims::{self, ALL, BUILD, CONTAINERS, USE};
use horizon_protocol::{
    entity_data::Particle,
    packets::play::{self, Clientbound as C},
};

fn kind(name: &str) -> u8 {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if matches!(
        n,
        "chest"
            | "trapped_chest"
            | "ender_chest"
            | "barrel"
            | "hopper"
            | "dropper"
            | "dispenser"
            | "furnace"
            | "blast_furnace"
            | "smoker"
            | "brewing_stand"
            | "crafter"
            | "lectern"
            | "chiseled_bookshelf"
            | "decorated_pot"
            | "jukebox"
    ) || n.ends_with("shulker_box")
        || n.ends_with("copper_chest")
    {
        CONTAINERS
    } else if matches!(
        n,
        "lever" | "repeater" | "comparator" | "note_block" | "bell"
    ) || ["_button", "_door", "_trapdoor", "_fence_gate"]
        .iter()
        .any(|s| n.ends_with(s))
    {
        USE
    } else {
        BUILD
    }
}
pub(super) fn say(host: &LanHost, c: u32, line: &str, overlay: bool) {
    if let Some(g) = host.hub.guest(c) {
        g.send(&C::SystemChat(play::SystemChat {
            content: component_nbt(&Text::literal(line.to_owned()).component()),
            overlay,
        }));
    }
}
pub(super) fn outline(host: &LanHost, c: u32, [_, y, _]: [i32; 3], area: claims::Rect) {
    preview_outline(host,c,[0,y,0],area,true)
}
pub(super) fn preview_outline(host:&LanHost,c:u32,[_,y,_]:[i32;3],area:claims::Rect,valid:bool){
    let Some(g) = host.hub.guest(c) else { return };
    let Some(id) = host
        .hub
        .registry_id("minecraft:particle_type", if valid {"minecraft:happy_villager"}else{"minecraft:angry_villager"})
    else {
        return;
    };
    let (a,b)=(area.x,area.z);
    let side=area.end_x-a+1;
    for i in (0..side).step_by(((side+63)/64) as usize) {
        for [px, pz] in [
            [a + i, b],
            [a + side, b + i],
            [a + side - i, b + side],
            [a, b + side - i],
        ] {
            g.send(&C::LevelParticles(play::LevelParticles {
                particle: Particle { id, data: None },
                override_limiter: false,
                always_show: false,
                pos: [px as f64, y as f64 + 0.45, pz as f64],
                dist: [0.; 3],
                max_speed: [0.; 3],
                count: 1,
                randomization: 1,
            }));
        }
    }
}
impl Game<'_> {
    pub(super) fn claim_denies(&self, id: u128, pos: [i32; 3], right: u8) -> bool {
        let dim = self.dim.id();
        let denied = |at| {
            self.claims
                .get(dim, at)
                .is_some_and(|c| !self.clans.shared_access(c, id) && !c.allows(id, right))
        };
        denied(pos)
            || (right & CONTAINERS != 0
                && self
                    .chest_other_half((pos[0], pos[1], pos[2]))
                    .is_some_and(|(x, y, z)| denied([x, y, z])))
    }
    pub(super) fn claim_build_denied(&self, id: u128, pos: [i32; 3]) -> bool {
        let [x, y, z] = pos;
        let name = &self.res.facts().get(self.world.block(x, y, z)).name;
        let right = if kind(name) == CONTAINERS {
            BUILD | CONTAINERS
        } else {
            BUILD
        };
        self.claim_denies(id, pos, right)
    }
    pub(super) fn claim_interaction(
        &self,
        host: &LanHost,
        gi: usize,
        pos: [i32; 3],
        adj: [i32; 3],
        off: bool,
        dig: bool,
    ) -> bool {
        let g = &host.hub.guests[gi];
        let empty = if off {
            g.offhand.is_none()
        } else {
            g.inventory.get(g.selected).is_none_or(Option::is_none)
        };
        let name = &self
            .res
            .facts()
            .get(self.world.block(pos[0], pos[1], pos[2]))
            .name;
        let right = kind(name);
        let denied = if dig {
            self.claim_build_denied(g.uuid, pos)
        } else {
            self.claim_denies(g.uuid, pos, right)
                || ((!empty || right == BUILD)
                    && (self.claim_denies(g.uuid, pos, BUILD)
                        || self.claim_denies(g.uuid, adj, BUILD)))
        };
        if denied {
            say(
                host,
                g.conn,
                "Terreno protegido. Pide permiso al dueño.",
                true,
            );
        }
        denied
    }
    pub(super) fn claim_command(&mut self, host: &mut LanHost, c: u32, command: &str) -> bool {
        let mut words = command.trim_start_matches('/').split_whitespace();
        let Some(cmd) = words.next() else {
            return false;
        };
        if self.claims.limit == 0
            || !matches!(
                cmd,
                "claim" | "unclaim" | "trust" | "untrust" | "claiminfo" | "claimborder"
            )
        {
            return false;
        }
        if !super::admin::permit(host, c, self.policy.permissions.claims) {
            return true;
        }
        let Some(g) = host.hub.guest(c) else {
            return true;
        };
        let pos = g.position.map(|v| v.floor() as i32);
        let (x, z) = claims::chunk(pos);
        let result = (|| -> Result<String, &'static str> {
            let g=host.hub.guest(c).ok_or("Jugador desconectado.")?;
            let dim=&g.dimension;
            if !g.loaded
                || !g.placed
                || g.dead
                || g.spectator()
                || !g.position.iter().all(|v| v.is_finite())
                || dim != self.dim.id()
            {
                return Err("Debes estar en el mundo y fuera del modo espectador.");
            }
            let args = words.collect::<Vec<_>>();
            if cmd == "claiminfo" || cmd == "claimborder" {
                if cmd == "claimborder" {
                    outline(host, c, pos, self.claims.bounds(dim,pos).unwrap_or_else(||claims::Rect::chunk(pos)));
                }
                let mut info = format!(
                    "Terreno {x}, {z} · {} / {} · ",
                    self.claims.count(g.uuid),
                    self.claims.limit
                );
                if let Some(cl) = self.claims.get(dim, pos) {
                    info.push_str(&cl.name);
                    if let Some(r)=self.claims.bounds(dim,pos){
                        info.push_str(&format!(" · X {} a {} · Z {} a {}",r.x,r.end_x,r.z,r.end_z));
                    }
                    if cl.owns(g.uuid) && cmd == "claiminfo" {
                        for m in cl.members.values() {
                            let rights =
                                [(BUILD, "construir"), (CONTAINERS, "cofres"), (USE, "usar")]
                                    .into_iter()
                                    .filter_map(|(bit, s)| (m.rights & bit != 0).then_some(s))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                            say(host, c, &format!("{} · {rights}", m.name), false);
                        }
                    }
                } else {
                    info.push_str("Libre");
                }
                return Ok(info);
            }
            let mut next = self.claims.clone();
            let text = match cmd {
                "claim" if args.is_empty() => {
                    if let Some([sx, _, sz]) = self.level.world_spawn
                        && dim == self.level.spawn_dimension()
                    {
                        let radius = host.hub.spawn_protection.max(0);
                        let (a, b) = (x * 16, z * 16);
                        if sx
                            .abs_diff(sx.clamp(a, a + 15))
                            .max(sz.abs_diff(sz.clamp(b, b + 15)))
                            <= radius as u32
                        {
                            return Err("El área de aparición está reservada.");
                        }
                    }
                    if !self.border.contains(g.position[0], g.position[2]) {
                        return Err("Fuera del borde del mundo.");
                    }
                    next.claim(dim, pos, g.uuid, &g.name)?;
                    "Terreno protegido"
                }
                "unclaim" => {
                    if args != [x.to_string(), z.to_string()] {
                        return Ok(format!("Confirma con /unclaim {x} {z}"));
                    }
                    let side=next.plot_side(dim,pos);
                    next.release(dim, pos, g.uuid)?;
                    if let Some(n)=side {
                        let i=host.hub.guests.iter().position(|p|p.conn==c).ok_or("Jugador desconectado.")?;
                        self.give_plot(next,host,i,n,false)?;
                        return Ok(format!("Parcela liberada. Recuperaste tu palo de {n} × {n}."));
                    }
                    "Terreno liberado"
                }
                "trust" | "untrust" => {
                    let Some(&name) = args.first() else {
                        return Err("Indica un jugador.");
                    };
                    let player = host
                        .hub
                        .guests
                        .iter()
                        .find(|other| other.name.eq_ignore_ascii_case(name));
                    let mut rights = 0;
                    if cmd == "trust" {
                        if args.len() < 2 {
                            return Err("Usa /trust jugador build,containers,use o all.");
                        }
                        for word in args[1..].iter().flat_map(|s| s.split(',')) {
                            rights |= match word {
                                "build" => BUILD,
                                "containers" => CONTAINERS,
                                "use" => USE,
                                "all" => ALL,
                                _ => return Err("Permisos válidos: build, containers, use, all."),
                            };
                        }
                    } else if args.len() != 1 {
                        return Err("Usa /untrust jugador.");
                    }
                    next.grant(
                        dim,
                        pos,
                        g.uuid,
                        player.map(|v| v.uuid),
                        player.map_or(name, |v| v.name.as_str()),
                        rights,
                    )?;
                    if rights == 0 {
                        "Permisos retirados"
                    } else {
                        "Permisos actualizados"
                    }
                }
                _ => return Err("Usa /claim, /claiminfo o /unclaim."),
            };
            next.save(&self.world_root)
                .map_err(|_| "No se guardaron los cambios. Revisa la carpeta del mundo.")?;
            self.claims = next;
            if cmd == "claim" {
                outline(host, c, pos,claims::Rect::chunk(pos))
            }
            Ok(format!("{text} · {x}, {z}"))
        })()
        .unwrap_or_else(str::to_owned);
        say(host, c, &result, false);
        self.travel_menu(host, c, false, &result);
        true
    }
}
