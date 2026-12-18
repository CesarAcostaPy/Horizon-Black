use super::{Game, lan::LanHost};
use horizon_client::lan::graves;
use horizon_protocol::{
    entity_data::Particle,
    packets::play::{self, Clientbound as C},
};

fn describe(site: &graves::Site) -> String {
    let [x, y, z] = site.pos;
    format!(
        "{} · {x}, {y}, {z} · {} pilas",
        site.dim.strip_prefix("minecraft:").unwrap_or(&site.dim),
        site.stacks
    )
}

impl Game<'_> {
    /// Called during enter_guest, when the player's own saved compound is in level.player_extra.
    pub(super) fn store_grave(
        &mut self,
        who: u128,
        at: [f64; 3],
        stacks: &[horizon_client::items::ItemStack],
    ) -> bool {
        if self.travel.grave_limit == 0
            || self.level.hardcore
            || self.lan_acting_uuid != Some(who)
            || stacks.is_empty()
        {
            return false;
        }
        let feet = self
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z])
            .unwrap_or(at);
        if !feet.into_iter().all(f64::is_finite) {
            return false;
        }
        let mut pos = feet.map(|v| v.floor() as i32);
        pos[1] = pos[1].clamp(self.world.shape.min_y + 1, self.world.shape.max_y() - 2);
        let saved = graves::deposit(
            &mut self.level.player_extra,
            self.dim.id(),
            pos,
            stacks,
            self.travel.grave_limit,
        );
        self.travel.grave_notice = Some(if saved {
            format!(
                "Tumba en {} · {}, {}, {}. Usa /graves.",
                self.dim.id(),
                pos[0],
                pos[1],
                pos[2]
            )
        } else {
            "No se pudo crear otra tumba. Tus objetos cayeron al suelo.".into()
        });
        saved
    }
    pub(super) fn grave_command(&mut self, host: &mut LanHost, c: u32, command: &str) -> bool {
        let cmd = command.trim_start_matches('/').trim();
        if !matches!(cmd, "graves" | "grave" | "recover") {
            return false;
        }
        if !super::admin::permit(host, c, self.policy.permissions.graves) {
            return true;
        }
        let Some(i) = host.hub.guests.iter().position(|g| g.conn == c) else {
            return true;
        };
        let g = &host.hub.guests[i];
        let all = graves::sites(g.saved.as_ref());
        if all.is_empty() && self.travel.grave_limit == 0 {
            return false;
        }
        let msg = if all.is_empty() {
            "No tienes tumbas pendientes.".to_owned()
        } else if cmd != "recover" {
            for site in all.iter().rev() {
                super::travel::tell(host, c, &describe(site));
            }
            format!("{} tumbas. Acércate y usa /recover.", all.len())
        } else if !g.loaded
            || !g.placed
            || g.dead
            || g.health <= 0.0
            || g.spectator()
            || g.menu.is_some()
            || g.dimension != self.dim.id()
        {
            "Debes estar vivo y cerrar los contenedores.".into()
        } else {
            let g = &mut host.hub.guests[i];
            match graves::recover(&mut g.saved, &mut g.inventory, &g.dimension, g.position) {
                Ok((taken, left)) => {
                    host.hub.send_inventory(i);
                    if left == 0 {
                        format!("Tumba recuperada. Pilas recogidas: {taken}.")
                    } else {
                        format!("Recogiste {taken} pilas. Quedan {left} en la tumba.")
                    }
                }
                Err(s) => s.to_owned(),
            }
        };
        super::travel::tell(host, c, &msg);
        self.travel_menu(host, c, false, &msg);
        true
    }
    pub(super) fn grave_particles(&self, host: &LanHost) {
        let Some(id) = host
            .hub
            .registry_id("minecraft:particle_type", "minecraft:soul_fire_flame")
        else {
            return;
        };
        for g in host
            .hub
            .guests
            .iter()
            .filter(|g| g.loaded && !g.dead && host.hub.here(g))
        {
            for site in graves::sites(g.saved.as_ref()) {
                if site.distance2(&g.dimension, g.position) > 24. * 24. {
                    continue;
                }
                let [x, y, z] = site.pos.map(f64::from);
                g.send(&C::LevelParticles(play::LevelParticles {
                    particle: Particle { id, data: None },
                    override_limiter: false,
                    always_show: false,
                    pos: [x + 0.5, y + 0.65, z + 0.5],
                    dist: [0.18, 0.35, 0.18],
                    max_speed: [0.; 3],
                    count: 7,
                    randomization: 1,
                }));
            }
        }
    }
}
