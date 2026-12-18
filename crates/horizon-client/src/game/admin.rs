use super::{Game, lan::LanHost, travel::tell};
use horizon_friends::governance::{allowed, can_kick};

pub(super) fn permit(host: &LanHost, c: u32, minimum: u8) -> bool {
    if host
        .hub
        .guest(c)
        .is_some_and(|g| allowed(g.permission, minimum))
    {
        return true;
    }
    tell(host, c, "No tienes permiso para usar este comando.");
    false
}

impl Game<'_> {
    pub(super) fn admin_command(&mut self, host: &mut LanHost, c: u32, line: &str) -> bool {
        let mut words = line.trim_start_matches('/').split_whitespace();
        if words.next() != Some("mp") {
            return false;
        }
        let Some(actor) = host.hub.guest(c) else {
            return true;
        };
        let level = actor.permission;
        let args = words.collect::<Vec<_>>();
        let p = &self.policy.permissions;
        let rule = self.ui.rules.int("players_sleeping_percentage");
        let reply = match args.as_slice() {
            [] | ["status"] => format!(
                "Tu nivel es {level}. Descanso al {} %. Mínimos para hogares {}, viajes {}, terrenos {}, tumbas {}, clanes {} y comercio {}.",
                self.policy.percentage(rule),
                p.homes,
                p.teleport,
                p.claims,
                p.graves,
                p.clans,
                p.economy
            ),
            _ if level < 3 => "Administración requiere nivel 3.".into(),
            ["sleep", value] => {
                let override_value = match *value {
                    "reset" => None,
                    raw => match raw.parse::<u8>() {
                        Ok(n @ 1..=100) => Some(n),
                        _ => {
                            tell(host, c, "Usa /mp sleep 1-100 o /mp sleep reset.");
                            return true;
                        }
                    },
                };
                self.policy.sleep.percentage = override_value;
                self.sleep_seen = (-1, -1);
                format!(
                    "Descanso al {} % durante esta sesión.",
                    self.policy.percentage(rule)
                )
            }
            [action @ ("inspect" | "kick"), name] => {
                match host
                    .hub
                    .guests
                    .iter()
                    .find(|g| g.placed && g.name.eq_ignore_ascii_case(name))
                {
                    None => "Jugador no encontrado.".into(),
                    Some(g) if *action == "inspect" => {
                        format!("{} tiene nivel {}.", g.name, g.permission)
                    }
                    Some(g) if can_kick(level, g.permission) => {
                        let target = g.conn;
                        let name = g.name.clone();
                        host.hub.kick(
                            target,
                            horizon_protocol::text::literal("Expulsado por administración."),
                        );
                        format!("Se expulsó a {name}.")
                    }
                    _ => "Solo puedes expulsar a jugadores de nivel inferior.".into(),
                }
            }
            _ => "Usa /mp status, /mp inspect Alex, /mp kick Alex o /mp sleep 50.".into(),
        };
        tell(host, c, &reply);
        true
    }
}
