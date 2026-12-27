//! Shops for coins: an NPC's stock, to buy, sell and buy back, and the Coin Shop that is open
//! everywhere. Coins are the game's own; nothing here costs real money.
use super::bag::{self, Dyes, Figure, icon, note, thousands, with};
use crate::{
    classic::window as old,
    feature::{Entry, Feature, Game},
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    input::Disc,
    ui::{FAINT, ROW, Ui},
};
use freerealms_net::{
    Event, text,
    wire::{
        Op,
        items::{Definition, Items},
        market,
        shop::{self, EVERYWHERE, Merchant, Row},
    },
};
use glam::Vec2;
use std::collections::{BTreeMap, HashSet};

const MAIN: &str = "main";
/// `ui_coin_icon_big`.
const PURSE: i32 = 952;
const TABS: [&str; 3] = ["Buy", "Sell", "Buy back"];
/// (R) The server keeps ten sales to buy back.
const SALES: usize = 10;
/// (R) One order at most; the server has its own limit for each item.
const MOST: u32 = 99;

/// A colour to choose.
const CELL: f32 = 46.0;

/// How long an answer may take.
const PATIENCE_S: f32 = 5.0;

/// (R) After an answer the button rests this long, or a double tap would buy twice.
pub(super) const REST_S: f32 = 0.8;

const WANTS: [Op; Items::WANTS.len() + 7] = with([
    market::STORE,
    shop::STOCK,
    shop::RECEIPT,
    shop::BOUGHT_BACK,
    shop::COIN_SHOP[0],
    shop::COIN_SHOP[1],
    shop::CATEGORIES,
]);

struct Sale {
    transaction: u32,
    item: i32,
    count: u32,
    price: u32,
}

/// What a shop shows: an item, and whether this player may buy it.
struct Goods {
    item: i32,
    can_buy: bool,
    /// The colours it comes in, a palette of [`Dyes`].
    palette: u32,
}

#[derive(Default)]
pub struct Shop {
    items: Items,
    /// The open shop, `None` for the Coin Shop.
    merchant: Option<Merchant>,
    stock: Vec<Goods>,
    fixed: Vec<Row>,
    changing: Vec<Row>,
    names: BTreeMap<u32, i32>,
    /// The Coin Shop's categories that have something, by name and with the first thing in them, the one shown, and whether the player
    /// chose it. Until then it is the first.
    aisles: Vec<(u32, String, i32)>,
    aisle: usize,
    picked: bool,
    asked: HashSet<i32>,
    /// What is sold for Station Cash. The Coin Shop's lists still name it, but take no coins for it.
    not_for_coins: HashSet<i32>,
    /// What the server has refused to sell to anybody.
    refused: HashSet<i32>,
    /// The item table that the shelves were made with.
    arranged: u64,
    tab: usize,
    /// An item when buying, a bag entry when selling.
    chosen: Option<i32>,
    count: u32,
    /// The colour to buy it in, 0 for its own.
    tint: i32,
    dyes: Dyes,
    figure: Figure,
    /// What the shop has refused to sell in another colour than its own.
    plain: HashSet<i32>,
    /// An order is on its way: how long the answer may still take.
    waiting: f32,
    /// No answer came. Nothing is sold again until the server has answered something later, for by
    /// then the coins and the bag show whether the order went through.
    checking: bool,
    /// How long the buttons still rest after an answer.
    rest: f32,
    sales: Vec<Sale>,
    news: Option<(String, bool)>,
}

impl Shop {
    fn start(&mut self, merchant: Option<Merchant>) {
        (self.merchant, self.tab, self.chosen, self.count) = (merchant, 0, None, 1);
        (self.tint, self.news) = (0, None);
        self.plain.clear();
    }

    fn at(&self) -> Merchant {
        self.merchant.unwrap_or(EVERYWHERE)
    }

