//! Card data: facts from data/oracle.json, behaviour from data/cards.json (see docs in README, "Mapping a card").
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

pub type CardId = u16;
pub const LAND: u8 = 1;
pub const CREATURE: u8 = 2;
pub const ARTIFACT: u8 = 4;
pub const ENCHANTMENT: u8 = 8;
pub const INSTANT: u8 = 16;
pub const SORCERY: u8 = 32;
pub const PERMANENT: u8 = LAND | CREATURE | ARTIFACT | ENCHANTMENT;

macro_rules! keywords { ($($n:ident $s:literal $i:expr),* $(,)?) => {
    $(pub const $n: u32 = 1 << $i;)*
    pub fn keyword(s: &str) -> Option<u32> { match s { $($s => Some($n),)* _ => None } }
}}
keywords! {
    FLYING "flying" 0, REACH "reach" 1, HASTE "haste" 2, VIGILANCE "vigilance" 3, TRAMPLE "trample" 4,
    DEATHTOUCH "deathtouch" 5, LIFELINK "lifelink" 6, FIRST "first_strike" 7, DOUBLE "double_strike" 8,
    MENACE "menace" 9, HEXPROOF "hexproof" 10, INDESTRUCTIBLE "indestructible" 11, CANT_BLOCK "cant_block" 12,
    UNBLOCKABLE "unblockable" 13, FLASH "flash" 14, MYRIAD "myriad" 15, DETHRONE "dethrone" 16,
    CHANGELING "changeling" 17, UNCOUNTERABLE "uncounterable" 18, CANT_ATTACK "cant_attack" 19,
}

