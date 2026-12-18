use super::{Game, lan::LanHost, travel::tell};

impl Game<'_> {
    pub(super) fn clan_command(&mut self, host: &mut LanHost, c: u32, command: &str) -> bool {
        let mut parts = command.trim_start_matches('/').split_whitespace();
        let Some(cmd) = parts.next() else {
            return false;
        };
        if !matches!(cmd, "clan" | "cc") {
            return false;
        }
        if !super::admin::permit(host, c, self.policy.permissions.clans) {
            return true;
        }
        if self.clans.limit == 0 {
            tell(host, c, "Clanes desactivados.");
            return true;
        }
        let Some(g) = host.hub.guest(c) else {
            return true;
        };
        let u = g.uuid;
        let args: Vec<_> = parts.collect();
        let id = self.clans.id(u);
        if cmd == "cc" {
            let Some(id) = id else {
                tell(host, c, "No perteneces a un clan.");
                return true;
            };
            let text = args.join(" ");
            if text.is_empty() || text.chars().count() > 220 || text.contains('§') {
                tell(host, c, "Usa /cc mensaje (máximo 220 caracteres).");
                return true;
            }
            let line = format!("[{}] {} › {text}", self.clans.groups[&id].name, g.name);
            if !self.chat_filter_text(
                host,
                c,
                &[&text],
                horizon_client::lan::hub::chat_filter::Place::Command,
            ) {
                return true;
            }
            for p in &host.hub.guests {
                if self.clans.id(p.uuid) == Some(id) {
                    tell(host, p.conn, &line)
                }
            }
            return true;
        }
        if args.is_empty() || args == ["info"] {
            if let Some(id) = id {
                let clan = &self.clans.groups[&id];
                tell(
                    host,
                    c,
                    &format!(
                        "{} · {}/{} · {}",
                        clan.name,
                        clan.members.len(),
                        self.clans.limit,
                        clan.banner.as_deref().unwrap_or("Sin estandarte")
                    ),
                );
                for m in clan.members.values() {
                    let rank = match m.rank {
                        3 => "Líder",
                        2 => "Oficial",
                        _ => "Miembro",
                    };
                    tell(host, c, &format!("{} · {rank}", m.name));
                }
                for (label, ids) in [("Aliados", &clan.allies), ("Propuestas", &clan.offers)] {
                    let names = ids
                        .iter()
                        .filter_map(|i| self.clans.groups.get(i).map(|v| v.name.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    if !names.is_empty() {
                        tell(host, c, &format!("{label}: {names}"))
                    }
                }
            } else {
                tell(
                    host,
                    c,
                    "Usa /clan create Nombre o acepta una invitación desde Multijugador.",
                )
            }
            return true;
        }
        let mut apply = || -> Result<String, &'static str> {
            if let ["share", mode @ ("on" | "off")] = args.as_slice() {
                if !g.placed || !g.loaded || g.dead || g.spectator() || self.claims.limit == 0 {
                    return Err("Terreno no disponible.");
                }
                let sharing = *mode == "on";
                let group = if sharing {
                    Some(id.ok_or("No perteneces a un clan.")?)
                } else {
                    None
                };
                let mut claims = self.claims.clone();
                claims.share(&g.dimension, g.position.map(|x| x.floor() as i32), u, group)?;
                claims
                    .save(&self.world_root)
                    .map_err(|_| "No se pudo guardar el terreno.")?;
                self.claims = claims;
                return Ok(if sharing {
                    "Tu clan puede usar y construir en este terreno."
                } else {
                    "Acceso del clan retirado."
                }
                .into());
            }
            if let ["invite", name] = args.as_slice() {
                let p = host
                    .hub
                    .guests
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(name))
                    .ok_or("Jugador no conectado.")?;
                self.clans.invite(u, p.uuid)?;
                let clan = &self.clans.groups[&id.unwrap()].name;
                tell(
                    host,
                    p.conn,
                    &format!("Invitación de {clan}. Usa /clan accept {clan} en 120 s."),
                );
                self.travel_menu(host, p.conn, false, "Invitación de clan recibida.");
                return Ok("Invitación enviada.".into());
            }
            let mut next = self.clans.clone();
            let msg = match args.as_slice() {
                ["create", name] => {
                    next.create(u, &g.name, name)?;
                    "Clan creado."
                }
                [op @ ("accept" | "deny"), name] => {
                    next.answer(u, &g.name, name, *op == "accept")?;
                    if *op == "accept" {
                        "Entraste al clan."
                    } else {
                        "Invitación rechazada."
                    }
                }
                ["leave"] => {
                    next.manage(u, "leave", "")?;
                    "Saliste del clan."
                }
                [
                    op @ ("kick" | "promote" | "demote" | "transfer" | "disband"),
                    name,
                ] => {
                    next.manage(u, op, name)?;
                    "Clan actualizado."
                }
                [op @ ("ally" | "unally"), name] => next.ally(u, name, *op == "unally")?,
                ["banner"] => {
                    if self.clans.rank(u) != 3 {
                        return Err("Solo el líder elige el emblema.");
                    }
                    let item = g
                        .inventory
                        .get(g.selected)
                        .and_then(Option::as_ref)
                        .ok_or("Sostén un estandarte en la mano principal.")?;
                    let color = item
                        .item
                        .strip_prefix("minecraft:")
                        .and_then(|s| s.strip_suffix("_banner"))
                        .ok_or("Sostén un estandarte en la mano principal.")?;
                    let mut emblem = color.to_owned();
                    if let Some(data) = item.data() {
                        for layer in data.banner_patterns.iter().take(6) {
                            let pat = layer
                                .pattern
                                .id()
                                .unwrap_or("custom")
                                .trim_start_matches("minecraft:");
                            let suffix = format!(" · {} {}", layer.color, pat);
                            if emblem.len() + suffix.len() > 150 {
                                break;
                            }
                            emblem.push_str(&suffix);
                        }
                    }
                    next.groups.get_mut(&id.unwrap()).unwrap().banner = Some(emblem);
                    "Estandarte adoptado."
                }
                _ => {
                    return Err(
                        "Usa /clan info, create, invite, accept, deny, leave, kick, promote, demote, transfer, disband, banner, share, ally o unally.",
                    );
                }
            };
            next.save(&self.world_root)
                .map_err(|_| "Error al guardar el clan. No se aplicó el cambio.")?;
            self.clans = next;
            Ok(msg.into())
        };
        let result = apply().unwrap_or_else(str::to_owned);
        tell(host, c, &result);
        self.travel_menu(host, c, false, &result);
        true
    }
}