    /// The Coin Shop's shelves, after its lists came or the player chose another.
    fn arrange(&mut self) {
        // The changing list has the last word on an item that is in both.
        let changing: HashSet<i32> = self.changing.iter().map(|row| row.item).collect();
        // What the server does not describe does not exist there, and what costs Station Cash is not
        // sold for coins: it would refuse both.
        let sold = |row: &&Row| {
            let known = self.items.definitions.contains_key(&row.item);
            let fits = !self.items.lacks_model(row.item);
            row.shown && known && fits && !self.not_for_coins.contains(&row.item) && !self.refused.contains(&row.item)
        };
        let all = self.changing.iter().chain(self.fixed.iter().filter(|row| !changing.contains(&row.item)));
        let rows: Vec<&Row> = all.filter(sold).collect();
        let mut shown = BTreeMap::new();
        for row in &rows {
            shown.entry(row.category).or_insert(row.item);
        }
        let name = |id: &u32| self.names.get(id).and_then(|name| text(*name)).unwrap_or_else(|| "Other things".into());
        let mut aisles: Vec<_> = shown.iter().map(|(id, first)| (*id, name(id), *first)).collect();
        aisles.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
        // The same shelf stays chosen while others come in around it.
        let before = self.aisles.get(self.aisle).filter(|_| self.picked).map(|(id, ..)| *id);
        self.aisle = aisles.iter().position(|(id, ..)| Some(*id) == before).unwrap_or(0);
        let aisle = aisles.get(self.aisle).map(|(id, ..)| *id);
        let mine = rows.iter().filter(|row| Some(row.category) == aisle);
        let stock = mine.map(|row| Goods { item: row.item, can_buy: row.can_buy, palette: row.palette }).collect();
        (self.aisles, self.stock, self.arranged) = (aisles, stock, self.items.version);
    }

    /// Ask what the things in the Coin Shop are, one page in a frame.
    fn ask_ahead(&mut self, game: &Game) {
        let unknown = |item: &i32| !self.items.definitions.contains_key(item) && !self.asked.contains(item);
        let shown = self.changing.iter().chain(&self.fixed).filter(|row| row.shown).map(|row| row.item);
        let ids: Vec<i32> = shown.filter(unknown).take(shop::MAX_ASKED).collect();
        if !ids.is_empty() {
            game.send(&shop::describe(&ids));
            self.asked.extend(ids);
        }
    }

    fn answered(&mut self) {
        (self.waiting, self.checking, self.rest) = (0.0, false, REST_S);
    }

    /// Whether another order may be given.
    fn free(&self) -> bool {
        self.waiting <= 0.0 && self.rest <= 0.0
    }

    fn goods(&mut self, ui: &mut Ui, body: Rect) {
        let key = format!("shop.buy.{}", self.aisle);
        if self.stock.is_empty() {
            return ui.empty(body, &Icon::Image(PURSE), "There's nothing to buy here right now.");
        }
        ui.list(&key, body, self.stock.len(), ROW, |ui, i, place| {
            let goods = &self.stock[i];
            let what = self.items.definitions.get(&goods.item);
            let price = what.map_or_else(|| "...".into(), |what| thousands(what.price_for(self.items.member)));
            if ui.choice(place, Some(&icon(&self.items, goods.item, 0)), &self.items.name(goods.item), &price, self.chosen == Some(goods.item)) {
                (self.chosen, self.count, self.tint, self.news) = (Some(goods.item), 1, 0, None);
            }
        });
    }

    fn mine(&mut self, ui: &mut Ui, body: Rect) {
        let sells = |id: &i32| self.items.what(*id).is_some_and(|what| what.sells());
        let stacks = self.items.stacks.values().rev().filter(|stack| stack.at_hand() > 0);
        let ids: Vec<i32> = stacks.map(|stack| stack.id).filter(sells).collect();
        if ids.is_empty() {
            return ui.empty(body, &Icon::Image(PURSE), "You don't have anything to sell.");
        }
        ui.list("shop.sell", body, ids.len(), ROW, |ui, i, place| {
            let Some(stack) = self.items.stacks.get(&ids[i]) else { return };
            let count = stack.at_hand();
            let name = self.items.name(stack.item);
            let name = if count > 1 { format!("{name} x{count}") } else { name };
            let worth = self.items.what(stack.id).map_or(0, |what| what.worth);
            if ui.choice(place, Some(&icon(&self.items, stack.item, stack.tint)), &name, &thousands(worth), self.chosen == Some(ids[i])) {
                (self.chosen, self.count, self.news) = (Some(ids[i]), 1, None);
            }
        });
    }

