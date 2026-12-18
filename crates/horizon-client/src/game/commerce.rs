use super::{Game, lan::LanHost, travel::tell};
use horizon_client::lan::{
    commerce::{Deal, Offer, Result, User, balance, exchange, price},
    guest::Guest,
};
use horizon_friends::travel::{Listing, Shop, TradeView};
use std::{collections::HashMap, time::Instant};
struct Sale {
    owner: User,
    item: Offer,
    price: u32,
    id: u64,
}
#[derive(Default)]
pub(super) struct Market {
    pub enabled: bool,
    next: u64,
    sales: Vec<Sale>,
    deals: Vec<Deal>,
    page: HashMap<User, usize>,
    requests: HashMap<User, Instant>,
    last: Option<Instant>,
}
fn who(g: &Guest) -> User {
    User(g.conn, g.uuid)
}
fn online(host: &LanHost, u: User) -> Option<&Guest> {
    host.hub.guest(u.0).filter(|g| {
        g.uuid == u.1
            && g.placed
            && g.loaded
            && !g.dead
            && g.health > 0.0
            && !g.creative()
            && !g.spectator()
    })
}
fn ready(host: &LanHost, u: User) -> Result<&Guest> {
    let g = online(host, u)
        .ok_or("Ambos jugadores deben estar conectados y en supervivencia o aventura.")?;
    if g.carried.is_some() || !super::lan_actions::guest_open_windows(host, u.0).is_empty() {
        return Err("Cierra los contenedores y deja el cursor vacío.");
    }
    Ok(g)
}
fn target(host: &LanHost, me: User, name: &str) -> Result<User> {
    host.hub
        .guests
        .iter()
        .find(|g| g.uuid != me.1 && g.name.eq_ignore_ascii_case(name))
        .map(who)
        .ok_or("Elige a otro jugador conectado.")
}
fn commit(
    host: &mut LanHost,
    a: User,
    b: User,
    first: &Offer,
    second: Option<&Offer>,
) -> Result<()> {
    if a.1 == b.1 || a.0 == b.0 {
        return Err("Los participantes deben ser distintos.");
    }
    ready(host, a)?;
    ready(host, b)?;
    let guests = &mut host.hub.guests;
    let i = guests
        .iter()
        .position(|g| who(g) == a)
        .ok_or("Jugador desconectado.")?;
    let j = guests
        .iter()
        .position(|g| who(g) == b)
        .ok_or("Jugador desconectado.")?;
    let [one, two] = guests
        .get_disjoint_mut([i, j])
        .map_err(|_| "Participantes inválidos.")?;
    exchange(&mut one.inventory, &mut two.inventory, first, second)?;
    host.hub.send_inventory(i);
    host.hub.send_inventory(j);
    Ok(())
}
impl Market {
    fn serial(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
    fn deal(&self, u: User) -> Option<usize> {
        self.deals.iter().position(|d| d.users.contains(&u))
    }
    fn selling(&self, u: User) -> bool {
        self.sales.iter().any(|s| s.owner == u)
    }
    fn prune(&mut self, host: &LanHost) {
        self.sales
            .retain(|s| online(host, s.owner).is_some_and(|g| s.item.available(&g.inventory)));
        self.deals.retain(|d|{
 let valid=d.start.elapsed().as_secs()<120&&d.users.iter().enumerate().all(|(i,u)|online(host,*u).is_some_and(|g|d.offers[i].as_ref().is_none_or(|o|o.available(&g.inventory))));
 if !valid{for u in d.users{if online(host,u).is_some(){tell(host,u.0,"Intercambio cancelado por cambio de inventario, desconexión o tiempo agotado.")}}}
 valid
 });
        self.page.retain(|u, _| online(host, *u).is_some());
        self.requests.retain(|_, t| t.elapsed().as_secs() < 15);
    }
    pub fn tick(&mut self, host: &LanHost) {
        if self.enabled && self.last.is_none_or(|t| t.elapsed().as_millis() >= 500) {
            self.last = Some(Instant::now());
            self.prune(host)
        }
    }
    pub fn view(&self, host: &LanHost, g: &Guest) -> Option<Shop> {
        if !self.enabled {
            return None;
        }
        let me = who(g);
        let mut v = Shop {
            balance: balance(&g.inventory),
            selling: self.selling(me),
            ..Default::default()
        };
        if let Some(i) = self.deal(me) {
            let d = &self.deals[i];
            let j = d.side(me).ok()?;
            let other = host.hub.guest(d.users[1 - j].0)?;
            v.deal = Some(TradeView {
                revision: d.revision,
                name: other.name.clone(),
                mine: d.offers[j].as_ref().map(Offer::description),
                theirs: d.offers[1 - j].as_ref().map(Offer::description),
                confirmed: d.confirmed[j],
                accepted: d.confirmed[1 - j],
            });
        }
        if !self.sales.is_empty() {
            let i = self.page.get(&me).copied().unwrap_or_default() % self.sales.len();
            let s = &self.sales[i];
            if let Some(p) = online(host, s.owner) {
                v.sale = Some(Listing {
                    id: s.id,
                    owner: p.name.clone(),
                    mine: s.owner == me,
                    price: s.price,
                    item: s.item.description(),
                    page: i + 1,
                    total: self.sales.len(),
                });
            }
        }
        Some(v)
    }
    fn run(
        &mut self,
        host: &mut LanHost,
        me: User,
        args: &[&str],
        notify: &mut Option<User>,
    ) -> Result<String> {
        let g = ready(host, me)?;
        let name = g.name.clone();
        let reply = match args {
            ["balance"] => return Ok(format!("Saldo: {} esmeraldas.", balance(&g.inventory))),
            ["pay", user, amount] => {
                let to = target(host, me, user)?;
                let n = price(amount)?;
                commit(host, me, to, &Offer::Money(n), None)?;
                tell(host, to.0, &format!("{name} te entregó {n} esmeraldas."));
                *notify = Some(to);
                "Pago realizado."
            }
            ["sell", amount] => {
                if self.deal(me).is_some() || self.selling(me) {
                    return Err("Cancela primero el intercambio o el anuncio anterior.");
                }
                let item = Offer::held(&g.inventory, g.selected)?;
                let n = price(amount)?;
                if matches!(&item,Offer::Stack(_,s) if &*s.item=="minecraft:emerald") {
                    return Err("Las esmeraldas son la moneda del mercado.");
                }
                let id = self.serial();
                self.page.insert(me, self.sales.len());
                self.sales.push(Sale {
                    owner: me,
                    item,
                    price: n,
                    id,
                });
                return Ok(format!("Anuncio #{id} publicado por {n} esmeraldas."));
            }
            ["unsell"] => {
                self.sales.retain(|s| s.owner != me);
                "Anuncio retirado."
            }
            ["market"] | ["market", "next"] | ["market", "prev"] => {
                let len = self.sales.len();
                if len == 0 {
                    return Ok("No hay anuncios.".into());
                }
                let i = self.page.entry(me).or_default();
                *i =
                    (*i + match args.get(1) {
                        Some(&"next") => 1,
                        Some(&"prev") => len - 1,
                        _ => 0,
                    }) % len;
                let s = &self.sales[*i];
                return Ok(format!(
                    "#{} · {} · {} esmeraldas",
                    s.id,
                    s.item.description(),
                    s.price
                ));
            }
            ["buy", id] => {
                let i = self
                    .sales
                    .iter()
                    .position(|s| Some(s.id) == id.parse().ok())
                    .ok_or("El anuncio ya no está disponible.")?;
                let sale = &self.sales[i];
                let seller = sale.owner;
                commit(
                    host,
                    seller,
                    me,
                    &sale.item,
                    Some(&Offer::Money(sale.price)),
                )?;
                tell(
                    host,
                    seller.0,
                    &format!("{name} compró tu anuncio por {} esmeraldas.", sale.price),
                );
                *notify = Some(seller);
                self.sales.remove(i);
                "Compra completada."
            }
            ["trade", user] => {
                let other = target(host, me, user)?;
                ready(host, other)?;
                if [me, other]
                    .iter()
                    .any(|u| self.deal(*u).is_some() || self.selling(*u))
                {
                    return Err("Un participante ya tiene un intercambio o anuncio.");
                }
                if self.requests.contains_key(&me) {
                    return Err("Espera 15 s entre solicitudes.");
                }
                self.requests.insert(me, Instant::now());
                let rev = self.serial();
                self.deals.push(Deal::new([me, other], rev));
                tell(
                    host,
                    other.0,
                    &format!("{name} propone un intercambio. Usa /offer o /canceltrade."),
                );
                *notify = Some(other);
                "Intercambio iniciado. Tienen 120 s para confirmar."
            }
            ["offer"] | ["offer", _] | ["confirm", _] | ["canceltrade"] | ["trade"] => {
                let i = self.deal(me).ok_or("No hay intercambio activo.")?;
                let side = self.deals[i].side(me)?;
                let other = self.deals[i].users[1 - side];
                *notify = Some(other);
                match args {
                    ["trade"] => {
                        let d = &self.deals[i];
                        return Ok(format!(
                            "#{} · Tú: {} · Recibes: {}",
                            d.revision,
                            d.offers[side]
                                .as_ref()
                                .map(Offer::description)
                                .unwrap_or_default(),
                            d.offers[1 - side]
                                .as_ref()
                                .map(Offer::description)
                                .unwrap_or_default()
                        ));
                    }
                    ["canceltrade"] => {
                        self.deals.remove(i);
                        tell(host, other.0, "Intercambio cancelado.");
                        "Intercambio cancelado."
                    }
                    ["confirm", rev] => {
                        let revision = rev.parse().map_err(|_| "Usa /confirm número.")?;
                        ready(host, other)?;
                        if !self.deals[i].confirm(me, revision)? {
                            tell(host, other.0, "Tu compañero confirmó su oferta.");
                            "Esperando la otra confirmación."
                        } else {
                            let d = self.deals.remove(i);
                            commit(
                                host,
                                d.users[0],
                                d.users[1],
                                d.offers[0].as_ref().unwrap(),
                                d.offers[1].as_ref(),
                            )
                            .inspect_err(|e| tell(host, other.0, e))?;
                            tell(host, other.0, "Intercambio completado.");
                            "Intercambio completado."
                        }
                    }
                    _ => {
                        let offer = if let Some(n) = args.get(1) {
                            Offer::Money(price(n)?)
                        } else {
                            Offer::held(&g.inventory, g.selected)?
                        };
                        if !offer.available(&g.inventory) {
                            return Err("Saldo insuficiente.");
                        }
                        let rev = self.serial();
                        self.deals[i].update(me, offer, rev)?;
                        tell(
                            host,
                            other.0,
                            &format!("Oferta modificada. Revisa /trade antes de confirmar #{rev}."),
                        );
                        return Ok(format!("Oferta #{rev} actualizada. Revisa ambas partes."));
                    }
                }
            }
            _ => {
                return Err(
                    "Usa /balance, /pay jugador cantidad, /sell precio, /market, /buy número o /trade jugador.",
                );
            }
        };
        Ok(reply.into())
    }
}
impl Game<'_> {
    pub(super) fn commerce_command(&mut self, host: &mut LanHost, c: u32, line: &str) -> bool {
        let args = line
            .trim_start_matches('/')
            .split_whitespace()
            .collect::<Vec<_>>();
        if !self.market.enabled
            || !matches!(
                args.first().copied(),
                Some(
                    "balance"
                        | "pay"
                        | "sell"
                        | "unsell"
                        | "market"
                        | "buy"
                        | "trade"
                        | "canceltrade"
                        | "confirm"
                        | "offer"
                )
            )
        {
            return false;
        }
        if !super::admin::permit(host, c, self.policy.permissions.economy) {
            return true;
        }
        let Some(me) = host.hub.guest(c).map(who) else {
            return true;
        };
        self.market.prune(host);
        let mut notify = None;
        let reply = self
            .market
            .run(host, me, &args, &mut notify)
            .unwrap_or_else(str::to_owned);
        self.market.prune(host);
        tell(host, c, &reply);
        self.travel_menu(host, c, false, &reply.chars().take(155).collect::<String>());
        if let Some(u) = notify {
            self.travel_menu(host, u.0, false, "");
        }
        true
    }
}