/// Subtypes that some filter mentions get a bit (interned while the mapping is parsed).
static SUBS: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn sub_bit(s: &str) -> u128 {
    let mut v = SUBS.lock().unwrap();
    let i = v.iter().position(|x| x == s).unwrap_or_else(|| {
        v.push(s.to_string());
        v.len() - 1
    });
    assert!(i < 128, "more than 128 subtypes in filters");
    1 << i
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Cost {
    pub c: [u8; 5], // W U B R G
    pub g: u8,
    pub x: u8,
}
pub const COLORS: [char; 5] = ['W', 'U', 'B', 'R', 'G'];
impl TryFrom<String> for Cost {
    type Error = String;
    fn try_from(s: String) -> Result<Cost, String> {
        let mut r = Cost::default();
        for t in s.split(['{', '}']).filter(|t| !t.is_empty()) {
            if t == "X" {
                r.x += 1
            } else if let Some(i) = COLORS.iter().position(|c| t.len() == 1 && t.starts_with(*c)) {
                r.c[i] += 1
            } else {
                r.g += t.parse::<u8>().map_err(|_| format!("mana symbol {t} in {s}"))?
            }
        }
        Ok(r)
    }
}
impl Cost {
    pub fn mv(&self) -> i32 {
        self.g as i32 + self.c.iter().map(|&x| x as i32).sum::<i32>()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Who {
    #[default]
    Any,
    You,
    Opp,
}
#[derive(Clone, Debug, Default)]
pub struct F {
    pub types: u8,
    pub not_types: u8,
    pub sub: u128,
    pub not_sub: u128,
    pub kw: u32,
    pub not_kw: u32,
    pub who: Who,
    pub other: bool,
    pub token: Option<bool>,
    pub tapped: Option<bool>,
    pub attacking: bool,
    pub commander: bool,
    pub tribe: bool,
    pub counters: bool,
    pub colors: u8,
    pub colorless: bool,
    pub pow: (i32, i32),
    pub tough: (i32, i32),
    pub mv: (i32, i32),
}
/// "dragon you other nontoken", "creature power>=4", alternatives with " | ".
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(try_from = "String")]
pub struct Filter(pub Vec<F>);
impl TryFrom<String> for Filter {
    type Error = String;
    fn try_from(s: String) -> Result<Filter, String> {
        s.split('|').map(parse_f).collect::<Result<_, _>>().map(Filter)
    }
}
fn type_bit(s: &str) -> Option<u8> {
    Some(match s {
        "land" => LAND, "creature" => CREATURE, "artifact" => ARTIFACT, "enchantment" => ENCHANTMENT,
        "instant" => INSTANT, "sorcery" => SORCERY, _ => return None,
    })
}
fn color_bit(s: &str) -> Option<u8> {
    ["white", "blue", "black", "red", "green"].iter().position(|c| *c == s).map(|i| 1 << i)
}
fn parse_f(s: &str) -> Result<F, String> {
    let mut f = F { pow: (-99, 99), tough: (-99, 99), mv: (-99, 99), ..F::default() };
    for t in s.split_whitespace() {
        let non = t.strip_prefix("non");
        if let Some(b) = type_bit(t) { f.types |= b; continue }
        if let Some(b) = keyword(t) { f.kw |= b; continue }
        if let Some(b) = color_bit(t) { f.colors |= b; continue }
        if let Some(b) = non.and_then(type_bit) { f.not_types |= b; continue }
        if let Some(b) = non.and_then(keyword) { f.not_kw |= b; continue }
        match t {
            "any" | "permanent" => {}
            "you" => f.who = Who::You,
            "opp" => f.who = Who::Opp,
            "other" => f.other = true,
            "token" => f.token = Some(true),
            "nontoken" => f.token = Some(false),
            "tapped" => f.tapped = Some(true),
            "untapped" => f.tapped = Some(false),
            "attacking" => f.attacking = true,
            "commander" => f.commander = true,
            "tribe" => f.tribe = true,
            "counters" => f.counters = true,
            "colorless" => f.colorless = true,
            _ => {
                let cmp = |k: &str| -> Option<Result<(i32, i32), String>> {
                    let r = t.strip_prefix(k)?;
                    let n = |x: &str| x.parse::<i32>().map_err(|_| format!("number in {t}"));
                    Some(if let Some(x) = r.strip_prefix(">=") { n(x).map(|n| (n, 99)) }
                         else if let Some(x) = r.strip_prefix("<=") { n(x).map(|n| (-99, n)) }
                         else { Err(format!("comparison {t}")) })
                };
                if let Some(r) = cmp("power") { f.pow = r?; continue }
                if let Some(r) = cmp("toughness") { f.tough = r?; continue }
                if let Some(r) = cmp("mv") { f.mv = r?; continue }
                // subtypes are capitalised, so a misspelt word is an error and not a silent subtype
                if let Some(x) = t.strip_prefix("non-") { f.not_sub |= sub_bit(x); continue }
                if t.chars().next().unwrap().is_uppercase() { f.sub |= sub_bit(t); continue }
                return Err(format!("unknown filter word '{t}' in '{s}'"));
            }
        }
    }
    Ok(f)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "serde_json::Value")]
pub enum Num {
    Lit(i32),
    X,
    Count(Filter),
    GyCount(Filter),
    MaxPower,
    ItPower,
    ItTough,
    SrcPower,
    OppTappedLands,
    Life,
    Hand,
    AttackPower,
    Half(Box<Num>),
}
impl Default for Num {
    fn default() -> Self {
        Num::Lit(1)
    }
}
fn parse_num(s: &str) -> Result<Num, String> {
    let s = s.trim();
    if let Ok(n) = s.parse() { return Ok(Num::Lit(n)) }
    if let Some(r) = s.strip_prefix("half ") { return Ok(Num::Half(Box::new(parse_num(r)?))) }
    if let Some(r) = s.strip_prefix("gy#") { return Ok(Num::GyCount(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix('#') { return Ok(Num::Count(r.to_string().try_into()?)) }
    Ok(match s {
        "x" => Num::X, "maxpower" => Num::MaxPower, "it.power" => Num::ItPower, "it.toughness" => Num::ItTough,
        "src.power" => Num::SrcPower, "opp_tapped_lands" => Num::OppTappedLands, "life" => Num::Life,
        "hand" => Num::Hand, "attack_power" => Num::AttackPower,
        _ => return Err(format!("unknown number '{s}'")),
    })
}
impl TryFrom<serde_json::Value> for Num {
    type Error = String;
    fn try_from(v: serde_json::Value) -> Result<Num, String> {
        match v {
            serde_json::Value::Number(n) => Ok(Num::Lit(n.as_i64().ok_or("integer")? as i32)),
            serde_json::Value::String(s) => parse_num(&s),
            _ => Err("number or string expected".into()),
        }
    }
}

/// "#Dragon you >= 3", "life >= 47", or a named state.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub enum Cond {
    Ge(Num, i32),
    Le(Num, i32),
    Monarch,
    Commander,
    Celebration,
    Behold(Filter),
    MostLife,
    FirstAttack,
    OppDamaged(i32),
}
impl TryFrom<String> for Cond {
    type Error = String;
    fn try_from(s: String) -> Result<Cond, String> {
        let int = |x: &str| x.trim().parse::<i32>().map_err(|_| format!("number in '{s}'"));
        if let Some(r) = s.strip_prefix("behold ") { return Ok(Cond::Behold(r.to_string().try_into()?)) }
        if let Some(r) = s.strip_prefix("opp_damaged ") { return Ok(Cond::OppDamaged(int(r)?)) }
        if let Some((l, r)) = s.split_once(" >= ") { return Ok(Cond::Ge(parse_num(l)?, int(r)?)) }
        if let Some((l, r)) = s.split_once(" <= ") { return Ok(Cond::Le(parse_num(l)?, int(r)?)) }
        Ok(match s.as_str() {
            "monarch" => Cond::Monarch, "commander" => Cond::Commander, "celebration" => Cond::Celebration,
            "most_life" => Cond::MostLife, "first_attack" => Cond::FirstAttack,
            _ => return Err(format!("unknown condition '{s}'")),
        })
    }
}

/// What an effect applies to. A bare filter is a target that the pilot picks.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub enum Sel {
    AnyTarget,
    Src,
    It,
    Opps,
    Players,
    You,
    ThatPlayer,
    Each(Filter),
    Target(Filter),
    /// a creature the attacked player controls
    Defending(Filter),
}
impl Default for Sel {
    fn default() -> Self {
        Sel::Src
    }
}
impl TryFrom<String> for Sel {
    type Error = String;
    fn try_from(s: String) -> Result<Sel, String> {
        if let Some(r) = s.strip_prefix("each ") { return Ok(Sel::Each(r.to_string().try_into()?)) }
        if let Some(r) = s.strip_prefix("defending ") { return Ok(Sel::Defending(r.to_string().try_into()?)) }
        Ok(match s.as_str() {
            "any_target" => Sel::AnyTarget, "self" => Sel::Src, "it" => Sel::It, "opps" => Sel::Opps,
            "players" => Sel::Players, "you" => Sel::You, "that_player" => Sel::ThatPlayer,
            _ => Sel::Target(s.try_into()?),
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Kw(pub u32);
impl<'de> Deserialize<'de> for Kw {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let mut k = 0;
        for w in s.split_whitespace() {
            k |= keyword(w).ok_or_else(|| serde::de::Error::custom(format!("unknown keyword '{w}'")))?;
        }
        Ok(Kw(k))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Destroy,
    Exile,
    Bounce,
    /// Chaos Warp: shuffled in, then the top card enters if it is a permanent
    Warp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Until {
    Eot,
    NextTurn,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Fx {
    Damage { n: Num, to: Sel },
    Remove { how: How, to: Sel },
    Draw { #[serde(default)] n: Num, #[serde(default = "you")] who: Sel },
    /// discard up to `discard`, then draw `draw` (only if a card was discarded)
    Rummage { discard: i32, draw: i32 },
    /// discard any number, draw that many
    Wheel,
    Token { name: String, #[serde(default)] n: Num, #[serde(default)] tapped: bool },
    Counters { #[serde(default)] n: Num, #[serde(default)] to: Sel },
    /// a charge / gold / page counter on the source
    Charge { #[serde(default)] n: Num },
    Pump { #[serde(default = "zero")] p: Num, #[serde(default = "zero")] t: Num, #[serde(default)] kw: Kw,
           #[serde(default)] to: Sel },
    /// the source becomes this until end of turn (base P/T optional)
    Become { pt: Option<[i32; 2]>, sub: String, #[serde(default)] kw: Kw },
    Life { n: Num, #[serde(default = "you")] who: Sel },
    /// exile the top n cards, playable `until`; `burn`: damage to each opponent per card left at the end step
    Impulse { #[serde(default)] n: Num, until: Until, #[serde(default)] burn: i32 },
    /// untap attackers, another combat after this one
    ExtraCombat,
    /// look at the top n, one matching card to hand
    Dig { n: i32, f: Filter },
    Regrow { f: Filter },
    RegrowSelf,
    Monarch,
    /// exile until a nonland card: cast it free if its mana value <= max, else to hand; `discover`: only stop at
    /// mana value <= max, and make tapped Treasures for the difference
    FreeCast { max: i32, #[serde(default)] discover: bool },
    AddMana { n: Num, c: char },
    /// a creature card from hand onto the battlefield, tapped and attacking the same player
    CheatAttacking { f: Filter },
    Hideaway { n: i32 },
    PlayHidden,
    /// Chandra's Ignition
    Ignite,
    /// pay any amount of red, that much damage to any target
    PayRedDamage,
    Choose { of: Vec<Vec<Fx>> },
    Counter { f: Filter },
}
fn you() -> Sel {
    Sel::You
}
fn zero() -> Num {
    Num::Lit(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ev {
    Enter,
    EnterSelf,
    Die,
    DieSelf,
    Attack,
    AttackSelf,
    /// this creature dealt combat damage to a player
    HitSelf,
    /// one or more matching creatures dealt combat damage to one player
    HitAny,
    Cast,
    Upkeep,
    Targeted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    #[default]
    Battlefield,
    Graveyard,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trig {
    pub on: Ev,
    #[serde(default)]
    pub f: Filter,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub pay: Option<Cost>,
    #[serde(default)]
    pub zone: Zone,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Act {
    pub cost: Cost,
    pub tap: bool,
    pub sac: bool,
    pub life: i32,
    pub charge: i32,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    /// only worth using after blocks (firebreathing)
    pub combat: bool,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ManaAb {
    pub n: i32,
    /// "R", "C" or "any"
    pub c: String,
    pub only: Option<Filter>,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub sac: bool,
    /// a matching spell paid with this enters with haste
    pub haste: Option<Filter>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Static {
    /// None: the card itself
    pub f: Option<Filter>,
    pub p: i32,
    pub t: i32,
    pub kw: Kw,
    pub base: Option<[i32; 2]>,
    pub sub: String,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub zone: Zone,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FNum {
    pub f: Filter,
    pub n: i32,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equip {
    pub cost: Cost,
    #[serde(default)]
    pub p: i32,
    #[serde(default)]
    pub t: i32,
    #[serde(default)]
    pub kw: Kw,
}

/// One entry of data/cards.json.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rules {
    /// what differs from the real card; empty: exact as far as the engine's rules go
    pub note: String,
    /// the card does nothing here
    pub blank: bool,
    pub kw: Kw,
    pub spell: Vec<Fx>,
    pub trig: Vec<Trig>,
    pub act: Vec<Act>,
    pub mana: Vec<ManaAb>,
    pub stat: Vec<Static>,
    /// matching spells you cast cost less
    pub less: Option<FNum>,
    /// this spell costs that much less
    pub less_self: Option<Num>,
    /// matching permanents enter with extra +1/+1 counters
    pub enter_with: Option<FNum>,
    /// +1/+1 counters this enters with
    pub counters: Option<Num>,
    pub tapped: bool,
    pub discard_cost: i32,
    pub equip: Option<Equip>,
    pub cycle: Option<Cost>,
    pub chapters: Vec<Vec<Fx>>,
    /// matching spells may be cast from the top of the library (and gain haste)
    pub cast_top: Option<Filter>,
    pub keep_red: bool,
    pub copy_eot: bool,
    /// the pilot's value of having it on the battlefield, on top of its P/T and mana (default: from its abilities)
    pub value: Option<f32>,
}

pub struct Card {
    pub name: String,
    pub cost: Cost,
    pub mv: i32,
    pub types: u8,
    pub subs: u128,
    pub colors: u8,
    pub legendary: bool,
    pub token: bool,
    pub p: i32,
    pub t: i32,
    pub kw: u32,
    pub r: Rules,
    pub trig_mask: u32,
    pub gy: bool,
    pub engine: f32,
}
#[derive(Deserialize)]
struct Oracle {
    #[serde(default)]
    cost: String,
    #[serde(rename = "type")]
    ty: String,
    power: Option<String>,
    toughness: Option<String>,
    #[serde(default)]
    text: String,
}
#[derive(Deserialize)]
struct TokenDef {
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    pt: [i32; 2],
    #[serde(default)]
    colors: String,
    #[serde(flatten)]
    r: serde_json::Map<String, serde_json::Value>,
}
#[derive(Deserialize)]
struct Mapping {
    tokens: BTreeMap<String, TokenDef>,
    cards: BTreeMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
struct DeckFile {
    commander: String,
    #[serde(default)]
    tribe: String,
    cards: BTreeMap<String, u32>,
}
pub struct Deck {
    pub slug: String,
    pub commander: CardId,
    pub tribe: u128,
    pub colors: u8,
    pub cards: Vec<CardId>,
}
pub struct Db {
    pub cards: Vec<Card>,
    pub index: HashMap<String, CardId>,
    pub decks: Vec<Deck>,
    pub treasure: CardId,
    pub unmapped: Vec<String>,
}

/// Keyword-only lines of the oracle text ("Flying, haste"), so the mapping needn't repeat them.
fn text_keywords(text: &str) -> u32 {
    let mut out = 0;
    for line in text.lines() {
        let line = line.split(" (").next().unwrap().trim();
        let ks: Vec<_> = line.split(", ").map(|w| keyword(&w.to_lowercase().replace(' ', "_"))).collect();
        if ks.iter().all(|k| k.is_some()) {
            out |= ks.into_iter().flatten().fold(0, |a, b| a | b);
        }
    }
    out
}

impl Db {
    pub fn load(root: &str, slugs: &[String]) -> Result<Db, String> {
        let read = |p: String| std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"));
        let oracle: HashMap<String, Oracle> =
            serde_json::from_str(&read(format!("{root}/data/oracle.json"))?).map_err(|e| e.to_string())?;
        let map: Mapping =
            serde_json::from_str(&read(format!("{root}/data/cards.json"))?).map_err(|e| format!("cards.json: {e}"))?;
        let mut files = vec![];
        for s in slugs {
            let d: DeckFile = serde_json::from_str(&read(format!("{root}/data/decks/{s}.json"))?)
                .map_err(|e| format!("{s}: {e}"))?;
            files.push((s.clone(), d));
        }
        // parse every rule first: filters intern the subtypes that matter
        let mut rules: HashMap<String, Rules> = HashMap::new();
        for (n, v) in &map.cards {
            rules.insert(n.clone(), serde_json::from_value(v.clone()).map_err(|e| format!("{n}: {e}"))?);
        }
        let mut db = Db { cards: vec![], index: HashMap::new(), decks: vec![], treasure: 0, unmapped: vec![] };
        for (n, t) in &map.tokens {
            let r: Rules = serde_json::from_value(serde_json::Value::Object(t.r.clone())).map_err(|e| format!("{n}: {e}"))?;
            let colors = COLORS.iter().enumerate().filter(|(_, c)| t.colors.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
            db.add(n, Cost::default(), &t.ty, t.pt[0], t.pt[1], colors, 0, r, true);
        }
        for (slug, d) in &files {
            for name in d.cards.keys().chain([&d.commander]) {
                if db.index.contains_key(name) {
                    continue;
                }
                let o = oracle.get(name).ok_or(format!("{name}: not in oracle.json"))?;
                let cost: Cost = o.cost.clone().try_into()?;
                let pt = |s: &Option<String>| s.as_deref().and_then(|x| x.parse().ok()).unwrap_or(0);
                let vanilla = o.text.is_empty() || o.ty.starts_with("Basic Land");
                let mut r = rules.get(name).cloned();
                if r.is_none() && !vanilla {
                    db.unmapped.push(format!("{slug}: {name}"));
                }
                if o.ty.starts_with("Basic Land") {
                    let c = o.text.split("Add {").nth(1).and_then(|x| x.chars().next()).ok_or("basic land")?;
                    r = Some(Rules { mana: vec![ManaAb { n: 1, c: c.to_string(), ..Default::default() }], ..Default::default() });
                }
                let colors = (0..5).filter(|&i| cost.c[i] > 0).fold(0, |a, i| a | 1 << i);
                db.add(name, cost, &o.ty, pt(&o.power), pt(&o.toughness), colors, text_keywords(&o.text),
                       r.unwrap_or_default(), false);
            }
        }
        db.treasure = *db.index.get("Treasure").ok_or("no Treasure token")?;
        for c in &db.cards {
            let mut fxs: Vec<&Vec<Fx>> = vec![&c.r.spell];
            fxs.extend(c.r.trig.iter().map(|t| &t.fx));
            fxs.extend(c.r.act.iter().map(|t| &t.fx));
            fxs.extend(c.r.chapters.iter());
            check_tokens(&db, &c.name, fxs)?;
        }
        for (slug, d) in files {
            let mut cards = vec![];
            for (n, k) in &d.cards {
                cards.extend(std::iter::repeat(db.index[n]).take(*k as usize));
            }
            let commander = db.index[&d.commander];
            let colors = db.cards[commander as usize].colors;
            db.decks.push(Deck { slug, commander, colors, cards, tribe: if d.tribe.is_empty() { 0 } else { sub_bit(&d.tribe) } });
        }
        Ok(db)
    }
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, name: &str, cost: Cost, ty: &str, p: i32, t: i32, colors: u8, kw: u32, r: Rules, token: bool) {
        let (left, right) = ty.split_once(" — ").unwrap_or((ty, ""));
        let types = left.split(' ').filter_map(|w| type_bit(&w.to_lowercase())).fold(0, |a, b| a | b);
        let mut subs = 0;
        let known = SUBS.lock().unwrap().clone();
        for w in right.split(' ') {
            if let Some(i) = known.iter().position(|x| x == w) { subs |= 1u128 << i }
        }
        let kw = kw | r.kw.0;
        if kw & CHANGELING != 0 { subs = u128::MAX }
        let trig_mask = r.trig.iter().filter(|t| t.zone == Zone::Battlefield).fold(0, |a, t| a | 1 << t.on as u32);
        let gy = r.trig.iter().any(|t| t.zone == Zone::Graveyard) || r.stat.iter().any(|s| s.zone == Zone::Graveyard);
        let mut e = 0.0;
        for t in &r.trig {
            e += match t.on {
                Ev::EnterSelf => 0.0,
                Ev::DieSelf | Ev::Targeted => 0.7,
                Ev::Upkeep => 3.0,
                Ev::AttackSelf | Ev::HitSelf => 1.5,
                _ => 2.0,
            }
        }
        e += r.act.iter().filter(|a| !a.sac && !a.combat).count() as f32;
        if let Some(l) = &r.less { e += 1.5 * l.n as f32 }
        if r.enter_with.is_some() || r.cast_top.is_some() { e += 1.5 }
        // an anthem pays for what isn't on the battlefield yet
        e += r.stat.iter().filter(|s| s.f.is_some() && s.zone == Zone::Battlefield).count() as f32 * 2.0;
        if r.equip.is_some() { e += 1.0 }
        let engine = r.value.unwrap_or(e);
        self.index.insert(name.to_string(), self.cards.len() as CardId);
        self.cards.push(Card { name: name.to_string(), mv: cost.mv(), cost, types, subs, colors, p, t, kw, trig_mask, gy, engine,
                               legendary: left.contains("Legendary"), token, r });
    }
}
fn check_tokens(db: &Db, card: &str, fxs: Vec<&Vec<Fx>>) -> Result<(), String> {
    for fx in fxs.into_iter().flatten() {
        match fx {
            Fx::Token { name, .. } if !db.index.contains_key(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Choose { of } => check_tokens(db, card, of.iter().collect())?,
            _ => {}
        }
    }
    Ok(())
}