    fn sold(&mut self, game: &mut Game, ui: &mut Ui, body: Rect) {
        if self.sales.is_empty() {
            return ui.empty(body, &Icon::Image(PURSE), "You can buy back items you've sold here.");
        }
        let mut wanted = None;
        ui.list("shop.back", body, self.sales.len(), ROW, |ui, i, place| {
            let sale = &self.sales[self.sales.len() - 1 - i];
            let name = format!("{} x{}", self.items.name(sale.item), sale.count);
            let cost = thousands(sale.price.saturating_mul(sale.count));
            if ui.item(place, Some(&icon(&self.items, sale.item, 0)), &name, &cost) {
                wanted = Some((sale.transaction, sale.price.saturating_mul(sale.count)));
            }
        });
        if let Some((transaction, cost)) = wanted.filter(|_| self.free()) {
            if cost > self.items.coins {
                self.news = Some(("You don't have enough coins.".into(), false));
            } else {
                game.send(&shop::buy_back(transaction));
                self.waiting = PATIENCE_S;
            }
        }
    }

    /// The chosen thing: what it is, how many, and the button that trades it.
    fn order(&mut self, game: &mut Game, ui: &mut Ui, card: &old::Stall, id: i32) {
        let selling = self.tab == 1;
        let item = if selling { self.items.stacks.get(&id).map(|stack| stack.item) } else { Some(id) };
        let Some(what) = item.and_then(|item| self.items.definitions.get(&item)).cloned() else {
            return ui.empty(card.upper, &Icon::Image(PURSE), "Checking with the shop...");
        };
        let tint = if selling { self.items.stacks.get(&id).map_or(0, |stack| stack.tint) } else { self.tint };
        ui.icon(card.slot.shrink(card.slot.size().x * 0.08), &Icon::item(what.icon, tint, what.icon_tint));
        let each = if selling { what.worth } else { what.price_for(self.items.member) };
        let most = if selling {
            self.items.stacks.get(&id).map_or(0, |stack| stack.at_hand())
        } else if what.max_stack == 1 || what.slot != 0 {
            1
        } else {
            u32::try_from(what.max_stack).ok().filter(|most| *most > 0).unwrap_or(MOST).min(MOST)
        };
        self.count = self.count.min(most).max(1);
        let total = each.saturating_mul(self.count);
        let listed = self.stock.iter().any(|goods| goods.item == what.id && goods.can_buy);
        let poor = !selling && total > self.items.coins;
        let stack = self.items.stacks.get(&id).filter(|_| selling);
        // Why the server would refuse, the truest reason first.
        let why = if let Some(stack) = stack {
            if let Some(job) = self.items.worn_by(stack.id) {
                Some(format!("You're wearing this as {}. Take it off to sell it.", text(job.name).unwrap_or_default()))
            } else {
                stack.rented_until.map(|_| "You can't sell rented items.".into())
            }
        } else if !listed {
            let why = self.items.cannot_wear(what.id).filter(|_| what.slot != 0);
            Some(why.unwrap_or_else(|| "You can't buy this right now.".into()))
        } else {
            None
        };
        // The price under the coin on the card's corner.
        let side = card.ball.size().y;
        let price = Rect { min: Vec2::new(card.ball.min.x, card.ball.max.y - side * 0.48), ..card.ball };
        old::plainly(ui, |ui| ui.line(price, Face::Bold, 14.0, crate::classic::speech::INK, &thousands(each), 0.5));
        let mut foot = card.lower;
        let trade = foot.bottom(ROW);
        let on = most > 0 && why.is_none() && !poor && self.free();
        let verb = if selling { "Sell" } else { "Buy" };
        let label = format!("{verb} for {}", thousands(total));
        if old::green(ui, trade, &label, on) {
            let count = self.count;
            game.send(&if selling { shop::sell(self.at(), id, count) } else { shop::buy(self.at(), id, self.tint, count) });
            (self.waiting, self.news) = (PATIENCE_S, None);
        }
        if most > 1 {
            let mut row = foot.bottom(ROW);
            const NUMBER: f32 = 32.0;
            let mut steps = vec![("-", -1), ("+", 1), ("+10", 10)];
            if selling {
                steps.push(("All", i64::from(most)));
            }
            // A small phone has room for three that a finger hits.
            if row.size().x < NUMBER + ROW * steps.len() as f32 {
                steps.retain(|(label, _)| !selling || *label != "+10");
            }
            let wide = ((row.size().x - NUMBER) / steps.len() as f32).min(56.0);
            for (i, (label, step)) in steps.into_iter().enumerate() {
                let times = ui.repeating(row.left(wide), label);
                self.count = (i64::from(self.count) + step * i64::from(times)).min(i64::from(most)).max(1) as u32;
                if i == 0 {
                    ui.line(row.left(NUMBER), Face::Bold, 15.0, WHITE, &self.count.to_string(), 0.5);
                }
            }
        }
        let mut body = card.upper.shrink(5.0);
        let name = self.items.name(what.id);
        for line in ui.hud.wrap(Face::Title, 15.5, &name, body.size().x).iter().take(2) {
            ui.line(body.top(18.0), Face::Title, 15.5, bag::rarity(&what), line, 0.5);
        }
        body.top(2.0);
        // What stops the player comes before what the thing is.
        let short = (poor && listed).then(|| format!("You need {} more coins.", thousands(total - self.items.coins)));
        let warn = self.items.cannot_wear(what.id).filter(|_| !selling && what.slot != 0);
        let mut lines: Vec<_> = why.or(short).or(warn).map(|why| (GOLD, why)).into_iter().collect();
        lines.extend(bag::facts(&what).map(|facts| (WHITE, facts)));
        let owned = self.items.owned(what.id);
        if owned > 0 && !selling {
            lines.push((WHITE, format!("You have {owned}.")));
        }
        if !selling {
            self.colors(game, ui, &mut body, foot.max.y, &what);
        }
        lines.extend(text(what.description).map(|words| (FAINT, words)));
        let wide = body.size().x - 8.0;
        let high = lines.iter().map(|(_, line)| ui.measure(wide, line) + 3.0).sum();
        ui.soft = old::DEEP;
        ui.scroll("shop.words", body, high, |ui, mut content| {
            for (color, line) in &lines {
                let high = ui.measure(wide, line) + 3.0;
                ui.paragraph(content.top(high), *color, line);
            }
        });
    }

    /// The colours it can be bought in, with its own as the first. They take the place of the
    /// description where there is no room for both, and then all of it down to `low`.
    fn colors(&mut self, game: &Game, ui: &mut Ui, body: &mut Rect, low: f32, what: &Definition) {
        let palette = self.stock.iter().find(|goods| goods.item == what.id).map_or(0, |goods| goods.palette);
        if !what.tintable || self.plain.contains(&what.id) {
            return;
        }
        let mut tints = vec![0];
        tints.extend(self.dyes.of(game, palette).iter().filter(|tint| **tint != what.icon_tint));
        if tints.len() == 1 {
            return;
        }
        ui.text(body.top(18.0), FAINT, "Pick a color");
        let across = (body.size().x / CELL).floor().max(1.0);
        let high = (tints.len() as f32 / across).ceil() * CELL;
        let both = body.size().y > high + 60.0;
        let mut place = body.top(if both { high } else { body.size().y });
        if !both {
            place.max.y = low.min(place.min.y + high).max(place.max.y) - 4.0;
        }
        ui.grid("shop.colors", place, tints.len(), Vec2::splat(CELL), |ui, i, cell| {
            let tint = tints[i];
            let label = if i == 0 { "Original color".into() } else { format!("Color {i}") };
            if ui.tile(cell, None, 0, self.tint == tint, &label) {
                self.tint = tint;
            }
            let color = self.dyes.color(if tint == 0 { what.icon_tint } else { tint });
            let disc = Disc { center: cell.center(), radius: 15.0 };
            ui.hud.disc(disc, color.unwrap_or(WHITE), 0.0);
            ui.hud.disc(disc, [1.0, 1.0, 1.0, 0.6], 1.5);
        });
    }

}

impl Feature for Shop {
    fn name(&self) -> &'static str {
        "shop"
    }

    fn wants(&self) -> &'static [Op] {
        &WANTS
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        if self.items.read(packet) {
            return;
        }
        if let Some((merchant, offers)) = shop::stock(packet) {
            self.start(Some(merchant));
            let offers = offers.iter().filter(|offer| !self.items.lacks_model(offer.item));
            let goods = offers.map(|o| Goods { item: o.item, can_buy: o.can_buy, palette: o.palette });
            self.stock = goods.collect();
            game.open(MAIN);
        } else if let Some(receipt) = shop::receipt(packet) {
            self.answered();
            let name = self.items.name(receipt.item);
            let total = thousands(receipt.price.saturating_mul(receipt.count));
            if receipt.wrong_color() {
                self.plain.insert(receipt.item);
                self.tint = 0;
            }
            self.news = Some(match (receipt.refusal(), receipt.sold) {
                _ if receipt.wrong_color() => ("This only comes in its original color.".into(), false),
                (Some(why), _) => (why.into(), false),
                (None, true) => (format!("Sold: {name} for {total} coins."), true),
                (None, false) => (format!("Bought: {name} for {total} coins."), true),
            });
            if self.merchant.is_none() && receipt.never() {
                self.refused.insert(receipt.item);
                self.chosen = None;
                self.arrange();
            }
            if receipt.sold && receipt.refusal().is_none() {
                let (transaction, item, count, price) = (receipt.transaction, receipt.item, receipt.count, receipt.price);
                self.sales.push(Sale { transaction, item, count, price });
                if self.sales.len() > SALES {
                    self.sales.remove(0);
                }
            }
        } else if let Some((transaction, refusal)) = shop::bought_back(packet) {
            self.answered();
            if refusal.is_none() {
                self.sales.retain(|sale| sale.transaction != transaction);
            }
            self.news = Some((refusal.unwrap_or("Bought back.").into(), refusal.is_none()));
        } else if let Some((fixed, changing)) = shop::coin_shop_lists(packet) {
            self.fixed = fixed.unwrap_or(std::mem::take(&mut self.fixed));
            self.changing = changing;
            if self.checking {
                self.answered();
                let news = "The shop didn't respond. Check your coins and bag before you try again.";
                self.news = Some((news.into(), false));
            }
            if self.merchant.is_none() {
                self.arrange();
            }
        } else if let Some(names) = shop::categories(packet) {
            self.names = names.into_iter().collect();
        } else if let Some(goods) = market::store(packet) {
            // A bundle of one thing has that thing's number.
            self.not_for_coins = goods.iter().filter_map(|one| i32::try_from(one.id).ok()).collect();
            if self.merchant.is_none() {
                self.arrange();
            }
        }
    }

    fn event(&mut self, game: &mut Game, event: &Event) {
        self.figure.hear(game, event);
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn update(&mut self, game: &mut Game) {
        self.rest = (self.rest - game.dt).max(0.0);
        if self.waiting > 0.0 {
            self.waiting -= game.dt;
            if self.waiting <= 0.0 {
                self.news = Some(("The shop isn't responding. Checking your coins and bag...".into(), false));
                // The server answers in turn, so what this order changed arrives before the list.
                game.send(&shop::ask_list());
                (self.waiting, self.checking) = (PATIENCE_S, true);
            }
        }
    }

    fn menu(&self) -> Option<Entry> {
        Some(Entry { label: "Coin Shop", icon: Icon::Image(PURSE), screen: "coins" })
    }

    fn screen(&mut self, game: &mut Game, screen: &'static str, ui: &mut Ui) {
        if screen == "coins" {
            // The menu's button: the shop itself is one screen, whoever keeps it.
            self.start(None);
            self.arrange();
            game.send(&shop::ask_list());
            if self.not_for_coins.is_empty() {
                game.send(&market::ask());
            }
            game.close("coins");
            return game.open(MAIN);
        }
        let npc = self.merchant.and_then(|merchant| game.person(merchant.guid)).map(|person| person.actor.name.clone());
        let title = npc.unwrap_or_else(|| if self.merchant.is_some() { "Shop".into() } else { "Coin Shop".into() });
        let buys = self.merchant.is_none() || self.tab == 0;
        let worn = self.chosen.filter(|_| buys).and_then(|id| self.items.definitions.get(&id));
        let fits = |what: &&Definition| what.fits(self.items.gender) && !self.items.lacks_model(what.id);
        let worn = worn.filter(fits).filter(|what| what.worn_look(0).is_some()).cloned();
        self.figure.try_on(game, worn.as_ref().map(|what| (what, self.tint)));
        ui.cover(Rect { min: Vec2::ZERO, max: ui.screen.size });
        let (frame, free) = old::place(ui, worn.is_some());
        if worn.is_some() {
            self.figure.show(game, ui, free);
        } else {
            game.unshoot();
        }
        let (mut body, card, closed) = old::stall(ui, frame, &title, &thousands(self.items.coins));
        if closed {
            game.close(MAIN);
        }
        if self.merchant.is_some() {
            let tab = self.tab;
            ui.tabs(body.top(ROW), &TABS, &mut self.tab);
            if self.tab != tab {
                (self.chosen, self.news) = (None, None);
            }
            body.top(4.0);
        } else {
            // Each shelf has the picture of its first thing.
            let picture = |(_, _, first): &(u32, String, i32)| icon(&self.items, *first, 0);
            let shelves: Vec<_> = self.aisles.iter().map(|aisle| (picture(aisle), aisle.1.as_str())).collect();
            if old::choose(ui, &mut body, "shop.aisles", &shelves, worn.is_some(), &mut self.aisle) {
                (self.picked, self.chosen) = (true, None);
                self.arrange();
            }
        }
        if let Some((news, good)) = &self.news {
            note(ui, &mut body, if *good { [0.6, 1.0, 0.6, 1.0] } else { GOLD }, news);
        }
        if self.merchant.is_none() {
            self.ask_ahead(game);
            if self.arranged != self.items.version {
                self.arrange();
            }
        }
        match self.chosen.filter(|_| self.tab < 2) {
            Some(id) => self.order(game, ui, &card, id),
            // The server takes things back only while a shopkeeper's own shop is open.
            None if self.merchant.is_none() => {
                ui.empty(card.upper, &Icon::Image(PURSE), "To sell items, visit a shopkeeper in the world.");
            }
            None => ui.empty(card.upper, &Icon::Image(PURSE), "Choose something."),
        }
        let body = old::sheet(ui, body, "Name", "Price");
        match self.tab {
            0 => self.goods(ui, body),
            1 => self.mine(ui, body),
            _ => self.sold(game, ui, body),
        }
        if self.tab == 1 && self.chosen.is_some_and(|id| !self.items.stacks.contains_key(&id)) {
            self.chosen = None;
        }
    }

    fn closed(&mut self, game: &mut Game, screen: &'static str) {
        if screen == MAIN {
            self.figure.put_away(game);
        }
    }
}
