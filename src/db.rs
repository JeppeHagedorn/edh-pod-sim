//! Card data: facts from data/oracle.json, behaviour from data/cards.json (see docs in README, "Mapping a card").
use crate::game::Combo;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::cell::RefCell;

pub type CardId = u16;
pub const LAND: u8 = 1;
pub const CREATURE: u8 = 2;
pub const ARTIFACT: u8 = 4;
pub const ENCHANTMENT: u8 = 8;
pub const INSTANT: u8 = 16;
pub const SORCERY: u8 = 32;
pub const PLANESWALKER: u8 = 64;
pub const BASIC: u8 = 128;
// --- names4 (no planeswalker is basic, and every other basic permanent is a land: src/battles.rs)
pub const BATTLE: u8 = PLANESWALKER | BASIC;
pub const PERMANENT: u8 = LAND | CREATURE | ARTIFACT | ENCHANTMENT | PLANESWALKER;

macro_rules! keywords { ($($n:ident $s:literal $i:expr),* $(,)?) => {
    $(pub const $n: u64 = 1 << $i;)*
    pub fn keyword(s: &str) -> Option<u64> { match s { $($s => Some($n),)* _ => None } }
    pub fn keyword_name(k: u64) -> &'static str { match k { $($n => $s,)* _ => "keyword" } }
    // no two keywords with the same bit
    const _: () = assert!((0u64 $(+ (1u64 << $i))*).count_ones() == 0 $(+ { let _ = $n; 1 })*);
}}
keywords! {
    FLYING "flying" 0, REACH "reach" 1, HASTE "haste" 2, VIGILANCE "vigilance" 3, TRAMPLE "trample" 4,
    DEATHTOUCH "deathtouch" 5, LIFELINK "lifelink" 6, FIRST "first_strike" 7, DOUBLE "double_strike" 8,
    MENACE "menace" 9, HEXPROOF "hexproof" 10, INDESTRUCTIBLE "indestructible" 11, CANT_BLOCK "cant_block" 12,
    UNBLOCKABLE "unblockable" 13, FLASH "flash" 14, MYRIAD "myriad" 15, DETHRONE "dethrone" 16,
    CHANGELING "changeling" 17, UNCOUNTERABLE "uncounterable" 18, CANT_ATTACK "cant_attack" 19,
    NO_COMBAT_DAMAGE "no_combat_damage" 20, MUST_ATTACK "must_attack" 21,
    // --- giada
    // --- sai
    // --- gisa
    // --- ghalta
    // can't be blocked by power 2 or less / by more than one creature; deals no combat damage
    EVADE_SMALL "evade_small" 28, ONE_BLOCKER "one_blocker" 29, DEALS_NONE "deals_no_combat_damage" 30,
    // --- zaffai
    // --- borg
    // --- satya
    // can't be blocked by coloured creatures, dealt damage by coloured sources, or targeted by opponents
    PROTECTION "protection" 27,
    // --- gornog
    // "Cowards can't block it" / no spell or ability may target it / blocks each combat if able
    SCARES "scares_cowards" 22, SHROUD "shroud" 23, MUST_BLOCK "must_block" 24,
    // --- hermes
    // can't be blocked while the defending player controls an Island / can't be targeted by anyone / needs three blockers
    ISLANDWALK "islandwalk" 25, THREE_BLOCKERS "three_blockers" 26,
    // --- wort
    // can't be blocked except by artifact and/or black creatures
    FEAR "fear" 32,
    // --- sidisi
    // --- brago
    // protection from red
    PRO_RED "protection_from_red" 38,
    // --- hapatra
    // damage to creatures as -1/-1 counters / (until end of turn, made by effects) combat damage to a player: its controller draws, or that player discards
    WITHER "wither" 41, HIT_DRAWS "hit_draws" 42, HIT_DISCARDS "hit_discards" 43,
    // --- alexios
    // can't attack its owner / attacks only alone / can't be blocked while the defending player controls a nonbasic land
    NOT_ITS_OWNER "cant_attack_owner" 46, ALONE "attacks_alone" 47, NONBASICWALK "nonbasic_landwalk" 48,
    // --- lightpaws
    // protection from creatures / shadow / assigns combat damage equal to its toughness / all damage it would deal is prevented
    PRO_CREATURES "protection_from_creatures" 49, SHADOW "shadow" 50, TOUGH_HITS "damage_by_toughness" 51, MUTE "damage_prevented" 52,
    // --- shigeki
    // --- irenicus
    // damage as poison counters and -1/-1 counters / can't be blocked except by Walls / hexproof from activated and triggered abilities
    INFECT "infect" 33, ONLY_WALLS "blocked_only_by_walls" 53, HEXPROOF_ABILITIES "hexproof_from_abilities" 54,
    // --- loki
    // --- magar
    // can't be blocked while the defending player controls a Swamp
    SWAMPWALK "swampwalk" 57,
    // --- xyris
    // all creatures able to block it do so
    LURE "lure" 59,
    // --- alena
    // at least one creature must block it if able
    LURES "must_be_blocked" 61,
    // --- kastral
    // --- vren
    // the Ring-bearer (made by `refresh`): can't be blocked by creatures with greater power (`too_big`)
    EVADE_BIG "evade_big" 31, BEARER "ring_bearer" 34,
    // --- xyris and ivy
    // can't be blocked while the defending player controls a land of that type / may assign its combat damage as though it weren't blocked
    PLAINSWALK "plainswalk" 35, MOUNTAINWALK "mountainwalk" 37, FORESTWALK "forestwalk" 39, PASSES "passes_blockers" 40,
    // --- sephiroth
    // (made by `refresh`) equipped, enchanted by its controller, or with a counter of any kind on it
    MODIFIED "modified" 36,
    // --- blocks
    // it doesn't untap in its controller's untap step
    CANT_UNTAP "cant_untap" 44,
    // --- staples
    // it has the ability called that (what keeps it from attacking is CANT_ATTACK): `Rules::walls_walk`
    DEFENDER "defender" 45,
    // when it attacks, it is sacrificed at end of combat (that it can't block is CANT_BLOCK)
    DECAYED "decayed" 55,
    // --- names3
    // can't be the target of spells or abilities of opponents that are of exactly one colour
    HEXPROOF_MONO "hexproof_from_monocolored" 56,
    // --- end
}

/// Subtypes that some filter mentions get a bit (interned while the mapping is parsed).
/// any power, toughness or mana value (a loop makes creatures of 100/100 and more)
const ANY: (i32, i32) = (-1_000_000, 1_000_000);
// Each `Db` has its own (`Db::sub_types`), for the decks that are loaded, so the 128 bits don't limit how many cards are mapped.
// While one is built they are here.
thread_local! { static SUBS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) } }
fn sub_bit(s: &str) -> u128 {
    SUBS.with_borrow_mut(|v| {
        let i = v.iter().position(|x| x == s).unwrap_or_else(|| {
            v.push(s.to_string());
            v.len() - 1
        });
        // (one too many: `subs_over` sees it)
        if i < 128 { 1 << i } else { 0 }
    })
}
/// Subtypes that no creature has by being every creature type (205.3).
const NO_CREATURES: &[&str] = &["Attraction", "Blood", "Bobblehead", "Clue", "Contraption", "Equipment", "Food", "Fortification", "Gold", "Incubator", "Infinity", "Junk", "Lander", "Map", "Powerstone", "Spacecraft", "Stone", "Treasure", "Vehicle",
    "Aura", "Background", "Cartouche", "Case", "Class", "Curse", "Plan", "Role", "Room", "Rune", "Saga", "Shard", "Shrine",
    "Cave", "Desert", "Forest", "Gate", "Island", "Lair", "Locus", "Mine", "Mountain", "Plains", "Planet", "Power-Plant", "Sphere", "Swamp", "Tower", "Town", "Urza's",
    "Adventure", "Arcane", "Lesson", "Omen", "Trap"];
/// More types than bits have been asked for.
fn subs_over() -> bool { SUBS.with_borrow(|v| v.len() > 128) }
/// Reads something that the loaded decks can do without. What fails takes no bits.
fn try_subs<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let had = SUBS.with_borrow(|v| v.len());
    let r = f();
    let r = if subs_over() { Err("the loaded decks name too many creature types".into()) } else { r };
    if r.is_err() { SUBS.with_borrow_mut(|v| v.truncate(had)) }
    r
}
/// The token of an amass: Armies are looked for by their type, which no filter need mention.
fn an_army<'d, D: serde::Deserializer<'d>>(d: D) -> Result<String, D::Error> {
    sub_bit("Army");
    <String as serde::Deserialize>::deserialize(d)
}
/// (a type that something enters as has a bit)
fn as_type<'d, D: serde::Deserializer<'d>>(d: D) -> Result<Option<(Filter, String)>, D::Error> {
    let x = <Option<(Filter, String)> as serde::Deserialize>::deserialize(d)?;
    if let Some(x) = &x { sub_bit(&x.1); }
    Ok(x)
}
/// The cards mapped by hand: common.json and one file per deck.
pub fn maps_of(root: &str) -> Result<Vec<(String, String)>, String> {
    let dir = std::fs::read_dir(format!("{root}/data/cards")).map_err(|e| format!("data/cards: {e}"))?;
    let mut paths: Vec<String> = dir.filter_map(|e| Some(e.ok()?.path().to_str()?.to_string())).filter(|p| p.ends_with(".json")).collect();
    paths.sort();
    paths.into_iter().map(|p| std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}")).map(|t| (p, t))).collect()
}

impl Db {
    /// The five basic land types.
    pub fn basics(&self) -> u128 { self.plains | self.island | self.swamp | self.mountain | self.forest }
    /// The bit of a subtype; none for one that nothing asks for.
    pub fn sub_bit(&self, s: &str) -> u128 {
        self.sub_types.iter().position(|x| x == s).map_or(0, |i| 1 << i)
    }
    /// The names of these creature types.
    /// the five basic land types
    pub fn soil_types(&self) -> u128 { self.plains | self.island | self.swamp | self.mountain | self.forest }
    pub fn sub_names(&self, k: u128) -> Vec<String> {
        if k == 0 { return vec![] }
        self.sub_types.iter().enumerate().filter(|x| k >> x.0 & 1 == 1).map(|x| x.1.clone()).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Cost {
    pub c: [u8; 5], // W U B R G
    pub g: u8,
    pub x: u8,
    /// hybrid, Phyrexian and {C} symbols, all alike: what may pay for one (bits as in `Source`; 64: 2 life), how many
    pub h: (u8, u8),
    /// energy ("{E}{E}", "{8E}"); `ex`: and X more ("{XE}")
    pub e: u8,
    pub ex: bool,
    // --- tally
}
pub const COLORS: [char; 5] = ['W', 'U', 'B', 'R', 'G'];
impl TryFrom<String> for Cost {
    type Error = String;
    fn try_from(s: String) -> Result<Cost, String> {
        let mut r = Cost::default();
        for t in s.split(['{', '}']).filter(|t| !t.is_empty()) {
            if t.starts_with("2/") {
                // (two generic mana or one of that colour: `Rules::twobrid`)
                r.g += 2
            } else if t == "X" {
                r.x += 1
            } else if t == "S" {
                // snow mana: any one mana (the only deck with it plays snow basics)
                r.g += 1
            } else if t == "XE" {
                r.ex = true
            } else if let Some(n) = t.strip_suffix('E') {
                r.e += if n.is_empty() { 1 } else { n.parse::<u8>().map_err(|_| format!("energy in {s}"))? }
            } else if let Some(i) = COLORS.iter().position(|c| t.len() == 1 && t.starts_with(*c)) {
                r.c[i] += 1
            } else if let Ok(n) = t.parse::<u8>() {
                r.g += n
            } else {
                let bit = |w: &str| Some(match w { "C" => 32, "P" => 64, _ => 1 << COLORS.iter().position(|c| w.len() == 1 && w.starts_with(*c))? });
                let m = t.split('/').map(bit).try_fold(0u8, |a, b| b.map(|b| a | b)).ok_or(format!("mana symbol {t} in {s}"))?;
                // --- named (kinds that share a colour: all of it in that one; `Rules::hybrids` knows the others)
                if r.h.1 > 0 && r.h.0 != m && (r.h.0 & m & 31).count_ones() == 1 { r.c[(r.h.0 & m).trailing_zeros() as usize] += r.h.1 + 1; r.h = (0, 0); continue }
                if r.h.1 > 0 && r.h.0 != m { return Err(format!("two kinds of hybrid mana in {s}")) }
                r.h = (m, r.h.1 + 1);
            }
        }
        Ok(r)
    }
}
impl Cost {
    pub fn mv(&self) -> i32 {
        self.g as i32 + self.c.iter().map(|&x| x as i32).sum::<i32>() + self.h.1 as i32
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
    pub kw: u64,
    pub not_kw: u64,
    pub who: Who,
    pub other: bool,
    pub token: Option<bool>,
    pub tapped: Option<bool>,
    pub attacking: bool,
    /// attacked this turn
    pub attacked: bool,
    pub commander: bool,
    pub tribe: bool,
    pub counters: bool,
    pub colors: u8,
    pub colorless: bool,
    pub colored: bool,
    /// what the source is attached to
    pub bearer: bool,
    /// the source itself
    pub this: bool,
    pub pow: (i32, i32),
    pub tough: (i32, i32),
    pub mv: (i32, i32),
    /// cast from hand / {X} in its mana cost
    pub from_hand: bool,
    pub has_x: bool,
    pub snow: bool,
    /// attacking or blocking
    pub fighting: bool,
    pub legendary: Option<bool>,
    /// "mv<=x": the X of the spell that searches (Search and Tutor only)
    pub mv_x: bool,
    /// with a -1/-1 counter on it
    pub waned: bool,
    pub multi: bool,
    // --- kastral
    /// blocking / attacking you or a planeswalker of yours (what asks)
    pub blocking: bool,
    pub at_you: bool,
    /// worth aiming something bad at (`Game::unwanted`): whom it works for counts, not who controls it. For a person it says nothing: it may aim at anything
    pub foe: bool,
    /// its own, as far as the pilot is concerned; a person may help anybody
    pub ours: bool,
    // --- vren
    /// it entered this turn / its mana value is at most the number of cards in its controller's graveyard
    pub fresh: bool,
    pub drowns: bool,
    /// it shares a colour with a legendary creature you control
    pub kin: bool,
    /// asks for nothing but types, subtypes, whose it is and "other" (`Game::fits_at`)
    pub plain: bool,
    // --- blocks
    /// what few filters ask for
    pub more: Option<Box<More>>,
    // --- axonil
    /// has a colour of its controller's commander (what a Heraldic Banner names)
    pub led_color: bool,
    // --- sets
}
/// What few filters ask for (each alternative of such a filter is checked by itself).
/// How long a card may be played from exile: this turn, until the end of your next turn, for as long as it lies there.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Span2 { Turn, NextTurn, Ever }
/// More words of filters (src/named5.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fifth { Suspected, OnBearer, KinBearer, UnderBearer, Milled, InPlay, Devoid, Bitten, Freerunning }
/// More words of filters (src/late.rs).
#[derive(Clone, Debug, PartialEq)]
pub enum Late {
    /// "recent": a card in a graveyard that was put there from the battlefield this turn
    Recent,
    /// "unblocked" (once blocks are declared) / "unattacking", "unblocking", "nonsnow"
    Unblocked, Unattacking, Unblocking, NonSnow,
    /// "renowned", "monstrous"
    Renowned, Monstrous,
    /// "mightiest": no creature on the battlefield has greater power
    Mightiest,
    /// "kin_it" / "kin_src": it shares a creature type with "it" of the effect / with what asks
    KinIt, KinSrc,
    /// "flashback", "adventure", "basic_type": a card with that / a land with a basic land type
    Flashback, Adventure, BasicType,
    /// "wounded_by_src" / "wounded_by_bearer": it was dealt damage this turn by what asks / by what that is attached to
    WoundedBySrc, WoundedByBearer,
    /// "blocks_src" / "blocks_it", "blocked_by_src": who blocks whom, once blocks are declared
    BlocksSrc, BlocksIt, BlockedBySrc,
    /// "sum<=5": power and toughness together
    Sum(i32),
    /// "aura_yours" / "aura_other": an Aura that you control / another one than what asks is on it
    AuraYours, AuraOther,
    /// "crewed_src": it crewed what asks this turn
    CrewedSrc,
    /// "of_marked": whoever the source enchants controls it / "at_marked": it attacks that player / "owned_by_marked"
    OfMarked,
    AtMarked,
    OwnMarked,
    /// "unworn": what asks isn't attached to it
    Unworn,
    /// "at_player": it attacks a player, no planeswalker
    AtPlayer,
    /// "saddled": until end of turn, by creatures that were tapped for it
    Saddled,
}
#[derive(Clone, Debug, Default)]
pub struct More {
    /// "nonblack": it has none of these colours
    pub not_colors: u8,
    /// "named:Sol~Ring"
    pub named: String,
    /// "equipped", "unequipped", "enchanted", "unenchanted": has it an Equipment, an Aura on it?
    pub equipped: Option<bool>,
    pub enchanted: Option<bool>,
    /// "grown": a +1/+1 counter on it
    pub grown: bool,
    /// "from:graveyard": the spell was cast from there
    pub whence: Option<crate::game::Place>,
    /// "elsewhere": the spell wasn't cast from hand
    pub elsewhere: bool,
    /// "odd", "even" mana value
    pub parity: Option<i32>,
    /// "strange": it shares no colour with what asks
    pub strange: bool,
    /// "facedown"
    pub facedown: bool,
    /// "theirs": "that player" of the effect controls it / "notit": it isn't what the effect calls "it"
    pub theirs: bool,
    pub notit: bool,
    /// "basepower>=1", "basetoughness<=1"
    pub base: Option<[(i32, i32); 2]>,
    /// "beside:{land~Forest}": its controller controls one of these
    pub beside: Option<Filter>,
    /// "at_that" / "at_opp": it attacks "that player" of the effect / an opponent of who asks. "cast", "uncast": was it cast? "noncommander"
    pub at_that: bool,
    pub at_opp: bool,
    pub cast: Option<bool>,
    pub common: bool,
    // --- sets
    /// "moved" / "unmoved": is it among what the last `Fx::Track` moved?
    pub moved: Option<bool>,
    /// "unmarked": no counter of any kind on it / "ungrown": no +1/+1 counter / "marked" or "laden": any counter
    pub unmarked: bool,
    pub ungrown: bool,
    pub marked: bool,
    /// "yours": you own it / "borrowed": its controller doesn't own it / "foreign": you don't own it
    pub yours: bool,
    pub foreign: bool,
    /// "on_src": attached to the source / "worn:{creature}": attached to one of these / "loose": attached to nothing
    pub on_src: bool,
    pub worn: Option<Filter>,
    /// "makes_mana": it has a mana ability / "taps": an activated ability with {T} in its cost
    pub makes_mana: bool,
    pub taps: bool,
    /// "stout": toughness greater than power / "swollen" or "bigger": power greater than its base power / "toxic"
    pub stout: bool,
    pub swollen: bool,
    pub toxic: bool,
    /// "mono": exactly one colour / "hurt": it was dealt damage this turn / "settled": it didn't enter this turn / "calm": it hasn't attacked this turn
    pub mono: bool,
    pub hurt: bool,
    pub settled: bool,
    pub calm: bool,
    /// "historic" / "unhistoric"
    pub historic: Option<bool>,
    // --- moves
    /// "picked" / "unpicked": is it among what `Fx::Elect` chose?
    pub picked: Option<bool>,
    /// "strongest", "weakest", "dearest": no creature that its controller has is stronger (weaker) / no permanent of the kinds that are asked for has a greater mana value
    pub strongest: bool,
    pub weakest: bool,
    pub dearest: bool,
    /// "goaded" / "namesake": it has the name of what the effect calls "it"
    pub goaded: bool,
    pub namesake: bool,
    // --- staples
    /// (--- named) "paired": it is what asks, or paired with it, as long as those two are
    pub paired: bool,
    /// "cheap": its mana cost is {0} or {1}
    pub cheap: bool,
    // --- names3
    /// "akin": it shares a creature type with a creature you control / "imprinted": a card type with a card exiled with what asks
    pub akin: bool,
    /// "borrowed": who controls it doesn't own it
    pub borrowed: bool,
    pub imprinted: bool,
    /// "unplayed": a land that enters without being played / "this_cast": a spell, or a permanent that was cast this turn
    pub unplayed: bool,
    pub this_cast: bool,
    // --- named3
    /// "stung_you": it has dealt combat damage to you this turn / "singular": no other permanent of its controller has its name / "unnamed:Tiamat" / "sunk": a card
    /// that was put into that graveyard this turn
    pub stung: bool,
    pub singular: bool,
    pub unnamed: String,
    pub sunk: bool,
    // --- named5
    /// "suspected" / "on_bearer": attached to what the source is attached to / "kin_bearer": another permanent that shares a creature type with that one / "under_bearer": what the source is attached to
    /// is attached to it / "milled": a card that was put into that graveyard from a library this turn / "in_play": a permanent, no spell and no card / "devoid"
    pub fifth: Vec<Fifth>,
    // --- names4
    /// "bicolored" / "nonbicolored": it has exactly two colours, or any other number
    pub two_hues: Option<bool>,
    /// "twofaced": a double-faced card / "transformed": a permanent with its other face up
    pub two_faces: bool,
    pub transformed: bool,
    /// "power<={#Goblin~you}": power (0), toughness (1), mana value (2) or the number of +1/+1 counters (3) is at most (or at least) a number that varies
    pub by: Vec<(u8, bool, Num)>,
    // --- tally
    /// "mark:slime": so many counters of this kind on it at least ("mark:slime>=2") and at most ("mark:slime<=0")
    pub tallied: Vec<(Counted, i32, i32)>,
    /// "hued": it has the colour chosen for what asks
    pub hued: bool,
    /// (--- late) see `Late`
    pub late: Vec<Late>,
    /// "does:trigger"... (only for `Rules::fed`: `Db::does`)
    pub does: Vec<String>,
}
/// "dragon you other nontoken", "creature power>=4", alternatives with " | ".
impl F {
    /// Whether a permanent matches doesn't depend on power, toughness or keywords, nor on which permanent asks (but for "other").
    pub fn sums(&self) -> bool {
        !self.this && !self.bearer && self.kw == 0 && self.not_kw == 0 && self.pow == ANY && self.tough == ANY
    }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(try_from = "String")]
pub struct Filter(pub Vec<F>);
impl TryFrom<String> for Filter {
    type Error = String;
    fn try_from(s: String) -> Result<Filter, String> {
        // (a bar inside braces belongs to the number there)
        let (mut out, mut rest) = (vec![], &s[..]);
        while let Some((a, b)) = split_at(rest, "|") { out.push(parse_f(a)?); rest = b }
        out.push(parse_f(rest)?);
        Ok(Filter(out))
    }
}
impl Filter {
    /// The same, whoever controls it.
    pub fn anyones(&self) -> Filter { Filter(self.0.iter().map(|f| F { who: Who::Any, foe: false, ours: false, ..f.clone() }).collect()) }
    /// It says nothing about whose it is.
    pub fn wide(&self) -> bool { self.0.iter().all(|f| f.who == Who::Any) }
    /// With the X of "mv<=x" filled in.
    pub fn at(&self, x: i32) -> std::borrow::Cow<'_, Filter> {
        if !self.0.iter().any(|f| f.mv_x) { return std::borrow::Cow::Borrowed(self) }
        std::borrow::Cow::Owned(Filter(self.0.iter().map(|f| if f.mv_x { F { mv: (f.mv.0, f.mv.1.min(x)), mv_x: false, ..f.clone() } } else { f.clone() }).collect()))
    }
}
pub(crate) fn type_bit(s: &str) -> Option<u8> {
    Some(match s {
        "land" => LAND, "creature" => CREATURE, "artifact" => ARTIFACT, "enchantment" => ENCHANTMENT,
        "instant" => INSTANT, "sorcery" => SORCERY, "planeswalker" => PLANESWALKER, "basic" => BASIC, "battle" => BATTLE, _ => return None,
    })
}
fn color_bit(s: &str) -> Option<u8> {
    ["white", "blue", "black", "red", "green"].iter().position(|c| *c == s).map(|i| 1 << i)
}
fn parse_f(s: &str) -> Result<F, String> {
    let mut f = F { pow: ANY, tough: ANY, mv: ANY, ..F::default() };
    for t in s.split_whitespace() {
        let non = t.strip_prefix("non");
        if let Some(b) = type_bit(t) { f.types |= b; continue }
        if let Some(b) = keyword(t) { f.kw |= b; continue }
        if let Some(b) = color_bit(t) { f.colors |= b; continue }
        if let Some(b) = non.and_then(type_bit) { f.not_types |= b; continue }
        if let Some(b) = non.and_then(keyword) { f.not_kw |= b; continue }
        match t {
            // --- sets
            "any" | "permanent" => {}
            "you" => f.who = Who::You,
            "opp" => f.who = Who::Opp,
            "other" => f.other = true,
            "token" => f.token = Some(true),
            "nontoken" => f.token = Some(false),
            "tapped" => f.tapped = Some(true),
            "untapped" => f.tapped = Some(false),
            "attacking" => f.attacking = true,
            "attacked" => f.attacked = true,
            "commander" => f.commander = true,
            "tribe" => f.tribe = true,
            "counters" => f.counters = true,
            "colorless" => f.colorless = true,
            "colored" => f.colored = true,
            "bearer" => f.bearer = true,
            "this" => f.this = true,
            "from_hand" => f.from_hand = true,
            "has_x" => f.has_x = true,
            "snow" => f.snow = true,
            "fighting" => f.fighting = true,
            "legendary" => f.legendary = Some(true),
            "nonlegendary" => f.legendary = Some(false),
            "mv<=x" => f.mv_x = true,
            "waned" => f.waned = true,
            "multicolored" => f.multi = true,
            // --- kastral
            "blocking" => f.blocking = true,
            "at_you" => f.at_you = true,
            "foe" => f.foe = true,
            "ours" => f.ours = true,
            // --- vren
            "fresh" => f.fresh = true,
            "drowns" => f.drowns = true,
            "kin" => f.kin = true,
            // --- blocks
            "equipped" => f.more.get_or_insert_default().equipped = Some(true),
            "unequipped" => f.more.get_or_insert_default().equipped = Some(false),
            "enchanted" => f.more.get_or_insert_default().enchanted = Some(true),
            "unenchanted" => f.more.get_or_insert_default().enchanted = Some(false),
            // ("bearer", "snow", "fighting", "blocking", "at_you", "fresh", "drowns", "kin": `Game::fits` asks them of all alternatives at once, unless one says this)
            "apart" => { f.more.get_or_insert_default(); }
            "grown" => f.more.get_or_insert_default().grown = true,
            "theirs" => f.more.get_or_insert_default().theirs = true,
            "notit" => f.more.get_or_insert_default().notit = true,
            "at_that" => f.more.get_or_insert_default().at_that = true,
            "at_opp" => f.more.get_or_insert_default().at_opp = true,
            "cast" => f.more.get_or_insert_default().cast = Some(true),
            "uncast" => f.more.get_or_insert_default().cast = Some(false),
            "noncommander" => f.more.get_or_insert_default().common = true,
            "elsewhere" => f.more.get_or_insert_default().elsewhere = true,
            "strange" => f.more.get_or_insert_default().strange = true,
            "facedown" => f.more.get_or_insert_default().facedown = true,
            "odd" => f.more.get_or_insert_default().parity = Some(1),
            "even" => f.more.get_or_insert_default().parity = Some(0),
            "from:graveyard" => f.more.get_or_insert_default().whence = Some(crate::game::Place::Graveyard),
            "from:exile" => f.more.get_or_insert_default().whence = Some(crate::game::Place::Exile),
            // --- sets
            "moved" => f.more.get_or_insert_default().moved = Some(true),
            "unmoved" => f.more.get_or_insert_default().moved = Some(false),
            "unmarked" => f.more.get_or_insert_default().unmarked = true,
            "ungrown" => f.more.get_or_insert_default().ungrown = true,
            "marked" | "laden" => f.more.get_or_insert_default().marked = true,
            "yours" => f.more.get_or_insert_default().yours = true,
            "foreign" => f.more.get_or_insert_default().foreign = true,
            "on_src" => f.more.get_or_insert_default().on_src = true,
            "makes_mana" => f.more.get_or_insert_default().makes_mana = true,
            "taps" => f.more.get_or_insert_default().taps = true,
            "stout" => f.more.get_or_insert_default().stout = true,
            "swollen" | "bigger" => f.more.get_or_insert_default().swollen = true,
            "toxic" => f.more.get_or_insert_default().toxic = true,
            "mono" => f.more.get_or_insert_default().mono = true,
            "hurt" => f.more.get_or_insert_default().hurt = true,
            "settled" => f.more.get_or_insert_default().settled = true,
            "calm" => f.more.get_or_insert_default().calm = true,
            "historic" => f.more.get_or_insert_default().historic = Some(true),
            "unhistoric" => f.more.get_or_insert_default().historic = Some(false),
            // --- moves
            "picked" => f.more.get_or_insert_default().picked = Some(true),
            "unpicked" => f.more.get_or_insert_default().picked = Some(false),
            "strongest" => f.more.get_or_insert_default().strongest = true,
            "weakest" => f.more.get_or_insert_default().weakest = true,
            "dearest" => f.more.get_or_insert_default().dearest = true,
            "goaded" => f.more.get_or_insert_default().goaded = true,
            "namesake" => f.more.get_or_insert_default().namesake = true,
            "from:library" => f.more.get_or_insert_default().whence = Some(crate::game::Place::Library),
            // --- staples
            "paired" => f.more.get_or_insert_default().paired = true,
            "cheap" => f.more.get_or_insert_default().cheap = true,
            // --- names3
            "borrowed" => f.more.get_or_insert_default().borrowed = true,
            "akin" => f.more.get_or_insert_default().akin = true,
            "imprinted" => f.more.get_or_insert_default().imprinted = true,
            "unplayed" => f.more.get_or_insert_default().unplayed = true,
            "this_cast" => f.more.get_or_insert_default().this_cast = true,
            "hued" => f.more.get_or_insert_default().hued = true,
            // --- named3
            "stung_you" => f.more.get_or_insert_default().stung = true,
            "singular" => f.more.get_or_insert_default().singular = true,
            "sunk" => f.more.get_or_insert_default().sunk = true,
            // --- names4
            "kindred" => f.more.get_or_insert_default().late.push(Late::KinSrc),
            "bicolored" => f.more.get_or_insert_default().two_hues = Some(true), "nonbicolored" => f.more.get_or_insert_default().two_hues = Some(false),
            "twofaced" => f.more.get_or_insert_default().two_faces = true, "transformed" => f.more.get_or_insert_default().transformed = true,
            // --- named5
            "suspected" | "on_bearer" | "kin_bearer" | "under_bearer" | "milled" | "in_play" | "devoid" | "bitten" | "freerunning" => f.more.get_or_insert_default().fifth.push(match t { "suspected" => Fifth::Suspected, "on_bearer" => Fifth::OnBearer, "kin_bearer" => Fifth::KinBearer, "under_bearer" => Fifth::UnderBearer, "bitten" => Fifth::Bitten, "freerunning" => Fifth::Freerunning, "milled" => Fifth::Milled, "in_play" => Fifth::InPlay, _ => Fifth::Devoid }),
            // --- late
            "recent" | "unblocked" | "unattacking" | "unblocking" | "nonsnow" | "renowned" | "monstrous" | "mightiest" | "kin_it" | "kin_src" | "with_flashback" | "adventure" | "basic_type" | "wounded_by_src" | "wounded_by_bearer"
                | "blocks_src" | "blocks_it" | "blocked_by_src" | "aura_yours" | "aura_other" | "crewed_src" | "unworn" | "at_player" | "saddled" | "of_marked" | "at_marked" | "own_marked" => f.more.get_or_insert_default().late.push(match t {
                "recent" => Late::Recent, "unblocked" => Late::Unblocked, "unattacking" => Late::Unattacking, "unblocking" => Late::Unblocking, "nonsnow" => Late::NonSnow, "renowned" => Late::Renowned, "monstrous" => Late::Monstrous,
                "mightiest" => Late::Mightiest, "kin_it" => Late::KinIt, "kin_src" => Late::KinSrc, "with_flashback" => Late::Flashback, "adventure" => Late::Adventure, "basic_type" => Late::BasicType, "wounded_by_src" => Late::WoundedBySrc,
                "wounded_by_bearer" => Late::WoundedByBearer, "blocks_src" => Late::BlocksSrc, "blocks_it" => Late::BlocksIt, "blocked_by_src" => Late::BlockedBySrc, "aura_yours" => Late::AuraYours, "aura_other" => Late::AuraOther, "unworn" => Late::Unworn, "at_player" => Late::AtPlayer, "of_marked" => Late::OfMarked, "at_marked" => Late::AtMarked, "own_marked" => Late::OwnMarked, "saddled" => Late::Saddled, _ => Late::CrewedSrc,
            }),
            // --- axonil
            "led_color" => f.led_color = true,
            _ => {
                // --- late
                if let Some(n) = t.strip_prefix("sum<=").and_then(|n| n.parse().ok()) { f.more.get_or_insert_default().late.push(Late::Sum(n)); continue }
                if let Some((k, r)) = t.strip_prefix("basepower").map(|r| (0, r)).or_else(|| t.strip_prefix("basetoughness").map(|r| (1, r))) {
                    let n = r.get(2..).and_then(|x| x.parse::<i32>().ok()).ok_or(format!("number in {t}"))?;
                    let b = &mut f.more.get_or_insert_default().base.get_or_insert([ANY, ANY])[k];
                    if r.starts_with(">=") { b.0 = n } else { b.1 = n }
                    continue;
                }
                if let Some(b) = non.and_then(color_bit) { f.more.get_or_insert_default().not_colors |= b; continue }
                if let Some(x) = t.strip_prefix("does:") { f.more.get_or_insert_default().does.push(x.to_string()); continue }
                if let Some(x) = t.strip_prefix("named:") { f.more.get_or_insert_default().named = x.replace('~', " "); continue }
                // --- named3
                if let Some(x) = t.strip_prefix("unnamed:") { f.more.get_or_insert_default().unnamed = x.replace('~', " "); continue }
                // --- tally
                if let Some(x) = t.strip_prefix("mark:") {
                    let num = |x: &str| x.parse::<i32>().map_err(|_| format!("number in {t}"));
                    let (k, lo, hi) = if let Some((k, n)) = x.split_once(">=") { (k, num(n)?, i32::MAX) } else if let Some((k, n)) = x.split_once("<=") { (k, 0, num(n)?) } else { (x, 1, i32::MAX) };
                    f.more.get_or_insert_default().tallied.push((Counted::of(k), lo, hi));
                    continue;
                }
                if let Some(x) = t.strip_prefix("worn:{").and_then(|x| x.strip_suffix('}')) { f.more.get_or_insert_default().worn = Some(x.replace('~', " ").try_into()?); continue }
                if let Some(x) = t.strip_prefix("beside:{").and_then(|x| x.strip_suffix('}')) { f.more.get_or_insert_default().beside = Some(x.replace('~', " ").try_into()?); continue }
                if let Some((l, x)) = t.split_once("={").and_then(|(l, x)| Some((l, x.strip_suffix('}')?))) {
                    let k = match l.trim_end_matches(['<', '>']) { "power" => 0, "toughness" => 1, "mv" => 2, "plus" => 3, _ => return Err(format!("comparison {t}")) };
                    let n = parse_num(&x.replace('~', " "))?;
                    f.more.get_or_insert_default().by.push((k, l.ends_with('<'), n));
                    continue;
                }
                let cmp = |k: &str| -> Option<Result<(i32, i32), String>> {
                    let r = t.strip_prefix(k)?;
                    let n = |x: &str| x.parse::<i32>().map_err(|_| format!("number in {t}"));
                    Some(if let Some(x) = r.strip_prefix(">=") { n(x).map(|n| (n, ANY.1)) }
                         else if let Some(x) = r.strip_prefix("<=") { n(x).map(|n| (ANY.0, n)) }
                         else { Err(format!("comparison {t}")) })
                };
                if let Some(r) = cmp("power") { let r = r?; f.pow = (f.pow.0.max(r.0), f.pow.1.min(r.1)); continue }
                if let Some(r) = cmp("toughness") { let r = r?; f.tough = (f.tough.0.max(r.0), f.tough.1.min(r.1)); continue }
                if let Some(r) = cmp("mv") {
                    let r = r?;
                    f.mv = (f.mv.0.max(r.0), f.mv.1.min(r.1));
                    continue;
                }
                // subtypes are capitalised, so a misspelt word is an error and not a silent subtype
                if let Some(x) = t.strip_prefix("non-") { f.not_sub |= sub_bit(x); continue }
                if t.chars().next().unwrap().is_uppercase() { f.sub |= sub_bit(t); continue }
                return Err(format!("unknown filter word '{t}' in '{s}'"));
            }
        }
    }
    let more = F { types: 0, not_types: 0, sub: 0, who: Who::Any, other: false, ..f.clone() };
    f.plain = format!("{more:?}") == format!("{:?}", F { pow: ANY, tough: ANY, mv: ANY, ..F::default() });
    Ok(f)
}

/// Who is asked in `Num::Of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose { You, That, OppsMax, OppsMin, OppsSum, PlayersMax, PlayersMin, OthersMax }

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
    Times(i32, Box<Num>),
    Plus(Box<Num>, Box<Num>),
    /// total power of the matching permanents
    PowerSum(Filter),
    /// the event's number: life gained, damage dealt
    Amount,
    ItCounters,
    SrcCounters,
    /// charge / page / gold counters on the source
    Charge,
    /// creatures attacking (you control)
    Attackers,
    /// cards the player drew this turn
    Drawn,
    Opps,
    // --- giada
    /// opponents with more cards in hand than you
    OppsMoreCards,
    /// the most lands you control with one name
    SameLands,
    // --- sai
    // --- gisa
    /// cards in every graveyard / in opponents' graveyards
    AllGyCount(Filter),
    OppGyCount(Filter),
    /// black mana symbols among your permanents
    DevotionBlack,
    /// Razorlash Transmogrant: 4 if an opponent controls four or more nonbasic lands
    NonbasicDiscount,
    // --- ghalta
    AttackingYou,
    /// how many permanents this effect has removed so far
    Removed,
    CommanderMv,
    // --- zaffai
    /// cards in the fullest opponent's hand
    OppHand,
    /// mana value of "it" (X counted for a spell)
    ItMv,
    /// total mana value of the matching cards in your graveyard
    GyMv(Filter),
    /// matching cards you own in exile
    Exiled(Filter),
    /// instants and sorceries you cast this turn
    Spells,
    /// mana value of the card exiled with the source
    HiddenMv,
    /// mana value of the spell this one was cast in response to
    TargetMv,
    /// "8 if ...", else 0
    When(i32, Box<Cond>),
    // --- borg
    /// opponents you attacked this turn
    OppsAttacked,
    // --- satya
    /// your energy counters / the energy you paid or lost this turn
    Energy,
    EnergyPaid,
    // --- gornog
    // --- hermes
    // --- wort
    // --- sidisi
    /// the most creatures that "that player" controls with one creature type
    SameType,
    LegendCreatures,
    // --- brago
    /// blue mana symbols among your permanents / legendary creatures you control
    DevotionBlue,
    LegendaryCreatures,
    // --- hapatra
    /// +1/+1 counters or -1/-1 counters on "it" as it last was (both kinds can lie on it until state-based actions)
    ItPlus,
    ItMinus,
    /// charge counters on the source as the ability was activated (it may be sacrificed by now)
    SrcCharge,
    // --- alexios
    /// how often you have cast a commander from the command zone
    CommanderCasts,
    /// the greatest mana value of a commander you own on the battlefield or in the command zone
    CommanderMvHere,
    // --- lightpaws
    // --- shigeki
    /// matching cards in your hand
    HandCount(Filter),
    /// the most black permanents that one opponent controls
    BlackPerms,
    // --- irenicus
    // --- loki
    /// cards with the source's name in your graveyard
    Namesakes,
    // --- magar
    /// creatures that died this turn
    Deaths,
    /// total mana value of the other spells you cast this turn
    OthersMv,
    // --- xyris
    /// red mana symbols among your permanents / the greatest power among matching creatures
    DevotionRed,
    MaxPowerOf(Filter),
    /// other attacking creatures that share a creature type with "it"
    AttackingKin,
    // --- alena
    /// the greatest power among your creatures that entered this turn / among your attacking creatures
    FreshPower,
    AttackMax,
    /// the same among the creatures declared as attackers
    DeclaredMax,
    /// the most creatures that one opponent controls
    OppCreatures,
    /// cards in all players' hands
    AllHands,
    /// the greatest mana value among the spells you cast this turn / creatures that entered under your control this turn
    CastMv,
    Newcomers,
    /// total toughness of the matching permanents
    ToughSum(Filter),
    // --- kastral
    /// spells you cast this turn
    SpellsCast,
    // --- vren
    /// creatures that were exiled this turn while opponents controlled them
    Vanished,
    // --- sephiroth
    /// different creatures that you declared as attackers this turn
    Raiders,
    // --- blocks
    /// the greatest / the total mana value among matching permanents
    MaxMv(Filter),
    MvSum(Filter),
    /// what happened this turn with something that matches: "cast#", "entered#", "died#" (creatures), "graved#", "sacrificed#", "buried#" (cards into a graveyard from anywhere)
    Past(Ev, Filter),
    /// life you gained this turn / your experience counters / the mana spent on the source as it was cast
    LifeGained,
    Experience,
    ManaSpent,
    /// "that player"'s life / opponents (`false`: players) that control something matching
    ThatLife,
    OppsWith(Filter),
    /// half, rounded up
    HalfUp(Box<Num>),
    /// "x and at most n"
    Most(i32, Box<Num>),
    /// different names / colours among matching permanents
    Names(Filter),
    ColorsOf(Filter),
    /// basic land types among lands you control / opponents who control more lands than you
    Domain,
    OppsMoreLands,
    /// how much the last `Fx::Watch` moved / colours of mana spent on the spell
    Done,
    Converge,
    // (src/bloom.rs)
    /// a Class's level / how often an ability of the source with `Fx::Tick` has resolved this turn, this time included
    Level,
    Ticks,
    /// spells you cast this turn with mana from a Treasure / cards in "that player"'s hand / creatures that attacked this turn
    Golds,
    ThatHand,
    Attacked,
    // --- axonil
    /// this turn: noncombat damage dealt to your opponents, by whomever / noncombat damage that red sources of yours have dealt / life that your
    /// opponents have lost
    Scorched,
    Seared,
    OppsLost,
    // --- sets
    /// a number as another player would count it: "that{life}", "opps_max{#artifact you}", "opps_min{..}", "opps_sum{..}", "players_max{..}", "players_min{..}", "others_max{..}"
    /// (everybody but "that player")
    Of(Whose, Box<Num>),
    /// "opps_if{life <= 10}": for how many opponents it is true, asked as if they were you
    OppsIf(Box<Cond>),
    /// "pick{life >= 30 ? 7 : x}"
    Pick(Box<(Cond, Num, Num)>),
    /// "devotion:WG" / cards in your library / your poison counters / the life you lost this turn
    Devotion(String),
    Library,
    Poison,
    LifeLost,
    /// the source's toughness; how many counters of any kind lie on the source / on "it"
    SrcTough,
    SrcMarks,
    ItMarks,
    /// the greatest toughness among matching permanents / card types among matching cards in your graveyard
    MaxTough(Filter),
    GyTypes(Filter),
    AllGyTypes(Filter),
    /// different powers (0) or mana values (1) among matching permanents / the colours of "it"
    Kinds(u8, Filter),
    ItColors,
    /// "party": creatures you control as Cleric, Rogue, Warrior and Wizard, one for each at most
    Party,
    /// "excess": the damage beyond what was lethal, of the last `Fx::Track` of that kind
    Excess,
    /// of what the last `Fx::Track` moved, what matches: how many (0), their power (1), toughness (2), mana value (3) together, the greatest power (4), toughness (5), mana value (6)
    Moved(u8, Filter),
    // --- moves
    // --- tally
    /// how many counters of a kind lie on the source ("src.mark:nest") / on "it" ("it.mark:slime"), as it last was
    SrcMark(Counted),
    ItMark(Counted),
    /// "marks#creature you": counters of every kind on matching permanents; "plus#..": only +1/+1 counters
    MarksOn(bool, Filter),
    // --- xyris and ivy
    /// Auras / Auras and Equipment attached to what the source is attached to; +1/+1 counters on it
    AurasOn,
    GearOn,
    BearerCounters,
    // --- staples
    /// your turns so far, this one included / the most spells that one opponent has cast this turn
    MyTurns,
    OppCasts,
    /// this turn: the most life that one opponent has lost, that any player has lost
    OppLost,
    MostLost,
    /// the mana that your permanents that aren't lands make together
    RockMana,
    /// the most matching permanents that have the same name
    Twins(Filter),
    /// lore counters among matching Sagas / how often the Ring has tempted you (four times at most)
    Lore(Filter),
    Tempted,
    // --- named
    /// of what entered ("came#") or died ("fell#", "fellpower#": the total power) together with what this triggered for, what matches
    Came(Ev, bool, Filter),
    /// the matching spells you cast this turn before the last one like "it"
    BeforePast(Filter),
    // --- late
    /// "kept#creature": cards like that exiled with the source ("kept": any) / "warps": 1 if a spell was warped this turn / "exiled_opp#..": such cards that your opponents own in exile
    Kept(Filter),
    Warps,
    ExiledOpp(Filter),
    /// how many cards from the top of the library have at least this total mana value ("top_mv:4") / mana from creatures spent on the last spell
    TopTo(i32),
    BeastMana,
    /// the mana spent on the spell that is being cast
    Spent,
    /// your speed / equip abilities you have activated this turn / the greatest mana value among cards in exile
    Speed,
    Equips,
    ExileMv,
    /// spells that anybody cast before this one this turn / card types among cards in opponents' graveyards
    Stormed,
    OppGyTypes,
    /// excess damage dealt to creatures of opponents (`Fx::Track`)
    OppExcess,
    // --- named3
    /// how much greater the power of "it" is than its base power
    ItGrowth,
    // --- names4
    /// the greatest power among matching cards in your hand (-1: none) / unspent mana that you have: of these colours ("pool:G") or any ("pool")
    HandPower(Filter),
    Pool(String),
    // --- named5
    /// a third, rounded up ("third_up life") / two to the power of it ("pow2 x") / the difference between the power and the toughness of "it"
    ThirdUp(Box<Num>),
    Pow2(Box<Num>),
    ItGap,
    /// how many kinds of counters lie on the source ("src.kinds")
    SrcKinds,
    /// your rad counters ("rad"), those of all players ("all_rad") / cards in exile with a hit counter that you own ("hits")
    Rad,
    AllRad,
    Hits,
    /// opponents who were dealt combat damage this turn ("opps_struck") / the damage that you have been dealt this turn ("hurt_turn")
    OppsStruck,
    HurtTurn,
    /// how often the source has mutated ("mutated") / +1/+1 counters that you have put on your creatures this turn ("grown_turn")
    Mutated,
    GrownTurn,
    /// Treasures whose mana paid for your last spell ("gold_paid") / mana from snow sources spent on it ("snow_paid")
    GoldPaid,
    SnowPaid,
    /// how many of your permanents untapped in your untap step ("woke_turn") / cards in the graveyard of the player chosen for the source ("marked_gy")
    WokeTurn,
    MarkedGy,
    /// the mana value of the spell under the one that resolves ("under.mv")
    UnderMv,
    /// your cards in exile with a silver counter ("silvers")
    Silvers,
    /// how many dungeons you have completed ("dungeons"), with different names ("dungeons:unlike"), or this one ("dungeons:Tomb of Annihilation")
    Dungeons(String),
    // --- end
}
impl Default for Num {
    fn default() -> Self {
        Num::Lit(1)
    }
}
/// The part before and the part after a separator that doesn't stand inside braces ("that{life + 1} + 2").
fn split_at<'a>(s: &'a str, sep: &str) -> Option<(&'a str, &'a str)> {
    if !s.contains('{') { return s.split_once(sep) }
    let mut deep = 0;
    for (i, c) in s.char_indices() {
        match c { '{' => deep += 1, '}' => deep -= 1, _ => if deep == 0 && s[i..].starts_with(sep) { return Some((&s[..i], &s[i + sep.len()..])) } }
    }
    None
}
// --- sets
/// "that{..}" and the others, if all of it is one of them.
fn parse_of(s: &str) -> Option<Result<Num, String>> {
    let (w, r) = s.split_once('{')?;
    let r = r.strip_suffix('}')?;
    let mut deep = 0;
    for c in r.chars() { match c { '{' => deep += 1, '}' => { deep -= 1; if deep < 0 { return None } } _ => {} } }
    if w == "opps_if" { return Some(r.to_string().try_into().map(|k| Num::OppsIf(Box::new(k)))) }
    if w == "pick" {
        let (k, r) = split_at(r, " ? ")?;
        let (a, b) = split_at(r, " : ")?;
        return Some((|| Ok(Num::Pick(Box::new((k.to_string().try_into()?, parse_num(a)?, parse_num(b)?)))))());
    }
    let who = match w { "you" => Whose::You, "that" => Whose::That, "opps_max" => Whose::OppsMax, "opps_min" => Whose::OppsMin, "opps_sum" => Whose::OppsSum, "players_max" => Whose::PlayersMax, "players_min" => Whose::PlayersMin, "others_max" => Whose::OthersMax, _ => return None };
    Some(parse_num(r).map(|n| Num::Of(who, Box::new(n))))
}
fn parse_num(s: &str) -> Result<Num, String> {
    let s = s.trim();
    if let Ok(n) = s.parse() { return Ok(Num::Lit(n)) }
    if let Some(r) = parse_of(s) { return r }
    // "2 + 2 if ..." is a sum
    if let Some((n, c)) = split_at(s, " if ").filter(|_| !s.starts_with("most ") && !s.starts_with("half")).and_then(|(n, c)| Some((n.trim().parse().ok()?, c))) {
        return Ok(Num::When(n, Box::new(c.to_string().try_into()?)));
    }
    if let Some((l, r)) = split_at(s, " + ") { return Ok(Num::Plus(Box::new(parse_num(l)?), Box::new(parse_num(r)?))) }
    if let Some((l, r)) = split_at(s, " * ") {
        return Ok(Num::Times(l.trim().parse().map_err(|_| format!("number in '{s}'"))?, Box::new(parse_num(r)?)));
    }
    // --- sets
    if let Some(r) = s.strip_prefix("top_mv:") { return r.parse().map(Num::TopTo).map_err(|_| format!("number in {s}")) }
    // --- names4
    if let Some(r) = s.strip_prefix("handpower#") { return Ok(Num::HandPower(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("dungeons") { return Ok(Num::Dungeons(r.trim_start_matches(':').to_string())) }
    if let Some(r) = s.strip_prefix("pool") { return Ok(Num::Pool(r.trim_start_matches(':').to_string())) }
    if let Some(r) = s.strip_prefix("devotion:") { return Ok(Num::Devotion(r.to_string())) }
    if let Some(r) = s.strip_prefix("maxtoughness#") { return Ok(Num::MaxTough(r.to_string().try_into()?)) }
    for (k, w) in ["powers#", "mvs#"].into_iter().enumerate() { if let Some(r) = s.strip_prefix(w) { return Ok(Num::Kinds(k as u8, r.to_string().try_into()?)) } }
    if let Some(r) = s.strip_prefix("allgytypes#") { return Ok(Num::AllGyTypes(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("gytypes#") { return Ok(Num::GyTypes(r.to_string().try_into()?)) }
    for (k, w) in ["moved#", "movedpower#", "movedtoughness#", "movedmv#", "movedmaxpower#", "movedmaxtoughness#", "movedmaxmv#"].into_iter().enumerate() {
        if let Some(r) = s.strip_prefix(w) { return Ok(Num::Moved(k as u8, r.to_string().try_into()?)) }
    }
    // --- tally
    if let Some(r) = s.strip_prefix("src.mark:") { return Ok(Num::SrcMark(Counted::of(r))) }
    if let Some(r) = s.strip_prefix("it.mark:") { return Ok(Num::ItMark(Counted::of(r))) }
    if let Some(r) = s.strip_prefix("marks#") { return Ok(Num::MarksOn(false, r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("plus#") { return Ok(Num::MarksOn(true, r.to_string().try_into()?)) }
    // --- blocks
    if let Some(r) = s.strip_prefix("most ") { let (n, r) = r.split_once(' ').ok_or("most")?; return Ok(Num::Most(n.parse().map_err(|_| format!("number in '{s}'"))?, Box::new(parse_num(r)?))) }
    // --- named5
    if let Some(r) = s.strip_prefix("third_up ") { return Ok(Num::ThirdUp(Box::new(parse_num(r)?))) }
    if let Some(r) = s.strip_prefix("pow2 ") { return Ok(Num::Pow2(Box::new(parse_num(r)?))) }
    if let Some(r) = s.strip_prefix("half_up ") { return Ok(Num::HalfUp(Box::new(parse_num(r)?))) }
    if let Some(r) = s.strip_prefix("maxmv#") { return Ok(Num::MaxMv(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("mv#") { return Ok(Num::MvSum(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("names#") { return Ok(Num::Names(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("colors#") { return Ok(Num::ColorsOf(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("opps_with#") { return Ok(Num::OppsWith(r.to_string().try_into()?)) }
    for (w, ev) in [("cast#", Ev::Cast), ("entered#", Ev::Enter), ("died#", Ev::Die), ("graved#", Ev::Grave), ("sacrificed#", Ev::Sacrificed), ("buried#", Ev::Buried), ("left#", Ev::Leave), ("discarded#", Ev::Discards)] {
        if let Some(r) = s.strip_prefix(w) { return Ok(Num::Past(ev, r.to_string().try_into()?)) }
    }
    if let Some(r) = s.strip_prefix("gymv#") { return Ok(Num::GyMv(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("exile#") { return Ok(Num::Exiled(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("allgy#") { return Ok(Num::AllGyCount(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("oppgy#") { return Ok(Num::OppGyCount(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("toughness#") { return Ok(Num::ToughSum(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("power#") { return Ok(Num::PowerSum(r.to_string().try_into()?)) }
    // --- xyris
    // --- named
    for (w, ev, power) in [("came#", Ev::Enter, false), ("fell#", Ev::Die, false), ("fellpower#", Ev::Die, true)] { if let Some(r) = s.strip_prefix(w) { return Ok(Num::Came(ev, power, r.to_string().try_into()?)) } }
    // --- late
    if let Some(r) = s.strip_prefix("kept#") { return Ok(Num::Kept(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("exiled_opp#") { return Ok(Num::ExiledOpp(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("before#") { return Ok(Num::BeforePast(r.to_string().try_into()?)) }
    // --- staples
    if let Some(r) = s.strip_prefix("lore#") { return Ok(Num::Lore(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("twins#") { return Ok(Num::Twins(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("maxpower#") { return Ok(Num::MaxPowerOf(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("half ") { return Ok(Num::Half(Box::new(parse_num(r)?))) }
    if let Some(r) = s.strip_prefix("hand#") { return Ok(Num::HandCount(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix("gy#") { return Ok(Num::GyCount(r.to_string().try_into()?)) }
    if let Some(r) = s.strip_prefix('#') { return Ok(Num::Count(r.to_string().try_into()?)) }
    Ok(match s {
        "x" => Num::X, "maxpower" => Num::MaxPower, "it.power" => Num::ItPower, "it.toughness" => Num::ItTough,
        "src.power" => Num::SrcPower, "opp_tapped_lands" => Num::OppTappedLands, "life" => Num::Life,
        "hand" => Num::Hand, "attack_power" => Num::AttackPower,
        "amount" => Num::Amount, "it.counters" => Num::ItCounters, "src.counters" => Num::SrcCounters,
        "charge" => Num::Charge, "attackers" => Num::Attackers, "drawn" => Num::Drawn, "opps" => Num::Opps,
        // --- giada
        "opps_more_cards" => Num::OppsMoreCards, "same_lands" => Num::SameLands,
        // --- sai
        // --- gisa
        "devotion_black" => Num::DevotionBlack, "nonbasic_discount" => Num::NonbasicDiscount,
        // --- ghalta
        "attacking_you" => Num::AttackingYou, "removed" => Num::Removed, "commander_mv" => Num::CommanderMv, "commander_mv_here" => Num::CommanderMvHere,
        // --- zaffai
        "opp_hand" => Num::OppHand, "it.mv" => Num::ItMv, "spells" => Num::Spells, "hidden_mv" => Num::HiddenMv, "target_mv" => Num::TargetMv,
        // --- borg
        "opps_attacked" => Num::OppsAttacked,
        // --- satya
        "energy" => Num::Energy, "energy_paid" => Num::EnergyPaid,
        // --- gornog
        // --- hermes
        // --- wort
        // --- sidisi
        "same_type" => Num::SameType, "legend_creatures" => Num::LegendCreatures,
        // --- brago
        "devotion_blue" => Num::DevotionBlue, "legendary_creatures" => Num::LegendaryCreatures,
        // --- hapatra
        "it.plus" => Num::ItPlus, "it.minus" => Num::ItMinus, "src.charge" => Num::SrcCharge,
        // --- alexios
        "commander_casts" => Num::CommanderCasts,
        // --- lightpaws
        // --- shigeki
        "black_perms" => Num::BlackPerms,
        // --- irenicus
        // --- loki
        "namesakes" => Num::Namesakes,
        // --- magar
        "deaths" => Num::Deaths, "others_mv" => Num::OthersMv,
        // --- xyris
        "devotion_red" => Num::DevotionRed, "attacking_kin" => Num::AttackingKin,
        // --- alena
        "fresh_power" => Num::FreshPower, "attack_max" => Num::AttackMax, "declared_max" => Num::DeclaredMax, "opp_creatures" => Num::OppCreatures, "all_hands" => Num::AllHands,
        "cast_mv" => Num::CastMv, "newcomers" => Num::Newcomers,
        // --- kastral
        "spells_cast" => Num::SpellsCast,
        // --- vren
        "vanished" => Num::Vanished,
        // --- sephiroth
        "raiders" => Num::Raiders,
        // --- blocks
        "life_gained" => Num::LifeGained, "experience" => Num::Experience, "mana_spent" => Num::ManaSpent, "that_life" => Num::ThatLife, "domain" => Num::Domain, "done" => Num::Done, "converge" => Num::Converge, "opps_more_lands" => Num::OppsMoreLands,
        "level" => Num::Level, "ticks" => Num::Ticks, "golds" => Num::Golds, "that_hand" => Num::ThatHand, "attacked" => Num::Attacked,
        // --- axonil
        "scorched" => Num::Scorched, "seared" => Num::Seared, "opps_lost" => Num::OppsLost,
        // --- sets
        "party" => { for w in ["Cleric", "Rogue", "Warrior", "Wizard"] { sub_bit(w); } Num::Party } "it.colors" => Num::ItColors, "excess" => Num::Excess, "library" => Num::Library, "poison" => Num::Poison, "life_lost" => Num::LifeLost, "src.toughness" => Num::SrcTough, "src.marks" => Num::SrcMarks, "it.marks" => Num::ItMarks,
        // --- moves
        // --- tally

        // --- xyris and ivy
        "auras_on" => Num::AurasOn, "gear_on" => Num::GearOn, "bearer.counters" => Num::BearerCounters,
        // --- staples
        "tempted" => Num::Tempted, "spent" => Num::Spent, "beasts" => Num::BeastMana, "speed" => Num::Speed, "equips" => Num::Equips, "exile_mv" => Num::ExileMv, "stormed" => Num::Stormed, "oppgytypes" => Num::OppGyTypes, "oppexcess" => Num::OppExcess,
        // --- named3
        "kept" => Num::Kept("any".to_string().try_into()?), "it.growth" => Num::ItGrowth,
        // --- late
        "warps" => Num::Warps,
        "my_turns" => Num::MyTurns, "opp_casts" => Num::OppCasts,
        "devotion_white" => Num::Devotion("W".into()), "devotion_green" => Num::Devotion("G".into()), "opp_lost" => Num::OppLost, "most_lost" => Num::MostLost, "rock_mana" => Num::RockMana, "devotion_u" => Num::Devotion("U".into()),
        // --- named5
        "it.gap" => Num::ItGap, "src.kinds" => Num::SrcKinds, "rad" => Num::Rad, "all_rad" => Num::AllRad, "hits" => Num::Hits, "opps_struck" => Num::OppsStruck, "hurt_turn" => Num::HurtTurn, "mutated" => Num::Mutated, "grown_turn" => Num::GrownTurn,
        "gold_paid" => Num::GoldPaid, "snow_paid" => Num::SnowPaid, "woke_turn" => Num::WokeTurn, "marked_gy" => Num::MarkedGy, "under.mv" => Num::UnderMv, "silvers" => Num::Silvers,
        // --- end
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
    /// a matching card in your hand
    InHand(Filter),
    MostLife,
    FirstAttack,
    OppDamaged(i32),
    Not(Box<Cond>),
    Both(Box<[Cond; 2]>),
    And(Box<Cond>, Box<Cond>),
    /// the event's player is you ("attacks you", "you draw")
    ThatIsYou,
    // --- names4
    /// "at_player": what attacks ("it") attacks the player, no planeswalker or battle
    AtPlayer,
    /// "at_battle": it attacks a battle
    AtBattle,
    YourTurn,
    // --- giada
    ItIs(Filter),
    ItIsSelf,
    OppMoreLife,
    OppMoreCreatures,
    /// no attacking creature attacks you
    YouNotAttacked,
    // --- sai
    /// you control the artifact with the greatest mana value (or tied)
    GreatestMv,
    /// your first main phase
    BeforeCombat,
    /// the source dealt combat damage to a player this turn
    HitSomeone,
    // --- gisa
    SrcUntapped,
    // --- ghalta
    /// you control the creature with the greatest power (or tied)
    GreatestPower,
    CreatureInGy,
    // --- zaffai
    /// the spell was cast from hand (not a copy)
    FromHand,
    // --- borg
    /// one of your main phases
    MainPhase,
    // --- satya
    /// the source was cast from its controller's hand
    CastFromHand,
    // --- gornog
    /// a creature died this turn
    CreatureDied,
    YourMain,
    YourCombat,
    /// a matching creature of yours dealt combat damage to a player this turn
    HitWith(Filter),
    // --- hermes
    /// you control as many creatures as there are creature cards in your library, or this many
    EnoughCreatures(i32),
    // --- wort
    /// the source entered the battlefield this turn
    JustEntered,
    /// the end step of the turn before yours
    LastEndStep,
    /// the source blocks something
    SrcBlocking,
    // --- sidisi
    /// it was dealt damage this turn / an opponent owns it / the source was cast
    ItDamaged,
    ItIsTheirs,
    WasCast,
    // --- brago
    /// "it" is a face-down creature
    FaceDown,
    // --- hapatra
    /// Blowfly Infestation: there is another creature with toughness 1 that the trigger could target, which you can spare
    SpareTarget,
    /// the spell waiting to resolve has a creature of yours, or you, as its only target
    AimedAtBeast,
    /// evolve: "it" has greater power or toughness than the source
    Outgrows,
    // --- alexios
    /// (in a "blocked" trigger) the source is the blocker
    BlockedBySelf,
    /// the spell waiting to resolve targets a creature you control with at least this power (-99: any permanent of yours)
    AimedAtMine(i32),
    /// these cards in your hand (or on the battlefield) can all be cast now, one after the other
    CanChain(Vec<String>),
    /// your commander is in the command zone
    CommanderWaits,
    // --- lightpaws
    /// "it" was cast (not put onto the battlefield)
    ItWasCast,
    /// one creature attacks
    AttacksAlone,
    /// an opponent controls more lands than you
    OppMoreLands,
    // --- shigeki
    /// four or more card types among the cards in your graveyard
    Delirium,
    /// an opponent cast a blue or black spell this turn
    OppCastDark,
    // --- irenicus
    /// "it" is a permanent you own
    ItIsYours,
    /// the source has a counter of any kind / can't be sacrificed / you gained life this turn
    SrcMarked,
    SrcBound,
    GainedLife,
    // --- loki
    /// the spell on top of the stack is yours and has a single target, a creature
    LoneTarget,
    // --- magar
    /// the card last discarded isn't a land
    TossedNonland,
    // --- xyris
    /// a land entered under your control this turn
    Landfall,
    /// (for "draw" triggers) it was that player's n-th card this turn / not the first one of their own draw step
    NthDraw(i32),
    ExtraDraw,
    /// the card is being cast for its miracle cost
    Miracle,
    // --- alena
    /// the spell "it" has cascade
    ItCascades,
    /// "it" has greater power than each other creature
    ItStrongest,
    /// "it" wasn't put onto the battlefield by `Fx::Follow`
    NotFollowed,
    /// the spell waiting to resolve belongs to the opponent chosen for the source and targets you or a permanent of yours
    FoeAims,
    // --- kastral
    /// (as it triggers only) it is the player's second card drawn / second spell cast this turn
    SecondCard,
    /// never: a card without a mana cost is cast only for free
    NoCost,
    /// (as it triggers only) "it" went into your graveyard, whoever controlled it
    IntoYours,
    SecondSpell,
    /// "that player" controls more lands than you
    ThatMoreLands,
    /// you attacked this turn, or can't any more
    AfterCombat,
    // --- vren
    /// "it" has the number that was chosen for the source as its mana value, power or toughness
    HasNumber,
    // --- blocks
    /// the source came under its controller's control since the last of that player's upkeeps
    FirstUpkeep,
    /// (as it triggers only) combat damage is being dealt
    CombatDamage,
    /// the source was cast from a graveyard
    FromGraveyard,
    /// the last `Fx::Watch` moved something ("if you do")
    Did,
    // (src/bloom.rs)
    /// you have the city's blessing
    Blessed,
    /// (as it triggers only) mana from a Treasure was spent on the spell / it is the first life gained this turn
    Golden,
    FirstGain,
    /// "that player" is the one chosen for the source / "it" is controlled by that one
    ThatIsMarked,
    ItIsMarked,
    /// somebody else's attackers are there, and their blockers have been chosen
    AfterBlocks,
    // --- axonil
    /// (a spell being cast) no mana was spent on it
    Unpaid,
    // --- sets
    /// two numbers compared: "life > hand", "#land you != 2" (>= 0, <= 1, != 2, > 3, < 4)
    Cmp(Num, u8, Num),
    /// the source is (or was, as it left) one of these
    SrcIs(Filter),
    /// the spell was cast from exile
    FromExile,
    FromLibrary,
    // --- events
    // --- permits
    // --- staples
    /// you control a commander, whoever owns it
    ACommander,
    // --- named5
    /// some player controls no creature / no combat phase has begun this turn
    Creatureless,
    Unfought,
    /// (as it triggers only) it is that player's first noncreature spell this turn
    FirstNoncreature,
    /// "it" has another name than your other creatures and the creature cards in your graveyard
    NewName,
    /// an opponent is the monarch / it is "that player"'s turn / (as it triggers only) the life just lost is the first this turn / (a card put into a
    /// graveyard) it wasn't on the battlefield
    OppMonarch,
    TheirTurn,
    FirstLoss,
    FromElsewhere,
    // --- late
    /// this creature is renowned / monstrous
    Renowned,
    IsMonstrous,
    /// no spell was cast last turn / a player cast two or more spells last turn / it is night
    QuietTurn,
    BusyTurn,
    Night,
    /// what enters now comes from a graveyard (and wasn't cast)
    FromTheGrave,
    /// an opponent has at most this much life / no two cards of your library have the same name
    OppLifeAt(i32),
    NoTwins,
    /// it is the first combat phase of the turn
    FirstCombat,
    /// (as it triggers only) it is the first spell of who cast it this turn / no other creature than "it" attacks "that player"
    FirstSpell,
    LoneAttacker,
    /// (as it triggers only) the source is attacking
    SrcAttacking,
    // --- events
    /// "then{...}": as it triggers only
    AsItWas(Box<Cond>),
    /// (as it triggers only) the spell that is being cast matches / the counters were put there by an effect of yours / so many cards at least that this player has drawn this turn
    SpellIs(Filter),
    YouPut,
    // --- permits
    /// the source is prepared
    Prepared,
    // --- names3
    /// you activated a loyalty ability this turn
    UsedLoyalty,
    // --- named3
    /// you played a land this turn
    PlayedLand,
    // --- names4
    /// this turn's combat damage hasn't been dealt yet / an opponent was dealt combat damage by a legendary creature this turn
    BeforeDamage,
    LegendHit,
    /// "it" wasn't cast, or no mana was spent on it
    ItFree,
    /// you haven't been dealt combat damage since your last turn
    Unstruck,
    /// you have completed a dungeon / have the initiative
    Completed,
    Initiative,
    // --- named5
    /// (as it triggers only) the permanent becomes tapped for the first time this turn / permanents untap in the untap step
    FirstTap,
    UntapStep,
    /// it is a combat phase, whoever's / one of the players who are attacked now has poison counters
    InCombat,
    PoisonedAttacked,
    // --- end
}
impl TryFrom<String> for Cond {
    type Error = String;
    fn try_from(s: String) -> Result<Cond, String> {
        // --- events
        if let Some(r) = s.strip_prefix("then{").and_then(|r| r.strip_suffix('}')).filter(|r| { let mut d = 0; r.chars().all(|c| { d += (c == '{') as i32 - (c == '}') as i32; d >= 0 }) }) { return Ok(Cond::AsItWas(Box::new(r.to_string().try_into()?))) }
        if let Some((l, r)) = split_at(&s, " and ") {
            return Ok(Cond::And(Box::new(l.to_string().try_into()?), Box::new(r.to_string().try_into()?)));
        }
        if let Some((a, b)) = s.split_once(" and ") { return Ok(Cond::Both(Box::new([a.to_string().try_into()?, b.to_string().try_into()?]))) }
        if let Some(r) = s.strip_prefix("not ") { return Ok(Cond::Not(Box::new(r.to_string().try_into()?))) }
        if let Some(r) = s.strip_prefix("can_chain ") { return Ok(Cond::CanChain(r.split(" / ").map(String::from).collect())) }
        if let Some(r) = s.strip_prefix("hit_with ") { return Ok(Cond::HitWith(r.to_string().try_into()?)) }
        if let Some(r) = s.strip_prefix("it_is ") { return Ok(Cond::ItIs(r.to_string().try_into()?)) }
        let int = |x: &str| x.trim().parse::<i32>().map_err(|_| format!("number in '{s}'"));
        if let Some(r) = s.strip_prefix("in_hand ") { return Ok(Cond::InHand(r.to_string().try_into()?)) }
        if let Some(r) = s.strip_prefix("behold ") { return Ok(Cond::Behold(r.to_string().try_into()?)) }
        // --- xyris
        if let Some(r) = s.strip_prefix("nth_draw ") { return Ok(Cond::NthDraw(int(r)?)) }
        // --- staples
        if let Some(r) = s.strip_prefix("opp_life ") { return Ok(Cond::OppLifeAt(int(r)?)) }
        if let Some(r) = s.strip_prefix("opp_damaged ") { return Ok(Cond::OppDamaged(int(r)?)) }
        // --- sets
        if let Some(r) = s.strip_prefix("spell_is ") { return Ok(Cond::SpellIs(r.to_string().try_into()?)) }
        if let Some(r) = s.strip_prefix("src_is ") { return Ok(Cond::SrcIs(r.to_string().try_into()?)) }
        for (k, op) in [" >= ", " <= ", " != ", " > ", " < "].into_iter().enumerate() {
            let Some((l, r)) = split_at(&s, op) else { continue };
            return match r.trim().parse::<i32>() {
                Ok(n) if k == 0 => Ok(Cond::Ge(parse_num(l)?, n)),
                Ok(n) if k == 1 => Ok(Cond::Le(parse_num(l)?, n)),
                _ => Ok(Cond::Cmp(parse_num(l)?, k as u8, parse_num(r)?)),
            };
        }
        Ok(match s.as_str() {
            "monarch" => Cond::Monarch, "commander" => Cond::Commander, "celebration" => Cond::Celebration,
            "most_life" => Cond::MostLife, "first_attack" => Cond::FirstAttack,
            /* --- names4 */ "at_player" => Cond::AtPlayer, "at_battle" => Cond::AtBattle,
            "that_is_you" => Cond::ThatIsYou, "your_turn" => Cond::YourTurn,
            // --- giada
            "it_is_self" => Cond::ItIsSelf, "opp_more_life" => Cond::OppMoreLife,
            "opp_more_creatures" => Cond::OppMoreCreatures, "you_not_attacked" => Cond::YouNotAttacked,
            // --- sai
            "greatest_mv" => Cond::GreatestMv, "before_combat" => Cond::BeforeCombat, "hit_someone" => Cond::HitSomeone,
            // --- gisa
            "src_untapped" => Cond::SrcUntapped,
            // --- ghalta
            "greatest_power" => Cond::GreatestPower, "creature_in_gy" => Cond::CreatureInGy,
            // --- zaffai
            "from_hand" => Cond::FromHand,
            // --- borg
            "main_phase" => Cond::MainPhase,
            // --- satya
            "cast_from_hand" => Cond::CastFromHand,
            // --- gornog
            "creature_died" => Cond::CreatureDied, "your_main" => Cond::YourMain, "your_combat" => Cond::YourCombat,
            // --- hermes
            "enough_creatures" => Cond::EnoughCreatures(3),
            // --- wort
            "just_entered" => Cond::JustEntered, "last_end_step" => Cond::LastEndStep, "src_blocking" => Cond::SrcBlocking,
            // --- sidisi
            "it_damaged" => Cond::ItDamaged, "it_is_theirs" => Cond::ItIsTheirs, "was_cast" => Cond::WasCast,
            // --- brago
            "face_down" => Cond::FaceDown,
            // --- hapatra
            "spare_target" => Cond::SpareTarget, "outgrows" => Cond::Outgrows,
            // --- alexios
            "blocked_by_self" => Cond::BlockedBySelf, "aimed_at_mine" => Cond::AimedAtMine(-99), "aimed_at_beast" => Cond::AimedAtBeast, "commander_waits" => Cond::CommanderWaits, "aimed_at_big" => Cond::AimedAtMine(7),
            // --- lightpaws
            "it_was_cast" => Cond::ItWasCast, "attacks_alone" => Cond::AttacksAlone, "opp_more_lands" => Cond::OppMoreLands,
            // --- shigeki
            "delirium" => Cond::Delirium,
            "opp_cast_dark" => Cond::OppCastDark,
            // --- irenicus
            "it_is_yours" => Cond::ItIsYours, "src_marked" => Cond::SrcMarked, "src_bound" => Cond::SrcBound, "gained_life" => Cond::GainedLife,
            // --- loki
            "lone_target" => Cond::LoneTarget,
            // --- magar
            "used_loyalty" => Cond::UsedLoyalty, "played_land" => Cond::PlayedLand, "tossed_nonland" => Cond::TossedNonland,
            // --- xyris
            "landfall" => Cond::Landfall, "extra_draw" => Cond::ExtraDraw, "miracle" => Cond::Miracle,
            // --- alena
            "it_cascades" => Cond::ItCascades, "it_strongest" => Cond::ItStrongest, "not_followed" => Cond::NotFollowed, "foe_aims" => Cond::FoeAims,
            // --- kastral
            "second_card" => Cond::SecondCard, "no_cost" => Cond::NoCost, "into_yours" => Cond::IntoYours, "second_spell" => Cond::SecondSpell, "that_more_lands" => Cond::ThatMoreLands, "after_combat" => Cond::AfterCombat,
            // --- vren
            "has_number" => Cond::HasNumber,
            // --- blocks
            "first_upkeep" => Cond::FirstUpkeep, "combat_damage" => Cond::CombatDamage, "from_graveyard" => Cond::FromGraveyard, "did" => Cond::Did,
            "blessed" => Cond::Blessed, "golden" => Cond::Golden, "first_gain" => Cond::FirstGain, "that_is_marked" => Cond::ThatIsMarked, "it_is_marked" => Cond::ItIsMarked, "after_blocks" => Cond::AfterBlocks,
            // --- axonil
            "unpaid" => Cond::Unpaid,
            // --- sets
            "from_exile" => Cond::FromExile, "from_library" => Cond::FromLibrary,
            // --- staples
            "unstruck" => Cond::Unstruck, "completed" => Cond::Completed, "initiative" => Cond::Initiative, "before_damage" => Cond::BeforeDamage, "legend_hit" => Cond::LegendHit, "it_free" => Cond::ItFree, "you_put" => Cond::YouPut, "prepared" => Cond::Prepared,
            "a_commander" => Cond::ACommander, /* --- named5 */ "creatureless" => Cond::Creatureless, "unfought" => Cond::Unfought, "first_noncreature" => Cond::FirstNoncreature,
            "new_name" => Cond::NewName, "opp_monarch" => Cond::OppMonarch, "their_turn" => Cond::TheirTurn, "first_loss" => Cond::FirstLoss, "from_elsewhere" => Cond::FromElsewhere, "no_twins" => Cond::NoTwins, "first_combat" => Cond::FirstCombat, "first_spell" => Cond::FirstSpell, "lone_attacker" => Cond::LoneAttacker, "src_attacking" => Cond::SrcAttacking,
            // --- late
            // --- named5
            "first_tap" => Cond::FirstTap, "untap_step" => Cond::UntapStep, "in_combat" => Cond::InCombat, "poisoned_attacked" => Cond::PoisonedAttacked,
            "from_the_grave" => Cond::FromTheGrave, "renowned" => Cond::Renowned, "monstrous" | "solved" => Cond::IsMonstrous, "quiet_turn" => Cond::QuietTurn, "busy_turn" => Cond::BusyTurn, "night" => Cond::Night,
            // --- end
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
    /// who controlled "it" (the last thing removed or targeted, or the event's permanent)
    ItsController,
    /// who owns "it"
    ItsOwner,
    /// the opponent the pilot minds helping least
    WeakOpp,
    /// the opponent with the least life
    LowOpp,
    /// each opponent but the event's player
    OtherOpps,
    RandomOpp,
    Each(Filter),
    Target(Filter),
    /// a creature the attacked player controls
    Defending(Filter),
    /// the blocking creature, in a "blocked" trigger
    Blocker,
    /// what the source is attached to
    Bearer,
    // --- sets
    // --- moves
    // --- late
    /// the player that the source enchants / whoever's turn it is, if that isn't "you" (each opponent attacking somebody)
    Marked,
    Assailant,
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
        // --- sets
        // --- moves

        Ok(match s.as_str() {
            "any_target" => Sel::AnyTarget, "self" => Sel::Src, "it" => Sel::It, "opps" => Sel::Opps,
            "players" => Sel::Players, "you" => Sel::You, "that_player" => Sel::ThatPlayer, "marked_player" => Sel::Marked, "attacker" => Sel::Assailant,
            "its_controller" => Sel::ItsController, "its_owner" => Sel::ItsOwner, "weak_opp" => Sel::WeakOpp, "low_opp" => Sel::LowOpp, "other_opps" => Sel::OtherOpps, "random_opp" => Sel::RandomOpp, "blocker" => Sel::Blocker, "bearer" => Sel::Bearer,
            _ => Sel::Target(s.try_into()?),
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Kw(pub u64);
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
    Sacrifice,
    /// exiled until the source leaves the battlefield
    ExileUntil,
    /// Chaos Warp: shuffled in, then the top card enters if it is a permanent
    Warp,
    /// on the top or the bottom of its owner's library, as they like
    TopOrBottom,
    /// on the bottom of its owner's library
    Bottom,
    /// third from the top of its owner's library
    Third,
    // --- moves
    /// on top of its owner's library / shuffled into it
    Top,
    Tuck,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Until {
    Eot,
    NextTurn,
    /// your next end step (this turn's, on your turn)
    MyEnd,
}

/// Where what an effect moved has gone ("left": off the battlefield, tokens too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way { Graveyard, Hand, Exile, Battlefield, Left, /** what was dealt beyond lethal damage: `excess` */ Excess }

// --- moves
/// Where cards are that aren't on the battlefield: "graveyard hand exile library", one or several, or "kept": exiled with the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zones(pub u8);
impl Zones {
    pub const GRAVEYARD: u8 = 1;
    pub const HAND: u8 = 2;
    pub const EXILE: u8 = 4;
    pub const LIBRARY: u8 = 8;
    /// exiled with the source ("kept")
    pub const KEPT: u8 = 32;
}
impl<'de> Deserialize<'de> for Zones {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let bit = |w: &str| Some(match w { "graveyard" => Zones::GRAVEYARD, "hand" => Zones::HAND, "exile" => Zones::EXILE, "library" => Zones::LIBRARY, "kept" => Zones::KEPT, _ => return None });
        s.split_whitespace().try_fold(0, |a, w| bit(w).map(|b| a | b)).filter(|&k| k != 0).map(Zones).ok_or_else(|| serde::de::Error::custom(format!("zones '{s}'")))
    }
}
/// How long `Fx::Rule` lasts: until end of turn, until your next turn, until the end of your next turn, for the rest of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Till { #[default] Eot, Next, MyEnd, Ever }
/// How long `Fx::Control` lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Span { Eot, Gone }
/// Where `Fx::Move` puts a card (`Discard`: from hand to the graveyard, as a discard; `Stay`: it is only chosen; `Kept`: into exile, and the source knows it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal { Battlefield, Hand, Exile, Graveyard, Discard, Top, Bottom, Third, Shuffle, Stay, Kept }

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Fx {
    /// `by_it`: "it" deals the damage (its deathtouch and lifelink count), not the ability's source
    Damage { n: Num, to: Sel, #[serde(default)] by_it: bool },
    Remove { how: How, to: Sel },
    Draw { #[serde(default)] n: Num, #[serde(default = "you")] who: Sel },
    /// discard up to `discard`, then draw `draw` (only if a card was discarded)
    Rummage { discard: i32, draw: i32 },
    /// discard any number, draw that many
    Wheel,
    /// `mark`: "it" is then the (last) token
    Token { name: String, #[serde(default)] n: Num, #[serde(default)] tapped: bool, #[serde(default = "you")] who: Sel, #[serde(default)] mark: bool },
    Counters { #[serde(default)] n: Num, #[serde(default)] to: Sel },
    /// a charge / gold / page counter on the source
    Charge { #[serde(default)] n: Num },
    /// `brief`: the pilot sees no lasting value in the keywords (hexproof and indestructible for a turn)
    Pump { #[serde(default = "zero")] p: Num, #[serde(default = "zero")] t: Num, #[serde(default)] kw: Kw,
           #[serde(default)] to: Sel, #[serde(default)] brief: bool },
    /// the source becomes this until end of turn (base P/T optional)
    Become { pt: Option<[i32; 2]>, sub: String, #[serde(default)] kw: Kw },
    Life { n: Num, #[serde(default = "you")] who: Sel },
    /// exile the top n cards, playable `until`; `burn`: damage to each opponent per card left at the end step
    /// `free`: without paying; `spells`: lands aren't playable
    Impulse { #[serde(default)] n: Num, until: Until, #[serde(default)] burn: i32, #[serde(default)] free: bool, #[serde(default)] spells: bool },
    /// untap attackers, another combat after this one
    ExtraCombat,
    /// look at the top n, one matching card to hand
    Dig { n: i32, f: Filter, #[serde(default)] to: To },
    Regrow { f: Filter, #[serde(default)] to: To, #[serde(default)] n: Num, #[serde(default)] counters: i32 },
    RegrowSelf { #[serde(default)] to: To, #[serde(default)] counters: i32 },
    Monarch,
    /// exile until a nonland card: cast it free if its mana value <= max, else to hand; `discover`: only stop at
    /// mana value <= max, and make tapped Treasures for the difference
    FreeCast { max: i32, #[serde(default)] discover: bool },
    /// `c` '*': any one colour; `spells`: only for instants and sorceries; `stays`: (red) kept until end of turn
    AddMana { n: Num, c: char, #[serde(default)] spells: bool, #[serde(default)] stays: bool },
    /// a creature card from hand onto the battlefield, tapped and attacking the same player
    CheatAttacking { f: Filter },
    Hideaway { n: i32 },
    PlayHidden,
    /// Chandra's Ignition
    Ignite,
    /// pay any amount of red, that much damage to any target
    PayRedDamage,
    /// `fresh`: a mode the source hasn't chosen yet this turn
    Choose { of: Vec<Vec<Fx>>, #[serde(default)] fresh: bool },
    /// `unless`: its controller pays this much (then `paid` happens); `exile`: the countered spell is exiled; `answer`: the pilot
    /// also uses it against a counterspell aimed at its own spell
    Counter { f: Filter, #[serde(default)] unless: Option<Num>, #[serde(default)] exile: bool, #[serde(default)] answer: bool, #[serde(default)] paid: Vec<Fx> },
    LoseLife { n: Num, who: Sel },
    Discard { #[serde(default)] n: Num, #[serde(default = "you")] who: Sel },
    /// each of these players sacrifices n matching permanents of their choice
    Sacrifice { #[serde(default)] n: Num, f: Filter, who: Sel },
    Mill { n: Num, #[serde(default = "you")] who: Sel },
    /// the graveyard whose loss hurts opponents most
    ExileGraveyard,
    Tap { to: Sel },
    /// run only if the condition holds
    If { c: Cond, then: Vec<Fx>, #[serde(default, rename = "else")] other: Vec<Fx> },
    /// look at the top card: to hand if it matches, else it stays there (known)
    PeekTop { f: Filter },
    // --- giada
    /// run for each opponent as "that player" (targets: "defending ...")
    EachOpp { fx: Vec<Fx> },
    /// starts a combo if everything for it is there (else the source's controller goes on)
    Combo { name: String },
    /// the opponents lose
    WinGame,
    Proliferate,
    /// Misleading Signpost: an attacker attacks another player instead
    Redirect,
    Surveil { n: i32 },
    // --- colours
    Scry { n: i32 },
    /// up to n matching cards from the library: onto the battlefield (`tapped`) or to hand; `alike`: they share a basic land type
    Search { f: Filter, #[serde(default)] n: Num, #[serde(default)] to: To, #[serde(default)] tapped: bool, #[serde(default)] alike: bool },
    /// return a land you control to its owner's hand
    ReturnLand,
    /// n token copies of a matching permanent (the pilot's choice; `it`: that one). `attacking`: tapped and attacking the
    /// player that the source attacks; `until`: what happens to them at the next end step
    CopyToken { of: Sel, #[serde(default)] n: Num, #[serde(default)] haste: bool, #[serde(default)] attacking: bool, #[serde(default)] until: Option<How>,
                /// up to one; `until` doesn't happen if its controller pays energy equal to its mana value
                #[serde(default)] ransom: bool,
                /// --- xyris and ivy: they aren't legendary
                #[serde(default)] common: bool },
    // --- sai
    /// a matching card from hand onto the battlefield
    PutFromHand { f: Filter, #[serde(default)] tapped: bool },
    /// the source has the P/T of the card just exiled ("it")
    Imprint,
    /// taps your untapped matching permanents; X becomes their number
    TapAll { f: Filter },
    /// makes this token and attaches the source to it
    LivingWeapon { token: String },
    /// destroys nonland permanents with mana value X of players this creature hit this turn
    HellkiteBlast,
    /// discards n cards, or one matching card
    DiscardUnless { n: i32, f: Filter },
    /// the best creature card (else any card) from an opponent's graveyard
    ExileGraveyardCard,
    ExileGraveyards,
    // --- gisa
    /// one matching card, from an opponent's graveyard if possible
    ExileFromGraveyard { f: Filter },
    /// God-Eternal Bontu: sacrifice any number of other permanents, draw that many
    /// (`f`: only of these)
    SacrificeAnyDraw { #[serde(default)] f: Option<Filter> },
    /// a target opponent sacrifices the creature with the greatest power
    SacrificeGreatest,
    /// each opponent loses n, you gain the total
    Drain { n: Num },
    /// the source may cast one matching card from your graveyard, for its cost
    CastFromGraveyard { f: Filter },
    /// exile the source from the graveyard to return another card
    ExileSelfRegrow { f: Filter },
    GraveyardToTop { f: Filter },
    // --- ghalta
    /// a creature of yours deals damage equal to its power to a creature you don't control; `excess`: with trample the
    /// rest goes to that creature's controller
    Bite { #[serde(default)] excess: bool },
    /// n damage divided among creatures you don't control
    /// (`any`: among any targets)
    Divide { n: Num, #[serde(default)] any: bool },
    /// Ezuri's Predation: a token for each creature opponents control, and each fights a different one
    Predation { name: String },
    /// double power and toughness until end of turn
    Double { to: Sel },
    /// one of your creatures that can attack this turn (with haste in `kw`: one that otherwise couldn't)
    PumpAttacker { #[serde(default)] f: Filter, #[serde(default = "zero")] p: Num, #[serde(default = "zero")] t: Num, #[serde(default)] kw: Kw },
    /// +1/+1 counters equal to its power on your strongest creature
    GrowByPower,
    /// a counter on each of up to n creatures of yours, those that gain a mana ability from it first
    Spread { n: i32 },
    /// cast a spell with mana value <= max from hand for free
    FreeFromHand { max: i32 },
    /// look at the top n, one matching card with mana value <= mv onto the battlefield
    DigUpTo { n: i32, f: Filter, mv: Num },
    /// reveal until a land: it enters tapped
    FetchLand,
    /// Scavenging Ooze: exile a creature card from a graveyard, a counter and 1 life
    EatCreature,
    ExileAllGraveyards,
    /// living weapon: make the token, attach this
    Stun,
    // --- zaffai
    /// copy "it", the spell just cast; with `f`: a matching spell that is waiting to resolve (`Game::stack`)
    CopySpell { f: Option<Filter>, /** (--- named3) the token it becomes isn't legendary */ #[serde(default)] common: bool },
    /// copy a spell with a single target for each other possible target
    CopyForOthers,
    /// the top n cards: cast one of those matching with mana value <= mv for free (`all`: any number); where the other
    /// matching ones go (`keep`) and the rest
    CastTop { n: Num, f: Filter, mv: Num, #[serde(default)] all: bool, keep: Pile, rest: Pile },
    /// cards from the top of a library until one matches: it may be cast for free, else it goes to `keep`; the others to the bottom
    CastUntil { f: Filter, who: Sel, #[serde(default)] shuffle: bool, keep: Pile },
    /// exile the top card of each library, cast any of them for free
    CastEachTop,
    /// a matching card from each opponent's graveyard, cast for free and then exiled
    CastFromGraves { f: Filter },
    /// a player at random exiles a matching card from their graveyard; a copy may be cast for free
    CastCopyRandom { f: Filter },
    /// exile a matching card from your graveyard: your creatures get +X/+0 (its mana value), and those that deal combat
    /// damage to a player this turn each cast a copy
    Surge { f: Filter },
    /// sacrifice the source to cast the card exiled with it for free
    SacCastHidden,
    /// cast a card with mana value <= mv from hand for free
    CastFromHand { mv: Num },
    /// (ability in hand) exile the card with n time counters
    Suspend { n: i32 },
    /// goad an opponent's creature; it can't be blocked. Until your next turn
    Goad,
    /// a creature has this base power and toughness until end of turn
    BasePt { pt: [i32; 2], /* the creature chosen before */ #[serde(default)] it: bool },
    /// an opponent gains control of the source
    GiveAway,
    RegrowRandom { f: Filter },
    /// put n cards from hand on top of the library
    PutBack { n: i32 },
    /// look at the top n, put them back in any order, or shuffle
    Arrange { n: i32 },
    /// the best `take` of the top n to hand, the rest on the bottom
    /// `f`: only matching ones; `think`: what does most next turn, not only what is worth most
    Take { n: i32, take: i32, #[serde(default)] f: Filter, #[serde(default)] think: bool },
    /// top three: one to hand, one on the bottom, one exiled and playable this turn
    SplitTop,
    /// discard a card, draw a card; a nonland card's mana value is dealt as damage
    DiscardBolt { to: Sel },
    /// exactly n permanents, yours only if there aren't enough others
    RemoveMany { how: How, f: Filter, n: i32 },
    /// an n/n token
    TokenX { name: String, n: Num },
    /// discard up to n cards, draw that many
    Loot { n: i32 },
    /// you may cast instants and sorceries from your graveyard, then exile them
    EmblemGraveyard,
    // --- borg
    /// a creature (card) enters, or comes, under your control with a +1/+1 counter as a Borg artifact creature
    Assimilate { from: Origin, #[serde(default)] f: Filter },
    /// the creature assimilated by this Saga is exiled and returns under its owner's control
    ReturnAssimilated,
    /// exile a target opponent's graveyard; the source remembers the cards
    ExileGraveyardWith,
    /// mill n, up to `take` matching ones to hand
    /// (`mark`: "it" is then the card taken)
    MillTake { n: i32, f: Filter, take: i32, #[serde(default)] mark: bool },
    /// discard a card; if it matches, run the rest
    DiscardThen { f: Filter, then: Vec<Fx> },
    /// charge counters on up to one target artifact
    ChargeTarget { n: Num },
    /// for a spell just cast ("it"): pay this any number of times, a token copy for each
    Replicate { cost: Cost },
    /// the next matching spell you cast this turn costs n less (counted when it is cast)
    NextLess { f: Filter, n: Num },
    /// until end of turn the source is a copy of one of your creatures, not legendary and also a Robot artifact
    BecomeCopy,
    /// protection from a colour of your choice until end of turn
    Protection { to: Sel },
    /// runs an effect; "amount" is then how many permanents matching `count` it took off the battlefield
    Tally { fx: Vec<Fx>, count: Filter },
    /// a card from your graveyard on top of your library
    Recall { f: Filter },
    // --- satya
    /// you get n energy counters
    Energy { n: Num },
    /// you may pay n energy (without `n`: any amount from 1 up, which becomes X); if you do, the rest
    PayEnergy { #[serde(default)] n: Option<Num>, then: Vec<Fx> },
    /// exile the source, then return it under its owner's control
    Blink,
    /// this Vehicle becomes a creature until end of turn
    CrewSelf,
    Untap { to: Sel },
    /// an n/n token; `t`: its toughness, if it isn't the power; `count`: how many of them; then it is "it"
    SizedToken { name: String, n: Num, #[serde(default)] t: Option<Num>, #[serde(default)] count: Num, #[serde(default)] tapped: bool, #[serde(default)] attacking: bool },
    /// n +1/+1 counters on it, or n Servos
    Fabricate { #[serde(default)] n: Num, #[serde(default)] to: Sel },
    /// return a matching permanent of yours to hand (the pilot's choice)
    BounceOwn { f: Filter },
    /// look at the top n, cast one spell from among them free, the rest on the bottom
    CastFromTop { n: i32 },
    /// exile cards until a nonland card: it may be cast for energy equal to its mana value
    CastForEnergy,
    /// may pay `energy`: the source becomes a copy of a matching permanent for good, and keeps its own triggers
    BecomeCopyOf { f: Filter, energy: i32 },
    /// may choose a token of yours: your other tokens become copies of it
    TokensBecome,
    /// n mana in the colours that the hand needs most
    AddAny { n: Num },
    /// a target opponent ("that player") chooses what happens
    OppChooses { of: Vec<Vec<Fx>> },
    /// may pay energy equal to a matching permanent's mana value to gain control of it
    Steal { f: Filter },
    /// "it"'s controller gains control of the source, which untaps
    GiveSelf,
    /// choose one or more
    ChooseAny { of: Vec<Vec<Fx>> },
    /// may pay `energy`: an instant or sorcery card in your graveyard gains jump-start until end of turn
    JumpStart { energy: i32 },
    ExtraTurn,
    /// goad a creature "that player" controls
    GoadTheirs,
    /// exile the top card of "that player"'s library; you may cast it this turn with mana of any colour
    StealTop,
    /// may pay energy equal to a matching card's mana value to return it from your graveyard to the battlefield
    ReturnForEnergy { f: Filter },
    /// may pay any amount of energy: your creatures with exactly that power are indestructible this turn; then the rest
    Spare { then: Vec<Fx> },
    /// shuffle hand and graveyard into the library, then draw n
    ShuffleDraw { n: i32 },
    /// return the source from the graveyard with haste; exiled at the end step or when it leaves
    Unearth,
    /// may copy the creature spell "it"; then an opponent copies it too
    Demonstrate,
    /// when the source leaves the battlefield, the controller of what was just exiled ("it") gets this token, sized by its mana value
    OweToken { name: String },
    /// exile the top card, playable until the source exiles another
    ImpulseKeep,
    /// every matching card with mana value X from your graveyard onto the battlefield
    RegrowAll { f: Filter },
    // --- gornog
    /// the source won't untap during its controller's next untap step
    Exert,
    /// n additional combat phases after this phase, `main`: and then a main phase
    MoreCombats { #[serde(default)] n: Num, #[serde(default)] main: bool },
    /// creatures that attacked this turn untap at the beginning of each combat this turn
    UntapEachCombat,
    /// a creature has this creature type and no other, until end of turn or (`lasting`) for good. A target is what would
    /// block best among the opponents' (`Defending`: the attacked player's), or for "you" the best attacker that isn't one yet
    BecomeType { sub: String, to: Sel, #[serde(default)] lasting: bool },
    /// matching creatures can't block this turn, whenever they come to match
    NoBlock { f: Filter },
    /// a target creature with power <= max can't block this turn
    CantBlock { f: Filter, max: Num },
    /// n tokens, tapped and attacking the event's player; `until`: what happens to them at the next end step
    AttackingToken { name: String, #[serde(default)] n: Num, #[serde(default)] until: Option<How>, /* --- late: it isn't tapped / has haste this turn */ #[serde(default)] awake: bool },
    /// a token copy of another attacking creature, attacking too; exiled at end of combat
    CopyAttacker,
    /// the source may become a copy of another creature of yours until end of turn; both get +2/+0 and haste and attack
    Mime,
    /// the source may tap a creature that stays home and get its power
    Enlist,
    /// "you may": tried both ways
    May { fx: Vec<Fx> },
    /// these players do it, not you
    As { who: Sel, fx: Vec<Fx> },
    /// happens unless "it"s controller pays
    UnlessPays { cost: Cost, fx: Vec<Fx> },
    GoadAll { f: Filter },
    /// a keyword counter; `goad`: and those creatures are goaded
    KeywordCounter { kw: Kw, to: Sel, #[serde(default)] goad: bool },
    /// a creature's power is doubled until end of turn
    DoublePower,
    /// damage from your sources to opponents and what they control is n times as much this turn
    DamageTimes { n: i32 },
    /// combat damage of your creatures to one opponent makes tapped Treasures this turn
    TreasureOnHit,
    /// discard any number of cards, draw that many and get that much {R}, which stays until end of turn
    DiscardForMana,
    /// exile three cards from the top, again until the last one is a land; a token for each nonland card
    Rally { name: String },
    /// may attach the source (Equipment) to "it"
    AttachToIt,
    /// a new target for an opponent's spell with a single target that waits to resolve
    Retarget,
    /// a land becomes a creature until end of turn
    Animate { pt: [i32; 2], sub: String, #[serde(default)] kw: Kw },
    // --- hermes
    /// one matching target, each likely one tried: `fx` with it as "it". `own`: usually one of your own; `may`: or none; `free`: chosen, not a target
    Aim { f: Filter, #[serde(default)] own: bool, #[serde(default)] may: bool, #[serde(default)] free: bool, fx: Vec<Fx> },
    /// this player reveals cards until a creature card (`alike`: a permanent card that shares a card type with "it"): it enters.
    /// The others are shuffled in, or go to the `bottom`
    RevealUntil { who: Sel, #[serde(default)] alike: bool, #[serde(default)] bottom: bool },
    /// exile your creatures, then reveal until as many creature cards (`later`: at the next end step)
    MassPolymorph { #[serde(default)] later: bool },
    /// the top card of the library face down as a 2/2
    Manifest { who: Sel },
    /// the permanent is this instead: a face-down creature, or the other side of the card
    TurnInto { name: String, #[serde(default)] to: Sel },
    /// a manifested creature card is turned face up, for its mana cost
    TurnUp,
    PhaseOut { to: Sel },
    /// a player's commanders go from the battlefield to the command zone
    Uncommand,
    /// search the library (`gy`: look in the graveyard) for the matching card that does most next turn; `may`: only if it is
    /// better than an average draw
    Tutor { f: Filter, #[serde(default)] gy: bool, #[serde(default)] to: Spot, #[serde(default)] may: bool },
    UntapLands { n: Num },
    /// these players sacrifice a permanent of their choice unless they pay
    SacrificeUnless { cost: Cost, who: Sel },
    /// base power and toughness of all matching permanents until end of turn
    BaseAll { f: Filter, n: Num },
    /// remove each matching permanent with at most this toughness
    RemoveSmall { how: How, f: Filter, tough: Num },
    /// a card at the beginning of the next turn's upkeep
    DrawLater,
    /// each nonland permanent you control becomes a copy of "it", for good (src/mirror.rs)
    AllBecome,
    /// (ability in hand) put this card onto the battlefield
    PutSelf,
    // --- wort
    /// you may put a -1/-1 counter on a creature you control; if you do, the rest
    Blight { then: Vec<Fx> },
    /// the same, then a tapped and attacking token copy of that creature, sacrificed at the end step
    BlightCopy,
    /// search for up to `max` matching cards and put them on top in any order. `plans`: orders worth trying (each entry "Card / Card": the
    /// first that is still there); without plans each single card. The pilot plays its next turns out with each
    StackLibrary { f: Filter, #[serde(default)] max: Option<usize>, #[serde(default)] plans: Vec<Vec<String>>, #[serde(default)] then: Vec<String> },
    /// search for a matching card, to hand, chosen in the same way
    Seek { f: Filter },
    /// reveal the top n: all matching cards to hand or onto the battlefield, the rest on the bottom
    RevealTake { n: i32, f: Filter, #[serde(default)] to: To },
    /// the bottom card of the library goes to the graveyard; a creature card with power up to the source's then enters
    BottomDig,
    /// the next time it would be destroyed this turn it is tapped, healed and leaves combat instead
    Regenerate { f: Filter },
    /// sacrifice the source unless you exile another matching permanent of yours until it leaves
    Champion { f: Filter },
    /// a hasty token copy of a nonlegendary creature you control, sacrificed at the next end step
    Mirror,
    /// as many of these copies of the source itself as beat every opponent's blockers, at most 120 (for a combo without end)
    SwarmCopy,
    /// search for a matching card and put it onto the battlefield
    Fetch { f: Filter },
    /// damage to a target player (or `loss` of life)
    HitPlayer { n: Num, #[serde(default)] loss: bool },
    /// damage to each opponent, again and again; `targeted`: not to one that can't be targeted
    Endless { #[serde(default)] targeted: bool },
    /// damage to a creature that the source blocks
    DamageBlocked { n: Num },
    /// a matching permanent in combat gains protection from this colour (a letter) until end of turn
    ProtectionFrom { f: Filter, color: String },
    /// you may pay the cost; if you do, the rest
    MayPay { cost: Cost, fx: Vec<Fx> },
    /// search for any card and put it into the graveyard; with the second mode of a spree spell: one that this returns
    Entomb,
    /// return up to n matching cards with total mana value up to `mv` from your graveyard to the battlefield
    ReturnTotal { f: Filter, n: usize, mv: i32 },
    /// look at the top card; if it shares a creature type with the source, you may reveal it and do the rest
    Kinship { fx: Vec<Fx> },
    // --- sidisi
    /// you may sacrifice a creature (this one, too); if you do, `then` ("it" is what was sacrificed), which with `gone` happens even if the
    /// source has left before
    Exploit { then: Vec<Fx>, #[serde(default)] gone: bool },
    /// a target player, each tried, as "that player" (`opp`: a target opponent)
    TargetPlayer { #[serde(default)] opp: bool, fx: Vec<Fx> },
    /// each player exiles all but the bottom n cards of their library
    KeepBottom { n: usize },
    /// exile the top n cards of this player's library; you may play them with mana of any colour (`life`: for life equal to their mana
    /// value instead) this turn or (`keep`) as long as they stay exiled. `free`: without paying / `spells`: no lands, and with mana of their own colours
    StealCards { #[serde(default)] n: Num, #[serde(default = "that_player")] who: Sel, #[serde(default)] keep: bool, #[serde(default)] life: bool, #[serde(default)] free: bool, #[serde(default)] spells: bool,
                 /// (--- named3) until the end of your next turn
                 #[serde(default)] next: bool,
                 /// (--- names4) the mana has to have their colours
                 #[serde(default)] own_mana: bool },
    /// a target creature of yours: when it dies this turn it returns tapped under its owner's control, with a +1/+1 counter or with this Role
    /// (`plain`: with neither)
    Rebound { #[serde(default)] role: Option<String>, #[serde(default)] plain: bool },
    /// "it" died: its controller may pay this much life. If you did, or an opponent didn't, it returns under your control with a finality counter
    Tithe { life: i32 },
    /// each of these players sacrifices the matching permanent with the greatest mana value
    SacrificeCostliest { f: Filter, who: Sel },
    /// look at the top n of "that player"'s library, exile one that you may cast with any mana, the rest on the bottom
    /// (`grave`: the rest into the graveyard)
    LookAndSteal { n: i32, #[serde(default)] grave: bool },
    /// (ability in hand) exile it; it may be cast for free on a later turn
    Plot,
    /// put a land card from "that player"'s graveyard onto the battlefield tapped under your control; it is exiled if it leaves
    TakeLand,
    /// a matching card from your graveyard, each likely one tried, but not the one just sacrificed for it
    Raise { f: Filter, #[serde(default)] to: To },
    /// "that player"'s creatures are 0/2 without abilities until end of turn
    Spoil,
    /// "that player" mills until a land card
    MillToLand,
    /// exile the source; a target goes into its owner's library beneath the top d10 cards
    Rift { f: Filter },
    /// may pay for it, if the mana has nothing better to do (extort; `may_pay` tries both)
    PaySpare { cost: Cost, fx: Vec<Fx> },
    /// the source becomes a copy of a land for good
    CopyLand,
    // --- brago
    /// exile up to n matching permanents of yours (99: any number), then return them. `under_you`: under your control, else under their
    /// owner's; `later`: at the beginning of the next end step; `exact`: n targets, no fewer
    Flicker { f: Filter, #[serde(default = "one")] n: i32, #[serde(default)] may: bool, #[serde(default)] under_you: bool, #[serde(default)] later: bool, #[serde(default)] exact: bool,
              /// (--- named3) what comes back has a +1/+1 counter more if it is a creature, (`loyal`) a loyalty counter if it is a planeswalker / all of them, nobody chooses
              #[serde(default)] plus: bool, #[serde(default)] loyal: bool, #[serde(default)] every: bool },
    /// (ability) copy a triggered ability of yours that waits to resolve, with new targets
    CopyTrigger,
    /// exile a target and everything with its name until the source leaves
    ExileNamesakes { f: Filter },
    /// until your next turn it can't attack or block and its activated abilities can't be activated
    Detain { to: Sel },
    /// until your next turn opponents' spells cost this much more
    Levy { n: i32 },
    /// you may cast spells this turn as though they had flash
    FlashTurn,
    /// at the beginning of your upkeep: an age counter, then pay {1} for each or sacrifice it
    CumulativeUpkeep,
    /// a matching card with mana value <= mv from hand onto the battlefield, or none
    Deploy { f: Filter, mv: Num, #[serde(default)] tapped: bool },
    /// look at the top n, exile the best one with the source, the rest on the bottom
    HideBest { n: i32 },
    ManifestDread { #[serde(default)] n: Num },
    /// a stun counter on up to one target
    StunTarget { f: Filter },
    /// exile the source from the graveyard: for each opponent a token copy with haste, sacrificed at the next end step
    Encore,
    // --- hapatra
    /// n -1/-1 counters on a target creature that the pilot picks (another one than those picked before by the same spell); `may`: or none
    Wane { #[serde(default)] n: Num, f: Filter, #[serde(default)] may: bool },
    /// blight n: that many -1/-1 counters on a creature you control
    BlightN { n: Num },
    /// "it" returns from the graveyard to the battlefield, under its owner's control or (`mine`) yours
    ReturnDead { #[serde(default)] mine: bool, #[serde(default)] tapped: bool, #[serde(default)] counters: i32 },
    /// removes all -1/-1 counters from the source
    Unwane,
    /// removes up to n counters from a target permanent
    RemoveCounters { n: i32 },
    /// Eventide's Shadow: removes any number of counters from among permanents: that many cards, that much life lost
    CountersToCards,
    /// Nesting Grounds: a counter from a permanent of yours onto another permanent
    MoveCounter,
    Poison { n: i32, who: Sel },
    /// a target opponent loses n, you gain n
    DrainOne { #[serde(default)] n: Num },
    /// a creature of yours gets +p/+t until end of turn and fights an opponent's (none is fine)
    Fight { #[serde(default = "zero")] p: Num, #[serde(default = "zero")] t: Num },
    /// destroys each matching permanent with exactly this mana value
    DestroyMv { f: Filter, mv: Num },
    /// a land card from the graveyard, else from hand, onto the battlefield tapped
    ReclaimLand,
    /// a creature card from your graveyard onto the battlefield, not the one just sacrificed
    Reanimate,
    /// a +1/+1 counter on a target creature (another one each time): Scurry Oak while more Squirrels are wanted, a creature with -1/-1 counters, else the best of yours
    GrowOne { f: Filter },
    /// Blowfly Infestation's counter, or the combo it is part of
    Infest { f: Filter },
    /// Scurry Oak: a Squirrel, unless there are plenty
    Squirrel,
    /// n of these tokens as the result of a loop: what triggers as they enter is part of the loop
    Swarm { name: String, n: i32 },
    /// n charge counters on your artifact that counts -1/-1 counters / n +1/+1 counters on Scurry Oak: the result of a loop
    InfestTools { n: i32 },
    OakGrows { n: i32 },
    /// the result of an endless drain: every opponent that your drains can reach loses all life
    Bleed,
    /// Yawgmoth: the chain of sacrifices that leaves the best position
    YawgmothChain,
    /// Scurry Oak and Yawgmoth: a -1/-1 counter on the Oak while its Squirrel is on the way, so that the Squirrel makes it evolve again
    OakChain,
    // --- alexios
    /// the event's player gains control of the source, untaps it and puts a +1/+1 counter on it; it gains haste until end of turn
    PassAround,
    /// gain control of a target creature until end of turn, untap it; it gains haste
    Borrow { f: Filter },
    /// attach "it" (an Equipment) to a target creature you control
    AttachNew { #[serde(default)] may: bool },
    /// your commander goes from the command zone to your hand
    CommanderToHand,
    DiscardRandom { #[serde(default)] n: Num },
    /// "it" returns to its owner's hand at end of combat
    BounceAfterCombat,
    /// until your next turn, "it" deals triple combat damage to your opponents
    TripleHits,
    /// attach a target Equipment to a target creature
    MoveEquipment,
    /// permanents your opponents control lose these keywords until end of turn
    StripKeywords { kw: Kw },
    /// one of these, judged by how the fight then goes
    ChooseFight { of: Vec<Vec<Fx>> },
    /// a creature that fights for you (its controller may be someone else), the most dangerous one: `fx` with it as "it"
    AimFighter { fx: Vec<Fx> },
    /// a target creature gets -1/-1 until end of turn
    Shrink { f: Filter },
    /// cast these cards from hand, in this order (those already on the battlefield are left out)
    CastChain { names: Vec<String> },
    // --- lightpaws
    /// Light-Paws: an Aura from the library with mana value <= that of "it" and another name than each Aura you control, attached to the source
    FetchAura,
    /// may pay this: each opponent loses 1 life, you gain that much
    Extort { cost: Cost },
    /// a matching creature gets protection from a colour (`colorless`: or from colourless) until end of turn; `skitter`: instead
    /// toxic 1, hexproof from the colour and unblockable by it. The pilot also uses it in response
    Shelter { f: Filter, #[serde(default)] colorless: bool, #[serde(default)] skitter: bool },
    /// damage to you and your permanents this turn is dealt to what the source is attached to
    TakesDamage,
    /// an attacking creature of yours leaves combat and untaps
    Withdraw,
    /// every enchantment card from your graveyard onto the battlefield; Auras with nothing to enchant stay
    Replenish,
    /// may return another permanent of yours that shares a permanent type with "it" to hand
    CurioReturn,
    /// may sacrifice the source; if you do, the rest
    SacSelfThen { then: Vec<Fx> },
    /// may pay this; if you do, the rest
    PayFor { cost: Cost, then: Vec<Fx> },
    /// "it" (an Equipment) is attached to a creature of yours
    AttachIt,
    /// a card from your graveyard on the bottom of your library
    GyToBottom,
    // --- shigeki
    /// up to n matching cards from the graveyard to hand, the pilot's choice; `modes`: each card by another one of these ("choose up to
    /// two"). A loop says which (`Game::chosen`)
    Recover { f: Filter, #[serde(default)] n: Num, #[serde(default)] modes: Vec<Filter> },
    /// untap all matching permanents; in its own main phase the player taps the lands among them for mana first
    UntapAll { f: Filter },
    /// lands you control are 2/2 creatures until end of turn
    AnimateLands,
    /// exile cards with total mana value n from the graveyard, the least useful ones
    CollectEvidence { n: i32 },
    /// Shigeki: reveal the top n, a land may enter tapped, the others go to the graveyard
    Spin { n: i32 },
    /// the top n: one matching card may go to hand (each likely one tried), the others to the graveyard
    MillPick { n: i32, f: Filter },
    /// choose creature or land: all of them among the top n to hand, the others to the graveyard
    WindingWay { n: i32 },
    /// Celestial Reunion: a creature card with mana value <= X to hand; onto the battlefield if it shares a type with two other
    /// creatures that you control or hold
    Reunion,
    /// up to X creature cards with different names and mana value X
    Uncage,
    /// one matching card from the library, each kind tried
    FetchBest { f: Filter, #[serde(default)] to: To, #[serde(default)] tapped: bool },
    /// a target creature is shuffled into its owner's library
    ShuffleAway { f: Filter },
    /// pay this at your next upkeep or lose the game
    Owe { cost: Cost },
    /// no combat damage this turn
    Fog,
    /// Veil of Summer: your spells can't be countered this turn; a card if an opponent cast a blue or black spell this turn
    VeilTurn,
    /// "it" loses all abilities and is a green Lizard creature 4/4 for good
    Lizard,
    // --- irenicus
    /// you lose the game
    LoseGame,
    /// these players lose half their life, rounded up
    HalveLife { who: Sel },
    /// target opponent gains control of a creature (or of the source: `itself`) for good, which gets counters and is tapped. `goad`: it is goaded for the
    /// rest of the game (`itself`: for as long as they control it), `bind`: it can't be sacrificed
    Donate { #[serde(default)] f: Filter, #[serde(default)] itself: bool, #[serde(default)] may: bool, #[serde(default)] counters: i32, #[serde(default)] tap: bool, #[serde(default)] goad: bool, #[serde(default)] bind: bool },
    /// exchange control of two matching permanents (`itself`: of the source and one), `alike`: that share a card type. `then`: if it happened ("it": the
    /// second one); `neither`: if you controlled none of them. `mine`: what the first one is
    Trade { f: Filter, #[serde(default)] itself: bool, #[serde(default)] alike: bool, #[serde(default)] then: Vec<Fx>, #[serde(default)] neither: Vec<Fx>, #[serde(default)] mine: Option<Filter> },
    /// sacrifice "it" unless you pay energy equal to its mana value
    KeepForEnergy,
    /// two target creatures exchange their text boxes while the source is on the battlefield
    /// (`itself`: the source and another creature, which isn't a target)
    SwapText { #[serde(default)] itself: bool },
    /// the source (an Equipment) becomes attached to a target
    Fasten { f: Filter },
    /// each player gains control of all creatures they own
    GoHome,
    /// gain control of a target permanent you own but don't control
    TakeBack,
    /// a target opponent gains control of any number of your permanents, you draw a card for each
    GiveMany,
    /// a face-down card is turned face up, for its morph cost (`Rules::morph`)
    Unmask,
    /// "that player" may have the creature that the source is attached to until end of turn, untapped
    LendBearer,
    /// the source, just sacrificed, returns under an opponent's control at the beginning of their next upkeep
    MovesOn,
    /// cumulative upkeep: sacrifice a creature
    CumulativeSacrifice,
    /// damage was dealt to one of the two chosen players: the other loses as much life
    Discord,
    /// look at the top n and put them back in any order
    Rearrange { n: i32 },
    /// a matching card from your graveyard onto the battlefield tapped
    RaiseTapped { f: Filter },
    /// a target creature is exiled with n time counters and suspend
    SuspendTarget { n: i32 },
    /// a +1/+1 counter on a target creature, and it phases out
    SlipOut,
    /// a target creature gets +1/+0 and infect until end of turn
    TaintedStrike,
    /// exile another target until the source leaves; you may cast it while it stays exiled, with mana of any type
    Hostage { f: Filter },
    /// a token copy of a creature of yours with this keyword, not legendary
    Duplicate { f: Filter, kw: Kw },
    /// {C} equal to the mana spent on the countered spell at your next main phase
    Sculpt,
    // --- loki
    /// gain control of the only target of the spell just cast until end of turn; in your turn it untaps and gains haste
    Seize,
    /// a target player gains control of a matching permanent of yours for good (you too: then a creature on loan stays)
    HandOver { f: Filter },
    /// you may pay {X}; if you do, the source deals X damage to a target player
    PayX,
    /// each player may discard their hand and draw n; `burn`: damage to each opponent who discarded
    OfferWheel { n: i32, #[serde(default)] burn: i32 },
    /// this turn opponents and their creatures with hexproof can be targeted by you as though they had none
    Pierce,
    /// creatures your opponents control lose hexproof and shroud and can't have them until end of turn
    Bare,
    /// mill a card; you may play it this turn
    MillPlay,
    /// instants and sorceries in your graveyard have flashback for their mana cost until end of turn
    FlashAll,
    /// a creature of yours adds {R} n times whenever it attacks this turn
    Firebend { n: i32 },
    /// if "it", dealt damage by this, would die this turn, it is exiled instead
    Singe,
    /// a legendary creature becomes a God for good, with a +1/+1 counter
    Deify,
    /// an indestructible counter on a God
    Immortal,
    /// sacrifice the source; when you do, the rest
    Expend { then: Vec<Fx> },
    // --- magar
    /// an instant or sorcery card from your graveyard enters face down as a "Noted Spell": see src/magar.rs
    NoteDown,
    /// (trigger of a Noted Spell) you may cast a copy of the noted card without paying its mana cost
    CastNoted,
    /// "choose one" (kicked: both): your creatures gain double strike, or your creatures untap and another combat follows
    Onslaught,
    /// each player mills n, then a creature or planeswalker card from each graveyard enters under your control
    HarvestGraves { mill: i32 },
    /// all matching cards from all graveyards enter under your control
    RaiseEverything { f: Filter },
    /// each opponent chooses: exile until a nonland card that you may cast for free, or exile n cards and take their total mana value
    FaceVillainy { n: i32 },
    /// each opponent exiles until a nonland card; you may cast any of those for free
    CastTheirTops,
    /// you may discard a card or sacrifice a matching permanent; if you do, the rest
    MayGive { sac: Filter, then: Vec<Fx> },
    /// look at the top n, one to hand, the rest into the graveyard
    LookKeep { n: i32 },
    /// search for a matching card and put it into the graveyard
    Bury { f: Filter },
    /// search for two cards, one to hand and the other into the graveyard
    PartCards,
    /// each opponent sacrifices the creature with the greatest power it controls
    SacrificeStrongest,
    /// each opponent may discard a card, else it loses n life; so many times
    DiscardOrBleed { n: i32, times: i32 },
    /// each other player discards a card; you draw as many
    SyphonHands,
    /// untap a target creature; another combat follows this one
    Rouse,
    /// you gain control of a matching permanent that "that player" controls
    SwipeFrom { f: Filter },
    /// exactly two of these modes
    ChooseTwo { of: Vec<Vec<Fx>> },
    // --- xyris
    /// each player discards their hand, then draws n cards (without n: the greatest number that a player discarded)
    /// (`shuffle`: the hand goes into the library instead)
    WheelAll { #[serde(default)] n: Option<Num>, #[serde(default)] shuffle: bool },
    /// that player puts their hand on the bottom of their library and draws as many cards
    HandUnder { #[serde(default = "that_player")] who: Sel },
    /// (for a "miracle" trigger) the card just drawn may be cast for its `other` cost
    Miracle,
    /// a spell or ability for one target creature, "it": in a fight the one that it helps most. Zada copies it for every other one.
    AimTrick { f: Filter, #[serde(default)] fx: Vec<Fx>, /* or none */ #[serde(default)] may: bool },
    /// tap a target permanent; it doesn't untap in its controller's next untap step
    Freeze { f: Filter },
    /// sacrifice this; if you do, each opponent of the event's player draws n cards
    BreakStandstill { n: Num },
    /// two target creatures you control that share a creature type can't be blocked this turn
    TwoSlip,
    /// this card returns from the graveyard and is an enchantment, not a creature
    ReturnHusk,
    /// tokens are sacrificed for this much {C} each, as many as a card in hand needs, and it is cast
    Fuel { each: i32 },
    // --- alena
    /// exile cards from the top until a nonland card with a lesser mana value than "it"; it may be cast for free. The rest goes to the bottom
    Cascade,
    /// the same up to mana value n, and to hand if it isn't cast
    Discover { n: Num },
    /// look at the top n: one spell with mana value <= mv may be cast for free, the rest go to the bottom (as an attack is declared)
    CubeCast { n: i32, mv: Num },
    /// up to two matching cards from the library onto the battlefield, the best pair
    FetchPair { f: Filter },
    /// scry n, then the top card may be revealed: a creature card enters tapped and attacking, until your next turn with these keywords,
    /// each if you control something that matches
    AttackingTop { n: i32, grants: Vec<(Filter, Kw)> },
    /// reveal until a creature card: it enters tapped and attacking, the rest go to the bottom
    RevealAttacking,
    /// "it" fights a target (`may`: or none)
    FightIt { f: Filter, #[serde(default)] may: bool, #[serde(default, rename = "self")] own: bool },
    /// reveal the top n: a land enters tapped, the rest go to the graveyard
    SpillLand { n: i32 },
    /// an opponent of your choice may put n +1/+1 counters on the source; if not, the rest
    Tribute { n: i32, fx: Vec<Fx> },
    /// each of your creatures attacking a player gets +1/+0 for each creature that player controls
    HordeBonus,
    /// may put a permanent card with mana value up to that of "it" from hand onto the battlefield (which doesn't trigger this again)
    Follow,
    /// an additional combat phase after this phase; as it begins, all your creatures untap
    WakeCombat,
    /// "that player" exiles the top n cards; then any land cards they own in exile enter under your control
    SowLands { n: i32 },
    /// exile the top card; a permanent card may enter, and then again
    SurgeOn,
    /// may search for a creature card with the total power and toughness of "it" and put it onto the battlefield
    PairUp,
    /// a shield counter from the source onto a creature
    MoveShield,
    /// the opponent chosen for the source is known now, and it can't be used again
    FoeKnown,
    /// the source's card goes from the graveyard into the library
    ShuffleSelf,
    // --- kastral
    /// may put a matching card from hand or graveyard onto the battlefield with a finality counter
    Roost { f: Filter },
    /// (a creature with `Rules::snatch` enters) exile the spell that waits to resolve: `plot`: it becomes plotted, else its owner may
    /// cast it for free when the source leaves the battlefield
    Snatch { #[serde(default)] plot: bool },
    /// return the source to its owner's hand; if you do, the rest
    HomeThen { then: Vec<Fx> },
    /// return another matching card with lesser mana value than "it" from your graveyard to the battlefield
    RaiseLess { f: Filter },
    /// a target player ("you" in it)
    AsPlayer { fx: Vec<Fx> },
    /// draw a card, then discard a card; a nonland card: a +1/+1 counter on the source
    Connive,
    /// may give a target attacking creature, whoever attacks, double strike until end of turn
    Duel,
    /// all damage that would be dealt to you this turn is prevented
    Calm,
    /// all damage that a source of your choice would deal this turn is prevented
    Hush,
    /// two target players each draw a card
    TwoDraw,
    /// for each player you choose a creature; the players sacrifice their creatures that share no creature type with it
    Winnow,
    /// Perch Protection: `gift` promised (X = 1): an opponent takes an extra turn after this one
    GiftTurn,
    /// ... and all your permanents phase out; until your next turn your life total can't change and you have protection from everything
    Perch,
    // --- vren
    /// (upkeep) may put a charge counter on it / may put a matching card whose mana value is the number of its charge counters onto the battlefield
    VialCharge,
    Vial { f: Filter },
    /// up to one matching target loses all abilities, a creature is also 2/2, until your next turn
    Strip { f: Filter },
    /// may sacrifice a permanent (`f`); each opponent may sacrifice one that shares a card type with it; who doesn't loses 2 life and you draw a card
    Tribulation { f: Filter },
    /// return a matching card with mana value X from your graveyard to the battlefield
    RaiseX { f: Filter },
    /// exile X target creatures, each one's controller gets this token
    Herd { name: String },
    /// a card with a void counter that an opponent owns may be played this turn without paying its mana cost
    FromVoid,
    /// the controller of "it" may pay 1 life to draw a card
    BloodPrice,
    /// up to one card from an opponent's graveyard is exiled
    Gnaw,
    /// may return "it", an attacker that has just been blocked, to its owner's hand
    Retreat,
    /// exile the top X cards of an opponent's library, any of them may be played for free
    Plunder,
    /// a matching card from an opponent's library onto the battlefield under your control
    Betray { f: Filter },
    /// up to one noncreature artifact becomes an artifact creature with its mana value as power and toughness until your next turn
    WakeArtifact,
    /// exile the top card of each library, one of them may be played this turn, a spell for life equal to its mana value
    Moonlight,
    /// each player sacrifices a creature or planeswalker, who can't discards a card
    Plague,
    /// ascend, then each opponent sacrifices a creature, with the city's blessing half of theirs rounded up
    Hunger,
    /// until your next turn an opponent who was dealt combat damage by the source this turn can't cast noncreature spells
    Silence,
    /// the Ring tempts you, then the rest (tried with every possible Ring-bearer)
    Tempt { #[serde(default)] then: Vec<Fx> },
    /// (the Ring) the creature that blocks the Ring-bearer is sacrificed at end of combat
    RingBlock,
    // --- sephiroth
    /// one matching target, "it" for the rest: usually an attacker of yours, chosen by how the fight then goes, and rather one that isn't modified yet
    Mark { f: Filter, #[serde(default)] may: bool, fx: Vec<Fx> },
    /// you may put a cell counter on a target creature; then each modified creature you control has this base power and toughness until end of turn
    Cells { pt: [i32; 2] },
    /// the source returns from the graveyard to the battlefield tapped
    Rise,
    /// you may discard a card; if you do, the rest
    MayPitch { then: Vec<Fx> },
    /// the next damage that a source of your choice would deal to you this turn is prevented, and dealt to its controller
    Palm,
    /// for each player you choose an artifact, a creature, an enchantment and a planeswalker; the players sacrifice their other nonland permanents
    Arrogance,
    /// (the source was just sacrificed) a target creature of yours gets its counters and one of its Equipment, and is indestructible until end of turn
    HandOn,
    /// a token copy of the source that is 1/1
    /// (`it`: of "it")
    Offspring { #[serde(default)] it: bool },
    /// look at the top card; a land may enter tapped
    TopLand,
    /// exile a target card from a graveyard; a permanent card: a +1/+1 counter on the source
    EatCard,
    /// discard your hand, then draw as many cards as a target opponent has in hand (`same`: as you discarded)
    Knowledge { #[serde(default)] same: bool },
    /// exile a matching card from your graveyard: you may cast it until the end of your next turn
    Reclaim { f: Filter },
    /// search for a matching card: onto the battlefield tapped if an opponent controls more lands (and you like), else to hand
    FetchOrHand { f: Filter },
    /// (chapters) exile the top card, playable in the turns in which the source gets a lore counter / your next creature spell this turn gains haste
    Chain,
    NextHaste,
    /// exile the graveyards of any number of players
    EmptyGraves,
    // --- blocks (src/blocks.rs)
    /// `fx` at the beginning of the next step of this kind; "it", "that player" and X are then what they are now
    Later { at: Soon, fx: Vec<Fx> },
    /// at the beginning of the next end step this happens to it
    AtEnd { how: How, #[serde(default)] to: Sel },
    /// it explores, n times
    Explore { #[serde(default)] n: Num, #[serde(default)] to: Sel },
    /// n +1/+1 counters on an Army you control, or on a new one of these tokens
    Amass { #[serde(default)] n: Num, #[serde(deserialize_with = "an_army")] name: String, #[serde(default)] sub: String },
    /// any number of +1/+1 counters from the source onto another matching permanent
    ShiftCounters { f: Filter },
    /// doubles the +1/+1 counters on it (`all`: each kind of counter)
    DoubleCounters { #[serde(default)] to: Sel, #[serde(default)] all: bool },
    /// n additional land drops this turn
    MoreLands { #[serde(default)] n: Num },
    /// it is this as well: card types, a creature type (`every`: all of them), base P/T, colours ("BR"), keywords, until end of turn or (`lasting`) for good
    Shape { #[serde(default)] to: Sel, #[serde(default)] pt: Option<[Num; 2]>, #[serde(default)] types: String, #[serde(default)] sub: String, #[serde(default)] every: bool, #[serde(default)] colors: Option<String>,
            #[serde(default)] kw: Kw, #[serde(default)] lasting: bool,
            /// (--- named3) until your next turn
            #[serde(default)] next: bool,
            /// (--- late) it loses its abilities / its other creature types
            #[serde(default)] strip: bool, #[serde(default)] sole: bool },
    /// gain control of a target for good
    TakeOver { f: Filter },
    Flip { win: Vec<Fx>, #[serde(default)] lose: Vec<Fx> },
    /// a die with that many sides: the last entry whose number is reached happens ("amount": the result)
    Roll { sides: i32, of: Vec<(i32, Vec<Fx>)>, /** (--- named3) so much is added to the result */ #[serde(default)] plus: Option<Num> },
    Experience { #[serde(default)] n: Num },
    /// the top n: up to `take` matching cards to hand or onto the battlefield, where the others go
    /// (`attacking`: and it attacks "that player")
    Sight { n: Num, #[serde(default)] f: Filter, #[serde(default = "one")] take: i32, #[serde(default)] to: To, #[serde(default)] tapped: bool, rest: Pile, #[serde(default)] attacking: bool },
    /// up to n matching cards from your graveyard (or somebody else's) onto the battlefield under your control
    Revive { f: Filter, #[serde(default)] n: Num, #[serde(default = "you")] whose: Sel, #[serde(default)] tapped: bool, #[serde(default)] haste: bool, #[serde(default)] counters: i32, #[serde(default)] until: Option<How>, #[serde(default)] may: bool,
             /// attacking "that player"; `not_src`: never the source, which was sacrificed for it
             #[serde(default)] attacking: bool, #[serde(default)] not_src: bool,
             /// --- staples: exiled if it would leave
             #[serde(default)] fleeting: bool },
    /// sacrifice the source unless you pay
    KeepFor { cost: Cost },
    /// `fx` n times, each time with another target
    Times { n: Num, fx: Vec<Fx> },
    /// may move a +1/+1 counter from the source onto "it"
    Graft,
    /// `fx`, and whether that moved any card or permanent, and how many (`Cond::Did`, `Num::Done`)
    Watch { fx: Vec<Fx> },
    /// the source is exiled and returns as its other face, under your control
    FlipOver { name: String, #[serde(default)] owners: bool },
    /// may cast a matching card from there ("graveyard": exiled afterwards; "command": the commander) without paying its mana cost
    CastFreely { f: Filter, from: String, #[serde(default)] mv: Option<Num> },
    /// (ability in hand) exile it face down; it may be cast for its `foretell` cost on a later turn
    Foretell,
    // (src/bloom.rs)
    /// the Class gains its next level
    LevelUp,
    /// an emblem: this entry among the tokens, whose statics (and `free_hand`) count for its owner from then on
    Emblem { name: String },
    /// tempting offer: you, then each opponent who likes, and you once more for each of these
    Offer { fx: Vec<Fx> },
    /// gain control of a target for as long as you control the source or (`shield`: it gets a shield counter) it has a shield counter
    Hold { f: Filter, #[serde(default)] may: bool, #[serde(default)] shield: bool },
    /// look at the top n, exile one of them face down with the source (one more each time) / play one of those without paying
    HideMore { n: i32 },
    PlayKept,
    /// the source fights the permanent that gave it this ability
    FightGiver,
    /// each player draws as many cards as damage was dealt to the source this turn by what they controlled
    WoundDraw,
    /// n token copies of a permanent (`twice`: twice as many of one that matches), with other base P/T, not legendary, attacking "that player"
    /// (`lore`: a Saga gets up to so many lore counters)
    CopyOf { #[serde(default)] lore: i32, of: Sel, #[serde(default)] n: Num, #[serde(default)] pt: Option<[i32; 2]>, #[serde(default)] common: bool, #[serde(default)] haste: bool, #[serde(default)] attacking: bool, #[serde(default)] until: Option<How>, #[serde(default)] twice: Option<Filter>, #[serde(default)] may: bool },
    /// "it" died: its controller gets two copies of it with half its power and toughness, rounded up
    Halves,
    /// each player keeps one creature and sacrifices the others; those kept can't attack you any more
    VowAll,
    /// destroys everything else with the name of "it"
    Namesakes,
    /// you may exile n cards from your graveyard; if you do, `fx`, and again
    Refeed { n: i32, fx: Vec<Fx> },
    /// you may pay {X}: X damage to any target
    PayBolt,
    /// until your next turn you draw a card whenever "it" deals combat damage
    Prize,
    /// all attacking creatures leave combat and untap; another combat follows, in which they attack somebody else than you
    Gambit,
    /// each player reveals their top card: {G} and 1 life for each nonland card; then each player draws a card
    Parley,
    /// n loyalty counters on each matching planeswalker
    Loyal { #[serde(default)] n: Num, f: Filter },
    /// up to one card from a graveyard is exiled with the source
    KeepCard,
    /// taps any number of your untapped matching permanents: that much mana in any colours
    TokenMana { f: Filter },
    /// the source goes from the graveyard into exile
    ExileSelfGy,
    /// looks at the top card of your library: `fx` if it matches
    TopIs { f: Filter, fx: Vec<Fx>, /* --- named5: if it doesn't match */ #[serde(default)] other: Vec<Fx> },
    /// your creature spells can't be countered this turn
    SureBeasts,
    /// a gift for an opponent of your choice ("that player")
    Give { fx: Vec<Fx> },
    /// (first in an ability that asks for `Num::Ticks`) it resolves
    Tick,
    /// what follows may have the same targets as what came before
    Anew,
    // --- axonil
    /// It returns from the graveyard to the battlefield tapped as its other side, this token (Ojer Axonil).
    Reborn { name: String },
    /// ... and transforms back.
    TurnBack,
    /// "You may exile that many cards from the top of your library. You may play them this turn."
    Kindle,
    /// Exile the top card; it can be played as long as it is exiled with this / the cards still exiled with it go to the graveyard, and it deals
    /// that much damage to each opponent (Valakut Exploration).
    Stoke,
    Erupt,
    /// Exile the top n cards, one of them can be played until the end of your next turn.
    Sift { n: i32, #[serde(default)] now: bool },
    /// Target enchantment deals damage equal to its mana value to its controller, unless they sacrifice it.
    Bane,
    /// Exile the top card, playable this turn; your commander gets +X/+0 until end of turn, X its mana value.
    Brawl,
    /// Your opponents can't gain life this turn.
    Parch,
    /// You may exile target land you control: lands with its name make one more (Extraplanar Lens).
    Imprison,
    // --- sets
    /// `fx`, and which cards it put there: `Num::Moved`, the filter words "moved" and "unmoved" ("left": permanents that left the battlefield, as they were)
    Track { to: Way, fx: Vec<Fx> },
    /// for each of these players in turn order, as "that player"
    ForEach { who: Sel, fx: Vec<Fx> },
    /// for each matching permanent, as "it"; `moved`: for each of what the last `Fx::Track` moved, wherever it is
    ForAll { f: Filter, #[serde(default)] moved: bool, fx: Vec<Fx> },
    /// for each of any number (or up to `max`) of target players, as "that player"
    TargetPlayers { #[serde(default)] opp: bool, #[serde(default)] max: Option<Num>, fx: Vec<Fx> },
    // --- moves
    /// Cards that aren't on the battlefield go from `from` ("graveyard hand exile library") of these players to `to`. Which ones: up to `n` that match (`every`: all of them,
    /// `random`: at random; `sum`: with this total mana value at most; `unlike`: with different names), chosen by `by` (you), `may`: or none, `each`: that many of each of these players (who are then "that player");
    /// or `card`: the source ("self"), "it", what the last `Fx::Track` moved ("each moved ..."). `aim`: they are targets, `old`: they were there before it was paid for and before the effects in front of this one.
    /// `single`: all of them from one player's zone.
    /// `top`: only that many cards from the top of each library, looked at; then the others of these go to `rest` (without it they stay where they are).
    /// Onto the battlefield under your control or (`theirs`) their owner's; `until`: what happens at the next end step. `fx` for each of them, as "it"
    Move { from: Zones, #[serde(default = "you")] whose: Sel, #[serde(default)] by: Option<Sel>, #[serde(default)] card: Option<Sel>, #[serde(default)] f: Filter, #[serde(default)] n: Num, #[serde(default)] every: bool,
           #[serde(default)] may: bool, #[serde(default)] random: bool, #[serde(default)] each: bool, #[serde(default)] sum: Option<Num>, #[serde(default)] aim: bool, #[serde(default)] old: bool, #[serde(default)] unlike: bool, #[serde(default)] single: bool, #[serde(default)] top: Option<Num>, #[serde(default)] rest: Option<Goal>, to: Goal,
           #[serde(default)] theirs: bool, #[serde(default)] tapped: bool, #[serde(default)] haste: bool, #[serde(default)] attacking: bool, #[serde(default)] counters: Option<Num>, #[serde(default)] until: Option<How>,
           #[serde(default)] finality: bool, #[serde(default)] fx: Vec<Fx> },
    /// Each of these players in turn order chooses up to `n` matching permanents (`least`: that many at least; `own`: which they control; `random`), then `fx` ("picked", "unpicked").
    /// `keep`: what is chosen is spared, else it is what suffers
    Elect { #[serde(default = "you")] who: Sel, f: Filter, #[serde(default)] n: Num, #[serde(default)] least: Num, #[serde(default)] own: bool, #[serde(default)] random: bool, #[serde(default)] keep: bool, fx: Vec<Fx> },
    /// `by` (you) gains control of it until end of turn, for as long as you control the source ("gone") or for good; it untaps, gets these keywords, and `fx` for it as "it"
    Control { to: Sel, #[serde(default)] by: Option<Sel>, #[serde(default)] until: Option<Span>, #[serde(default)] untap: bool, #[serde(default)] kw: Kw, #[serde(default)] may: bool, #[serde(default)] fx: Vec<Fx> },
    /// an Equipment or Aura (what a filter of yours finds, "it", the source) is attached to something else, both chosen together (`free`: they aren't targets)
    Fix { what: Sel, to: Sel, #[serde(default)] may: bool, #[serde(default)] free: bool },
    /// these players turn over cards until `n` of them match: those go to `to`, the others to `rest`; `fx` for each of the first, as "it". `may`: they needn't go there (then they go with the others)
    Until { #[serde(default = "you")] whose: Sel, f: Filter, #[serde(default)] n: Num, to: Goal, rest: Goal, #[serde(default)] theirs: bool, #[serde(default)] tapped: bool, #[serde(default)] may: bool, #[serde(default)] fx: Vec<Fx> },
    /// n +1/+1 counters divided among up to `most` matching creatures
    /// (`may`: none of them; `some`: also fewer counters; `free`: they aren't targets). They are `picked` afterwards.
    Portion { n: Num, f: Filter, #[serde(default)] most: Option<Num>, #[serde(default)] may: bool, #[serde(default)] some: bool, #[serde(default)] free: bool },
    /// Search for up to `n` matching cards (`unlike`: with different names); an opponent (`mine`: you) chooses `take` of them, which go to `first`, the others to `rest`
    Parcel { f: Filter, n: Num, #[serde(default)] unlike: bool, #[serde(default)] mine: bool, take: usize, first: Goal, rest: Goal, #[serde(default)] tapped: bool },
    /// it is goaded
    Goads { to: Sel },
    /// an Aura token (a Role) attached to it
    Dress { name: String, to: Sel },
    /// from `least` to `most` different modes; `ever`: none that the source has chosen before
    Modes { of: Vec<Vec<Fx>>, least: Num, most: Num, #[serde(default)] ever: bool },
    // --- tally
    /// n counters of this kind ("stun", "shield", "loyalty", "+1/+1", "flying", "charge", "nest"...) on each of these
    Put { kind: Counted, #[serde(default)] n: Num, #[serde(default)] to: Sel },
    /// The counters that the source had (`it`: what the event is about) go on a target: all of them, or (`plus`) only the +1/+1 counters. `may`: or on none; `free`: chosen, not a target
    Heir { f: Filter, #[serde(default)] it: bool, #[serde(default)] plus: bool, #[serde(default)] may: bool, #[serde(default)] free: bool },
    /// n counters (`all` of them) of this kind, or of any, come off it; `up_to`: fewer if that is better. How many: "amount" for what follows
    Uncount { #[serde(default)] kind: Option<Counted>, #[serde(default)] n: Num, #[serde(default)] all: bool, #[serde(default)] up_to: bool, #[serde(default)] to: Sel },
    /// n counters (none: as many as you like, `all`: all of them) of this kind, or of any, go from one permanent to the other
    Carry { #[serde(default)] kind: Option<Counted>, #[serde(default)] n: Option<Num>, #[serde(default)] all: bool, #[serde(default)] from: Sel, to: Sel },
    /// a land of yours becomes a 0/0 creature with haste that is still a land, with n +1/+1 counters; when it dies or is exiled, it returns tapped
    Earthbend { #[serde(default)] n: Num },
    /// a token copy of the source, a card that its price exiled: a Zombie without a mana cost (`big`: black and 4/4, else white)
    Mummy { #[serde(default)] big: bool },
    /// n +1/+1 counters on the source, if it isn't monstrous yet, and then it is / on the creature of yours with the least toughness
    Monstrous { #[serde(default)] n: Num },
    Bolster { #[serde(default)] n: Num },
    /// a token's other side (Incubator): it stays the same object, with its counters
    TurnToken { name: String },
    /// a token by that name with n +1/+1 counters (incubate: the number is known before the token is there)
    Incubate { name: String, #[serde(default)] n: Num },
    /// you may pay this (the parts of a cost, as an ability has them); `fx` if you did. "it" is what was sacrificed, if something was,
    /// or with `keep` still what it was before
    Pays { price: Box<Act>, fx: Vec<Fx>, #[serde(default)] keep: bool },
    /// `fx`, unless `who` pays this
    Unless { price: Box<Act>, #[serde(default = "that_player")] who: Sel, fx: Vec<Fx> },
    /// n mana, each of one of these colours ("RG", "any"); `unlike`: of different colours, `same`: all of one, `stays`: it doesn't go away as the phases end this turn
    AddOf { n: Num, of: String, #[serde(default)] unlike: bool, #[serde(default)] same: bool, #[serde(default)] stays: bool },
    // --- events
    // --- lasting
    /// a rule that belongs to no permanent, for as long as `until` says: `name` is the entry with its triggers, statics and replacements (an emblem's: `Fx::Emblem`)
    Rule { name: String, #[serde(default)] until: Till },
    /// permanents have the triggers of the entry `name` until end of turn (`ever`: for good)
    Grant { name: String, #[serde(default)] to: Sel, #[serde(default)] ever: bool },
    /// n tokens that are copies of a permanent (or of what "it" was), but are something besides: card types, creature types, colours, keywords, another size, not legendary
    CopyAs { of: Sel, #[serde(default)] n: Num, #[serde(default)] types: String, #[serde(default)] sub: String, #[serde(default)] pt: Option<[i32; 2]>, #[serde(default)] colors: String, #[serde(default)] kw: Kw, #[serde(default)] tapped: bool, #[serde(default)] common: bool,
             #[serde(default)] haste: bool, #[serde(default)] until: Option<How>, #[serde(default)] may: bool, /* --- named: it is legendary */ #[serde(default)] noble: bool, /* --- names4: instead of its own colours and creature types */ #[serde(default)] sole: bool },
    /// a matching card in your graveyard gains flashback for its mana cost, until the end of the turn (`FlashAll`: all instants and sorceries)
    FlashOne { f: Filter },
    // --- permits
    /// a creature becomes prepared: a copy of its spell may be cast (`CastCopy`, by an ability of it that costs what the spell costs), and then it is no longer
    Prepare { #[serde(default)] to: Sel },
    CastCopy { name: String },
    /// a life total becomes n
    LifeIs { n: Num, #[serde(default = "you")] who: Sel },
    // --- xyris and ivy
    /// each player draws n cards, then discards n at random
    Churn { n: i32 },
    /// "that player" may draw up to two cards at the beginning of the next turn's upkeep
    TheyDrawLater,
    // (Ivy)
    /// "it" and this creature: power and toughness are switched until end of turn
    Twist,
    /// whenever "it" deals combat damage to a player this turn, its controller draws that many cards
    Insight,
    /// until end of turn the source's base power is the number of cards in its controller's hand
    Fist,
    /// may pay {X} to draw X cards
    PayDraw,
    /// this land becomes a copy of a target creature you control until end of turn; no legend rule for you this turn
    EchoHall,
    /// (ability) copy a spell of yours that wasn't cast (`Game::echo_one`)
    CopyUncast,
    // --- staples (src/staples.rs)
    /// happens unless the controller of "it" pays this and `more` generic mana; what else waits because of the same player is settled together
    Tax { #[serde(default)] cost: Cost, #[serde(default = "zero")] more: Num, fx: Vec<Fx> },
    /// you have protection from everything until your next turn
    Haven,
    /// ... your life total can't change as long, and all your permanents phase out
    Fade,
    /// this turn: your life total can't change / you have hexproof
    Steady,
    HexYou,
    /// your opponents can't cast matching spells this turn
    Forbid { #[serde(default)] f: Filter },
    /// the next spell you cast this turn can't be countered
    /// (`spells`: --- named3, the next instant or sorcery)
    NextSure { #[serde(default)] spells: bool },
    /// you may exile a matching card from your hand: the source makes mana of its colours
    Etch { f: Filter },
    /// {C} equal to the mana value of the countered spell at your next main phase
    Siphon,
    /// a card from any graveyard on top of its owner's library
    OnTop,
    /// look at a player's hand
    Peek,
    /// `fx` with a target opponent as "that player": for the pilot the one it minds least
    ToWeak { fx: Vec<Fx> },
    /// target land you control becomes a 0/0 creature with haste that's still a land, with n +1/+1 counters; it returns tapped when it dies or is exiled
    /// keywords until your next turn
    Guise { kw: Kw, #[serde(default)] to: Sel },
    /// each opponent chooses a permanent of each type that they control and sacrifices the rest
    KeepKinds,
    /// sacrifice the source unless you sacrifice a matching permanent
    Forfeit { f: Filter },
    /// n damage to what has just been dealt 1 damage (`Ev::Pinged`)
    Ping { #[serde(default)] n: Num },
    /// you may draw that many cards; only once each turn (it waits for more if more is sure to come)
    Harvest { n: Num },
    /// until end of turn an Island that is tapped for mana makes {U} more, whoever's it is
    Tide,
    /// n mana, each in one of these colours ("UR")
    AddMix { n: Num, c: String },
    // (playing from the library and the graveyard, searching, returning)
    /// up to n (`exact`: n, no fewer) matching cards from your graveyard, chosen first (`apart`: no two with the same mana value); `sac`: then you sacrifice
    /// one of these, or nothing returns
    RaiseSome { f: Filter, #[serde(default = "many")] n: Num, #[serde(default)] exact: bool, #[serde(default)] apart: bool, #[serde(default)] tapped: bool, #[serde(default)] sac: Option<Filter> },
    /// each player exiles the creature cards of their graveyard, sacrifices all creatures and puts the exiled cards onto the battlefield
    LivingDeath,
    /// (an Aura with `grave` enters) a matching card from any graveyard under your control, with the source attached to it
    Haunt { f: Filter },
    /// a matching card from your library (`gy`: or graveyard) onto the battlefield
    Summon { f: Filter, #[serde(default)] gy: bool },
    /// copy the spell that resolves
    CopySelf,
    /// search for up to n matching cards and put them into the graveyard
    BuryMany { f: Filter, n: Num },
    /// draw a card, then put the source on top of its owner's library
    TopOff,
    /// you may draw two cards; then two cards in your hand that were drawn this turn: 4 life for each, or it goes on top of the library
    TwoMore,
    /// exile the top card of your library
    ExileTop,
    /// look at as many cards as your devotion to blue, one of them on top, the rest on the bottom; if there are no more than that in the library, you win
    Devout,
    /// exile the top card face down; it comes to hand at the beginning of your next end step
    Lay,
    /// "it", a card just discarded, is exiled from the graveyard
    ExileTossed,
    /// put any number of cards from hand on the bottom of the library, then draw as many and one more
    Refresh,
    /// mill n cards; you may pay this and some life to take one of them
    Ripple { n: i32, cost: Cost, life: i32 },
    /// you can't cast spells any more this turn
    Seal,
    /// look at the top n and put them back in any order (an ability that can be used again and again: the pilot does it once a turn)
    LookOver { n: i32 },
    /// a matching card in your graveyard may be cast this turn
    OpenGrave { f: Filter },
    /// you have no maximum hand size for the rest of the game
    Boundless,
    /// reveal n cards, an opponent makes two piles, one goes to your hand and the other into your graveyard
    Piles { n: i32 },
    /// the source is harnessed: "charge >= 1"
    Harness,
    /// you may exile a matching card from hand with the source / cast a copy of that card without paying its mana cost
    Engrave { f: Filter },
    CastEngraved,
    /// each player exiles cards from the top of their library until a nonland card; you may cast any of those for free
    CastAllTops,
    /// exile a matching card from your graveyard (X = 1: all of them), and cast copies of them for free
    CastCopies { f: Filter },
    /// search for a card and exile it; with X = 1 it may be cast for free if its mana value is at most this; else it goes to hand
    SeekCast { mv: i32 },
    /// exile the top card, and it may go to hand unless it has the name of another one exiled so; again until one does or two have the same name
    TaintedPact,
    /// name a card, exile six cards, then all until that card, which goes to hand
    Consult,
    /// if it was cast from hand and is the second one of its name this game, you win; else 7 life, and (`Rules::seventh`) back into the library
    Approach,
    /// any number of matching cards from hand onto the battlefield
    Unload { f: Filter },
    /// a creature card from your graveyard: onto the battlefield if its mana value is at most your experience counters, else to hand
    ExperiencedReturn,
    /// "that player" gets as many poison counters as the event's amount
    Venom,
    /// you may do this only once each turn
    OnceMay { fx: Vec<Fx> },
    /// reveal cards until one matches: it enters, the rest go to the bottom
    RevealFor { f: Filter },
    /// exile cards until a legendary nonland card with lesser mana value than "it"; it may be cast for free, the rest go to the bottom
    Unify,
    /// exile the top n cards of "that player"'s library; those with mana value up to n may be cast for free
    Ransack { n: Num },
    /// look at the top n: one may go to hand, any lands enter tapped, the rest go into the graveyard
    Flock { n: Num },
    /// you may sacrifice a matching permanent; if you do, the rest ("it" is what was sacrificed)
    MaySac { f: Filter, then: Vec<Fx> },
    // (the stack, combat, equipment, artifacts and copies)
    /// exile the top card of "that player"'s library; you may cast it this turn, for its own colours
    StealCast,
    /// put the counters that "it" had as it left on the source / you may move all counters from the source onto a target creature
    Gather,
    Decant,
    /// each creature deals 1 damage to its controller
    Backbite,
    /// the source becomes a copy of a target permanent card in your graveyard until end of turn / of a matching permanent of yours with mana value X, for good
    EchoGrave,
    EchoMine { f: Filter },
    /// untap a target attacking creature; no combat damage is dealt to it or by it this turn
    Maze,
    /// combat damage that would be dealt to you this turn is prevented, and for each 1 of it you get this token
    Inkshield { name: String },
    /// proliferate; then any permanents of yours that got a counter by it phase out
    Ripples,
    /// X times: each opponent loses n life unless they sacrifice a nonland permanent or discard a card
    Torment { n: i32 },
    /// choose a creature type: this happens to all creatures of other types
    Cull { how: How },
    /// gain control of all matching permanents that "that player" controls
    TakeAll { f: Filter },
    /// (the spell under this one has been countered) its controller mills one to three cards at random, then exiles cards until a nonland card with another name,
    /// which they may cast for free; the rest goes to the bottom
    Trickery,
    /// (the spell under this one goes back to its owner's hand) copy it once it is there
    Revert,
    /// (you have cast a spell) up to one: a spell that you don't control, or a nonland permanent, returns to its owner's hand
    Repel,
    /// exile up to one target creature you own, search for a basic land; both enter under your control
    HearthHome,
    /// copy the spell just cast ("it"); the copy of a permanent spell becomes a token
    CopyCast,
    /// the next spell you cast this turn has improvise
    NextImprovise,
    Shuffle,
    /// return a target to its owner's hand; its controller may then sacrifice a land to do the same with a target of their choice, and so on
    Ricochet { to: Sel },
    /// change the target of an instant or sorcery with a single target to the source
    Reaim,
    /// (Springheart Nantuko) you may pay this if the source is attached to a creature you control: a token copy of it. If there is none: this token
    Sprout { cost: Cost, name: String },
    /// what the flicker before this has brought back gets a +1/+1 counter if it is of this type
    Haunted { sub: String },
    // (commanders with rules of their own)
    /// these players get a rad counter
    Rad { #[serde(default)] n: Num, who: Sel },
    /// a +1/+1 counter on each of up to n target creatures
    GrowSome { n: Num },
    /// each player discards a card, then you draw a card for each card type among those
    DiscardTypes,
    /// a token copy of "it", a card, tapped, that is this instead of its own size, creature types and colours
    /// (`ready`: untapped)
    CopyCard { pt: [i32; 2], sub: String, colors: String, #[serde(default)] ready: bool },
    /// a creature card from any graveyard onto the battlefield under its owner's control
    Exhume { f: Filter },
    /// attach up to one Equipment you control to the source
    TakeUp,
    /// a matching card in an opponent's graveyard that was put there from their library this turn, onto the battlefield under your control
    Salvage { f: Filter },
    /// a token copy of "it" with haste; at your next end step it is sacrificed unless you pay this
    SecondLife { cost: Cost },
    /// exile the top n cards of a target opponent's library: `one_free` may let you cast one
    Glean { n: i32 },
    /// put n cards from hand on the bottom of the library
    Tuck { n: i32 },
    /// the active player pays this, or their creatures can't attack planeswalkers of the source's kind that you control this turn
    Shun { cost: Cost },
    /// roll a six-sided die, and another one for each mana from a Treasure that paid for this
    Dice,
    /// move a counter from a creature you control onto another one
    MoveOne,
    /// the top card of your library goes to your hand ("amount": its mana value)
    TopToHand,
    /// firebending n: that much {R}, which stays until end of combat
    Fire { n: i32 },
    /// the source is exiled and returns with its front face up, under its owner's control
    FrontAgain,
    // --- named (src/named.rs)
    /// until your next turn creatures of your opponents attack each combat, somebody else than you if they can
    Rampage,
    /// "that player" may tap "it"; if not, `fx`
    TapOr { fx: Vec<Fx> },
    /// you may pay {X}, up to `most`; if you do, `fx` with X
    PayUpTo { most: Num, fx: Vec<Fx> },
    /// the top card goes to hand, for life equal to its mana value, as often as you like
    Nauseam,
    /// the source becomes a copy of a matching target, until end of turn or (`stays`) for good
    Mirage { f: Filter, #[serde(default)] stays: bool },
    /// for each matching permanent that entered (`fell`: died) together with the one that this triggered for, as "it"
    ForCame { f: Filter, #[serde(default)] fell: bool, fx: Vec<Fx> },
    /// one of the matching cards that were put into your graveyard from the library together with the one that this triggered for enters
    RaiseSunk { f: Filter },
    /// activated abilities of a permanent can't be activated this turn
    Quiet { to: Sel },
    /// scry a number that varies
    ScryBy { n: Num },
    /// exile any number of cards from hand, draw as many from the top without drawing, put the others on top in any order
    Rack,
    /// exile the top card of the library: you may cast it now, else that much damage to each opponent
    TryTop { burn: i32 },
    /// n damage to each opponent, and you gain what was dealt
    Sap { n: Num },
    /// an extra turn after this one, and you lose the game at the beginning of its end step
    LastTurn,
    /// `fx`, again and again as long as something moved (`Cond::Did`)
    Repeat { fx: Vec<Fx> },
    /// n copies of the spell just cast ("it")
    CopyTimes { n: Num },
    /// each player looks at the top n: a land card and an instant or sorcery card may go to hand, the rest to the bottom
    Vast { n: i32 },
    /// it connives n: its controller draws n cards, discards n, and it gets a +1/+1 counter for each nonland card among those
    Connives { #[serde(default)] n: Num, to: Sel },
    /// for each creature that was tapped to convoke this spell, as "it"
    Convoked { fx: Vec<Fx> },
    /// a target creature can't be blocked this turn by creatures of a player with the most life
    Gate,
    /// it can't be blocked this turn except by creatures with haste
    Brisk { to: Sel },
    /// gain control of "it" until the end of your next turn
    Nab,
    /// a target artifact and a target artifact card in its controller's graveyard change places
    Weld,
    /// look at the top n: a land may enter tapped, else one of them goes to hand; the rest to the bottom
    Genesis { n: i32 },
    /// two target creatures of different players return to their owners' hands
    Part,
    /// each player chooses a creature type; each player returns all their creature cards of these types to the battlefield
    Bidding,
    /// each player chooses a number in secret: damage for the highest, a new hand for all but the lowest
    Misfortune,
    /// each opponent chooses: you have a creature of theirs until end of turn, or you draw a card and get a Treasure
    Spotlight,
    /// a token copy of a creature of yours, tapped and attacking "that player", exiled at end of combat; from 15 on a d20 perhaps another one
    Wild,
    /// search the library of this player for a card, exile it face down; you may play it as long as it stays there
    Stash { whose: Sel },
    /// up to one target creature is spared, all others are exiled, and their owners may cast them for {2}; until your next turn opponents cast spells from hand only
    Airbend,
    /// any number of Auras and Equipment from your graveyard enter attached to what the source enchants
    Mantle,
    /// attach any number of Auras and Equipment you control to a permanent
    FitOut,
    /// "it" is a Treasure and nothing else, for good
    Gild,
    /// "that player" gets poison counters until they have n
    PoisonTo { n: i32 },
    /// modes for n pawprints in all, each as often as you like, in the printed order
    Pawprints { n: i32, of: Vec<(i32, Vec<Fx>)> },
    /// for each player you choose a creature; all others are sacrificed
    OneEach,
    /// a target player can't cast spells this turn; X = 1: and creatures can't attack
    Chant,
    /// the card just discarded is exiled from the graveyard and may be played this turn / (`free`) it may be cast now without paying its mana cost
    Replay { #[serde(default)] free: bool },
    /// search for any number of colorless nonland cards and exile them; they may be cast this turn without paying their mana costs
    Unbound,
    /// "it" doesn't untap during its controller's next untap step
    Stiffen,
    /// n damage divided among up to `most` target creatures and planeswalkers
    Split { n: Num, #[serde(default)] most: Num, #[serde(default)] f: Option<Filter> },
    /// X mana spent on X and on more targets: that much less damage to each of one target more
    Comet,
    /// the power and toughness of "it", a land that was made a creature, are the number of lands its controller has
    Acres,
    /// (soulbond) the source and another unpaired creature you control are paired (`it`: with the one that has just entered)
    Bond { #[serde(default)] it: bool },
    /// when it dies its controller draws a card, and it is sacrificed at the beginning of the next end step (what blitz says)
    Blitzed { to: Sel },
    /// the top card is exiled face down, and goes to your hand when this new token leaves the battlefield
    Guarded { name: String },
    // --- names2
    /// permanents have these keywords and +p/+t until then (`until`: eot, next, my_end; `ever`: as long as the source is there), those that match now
    Lasts { #[serde(default)] kw: Kw, #[serde(default = "zero")] p: Num, #[serde(default = "zero")] t: Num, #[serde(default)] to: Sel, #[serde(default)] until: Till },
    /// until end of turn a Swamp that is tapped for mana makes {B} more, whoever's it is
    Muck,
    /// the source's toughness and the life total of a target opponent change places
    Perdition,
    /// the active player does it ("that player" stays who it was)
    Active { fx: Vec<Fx> },
    /// the next instant or sorcery spell you cast this turn is copied n times
    NextCopies { #[serde(default)] n: Num },
    /// protection from each colour until end of turn
    EachColor { to: Sel },
    /// a commander you own goes from the command zone onto the battlefield with haste, and back at the beginning of the next end step
    CallOver,
    /// search for a matching card and cast it without paying its mana cost
    SearchCast { f: Filter },
    /// up to one matching target is airbent: exiled, and its owner may cast it for {2}
    AirbendOne { f: Filter },
    /// the source returns from the graveyard to the battlefield, attached to "it"
    Cling,
    /// nobody loses life this turn, and every player has hexproof
    AllLive,
    /// this turn you may cast spells from your graveyard, and cards that would go there are exiled
    Cellar,
    /// the other door of the source, a Room, is unlocked (1: the left one, 2: the right one): it is this entry from now on
    Unlock { name: String, door: i32 },
    // --- names3 (src/names3.rs)
    /// the next creature spell you cast this turn enters with n +1/+1 counters more
    NextGrown { #[serde(default)] n: Num },
    /// for each planeswalker you control one more loyalty ability may be activated this turn
    VeilMore,
    /// doubles the number of each kind of counter that you have (energy, experience)
    DoubleOwn,
    /// reveal the top n: a creature card and a land card may enter, the rest go to the bottom
    Reap { n: Num },
    /// you may unattach an Equipment from a creature of yours: that creature is tapped and indestructible until end of turn
    Unhook,
    /// it loses all abilities and is a creature with this type, size and colour, for good (it keeps its other card types)
    Elk { to: Sel, sub: String, pt: [i32; 2], colors: String },
    /// all these lose all abilities until end of turn
    StripAll { to: Sel },
    /// exile the top n, playable this turn; at the next end step what is left goes to the graveyard, and this token comes for each
    Glimpse { n: i32, name: String },
    /// "that player" has the rule `name` until your next turn
    Brand { name: String },
    /// each player exiles cards until a nonland card; an opponent chooses one of those, up to n of the others may be cast for free
    TopsBut { n: i32 },
    /// another end step after this one, once each turn
    EndAgain,
    /// each player keeps creatures with total power n or less and sacrifices the others
    KeepUnder { n: Num },
    /// a target creature with a counter on it: when it dies this turn it returns to its owner's hand
    Vouch,
    /// Lim-Dûl's Vault
    Vault,
    /// another counter of a kind that is there already on a target permanent
    OneMore,
    /// (in `Fx::Repeat`) and so once more
    Again,
    /// you may exile a nonland card from hand with the source: what shares a card type with it ("imprinted") is what counts
    Resemble,
    /// exile an instant or sorcery card at random from your graveyard with the source, then cast copies of all cards exiled so
    Bombard,
    /// a target (`f`) becomes a copy of another target (`of`) until end of turn, and is an artifact as well
    Liken { f: Filter, of: Filter },
    /// exile the top n: a land may enter, and one spell of each card type may be cast for free
    Augury { n: i32 },
    /// you, and an opponent if you like, manifest n cards from hand; you draw a card for each
    ManifestHands { n: i32 },
    /// "it", a creature that died, may be exiled with the source; the cards exiled before go to the graveyard / `fx` with that card as "it"
    Vat,
    WithKept { fx: Vec<Fx> },
    /// n mana that is only for something: `ab` says what colours and what for (`lasts`: it doesn't go away before the turn ends)
    AddFor { n: Num, ab: Box<ManaAb> },
    /// each player votes for time (you take an extra turn) or money (you gain control of a permanent the voter owns)
    Council,
    /// you may choose two of these, each for another player
    Charms { of: Vec<Vec<Fx>> },
    /// you choose how creatures block this combat (always: they don't)
    Marshal,
    /// each opponent exiles cards until an instant or sorcery card; up to n of those may be cast for free
    Wonder { n: i32 },
    /// the card just discarded is exiled from "that player"'s graveyard: it may be played in your turns while you have the source
    Boneyard,
    /// a matching card from "that player"'s graveyard may be cast now, with mana of any type
    PickGrave { f: Filter },
    /// the source and this card, both on the battlefield, become one permanent, `name`
    Meld { with: String, name: String, /* --- named5: tapped and attacking */ #[serde(default)] attacking: bool },
    /// pay the mana value of a creature card in your graveyard: the source becomes a copy of it that flies and has the abilities of the entry `name`
    LikeCard { name: String },
    /// the source may become a copy of "it" until end of turn, but legendary and with its own name
    LikeIt,
    /// instants and sorceries may be cast from the graveyards of the opponents this turn, and are exiled then
    GraveTurn,
    /// up to one target creature blocks "it" this turn if it can
    Compel,
    /// a target creature with defender can attack this turn
    WalkOut,
    /// each of these regenerates: the next time it would be destroyed this turn it is tapped instead
    RegenAll { to: Sel },
    // --- named3 (src/named3.rs)
    /// "it" deals n damage to any target; of the permanents only what matches
    Riposte { n: Num, #[serde(default)] f: Filter },
    /// a target player other than "that player", as "that player"
    TargetOther { fx: Vec<Fx> },
    /// "that player" exiles the top card of their library; a nonland card may be cast without paying
    Pry,
    /// exile the opponents' graveyards; the spells there may be cast this turn with mana of any type, what is left goes back at the next end step
    Betrayal,
    /// lands may be played from the graveyard this turn as well (with `Cellar`)
    Will,
    /// "it" has just died: it is exiled with a hit counter / you may take a hit counter from a card that "that player" owns in exile; if you do, `fx`
    HitMark,
    Collect { fx: Vec<Fx> },
    /// any number of matching permanents are airbent / up to one is exiled, and its owner may cast it for its own cost
    AirbendMany { f: Filter },
    Levitate { f: Filter },
    /// copy the spell just cast ("it"); a token gains haste and is sacrificed at the end step
    CopyBrief,
    /// destroy any number of matching permanents with this total mana value at most
    Shatter { f: Filter, sum: Num },
    /// you may cast a spell from "that player"'s hand without paying
    PickHand,
    /// you separate the permanents of "that player" into two piles; they sacrifice the one of their choice
    Sunder,
    /// a player gets two +1/+1 counters on a creature of theirs, a second one a card, a third one two Treasures
    Bestow,
    /// each opponent chooses one of these, which happens to "that player" (and to you, as it says)
    EachPicks { of: Vec<Vec<Fx>> },
    /// you and "that player" reveal your top cards: each loses life by the other's mana value, and the cards go to hand
    Compare,
    /// each player that the source attacked this turn loses the game
    Destiny,
    /// your life total and the source's toughness change places
    ExchangeLife,
    /// the next n damage that would be dealt to a matching target this turn is prevented
    PreventNext { n: i32, f: Filter },
    /// a player may copy the spell that resolves (Chain of Smog)
    Smog { n: i32 },
    /// the damage that was prevented is dealt to its source instead: "it" if that is a creature, else whoever controls it
    Comeuppance,
    /// you may cast an instant or sorcery card from your graveyard, paying for it; it is exiled afterwards. Once each turn for the source
    CastOld,
    /// that much {R}, which stays until end of combat
    FireBy { n: Num },
    /// the source becomes a copy of a matching target for good, but keeps its name and the entry `name`; then a +1/+1 counter
    Reflect { f: Filter, name: String },
    /// a token that blocks the creature that the source blocks
    BlockingToken { name: String },
    /// after the second main phase another combat (attackers untap as it begins) and another main phase
    LateCombat,
    /// exile any number of your other nonland permanents until the source leaves; a token for each
    Shelve { name: String },
    /// look at the top card of the library; it may be cast without paying, else it stays there
    TopFree,
    /// X is this for what follows
    LetX { n: Num, fx: Vec<Fx> },
    /// these players can't cast spells this turn
    Muzzle { who: Sel },
    /// the turn ends
    EndTurn,
    /// a counter of this kind on a target land; as long as it lies there the land is of this type as well, or (no type) has no types and abilities but {T}: Add {C}
    Scar { kind: Counted, #[serde(default)] sub: String },
    // --- names4 (src/names4.rs)
    /// each player, you first, may put so many +1/+1 counters on a creature of theirs, or draw a card; who does can't attack you until your next turn (`theirs`: during their next turn)
    Truce { #[serde(default)] counters: i32, #[serde(default)] draw: bool, #[serde(default)] theirs: bool },
    /// a target gains protection from a card type of your choice until end of turn / these: from each colour of "it" / from one colour of your choice
    KindShield { f: Filter },
    Shades { to: Sel },
    HueShield { to: Sel },
    /// (a creature with `Rules::snatch` enters) counter the spell that waits to resolve, if it matches; else `other`
    Stutter { f: Filter, #[serde(default)] draw: bool, #[serde(default)] other: Vec<Fx> },
    /// each player chooses a colour: exile each permanent that has a colour, unless it is only the one its controller chose
    Obliterate,
    /// each player votes for a nonland permanent that you don't control: those with the most votes are exiled
    ExileByVote,
    /// each opponent chooses silence or snitch in secret (Prisoner's Dilemma)
    Dilemma,
    /// each player may pay any amount of mana, then each player draws as many cards as was paid in all
    JoinForces,
    /// reveal the top n: a card of each card type may go to hand, the rest to the bottom
    OneOfEach { n: i32 },
    /// sacrifice an artifact, search for another one; you pay the difference in mana value, or it goes to the graveyard
    Transmute,
    /// exile an instant or sorcery card from any graveyard, and cast up to n copies of it for free
    Deluge { n: i32 },
    /// roll two dice: one result is damage to each creature, the other a number of Treasures
    TwoDice { sides: i32 },
    /// "that player" mills n, again and again as long as the two cards are nonland cards that share a colour
    Grind { n: i32 },
    /// the spell that this triggered for returns to its owner's hand
    Unspell,
    /// each Aura card from your graveyard onto the battlefield, on creatures only
    ReturnAuras,
    /// choose a creature type: up to n creature cards of it from your graveyard to the battlefield (all of them if the spell was foretold)
    Voyage { n: i32 },
    /// "it" returns from the graveyard face down under its owner's control, as this land
    Root { name: String },
    /// look at the top n, exile one of them, which you may play this turn; the rest to the bottom
    Scion { n: Num },
    /// the player to your right / a target opponent gains control of the source
    PassRight,
    HandOverSelf,
    /// it deals the event's amount to any other target; a player who is dealt it can't gain life any more
    Nemesis,
    /// the source, which has died, returns from the graveyard as its other face under its owner's control, with so many charge counters
    Arise { name: String, #[serde(default)] tapped: bool, #[serde(default)] charge: i32 },
    /// copy the spell just cast ("it"); a copy of a permanent spell isn't legendary
    CopyCommon,
    /// "it", a card in exile, may be cast without paying its mana cost
    FreeIt,
    /// another combat phase after this one, in which only land creatures can attack
    LandCombat,
    /// exile the top card: it may be played in any turn in which its player attacked with a token (which has just happened) / in its player's turns in which they have
    /// sacrificed a nontoken permanent (as has just happened), as long as the source is there
    Vanguard,
    Stray,
    /// exile the top n cards of "that player"'s library; spells among them may be cast this turn, with mana of any type
    StealSpells { n: Num },
    /// exile the top n cards of your library: those that match may be cast this turn for free
    OpenTop { n: i32, f: Filter },
    /// a matching card from an opponent's graveyard is exiled and may be cast this turn, with mana of any type; then it is exiled again
    Poach { f: Filter },
    /// exile the top card of a target opponent's library: it may be played as long as it stays there, with mana of any type; the monarch may cast one of the cards exiled so for free
    CourtTop,
    /// (an Aura on a player) a six-sided die: that much damage to "that player", then it moves to another opponent at random
    Hex,
    /// each opponent loses all counters
    LoseCounters,
    /// when "it" deals combat damage to a player in this combat, the source becomes prepared / it has happened
    Blooded,
    BloodPrep,
    /// cast a copy of this card for X, which has been paid; the source is no longer prepared
    CastCopyX { name: String },
    /// the source may become a copy of "it" for good, but keeps its name and has the abilities of the entry `name`
    Mimic { name: String },
    /// "it", an Equipment, has equip abilities that cost {2} less, and is sacrificed at the beginning of the next upkeep
    Handy,
    /// a card at random from each opponent's graveyard is exiled; you may cast these for free, and who owns what you cast loses life equal to its mana value
    Raid,
    /// any number of untapped artifacts of yours become tapped: a creature gets +1/+0 for each until end of turn
    Starforge,
    /// (an enchantment) another artifact or enchantment: the monarch may create a copy of it, anybody else's source may become one and has the abilities of the entry `name` besides
    CourtCopy { name: String },
    /// "it" goes into its owner's library, second from the top
    Second,
    /// pay one mana of a kind of your choice: the source gets a charge counter and remembers the kind
    Amulet,
    /// twice as much unspent mana of each kind (the pilot taps the rest of its sources first)
    Cube,
    /// each opponent exiles a card from hand or a permanent they control
    ExileToll,
    /// for each opponent a tapped copy of the card exiled with the source, attacking that player; they are sacrificed at your next end step
    SiegeCopies,
    /// up to one other target creature of yours is exiled until the source leaves (for `SiegeCopies`)
    SiegeTake,
    /// "that player" may have the source until end of turn, untapped and goaded, and it can't be sacrificed; or else it becomes its other face
    Slice { name: String },
    /// the source becomes its other face at the end of this combat
    AfterCombat,
    /// (src/dungeons.rs) you take the initiative / venture into the dungeon (`undercity`: into Undercity)
    Initiative,
    Venture { #[serde(default)] undercity: bool },
    /// (rooms) the top cards may be played as long as they stay exiled; one of three drawn cards may be cast free; the best creature of ten
    Runestone,
    /// (src/battles.rs) your hand is exiled and you draw as many cards; you may play those until the end of your next turn
    HandAway,
    /// a nonland card from the hand of "that player" is exiled: its owner may play it, for {2} more
    Impound,
    /// cards from the top until two match: one of them may be cast for nothing, one goes to hand, the rest to the bottom
    TwoOf { f: Filter },
    /// tap any number of untapped creatures of yours: a nonland permanent of an opponent's with at most as much mana value is shuffled into its owner's library
    TapTuck,
    Lair,
    Throne,
    // --- named5 (src/named5.rs)
    /// "it" can attack this turn as though it didn't have defender
    WalkIt,
    /// the next creature spell you cast this turn gains hexproof until your next turn as it enters
    NextGuise,
    /// the owner of the source does it ("you" in it)
    OwnerDoes { fx: Vec<Fx> },
    /// "it" deals n damage to any other target and n to itself
    BurstFrom { n: Num },
    /// the power of "it" is doubled until end of turn
    DoublePowerIt,
    /// a matching card from your hand, your graveyard or among the cards you own in exile may be cast without paying its mana cost
    AnyFree { f: Filter },
    /// n (or more) dice at once: `odd` and `even` for each such result, `sum` once with "amount" as their total; `sevens`: exactly seven sixes win the game
    RollSome { #[serde(default)] n: Num, sides: i32, #[serde(default)] odd: Vec<Fx>, #[serde(default)] even: Vec<Fx>, #[serde(default)] sum: Vec<Fx>, #[serde(default)] sevens: bool },
    /// each player rolls a die with 20 sides: the source can't attack the opponents who have the highest result this combat
    RollOff,
    /// all creatures you control and all of "that player"'s untap, and you exchange control of all of them until end of turn; they have haste
    Reins,
    /// up to n matching cards from there ("graveyard hand") enter attached to "it"
    Attire { from: Zones, f: Filter, #[serde(default)] n: Num },
    /// create this token; if "it" is an Aura, it may be attached to the token
    Rehang { name: String },
    /// flip a coin until you lose: `fx` with X as the number of flips won
    Streak { fx: Vec<Fx> },
    /// look at the top n of "that player"'s library and put them back in any order, or that player shuffles
    Portent { n: i32 },
    /// remove a lore counter from each of any number of your Sagas; "amount" is then how many
    Unlore,
    /// it is suspected: menace, and it can't block
    Suspect { #[serde(default)] to: Sel },
    /// you manifest the top card of "that player"'s library
    ManifestTop,
    /// you may pay any amount of life and draw as many cards
    PayLifeDraw,
    /// exile all creatures but those that share a creature type with one that convoked this spell, all artifacts and all enchantments
    Dust,
    /// what the source is attached to leaves combat; "that player" is then who controls it
    Unfight,
    /// damage that would be dealt to "it" this turn is prevented, and it gets as many +1/+1 counters
    GrowsByDamage,
    /// whoever activated this gains control of the source, which gets a -1/-1 counter
    NabSelf,
    /// you and the players whom your Devils attack each draw a card, then discard one at random
    ChaosRide,
    /// a matching card is revealed from hand: `fx` with X as its mana value
    ShowHand { f: Filter, fx: Vec<Fx> },
    /// a token copy of "it", a card, that is a 3/3 black Wraith with menace, tapped and attacking; it is exiled at the end step unless the source bears the Ring
    Wraith,
    /// "it", which has just been exiled, has a hit counter
    HitExiled,
    /// any number of creature cards with this total power at most return from your graveyard
    RaisePower { n: i32 },
    // (src/names5.rs)
    /// what enters next this turn, creatures or planeswalkers, enters as a copy of a matching target
    Mirrored { f: Filter },
    /// (a creature with `Rules::snatch` enters) the spell that waits to resolve, if it matches, goes to the top or bottom of its owner's library
    Relegate { f: Filter },
    /// one counter of a kind that a target permanent or suspended card has: off, or one more on
    Clockspin,
    /// one or more of these, each for another opponent ("that player")
    Distinct { of: Vec<Vec<Fx>> },
    /// the source is sacrificed; a creature card exiled with it enters under your control with two +1/+1 counters
    Supernova,
    /// n cards of your library and graveyard are your library, in any order; the rest is exiled
    DoomPile { n: i32 },
    /// all damage to you and your permanents this turn goes to a creature or planeswalker of yours
    Martyr,
    /// your spell that waits to resolve has deathtouch and lifelink / one of these, judged together with that spell
    Deadly,
    Versed { of: Vec<Vec<Fx>> },
    /// until your next turn each player attacks only the next opponent to the left, or to the right
    Heading,
    /// you choose which creatures attack and block this turn, and how
    Warcraft,
    /// a copy of your instant or sorcery with one target, for a target of its own / your instant or sorcery comes back at the end step
    Resound,
    Plume,
    /// a target card in a graveyard / the top card of that player's library is exiled with the source (`Rules::kept_play`)
    Interred,
    Pilfer,
    /// you may cast a target creature card in a graveyard this turn; then the source has its activated abilities
    LichCall,
    /// a matching card in your graveyard has encore for its mana value, paid now
    Encores { f: Filter },
    /// n more loyalty abilities of the source this turn
    OnceAgain { n: i32 },
    /// n loyalty counters on a Jace token of yours, which is created if there is none
    Empower { n: Num },
    /// creature cards of that player's graveyard with total mana value X enter under your control
    Dominion,
    /// name a card: up to n of them leave the graveyard, hand and library of a target opponent for exile
    Expunge { n: i32 },
    /// a card exiled with the source at random, which you may cast for nothing
    Recite,
    /// one of the nonland cards just discarded may be exiled; you may cast it this turn
    Theorize,
    /// each opponent chooses a creature that it controls, and exiles it with the source
    Yield,
    /// a matching card from your hand may be cast without paying its mana cost
    HandFree { f: Filter },
    /// (as it is cast) that creature enters with haste
    HasteSpell,
    /// "that player" shuffles
    ShuffleTheirs,
    /// "it" isn't a target of what follows ("any other target") / no planeswalker or battle is ("a creature or player")
    NotIt,
    NoWalkers,
    /// ... no creature is ("a player or planeswalker")
    NoCreatures,
    /// a token copy of "it" that is only a Food artifact, with this entry's ability besides
    Cocoon { name: String },
    /// (given by an Equipment to its creature) it comes off, deals n damage to any target and returns to hand
    Fling { n: Num },
    /// one of these at random
    AtRandom { of: Vec<Vec<Fx>> },
    /// "it"'s owner can't cast spells with its name until your next turn
    Unspoken,
    /// "it" doesn't untap in its controller's untap step for as long as you control the source
    HoldDown,
    /// the next matching spell you cast this turn has flash / convoke / costs nothing
    NextFlash { #[serde(default)] f: Filter },
    NextConvoke,
    NextFree { f: Filter },
    /// matching spells that you cast this turn cost n less
    TurnLess { f: Filter, n: Num },
    /// the rule that this belongs to ends ("the next time")
    RuleEnds,
    /// "it" can't be the target of spells and abilities of your opponents this turn
    Untouched,
    /// (an Aura) what it enchants is sacrificed and the source goes onto another creature of yours; if so, `fx`
    Rehost { fx: Vec<Fx> },
    /// the target permanent is destroyed, unless its controller has the source deal damage equal to its power to them
    Scorch,
    /// a matching card from any graveyard may be cast without paying its mana cost, and is exiled then
    FreeGrave { f: Filter },
    /// each player may put a land card from hand onto the battlefield, then each opponent who didn't draws a card
    EachLand,
    /// one permanent (`f`) of a player to whom three or more Pirates have dealt combat damage this turn is yours
    Plunderers,
    /// for each colour a +1/+1 counter on a Dragon of yours that has it; with five of them you win
    FiveDragons,
    /// two target players exchange their life totals; then this token, as big as the difference
    SwapLives { name: String },
    /// like `let_play`, for cards that lie in a graveyard (this turn) or in exile, and only one of them (`until`)
    LetOne { until: Span2, #[serde(default)] f: Filter, /** the cards went to a graveyard, not into exile */ #[serde(default)] grave: bool },
    /// remove a loyalty counter from each of any number of your permanents, and exile that many cards from the top of your library: they may be played this turn
    Embers,
    /// "that player" may have you draw a card; if so the source untaps and leaves combat
    Shakedown,
    /// what you have in play that is of these kinds, and you take all commanders, those in the command zone, too
    AllLeaders,
    /// the two top cards: an opponent chooses the one that goes to your hand, the other is exiled with a silver counter / one of those comes to hand
    Silver,
    SilverBack,
    // --- end
    // --- late
    /// flanking: what blocks    // --- end
    // --- late
    /// flanking: what blocks this creature ("blocker") gets -1/-1, unless it has flanking itself
    Flank,
    /// this creature becomes renowned, with n +1/+1 counters, unless it is
    Renown { #[serde(default = "one")] n: i32 },
    /// cipher: the spell may be exiled encoded on a creature of its player's, which then has the abilities of the entry `name` / a copy of the spell `name` is cast for nothing
    Encode { name: String },
    CastCipher { name: String },
    /// a Case is solved
    Solve,
    /// it becomes day, night, or the other of the two
    Sky { to: String },
    /// this Mount becomes saddled until end of turn
    Mounted { to: Sel },
    /// the source, a card in its owner's graveyard by now, returns to the battlefield with this face up (`mine`: under your control)
    BackAs { name: String, #[serde(default)] mine: bool },
    /// what the last `Fx::Track` moved into exile (cards like `f`): you may play it from there; `any`: with mana of any type
    LetPlay { until: Span2, #[serde(default)] free: bool, #[serde(default)] any: bool, #[serde(default)] f: Filter },
}
/// When a delayed ability triggers: the next end step, one's own next end step, the next upkeep of the next turn, one's own next upkeep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Soon {
    End,
    MyEnd,
    Upkeep,
    MyUpkeep,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum To {
    #[default]
    Hand,
    Battlefield,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pile {
    Hand,
    Graveyard,
    Bottom,
    Exile,
}
/// Where an assimilated creature comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// the first creature card in a target opponent's library
    Library,
    /// each opponent reveals until a creature card, you take one of these
    EachLibrary,
    /// for each opponent, a creature card that went from the battlefield to their graveyard this turn
    Fallen,
    /// the cards exiled with the source
    Exiled,
    /// a target creature on the battlefield
    Battlefield,
}
/// Where a card that was searched for goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spot {
    #[default]
    Hand,
    Top,
    ThirdFromTop,
    Graveyard,
}
fn you() -> Sel {
    Sel::You
}
fn that_player() -> Sel {
    Sel::ThatPlayer
}
fn one() -> i32 {
    1
}
fn many() -> Num { Num::Lit(99) }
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
    /// a permanent leaves the battlefield (dying included)
    Leave,
    /// a player gains life (`that`; Num "amount")
    GainLife,
    /// a player draws a card (`that`)
    Draw,
    /// a permanent is dealt damage (`amount`)
    Damaged,
    /// each matching creature that dealt combat damage to a player
    Hit,
    /// once per combat, for the attacking player (`that`; Num "attackers"); `f` is checked on one of the attackers
    AttackGroup,
    Block,
    End,
    /// +1/+1 counters are put on a permanent (`amount`)
    CountersPut,
    // --- giada
    // --- sai
    /// this permanent went to the graveyard from the battlefield (die_self is for creatures)
    GraveSelf,
    // --- gisa
    // --- ghalta
    /// at the beginning of every combat, whoever's turn it is
    Combat,
    /// at the beginning of your first main phase
    Main,
    // --- zaffai
    /// you cast or copy a spell: emitted for instants and sorceries only (`amount`: X)
    Magecraft,
    /// this creature dealt combat damage
    DealtSelf,
    // --- borg
    /// a matching creature ("it") becomes blocked, once for each blocker (`"to": "blocker"`)
    Blocked,
    // --- satya
    /// a permanent goes to the graveyard from the battlefield, tokens too
    Grave,
    /// every player's upkeep
    AnyUpkeep,
    /// once per attacked player with an unblocked attacker (`that`: the attacked player; "it": the attacker)
    Unblocked,
    /// this creature dealt excess combat damage to a creature (`amount`)
    Excess,
    // --- gornog
    /// once per attacked player (`that`); `f` is checked on the creatures that attack them
    AttackPlayer,
    // --- hermes
    /// you attack with at least one matching creature (once per combat)
    AttackWith,
    // --- wort
    // --- sidisi
    // --- brago
    /// a creature is exiled from the battlefield
    ExiledFromField,
    /// one or more matching permanents left the battlefield without dying (once for all that go together)
    LeftAlive,
    // --- hapatra
    /// -1/-1 counters are put on a creature (`that`: by whom, `amount`: how many), also as it enters
    MinusPut,
    /// a creature with a -1/-1 counter on it dies (`amount`: permanents with a smaller id were there to be targeted)
    DieWaned,
    /// a token is sacrificed (`that`: by whom)
    TokenSacrificed,
    /// one or more creature cards leave a graveyard (`that`: whose)
    LeaveGrave,
    /// this creature dealt combat damage to a creature ("to": "blocker")
    WoundSelf,
    // --- alexios
    /// a matching creature dealt combat damage, to whatever and however many: once for each time damage is dealt
    DealtCombat,
    // --- lightpaws
    // --- shigeki
    // --- irenicus
    /// a player ("that player") is dealt damage by a permanent or spell ("it", `amount`)
    Hurt,
    /// this permanent dealt damage to a creature (`amount`)
    Stung,
    // --- loki
    /// a player (`that`) targets an opponent, something an opponent controls or a card in an opponent's graveyard
    Crime,
    /// at the beginning of every end step, whoever's turn it is
    AnyEnd,
    // --- magar
    /// a player discards a card (`that`)
    Discards,
    /// this permanent became untapped in its controller's untap step
    Untaps,
    // --- xyris
    /// every player's draw step, after the draw (`that`: whose)
    DrawStep,
    /// (not a trigger of a permanent) this card was the first one its owner drew this turn
    Miracle,
    // --- alena
    // (cast_self: when you cast this spell; mana_spent: the source's mana paid for a matching spell)
    CastSelf,
    ManaSpent,
    // --- kastral
    // --- vren
    /// (put on the stack by `goes_to_head`) this permanent exiled a creature instead of letting it die ("when you do")
    Hunted,
    // --- blocks
    /// a permanent is sacrificed (`that`: by whom)
    Sacrificed,
    /// this permanent becomes tapped
    Tapped,
    /// a player plays a land (`that`)
    PlayLand,
    /// a card is put into a graveyard from anywhere (`that`: whose)
    Buried,
    /// a player spends mana on spells: once for each, `amount` is how much it is this turn (`that`)
    Expend,
    /// a player gives a gift (`that`) / (only in `lend`) the spell was cast for `lend_kid` as well and has entered
    Gift,
    Kid,
    // --- axonil
    /// a source has dealt n noncombat damage to an opponent of its controller (it: the source) / a postcombat main phase of yours begins
    Burnt,
    Main2,
    // --- events
    /// a source ("it") has dealt damage, to whatever and however many at once (`amount`: all of it) / a permanent ("it") or a player (`that`) has been dealt it, all that comes at once
    Deals,
    Struck,
    HurtOnce,
    /// one or more matching sources have dealt damage to players at once (`amount`: to how many of your opponents)
    HitAll,
    /// a creature ("it") becomes blocked, by however many
    Stopped,
    /// one or more matching cards are put into a graveyard from the library at once (`that`: whose)
    Sunk,
    /// a player (`that`) activates an ability of a permanent ("it") that isn't a mana ability (`amount` 1: a loyalty ability)
    Activates,
    /// a state trigger: whenever its condition holds
    State,
    /// a player (`that`) taps a permanent ("it") for mana
    TapsForMana,
    // --- xyris and ivy
    /// a player (`that`) casts a spell with this target ("it"; `amount` 1: its only one)
    Aimed,
    /// a permanent becomes the target of a player's (`that`) spell, copies included
    Marked,
    /// this creature mutates
    Mutates,
    // --- staples
    /// this land is tapped for mana
    TapMana,
    /// a player (`that`) loses life, by damage and by paying too (`amount`)
    LostLife,
    /// a player (`that`) searches their library
    Searched,
    /// a permanent becomes tapped (`tapped`: this one)
    AnyTapped,
    /// one or more cards leave a graveyard (`that`: whose) / each card that does ("it")
    CardsLeft,
    CardLeft,
    /// another source of its controller deals exactly 1 damage: "it" is the permanent (`amount`: its number), or "that player" was dealt it (`amount` 0)
    Pinged,
    /// one or more nonland cards are milled, by whomever (`amount`: how many)
    Milled,
    /// a die is rolled (`that`: by whom, `amount`: the result) / the Ring tempts a player (`that`) / the last chapter ability of a Saga has resolved
    Rolled,
    Tempted,
    ChapterDone,
    /// a player (`that`) earthbends or firebends (nothing here waterbends or airbends yet)
    Bent,
    // --- named
    /// a player (`that`) puts counters of any kind on a permanent ("it") or a player (`amount`: how many)
    Puts,
    /// a permanent becomes untapped, whenever and by whatever / a spell or an ability of a player (`that`) counters a spell
    Woke,
    Foils,
    // --- names2
    /// this permanent is dealt damage (`that`: who controls the source, `amount`)
    Smitten,
    /// damage that would have been dealt to a player (`that`) was prevented (`amount`)
    Averted,
    /// a door of a Room is unlocked (`amount`: 1 the left one, 2 the right one, 3: and now both are)
    Opened,
    // --- named3, names4
    /// a player (`that`) has scried or surveiled (with `Scried` or `Surveiled`, for cards that say both)
    Foreseen,
    /// a player (`that`) has activated a ninjutsu ability / completed a dungeon
    Ninja,
    Completed,
    /// the source has dealt combat damage to a battle
    Razes,
    // --- late
    /// a creature ("it") attacks a player (`that`) and isn't blocked / combat ends (`that`: whose turn)
    Slips,
    CombatEnd,
    /// a permanent becomes the target of a player's (`that`) spell or ability (`amount` 1: of an instant or a sorcery, 2: of another spell, 0: of an ability)
    Touched,
    /// a player (`that`) cycles a card ("it") / scries / surveils (`amount`: how many cards) / proliferates
    Cycled,
    Scried,
    Surveiled,
    Spread,
    /// a creature has explored (`amount` 1: a land) / become monstrous (`amount`: how many counters) / been transformed / a permanent has been turned face up
    Explored,
    Swollen,
    Transformed,
    Unmasked,
    /// day has become night or night day
    Sky,
    /// a permanent has left the battlefield without going to a graveyard (`amount` 1: to exile, 2: to its owner's hand, 3: into the library)
    Gone,
    // --- named5
    /// a creature or planeswalker has been dealt more noncombat damage than was lethal (`amount`: the excess) / at the beginning of each player's first main phase (`that`)
    Overspill,
    AnyMain,
    /// a permanent has become tapped, by a spell or an ability of a player (`that`)
    TapBy,
    // --- end
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    #[default]
    Battlefield,
    Graveyard,
    /// abilities only: discards the card (or suspends it)
    Hand,
    // --- blocks
    /// triggers only: a commander in the command zone (eminence)
    Command,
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
    /// only once each turn
    #[serde(default)]
    pub once: bool,
    // --- names2
    /// ("hit_any") X is the damage that the matching creatures dealt to that player
    #[serde(default)]
    pub sum: bool,
    // --- sets
    /// it is the same ability as the trigger before it in the list ("this or another"): both together only once each turn
    #[serde(default)]
    pub same: bool,
    // --- sephiroth
    /// "one or more": what happens again before this one resolves is part of it
    #[serde(default)]
    pub batch: bool,
    // --- events
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
// --- tally
/// A kind of counter, by its name. (Kept once for each name, so that a copy of a permanent copies nothing.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted(pub &'static str);
impl<'de> Deserialize<'de> for Counted { fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Counted, D::Error> { Ok(Counted::of(&String::deserialize(d)?)) } }
impl Counted {
    pub fn of(s: &str) -> Counted {
        static ALL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(vec![]);
        let mut all = ALL.lock().unwrap();
        if let Some(k) = all.iter().find(|x| **x == s) { return Counted(k) }
        let k: &'static str = Box::leak(s.to_string().into_boxed_str());
        all.push(k);
        Counted(k)
    }
    /// The one kind of counter that a card's own text puts on it and that has no meaning in the rules: `Perm::charge` counts those. (An entry has only one such kind.)
    pub(crate) fn own(text: &str) -> Option<Counted> {
        const NONE: [&str; 40] = ["a", "an", "the", "that", "each", "those", "these", "more", "another", "additional", "of", "one", "two", "three", "four", "five", "six", "seven", "ten", "x", "many", "all", "any", "no", "different",
            "other", "loyalty", "stun", "shield", "finality", "lore", "energy", "poison", "experience", "rad", "ticket", "+1/+1", "-1/-1", "or", "with"];
        let low = text.to_lowercase();
        let w: Vec<&str> = low.split(|c: char| c.is_whitespace() || ".,:;()\"—".contains(c)).filter(|w| !w.is_empty()).collect();
        (1..w.len()).filter(|&k| w[k] == "counter" || w[k] == "counters").map(|k| w[k - 1]).find(|x| !NONE.contains(x) && keyword(x).is_none() && *x != "strike" && x.chars().all(|c| c.is_alphabetic() || c == '-')).map(Counted::of)
    }
}
/// --- late (another face has no text here: its own kind of counter is the one that its entry names, if that is a single one)
fn own_by_entry(words: &str) -> Option<Counted> {
    if !words.contains("Charge") { return None }
    let mut all: Vec<&str> = words.split("Counted(\"").skip(1).filter_map(|w| w.split('"').next()).collect();
    all.sort_unstable();
    all.dedup();
    let [k] = all[..] else { return None };
    Counted::own(&format!("a {k} counter"))
}
/// (a cost) n counters of this kind, or of any, from permanents that match and that you control.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unmark {
    #[serde(default)]
    pub kind: Option<Counted>,
    #[serde(default)]
    pub n: Num,
    pub f: Filter,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Act {
    pub cost: Cost,
    pub tap: bool,
    pub sac: bool,
    pub life: i32,
    /// pay 1 life for each colour of the commander
    pub life_colors: bool,
    pub charge: i32,
    /// remove X charge counters
    pub charge_x: bool,
    pub discard: i32,
    /// sacrifice n others matching / tap n untapped others matching (summoning-sick ones may)
    pub sac_f: Option<FNum>,
    pub tap_f: Option<FNum>,
    /// sac_f returns them to hand instead
    pub sac_bounce: bool,
    /// {X}: the pilot tries every X up to 8
    pub less: Option<Num>,
    pub zone: Zone,
    pub sorcery: bool,
    pub once: bool,
    /// it is the ability before it in the list, paid for in another way ("sacrifice a creature": this one): both together only once each turn
    pub same: bool,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    /// only worth using after blocks (firebreathing)
    pub combat: bool,
    /// evasion for a turn: worth using before the attack (weighed together with it) or before blocks
    pub before: bool,
    /// returns itself to hand as a cost
    pub bounce: bool,
    /// a planeswalker's ability: loyalty counters added or (negative) removed
    pub loyalty: Option<i32>,
    // --- borg
    /// tap another untapped creature you control (made from `Rules::station`)
    pub station: bool,
    /// remove a counter of any kind from it
    pub any_counter: bool,
    /// a creature's {T} ability that the pilot weighs against attacking with it
    pub or_attack: bool,
    /// its own mana can't pay for this: it wants to stay untapped
    pub untapped: bool,
    /// (ability in hand or in the graveyard) the card is exiled as a cost
    pub exile_self: bool,
    // --- named5
    /// it goes to the bottom of its owner's library
    #[serde(default)]
    pub sinks_self: bool,
    /// a filter in its condition ("if") asks for {x}
    #[serde(default)]
    pub asks_x: bool,
    /// -1/-1 counters removed from it
    pub minus: i32,
    // --- alena
    /// discard a matching card
    pub pitch: Option<Filter>,
    // --- kastral
    /// exile n matching cards from your graveyard
    pub gy_exile: Option<FNum>,
    // --- vren
    /// sac_f is exiled instead / discard X cards
    pub sac_exile: bool,
    pub discard_x: bool,
    // --- moves (targets that are chosen before the cost)
    // --- tally
    /// counters of any kind (`kind`: of this one) removed from matching permanents you control, n in all
    pub unmark: Option<Unmark>,
    /// loyalty counters: X of them removed
    pub loyalty_x: bool,
    // --- named3
    /// any player may activate it
    #[serde(default)]
    pub anyone: bool,
    /// {X}, but X can't be 0
    pub some_x: bool,
    /// put n -1/-1 counters on it / the top n cards of your library go to the graveyard
    pub wither: i32,
    pub mill: i32,
    /// n -1/-1 counters on a creature you control
    pub blight: i32,
    /// only once as long as it is on the battlefield (exhaust, power-up); `newly`: it costs less by the permanent's mana cost in the turn it entered
    pub ever: bool,
    pub newly: bool,
    /// (`Fx::Pays` only) and so much life
    pub life_by: Option<Num>,
    /// more costs, with what is sacrificed for them chosen as they are paid (so that X is free); (`Fx::Pays` only) cards that are drawn first
    pub also: Option<Box<Act>>,
    pub draw: i32,
    // --- sephiroth
    /// +1/+1 counters removed from it / a counter of any kind removed from a permanent you control
    pub plus: i32,
    pub uncount: bool,
    // --- blocks
    /// a +1/+1 counter removed from a matching creature you control
    pub plus_f: Option<Filter>,
    /// sacrifice X of these, never the source itself
    pub sac_many: Option<Filter>,
    // --- staples
    /// discard the whole hand
    pub discard_hand: bool,
    // --- names2
    /// (an Equipment) it becomes unattached
    #[serde(default)]
    pub unattach: bool,
    // --- names3
    /// {Q}: it becomes untapped / untap n tapped matching permanents of yours
    #[serde(default)]
    pub untap: bool,
    #[serde(default)]
    pub untap_f: Option<FNum>,
    // --- names4
    /// its generic mana may be paid by tapping artifacts and creatures (waterbend) / sacrifice so many artifact tokens with different names
    #[serde(default)]
    pub bends: bool,
    #[serde(default)]
    pub unlike: i32,
    /// (`Rules::price`) exile one of these that you control, or such a card from hand: it is exiled with the permanent
    #[serde(default)]
    pub behold: Option<Filter>,
    /// its generic mana has to be of the colour chosen for it
    pub hued: bool,
    // --- named5
    /// only mana of this colour pays for X
    pub x_of: Option<char>,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ManaAb {
    pub n: i32,
    /// "R", "C", a choice ("UR"), "any" (the commander's colours), "opp" (what opponents' lands make) or "fallen" (the colours of
    /// legendary creature cards in your graveyard)
    pub c: String,
    pub only: Option<Filter>,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub sac: bool,
    /// costs {1}: must be paid from another source
    pub feed: bool,
    /// `only` also covers abilities of matching permanents
    pub abil: bool,
    /// a matching spell paid with this enters with haste
    pub haste: Option<Filter>,
    /// one mana of each colour in `c`
    pub each: bool,
    /// costs this one mana, paid from elsewhere (Signets "{1}", filter lands "{W/U}"); see `feed` for mana that is only for something
    pub filter: Option<Cost>,
    /// life lost when it is used
    pub life: i32,
    /// a matching spell paid with this is copied
    pub copy: Option<Filter>,
    /// n for each charge counter on it
    pub per_charge: bool,
    /// energy it costs
    pub energy: i32,
    /// using it puts this many charge counters on the permanent; negative: takes them off, and the last one sacrifices it (depletion)
    pub charge: i32,
    /// also taps an untapped creature (Springleaf Drum)
    pub taps_creature: bool,
    /// all of it in one colour
    pub same: bool,
    // --- lightpaws
    /// that many times `n` (Serra's Sanctum)
    pub count: Option<Num>,
    /// with `haste`: costs {R} and an exert of the land besides, so it makes no more mana
    pub exert: bool,
    /// using it removes a -1/-1 counter from it
    pub minus: bool,
    /// only for abilities, never for spells (with `only`)
    pub abil_only: bool,
    /// a spell paid with it can't be countered
    pub sure: bool,
    /// it doesn't tap (Eldrazi Spawn: "Sacrifice this creature: Add {C}")
    pub no_tap: bool,
    // --- sidisi
    /// n is the number of these you control
    pub per: Option<Filter>,
    /// generic mana it costs, paid from elsewhere (monocoloured decks only)
    pub fee: i32,
    /// it untaps a land of the kind with a `fee` instead, which is then used again (its fee included here)
    pub again: bool,
    // --- blocks
    /// it costs a charge counter (the permanent stays without them)
    pub wears: bool,
    // --- tally
    /// generic mana it costs, paid from elsewhere, in any deck (Cascading Cataracts, Crypt of Agadeem); see `filter` for one mana
    pub toll: u8,
    /// using it: its controller gains life / each opponent does (only for its colours, as `life`) / the top cards of the library go to the graveyard
    pub gain: i32,
    pub gift: i32,
    pub mill: i32,
    /// `only` says which spells; abilities of any kind can be paid with it as well (a Powerstone)
    pub any_abil: bool,
    /// with `sure`: only these spells can't be countered
    pub sure_f: Option<Filter>,
    // --- staples (`c` may also be "lands": any type that a land of yours could make; "among": a colour among what matches `among`;
    // "devotion": all of it in one colour, as much as your devotion to that)
    pub among: Option<Filter>,
    /// mana that it costs, of any kind and in decks of any colours: `n` (and `count`) in one colour of `c`. For what `toll` can't say: a cost with colours, or another amount for each colour
    pub burst: Option<Cost>,
    /// instead of its other mana: it gets a -1/-1 counter
    pub wanes: bool,
    // --- names3
    /// (`Fx::AddFor`) it stays until the turn ends
    #[serde(default)]
    pub lasts: bool,
    // --- names4 (`c` may also be "kept": the colours of the cards exiled with it)
    /// it costs a -0/-1 counter on it, once each turn
    pub roots: bool,
    /// it can't pay generic mana
    pub pure: bool,
}
/// What opponents of its controller can't do while this is on the battlefield.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Ban {
    // --- names2
    /// it binds its controller, too
    #[serde(default)]
    pub all: bool,
    /// only during its controller's turn
    pub mine: bool,
    /// the spells (none named: all of them) / only those that aren't cast from hand
    pub f: Filter,
    pub far: bool,
    /// ... nor activate abilities of artifacts, creatures and enchantments
    pub acts: bool,
    // --- named
    /// only while this holds
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Static {
    /// None: the card itself
    pub f: Option<Filter>,
    // --- tally
    /// `p` and `t` for each counter of this kind on the creature that gets them
    pub by_mark: Option<Counted>,
    #[serde(default = "zero")]
    pub p: Num,
    #[serde(default = "zero")]
    pub t: Num,
    pub kw: Kw,
    pub base: Option<[i32; 2]>,
    pub sub: String,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub zone: Zone,
    // --- blocks
    /// card types it adds ("creature"), every creature type
    pub types: String,
    pub every: bool,
    // --- staples
    /// a printed */4 or */1+*: `p` and `t` are its base power and toughness, not a bonus
    pub star: bool,
    #[serde(skip)]
    pub type_bits: u8,
    // --- lasting
    // --- names3
    /// the base power and toughness are the mana value
    #[serde(default)]
    pub base_mv: bool,
    // --- named3
    /// they are this number
    #[serde(default)]
    pub base_num: Option<Num>,
}
/// Matching permanents (spells, for `cast_self`) of its controller or whoever `f` says have these triggers.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loan {
    pub f: Filter,
    #[serde(rename = "if", default)]
    pub cond: Option<Cond>,
    #[serde(default)]
    pub trig: Vec<serde_json::Value>,
    #[serde(default)]
    pub act: Vec<serde_json::Value>,
}
/// What replaces damage: that much more (`plus`, negative: less), then so many times (0: prevented).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Harm {
    /// the source (None: any)
    pub by: Option<Filter>,
    /// permanents it is dealt to, and players: "you", "opps", "players"
    pub to: Option<Filter>,
    pub who: String,
    pub plus: i32,
    #[serde(default = "one")]
    pub times: i32,
    /// no more than this is dealt ("prevent all but 1")
    pub most: Option<i32>,
    /// only combat damage / only other damage
    pub combat: Option<bool>,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    // --- events
    /// half of it is prevented, rounded up / that much more, a number that is worked out as it is dealt
    pub half: bool,
    pub more: Option<Num>,
    /// all of it is prevented, and this happens instead ("amount"; "it": the permanent it was for; "that player": the player, or who controls that permanent)
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
    // --- named3
    /// ... and "it" is the source of the damage
    pub back: bool,
}
/// Counters put on matching permanents of yours: that many more, then so many times.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    pub f: Filter,
    #[serde(default)]
    pub plus: i32,
    #[serde(default = "one")]
    pub times: i32,
    // --- staples
    /// counters of every kind, not only +1/+1 / `costs`: those of costs and of the rules too, and what goes to a player
    #[serde(default)]
    pub all: bool,
    #[serde(default)]
    pub costs: bool,
    #[serde(rename = "if", default)]
    pub cond: Option<Cond>,
    // --- events
    /// on matching permanents of anybody / only those that "you" or "opps" put there / half as many, rounded down
    #[serde(default)]
    pub wide: bool,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub half: bool,
    /// counters that players get: "you", "any" ("": you, with `costs`) / and only those
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub only_who: bool,
}
/// Triggered abilities of matching permanents of yours that trigger once more.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Twice {
    pub f: Filter,
    /// only those that "attack"ing creatures ("attack_own": creatures of yours), "die"ing creatures or a "land" that enters cause
    pub on: String,
    // --- events
    /// (... or "leave": what matches `by` leaves the battlefield; "hit": a creature of yours deals combat damage to a player) / while this holds
    pub by: Option<Filter>,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
}
/// What may be played from the graveyard or the top of the library (`Game::permits`): lands, spells that match `f`, or both.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Permit {
    /// from the top of the library, not from the graveyard
    pub top: bool,
    pub lands: bool,
    pub f: Option<Filter>,
    /// what a spell costs instead: its mana value in life / its mana cost and so many other cards of the graveyard exiled
    pub life: bool,
    pub exile: i32,
    /// ... or besides: a land card discarded / (--- named) one of these sacrificed
    pub land: bool,
    pub sac: Option<Filter>,
    /// one land and one spell of each permanent type each turn / one card each turn
    pub each: bool,
    pub once: bool,
    /// only during its controller's turn
    pub mine: bool,
    /// only cards that were discarded this turn (mayhem)
    pub tossed: bool,
    // --- named
    /// only while this holds / and only then the top card is looked at, too
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    pub shut: bool,
    // --- names2
    /// only these lands
    #[serde(default)]
    pub only_lands: Option<Filter>,
    // --- named3
    /// a spell cast so is exiled afterwards
    #[serde(default)]
    pub gone: bool,
    // --- named5
    /// besides: a Food sacrificed or three other cards of the graveyard exiled (forage) / it enters with a finality counter
    pub forage: bool,
    pub finality: bool,
}
/// When cards exiled with a permanent may be played (`Rules::kept_play`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct KeptPlay {
    /// only these spells / lands, too
    pub f: Option<Filter>,
    pub lands: bool,
    /// with mana of any colour / only one's own cards / only in one's own turn
    pub any: bool,
    pub own: bool,
    pub mine: bool,
    /// besides: so many counters off creatures of yours
    pub counters: i32,
    /// it enters with a finality counter
    pub finality: bool,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
}
/// What matching permanents are as they enter, besides (`Rules::enter_shape`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnterShape {
    pub f: Filter,
    #[serde(default)]
    pub types: String,
    #[serde(default)]
    pub sub: String,
    pub pt: Option<[i32; 2]>,
}
/// Another cost that matching spells may be cast for (`OFFERED`): what it costs (None: the card's own mana cost), what that costs less.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub name: String,
    pub f: Filter,
    #[serde(default)]
    pub cost: Option<Cost>,
    #[serde(default)]
    pub less: Option<Num>,
    /// only from hand
    #[serde(default)]
    pub hand: bool,
    /// blitz: haste, sacrificed at the next end step, and it has the triggers of the first `lend`. Else (evoke) those are "kid" triggers
    #[serde(default)]
    pub blitz: bool,
    // --- names2
    /// for one spell each turn / only during its controller's turns / not from the graveyard and exile
    #[serde(default)]
    pub once: bool,
    // --- names4
    /// and life equal to the spell's mana value
    #[serde(default)]
    pub life: bool,
    #[serde(default)]
    pub mine: bool,
    #[serde(default)]
    pub near: bool,
}
/// What a copy is besides (`Rules::clone`): these card types, this creature type, keywords, so many counters more, not legendary. `spent`: only of what
/// has at most the mana spent on it as its mana value.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Besides {
    pub types: String,
    pub sub: String,
    pub kw: Kw,
    pub counters: i32,
    pub common: bool,
    pub spent: bool,
    // --- named
    /// it is sacrificed when it becomes a target / it keeps the abilities of its own card that are about the legend rule (Sakashima)
    pub frail: bool,
    // --- names3
    /// it has the abilities of this entry, too / it is legendary / it is a Vehicle artifact and no other card type, with its own crew number
    #[serde(default)]
    pub also: String,
    #[serde(default)]
    pub noble: bool,
    #[serde(default)]
    pub mech: bool,
    // --- named3
    // --- named5
    /// it enters tapped
    pub asleep: bool,
    /// it is of these card types and no other / it has vanishing with so many time counters, unless what it copies has vanishing
    pub lone: bool,
    pub vanish: i32,
}
/// Matching tokens created under your control: so many times as many, or (`name`) one of these more each time.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Mint {
    pub f: Filter,
    pub times: i32,
    pub name: Option<String>,
    // --- events
    /// tokens of every player / this one instead of each of them
    pub all: bool,
    pub swap: Option<String>,
}
/// How matching permanents enter, whoever controls them: tapped, or untapped.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Arrival {
    pub f: Filter,
    pub tapped: bool,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
}
/// A matching permanent that would die (or go to a graveyard) is exiled instead, and then this happens. `keep`: it is exiled with this permanent.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Fall {
    pub f: Filter,
    pub keep: bool,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
/// Matching spells of "opps", "players" or "waiting" (whoever's turn it isn't) cost {n} more, if ...
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Dues {
    pub f: Filter,
    pub n: i32,
    pub who: String,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
}
/// A card that "you", "opps" or "players" would draw: this happens instead. `extra`: not the first one of their own draw step; `may`: as its controller likes.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Instead {
    pub who: String,
    pub extra: bool,
    pub may: bool,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}
/// What flashback costs besides mana.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Price {
    pub life: i32,
    pub sac: Option<FNum>,
    pub discard: i32,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrift {
    pub f: Filter,
    #[serde(default)]
    pub n: Num,
    #[serde(default)]
    pub all: bool,
    // --- names4
    /// "abilities you activate that aren't mana abilities": from hand and graveyard, too, and reconfigure; no mana abilities
    #[serde(default)]
    pub wide: bool,
    /// --- late: only equip abilities; cycling (of cards in its controller's hand) and no other, or as well
    #[serde(default)]
    pub equips: bool,
    #[serde(default)]
    pub cycles: Option<bool>,
}
/// --- late
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimLess {
    pub f: Filter,
    pub n: Num,
    #[serde(default)]
    pub of: Option<Filter>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FNum {
    pub f: Filter,
    #[serde(default)]
    pub n: Num,
}
/// The equip cost of what has none.
pub const NO_EQUIP: u8 = 99;
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equip {
    /// --- late: its equip ability costs that much less ("it" is the creature that it goes to)
    #[serde(default)]
    pub less: Option<Num>,
    /// ({99}: it has no equip ability and is attached in other ways only, `NO_EQUIP`)
    pub cost: Cost,
    #[serde(default = "zero")]
    pub p: Num,
    #[serde(default = "zero")]
    pub t: Num,
    #[serde(default)]
    pub kw: Kw,
    /// Aura: enters attached (no equip), goes to the graveyard with the creature. `on`: what it may enchant
    #[serde(default)]
    pub aura: Option<Filter>,
    #[serde(default)]
    pub sub: String,
    #[serde(default)]
    pub base: Option<[i32; 2]>,
    /// enchanted creature loses its abilities
    #[serde(default)]
    pub blank: bool,
    /// reconfigure (a creature while unattached); this is the cost with energy
    #[serde(default)]
    pub reconfigure: Option<Cost>,
    /// Aura: the permanent is a colourless land with "{T}: Add {C}" and nothing else
    #[serde(default)]
    pub moon: bool,
    // --- lightpaws
    /// protection from these colours ("BR"), or from one chosen as it enters
    #[serde(default)]
    pub prot: String,
    #[serde(default)]
    pub prot_choice: bool,
    /// what this protection doesn't remove: "self", or "mine": your Auras and Equipment that were attached before it
    #[serde(default)]
    pub keeps: String,
    #[serde(default)]
    pub umbra: bool,
    /// damage that would be dealt to you is dealt to the enchanted creature instead
    #[serde(default)]
    pub pariah: bool,
    /// keywords in the turn it entered
    #[serde(default)]
    pub fresh_kw: Kw,
    /// the permanent is a Treasure artifact and nothing else
    #[serde(default)]
    pub gild: bool,
    /// (with `blank` and `sub`) it is an artifact creature
    #[serde(default)]
    pub artifact: bool,
    /// it enchants a land
    #[serde(default)]
    pub land: bool,
    /// what it enchants has ward
    #[serde(default)]
    pub ward: Option<Cost>,
    /// only on a creature with another Aura
    #[serde(default)]
    pub needs_aura: bool,
    #[serde(default)]
    pub tough_if_vigilant: bool,
    /// the pilot puts it on an opponent's creature
    #[serde(default)]
    pub harm: bool,
    /// ... or on its own, where that isn't plain from P/T and keywords
    #[serde(default)]
    pub helps: bool,
    /// the Aura's own colours, those of `prot` as bits, "enchant creature you control"
    #[serde(skip)]
    pub colors: u8,
    #[serde(skip)]
    pub guards: u8,
    #[serde(skip)]
    pub yours: bool,
    /// "equip legendary creature" for this
    #[serde(default)]
    pub legend: Option<Cost>,
    /// ... and no other creature
    #[serde(default)]
    pub nobles: bool,
    /// Aura without a bonus that the pilot wants on a creature of its own
    #[serde(default)]
    pub mine: bool,
    /// Aura on any permanent, whose controller sacrifices it when the Aura leaves
    #[serde(default)]
    pub doom: bool,
    /// equip only once each turn
    #[serde(default)]
    pub once: bool,
    // --- xyris and ivy
    /// you control the enchanted creature
    #[serde(default)]
    pub takes: bool,
    /// a land type is chosen as it enters: landwalk
    #[serde(default)]
    pub walk: bool,
    /// the creature's activated abilities can't be activated
    #[serde(default)]
    pub mutes: bool,
    /// it can enchant any permanent
    #[serde(default)]
    pub any: bool,
    // --- names3
    /// what wearing it is worth to the pilot, where it isn't plain from power, toughness and keywords (`Game::worn_prizes`)
    #[serde(default)]
    pub prize: f32,
    // --- magar
    /// what it is attached to can't be blocked as long as its power is this or less
    #[serde(default)]
    pub sly: Option<i32>,
    // --- axonil
    /// keywords while what it is attached to is legendary
    #[serde(default)]
    pub legend_kw: Kw,
    // --- staples
    /// it enters attached to nothing: its own trigger (`Fx::Haunt`) finds the creature
    #[serde(default)]
    pub grave: bool,
    /// "equip commander" for this / protection from the colours outside the commander's colour identity
    #[serde(default)]
    pub leader: Option<Cost>,
    #[serde(default)]
    pub alien: bool,
    /// keywords it takes away
    #[serde(default)]
    pub loses: Kw,
    /// bestow: cast for its other cost it is an Aura and no creature, as long as it is attached
    #[serde(default)]
    pub bestow: bool,
    // --- names2
    /// (with `blank` and `sub`) it keeps its card types
    #[serde(default)]
    pub still: bool,
    // --- names3
    /// "equip Wizard" for this / the equip cost is {1} less for each colour of the creature
    #[serde(default)]
    pub kind: Option<(Filter, Cost)>,
    #[serde(default)]
    pub per_hue: bool,
    /// for the pilot: on no token (what dies comes back)
    #[serde(default)]
    pub real: bool,
    /// protection from spells that are these (Sword of Wealth and Power)
    #[serde(default)]
    pub wards: Option<Filter>,
    // --- names4
    /// life that equipping costs besides / (with `sub`) that creature type instead of its own
    #[serde(default)]
    pub life: i32,
    #[serde(default)]
    pub alone: bool,
    // --- late (with `bestow`: the subtype that it has while it is attached)
    #[serde(skip)]
    pub aura_sub: u128,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alt {
    pub cost: Cost,
    pub tap: FNum,
    #[serde(rename = "if", default)]
    pub cond: Option<Cond>,
}

/// Spacecraft: tap another creature to put charge counters equal to its power on this. Abilities that need counters
/// have the condition "charge >= n".
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Station {
    /// the (last) threshold
    pub n: i32,
    /// it is no creature then
    pub never_creature: bool,
    /// the pilot's value of the abilities at the threshold, on top of its P/T
    pub worth: f32,
}
/// Matching permanents have "{T}: Add one mana of this kind (C: colourless)", only for matching spells and abilities.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lend {
    pub f: Filter,
    pub c: char,
    pub only: Filter,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Other {
    /// what it is called
    pub name: String,
    pub cost: Cost,
    /// (staples) `cost` is the card's own: what is sacrificed comes on top of it (bargain)
    pub besides: bool,
    #[serde(rename = "if")]
    pub cond: Option<Cond>,
    /// exile n matching cards from hand
    pub exile: Option<FNum>,
    /// sacrifice one of these
    pub sac: Option<Filter>,
    /// it has haste and returns to hand at the next end step
    pub dash: bool,
    /// from hand only; exiled at the next end step, castable from exile afterwards
    pub warp: bool,
    // --- named
    /// it has haste, is sacrificed at the next end step, and draws a card when it dies
    pub blitz: bool,
    // --- xyris
    /// life to pay, and life that an opponent gains
    pub life: i32,
    pub gift_life: i32,
    // --- names3
    /// what `sac` says returns to its owner's hand instead
    #[serde(default)]
    pub home: bool,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    pub cost: Cost,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tier {
    pub cost: Cost,
    /// all your permanents, not one creature
    pub all: bool,
    pub life: i32,
}
/// Static restrictions, as bits. Those from OPP_TAPPED on concern only the opponents of the permanent's controller.
#[derive(Clone, Copy, Debug, Default)]
pub struct Laws(pub u32);
/// one spell each turn for each player / one noncreature spell
pub const ONE_SPELL: u32 = 1;
pub const ONE_NONCREATURE: u32 = 2;
/// creature cards in graveyards and libraries can't enter, no spells from graveyards and libraries
pub const CAGED: u32 = 4;
/// permanent cards in graveyards can't enter, no noncreature spells from graveyards and exile
pub const JAILED: u32 = 8;
/// what would go to a graveyard is exiled
pub const NO_GRAVEYARD: u32 = 16;
/// activated abilities of artifacts can't be activated, mana abilities neither
pub const STONY: u32 = 32;
/// a nontoken creature that would enter and wasn't cast is exiled
pub const PRIEST: u32 = 64;
/// artifacts and creatures entering don't cause abilities to trigger
pub const QUIET: u32 = 128;
/// creatures of opponents enter tapped
pub const OPP_CREATURES_TAPPED: u32 = 4096;
/// artifacts and creatures enter tapped / nonbasic lands do / libraries are searched only four cards deep
pub const OPP_TAPPED: u32 = 256;
pub const OPP_LANDS_TAPPED: u32 = 512;
pub const OPP_TOP_FOUR: u32 = 1024;
/// only for `stopped_by` of a combo: activated abilities of creatures can't be activated (on a card it is `totem`)
pub const TOTEM: u32 = 2048;
impl<'de> Deserialize<'de> for Laws {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let mut k = 0;
        for w in s.split_whitespace() {
            k |= match w {
                "one_spell" => ONE_SPELL, "one_noncreature" => ONE_NONCREATURE, "caged" => CAGED, "jailed" => JAILED, "no_graveyard" => NO_GRAVEYARD,
                "stony" => STONY, "priest" => PRIEST, "quiet" => QUIET, "opp_tapped" => OPP_TAPPED, "opp_lands_tapped" => OPP_LANDS_TAPPED,
                "opp_top_four" => OPP_TOP_FOUR, "opp_creatures_tapped" => OPP_CREATURES_TAPPED, "totem" => TOTEM, _ => return Err(serde::de::Error::custom(format!("unknown law '{w}'"))),
            }
        }
        Ok(Laws(k))
    }
}

/// A card's part in Shigeki's loop (src/shigeki.rs).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LoopPart {
    /// it untaps "basics", "lands" or "forests" (`crack`: a creature that is tapped and sacrificed for it)
    pub untap: String,
    pub crack: bool,
    /// it returns n matching cards from the graveyard to hand; `modes`: each by another one of these
    pub regrow: Option<Filter>,
    pub n: i32,
    pub modes: Vec<Filter>,
    /// an opponent draws a card when it returns two
    pub gift: bool,
    /// needs another green card in hand
    pub reveal: bool,
    /// with endless mana: "dig" (goes through the library), "tutor" (finds a creature), "recycle" (a permanent that sacrifices itself),
    /// "mill" (mills a player and stays), "clue" (makes artifacts), "wear" (destroys two for a gift)
    pub role: String,
}

/// A room of a dungeon: what it is called, what happens in it, and the rooms it leads to (by their place in the list).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub name: String,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
    #[serde(default)]
    pub to: Vec<usize>,
}
/// One entry of data/cards.json.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rules {
    /// what differs from the real card; empty: exact as far as the engine's rules go
    pub note: String,
    /// a play the pilot never considers, or a choice it always makes the same way (the card's rules are all there)
    pub play: String,
    /// the printed lines that don't work here, word for word; the rest does (tools/forge_partial.py)
    pub missing: Vec<String>,
    /// the card does nothing here
    pub blank: bool,
    /// stands in for a card that isn't mapped: nothing but cycling, never cast (web/deck.js, `fillers`)
    pub filler: bool,
    pub kw: Kw,
    /// nobody responds while it is on the stack (`Game::split_second`)
    pub split_second: bool,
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
    /// power and toughness (*/*)
    pub pt: Option<Num>,
    /// Vehicle: crew N (an artifact, a creature while crewed)
    pub crew: Option<i32>,
    pub ward: Option<Cost>,
    pub ward_life: i32,
    /// creatures can't attack you unless their controller pays this for each
    pub attack_tax: i32,
    pub attack_tax_untapped: bool,
    pub flashback: Option<Cost>,
    // --- blocks (the flashback costs this much less)
    pub flashback_less: Option<Num>,
    /// castable from the graveyard for its cost
    pub gy_cast: Option<Cond>,
    /// optional extra cost; paid: X = 1 ("x >= 1" in conditions, on resolution and when it enters)
    pub kicker: Option<Cost>,
    /// instant that saves a permanent of yours: what it gives
    pub protect: Kw,
    /// matching spells you cast have flash
    pub give_flash: Option<Filter>,
    pub no_max_hand: bool,
    /// a mode is chosen as it enters: X = 1.. in its conditions (0 = the first, when it wasn't cast)
    pub modes: i32,
    // --- giada
    /// cycling searches for a matching card instead of drawing
    pub cycle_to: Option<Filter>,
    /// while this attacks, creatures can't block unless their controller pays this for each
    pub block_tax: i32,
    pub cant_lose: bool,
    pub player_hexproof: bool,
    /// alternative cost: mana, and untapped permanents to tap (chosen with X = 1, like a kicker)
    pub alt: Option<Alt>,
    /// not castable before this round
    pub from_round: u32,
    /// is of the deck's chosen type
    pub is_tribe: bool,
    pub life_bonus: i32,
    // --- sai
    /// artifacts without mana may be tapped for {1} each
    pub improvise: bool,
    /// permanents you tap for {C} add one more
    pub extra_c: bool,
    /// Aura: the creature doesn't untap unless its controller is the monarch
    pub frozen: bool,
    // --- gisa
    pub tapped_unless: Option<Cond>,
    /// opponents' nontoken creatures that would die are exiled instead, and you get a Zombie
    pub exile_dying: bool,
    /// dies or is exiled: third from the top of the library
    pub library_third: bool,
    /// life lost at your next upkeep (the pilot takes it into account)
    pub toll: Option<Num>,
    // --- ghalta
    /// matching creatures have "{T}: add one mana of this colour"
    pub mana_grant: Option<(Filter, char)>,
    pub extra_lands: i32,
    /// what it does pays off in this turn's attack: the pilot judges it together with the attack
    pub overrun: bool,
    // --- zaffai
    /// copies itself for each spell cast before it this turn
    pub storm: bool,
    /// copies itself, and an opponent gets a copy
    pub demonstrate: bool,
    /// cards exiled from your graveyard pay for generic mana
    pub delve: bool,
    /// castable from the graveyard by discarding a land card as well
    pub retrace: bool,
    /// exiled as it resolves, with this many time counters
    pub exile_after: Option<i32>,
    /// castable only if this holds (it needs a target)
    pub needs: Option<Cond>,
    /// your spells' triggers happen once more
    pub echo: bool,
    /// as it enters, a matching card from your graveyard is exiled with it
    pub enter_exile: Option<Filter>,
    /// planeswalker: the loyalty it enters with
    pub loyalty: i32,
    /// what casting this spell is worth to the pilot while there isn't the mana for it (rituals look at it)
    pub later: Option<f32>,
    // --- borg
    pub station: Option<Station>,
    /// charge counters this enters with
    pub charges: Option<Num>,
    /// charge counters put on your artifacts: that many more each time
    pub extra_charge: i32,
    /// {X} on top of the cost, a multiple of this generic mana; X = how often it was kicked
    pub multikicker: Option<Cost>,
    pub mana_lend: Option<Lend>,
    /// matching permanents have this ward too
    pub grant_ward: Option<(Filter, Cost)>,
    /// matching permanents of yours untap in every other player's untap step
    pub untap_others: Option<Filter>,
    /// additional cost: X life
    pub life_x: bool,
    /// this much life instead of `discard_cost`
    pub or_life: i32,
    /// what "discard this card" does instead of drawing (cost: `cycle`; at instant speed)
    pub cycle_do: Vec<Fx>,
    /// a Saga without read ahead
    pub in_order: bool,
    /// `protect` saves only what matches, and the whole spell happens
    pub protect_f: Option<Filter>,
    // --- satya
    /// you get twice as much energy / this much more
    pub energy_double: bool,
    pub energy_plus: i32,
    /// your Treasures make two mana of one colour
    pub treasure_two: bool,
    /// `protect` covers all your creatures; `protect_more`: with a commander also this
    pub protect_all: bool,
    pub protect_more: Kw,
    // --- gornog
    /// another way to pay for it (chosen with X = 1, like a kicker): dash, overload, freerunning...
    pub other: Option<Other>,
    /// spree: each mode has its own cost; X = the chosen modes as bits
    pub spree: Vec<Mode>,
    /// additional cost: sacrifice one of these (the pilot chooses, X is its power on resolution)
    pub sac_cost: Option<Filter>,
    /// the land on the back of a modal double-faced card, defined among the tokens
    pub back: Option<String>,
    /// enters tapped unless this much life is paid
    pub pay_untapped: i32,
    /// shuffled into its owner's library as it resolves
    pub shuffled_back: bool,
    /// the pilot keeps it for combat, after blocks
    pub trick: bool,
    /// creatures can attack its controller's opponents as though they had haste
    pub rush: bool,
    /// creatures you control deal double damage
    pub double_damage: bool,
    /// activated abilities of creatures can't be activated
    pub totem: bool,
    /// keeps its name as a copy (no legend rule with what it copies)
    pub own_name: bool,
    /// the pilot values each level counter up to this many
    pub levels: i32,
    /// colours that aren't in the mana cost (a colour indicator)
    pub colors: String,
    // --- hermes
    /// {X} is how often this extra cost was paid: that many charge counters
    /// castable for this in the declare blockers step, returning an unblocked attacker to hand
    pub sneak: Option<Cost>,
    /// creatures can be tapped for its mana
    pub convoke: bool,
    /// the pilot waits until this holds
    pub wait: Option<Cond>,
    /// an instant that the pilot casts in the turn before its own, before the end step (or in its own main phase)
    pub before_end: bool,
    /// the pilot plays other lands first until this one enters untapped
    pub land_later: bool,
    /// another untap, upkeep and draw step after your second main phase
    pub second_beginning: bool,
    /// creatures without flying or islandwalk can't attack
    pub grounded: bool,
    /// a spell that you counter is exiled instead, and you may cast it for free
    pub steal_countered: bool,
    /// goes from the graveyard into the library
    pub reshuffle: bool,
    /// the same, but all of its owner's graveyard goes with it (Kozilek, Butcher of Truth)
    pub reshuffle_all: bool,
    // --- wort
    /// it has the activated abilities of the top card of the library while that matches `cast_top` (whose spells gain no haste)
    pub top_acts: bool,
    /// your other matching permanents have ward with this much life
    pub lend_ward_life: Option<FNum>,
    /// your spells can't be countered
    pub sure_spells: bool,
    /// at each of your upkeeps a matching card comes back from the graveyard (what the pilot thinks one there is worth)
    pub regrows: Option<Filter>,
    /// combat damage to and by it is prevented when it blocks
    pub safe_block: bool,
    // --- sidisi
    /// `sac_cost` or discard a card
    pub or_discard: bool,
    /// X is the mana value, not the power, of what `sac_cost` sacrificed
    pub sac_mv: bool,
    /// the pilot also tries the largest X, and those that kill a player or empty a library / X = 0
    pub big_x: bool,
    pub zero_x: bool,
    /// enters tapped as a copy of a land on the battlefield, for good
    pub copy_land: bool,
    /// lands of yours that match make one more mana when tapped for mana
    pub tap_extra: Option<Filter>,
    /// exiled as it resolves; a copy may be cast at the beginning of each of its owner's first main phases
    pub paradigm: bool,
    /// ward: discard this many cards
    pub ward_discard: i32,
    /// the spell on the same card (an Omen), defined among the tokens; `omen_of`: and the card it belongs to
    pub omen: Option<String>,
    pub omen_of: Option<String>,
    /// cards each opponent's library loses to it every round
    pub library_drain: i32,
    /// it can leave players with a handful of cards: the pilot counts libraries (`Game::race`)
    pub short_library: bool,
    // --- brago
    /// abilities of your permanents that trigger because a matching permanent enters do so once more
    pub enter_double: Option<Filter>,
    /// permanents entering don't cause abilities of opponents' permanents to trigger
    pub enter_mute: bool,
    /// opponents can cast spells only when they could cast a sorcery
    pub sorcery_timing: bool,
    /// it is a creature only while this holds
    pub creature_if: Option<Cond>,
    /// base power and toughness if it was cast for its other cost (prototype)
    pub prototype: Option<[i32; 2]>,
    /// may enter as a copy of a matching permanent, for good
    pub clone: Option<Filter>,
    /// cast from hand: exiled as it resolves, and cast once more at your next upkeep
    pub rebound: bool,
    /// the card exiled with it goes to its owner's hand when this leaves
    pub hidden_to_hand: bool,
    // --- hapatra
    /// ward: get this many poison counters
    pub ward_poison: i32,
    /// protection from these
    pub prot_from: Option<Filter>,
    /// activated abilities of artifacts can't be activated
    pub null_rod: bool,
    /// matching permanents have "{T}: Add one mana of any color"
    pub lend_any: Option<Filter>,
    /// additional cost: blight n (if X = 0; `other` is the way without)
    pub blight_cost: i32,
    /// additional cost: sacrifice X creatures, the cheapest
    pub sac_x: bool,
    /// `protect` helps only against spells of these colours that target or counter, and lasts for the turn (Autumn's Veil)
    pub veil: String,
    /// `protect` also puts this many +1/+1 counters on it
    pub protect_counters: i32,
    // --- alexios
    /// it can't be sacrificed
    pub no_sacrifice: bool,
    /// no more than one creature can attack, and one block, each combat
    pub one_fighter: bool,
    /// creatures with at least this power don't untap in their controllers' untap steps
    pub heavy_stay: Option<i32>,
    /// players untap no more than one creature in their untap steps
    pub one_untap: bool,
    /// creatures that enter don't cause abilities to trigger
    pub quiet_entries: bool,
    /// its triggers about opponents' creatures resolve first (its controller orders them)
    pub foes_first: bool,
    /// Aura: the creature's combat damage is doubled / it is goaded by the Aura's controller
    pub twice_combat: bool,
    pub goads: bool,
    /// the instant or sorcery half of an adventurer card, defined among the tokens, and its cost
    pub adventure_half: Option<(String, Cost)>,
    /// a counterspell with a second mode (X = 1): destroy one of these
    pub counter_or: Option<Filter>,
    /// "choose one": X = 1.. is the mode
    pub pick_one: Vec<Vec<Fx>>,
    /// `discard_cost` may be a sacrifice instead (`other`)
    pub sac_instead: bool,
    // --- lightpaws
    /// what nobody may do (or only opponents) while this is on the battlefield
    pub laws: Laws,
    /// a commander that kills by itself: the pilot's Auras go there, and its commander damage counts in everyone's judgement
    pub voltron: bool,
    pub toxic: i32,
    /// has flash if this holds
    pub flash_if: Option<Cond>,
    /// tiered: one of these additional costs, with what comes on top of `protect` (the pilot takes the last it can pay for)
    pub tiers: Vec<Tier>,
    /// `protect` also gives the player hexproof and prevents damage from these colours to creatures this turn
    pub prevents: String,
    /// at the end of combat its controller's attackers untap (Reconnaissance after damage)
    pub withdraws: bool,
    // --- shigeki
    /// its owner may let it go to any zone although it is a commander (it wants to be in hand or in the graveyard)
    pub free_commander: bool,
    /// "{T}: untap target Forest": as much mana as the best Forest makes
    pub arbor: bool,
    /// a Mountain, Forest or Plains tapped for mana gives its player one more
    pub keeper: bool,
    /// abilities of your creatures can be activated as though they had haste
    pub activation_haste: bool,
    /// with that many counters, matching permanents have "{T}: add that much" (levels): filter, counters, mana
    pub level_grant: Option<(Filter, i32, i32)>,
    /// players can cast spells only during their own turns
    pub own_turn_spells: bool,
    /// all damage to its controller is prevented
    pub shield: bool,
    /// a land that the pilot plays only in danger
    pub refuge: bool,
    /// matching creatures can't attack its controller
    pub no_attack: Option<Filter>,
    /// cumulative upkeep: mana or life
    pub cumulative: Option<Cost>,
    pub cumulative_life: i32,
    /// cast in response to a counterspell
    pub summer: bool,
    /// Aura on a land: that much more mana from it
    pub land_mana: i32,
    /// the kicker (gift, entwine, collect evidence) may only be chosen if this holds
    pub kick_if: Option<Cond>,
    /// what the card does in Shigeki's loop
    pub looped: Option<LoopPart>,
    // --- irenicus
    /// what controlling it costs, in the pilot's points (upkeep costs and the like; it is worth that much less, and more as a present)
    pub harm: Option<Num>,
    /// "you can't win the game and your opponents can't lose the game"
    pub mercy: bool,
    /// Equipment: the creature can't be sacrificed and can't attack this one's controller or their planeswalkers
    pub suit: bool,
    /// no more than this many creatures can attack its controller each combat
    pub crawl: i32,
    /// its controller can't cast creature spells
    pub no_creatures: bool,
    /// matching spells you cast cost one more mana of this colour
    pub dearer: Option<(Filter, char)>,
    /// a suspended card that loses a time counter whenever an opponent casts a spell
    pub hastens: bool,
    /// two players are chosen as it enters (`Fx::Discord`)
    pub discord: bool,
    /// castable face down (`other`, X = 1) as this token, which turns it up for this cost; what happens then
    pub morph: Option<(String, Cost)>,
    pub turned_up: Vec<Fx>,
    /// its "end" triggers happen in every player's end step
    pub each_end: bool,
    /// the spell it counters returns to its owner's hand
    pub rebuffs: bool,
    // --- loki
    /// opponents' creatures can be targeted by you as though they didn't have hexproof
    pub pierce: bool,
    /// triggered abilities of permanents you control but don't own trigger once more
    pub mock: bool,
    /// with that many charge counters: your sources deal that much more noncombat damage to opponents and what they control
    pub vex: Option<(i32, i32)>,
    /// creatures cast by opponents enter tapped
    pub cast_tapped: bool,
    /// while it is suspended: sacrifice one of these to remove a time counter
    pub time_sac: Option<Filter>,
    /// the last mode of `pick_one` can be chosen only if this holds
    pub last_if: Option<Cond>,
    /// what the modes of `pick_one` are called, where they aren't the lines of the card
    pub mode_words: Vec<String>,
    // --- magar
    /// what it destroys can't be regenerated
    pub buries: bool,
    /// (a card that costs a lot) what casting it for free is worth to a pilot that can note its name
    pub noted: Option<Num>,
    // --- xyris
    /// a split card: the cost of each half is in `spree` (both: fuse), the printed one counts for nothing
    pub split: bool,
    /// `adventure_half` is another mode of the card: it goes to the graveyard, not on an adventure
    pub half_mode: bool,
    /// what a protective instant does besides `protect`, to "it"
    pub protect_do: Vec<Fx>,
    /// `protect` is for all permanents of its controller
    pub protect_perms: bool,
    /// a spell of yours that targets only this is copied for each other creature of yours
    pub copies_solo: bool,
    /// triggers of your permanents for a card being drawn happen once more
    pub draw_twice: bool,
    /// for this a target of a spell or ability becomes this permanent
    pub takes_aim: Option<Cost>,
    /// for the pilot: it makes something of the cards that opponents draw
    pub gorges: bool,
    /// ... so many cards that each opponent draws in a round because of this (-1: as many as they have in hand)
    pub feeds: i32,
    // --- alena
    /// whenever you tap a land for mana, one more: 'G', or '*' for any colour
    pub tap_bonus: Option<char>,
    pub tap_bonus_if: Option<Cond>,
    /// damage to its controller's opponents is doubled, whatever deals it
    pub opp_double: bool,
    /// shield counters it enters with
    pub shields: i32,
    /// your creatures get +1/+0 for each time they attacked this turn
    pub strike_bonus: bool,
    /// while it attacks, your creatures may assign their combat damage as though they weren't blocked
    pub ram: bool,
    /// damage to your other creatures becomes +1/+1 counters
    pub vigor: bool,
    /// an opponent is chosen in secret as it enters
    pub foe: bool,
    // --- kastral
    /// flashback: tap these instead of mana
    pub flashback_tap: Option<FNum>,
    /// modes with `spree` that cost nothing: each beyond the first by tapping an untapped creature
    pub escalate_tap: bool,
    /// opponents' spells that target a matching permanent of yours cost this much more; `once`: once for all targets
    pub aim_tax: Option<(Filter, i32)>,
    pub aim_tax_once: bool,
    /// spells opponents cast from graveyards or exile cost this much more
    pub far_tax: i32,
    /// it exiles such a spell as it enters: cast in response to one (`Fx::Snatch`)
    pub snatch: Option<Filter>,
    /// creatures without flying can't attack
    pub moat: bool,
    /// two colours are chosen as it enters: your spells cost {1} less for each of these that they have
    pub seal: bool,
    /// when a legendary creature of yours attacks and isn't blocked while this card is in exile, it enters attacking
    pub outrider: bool,
    // --- vren
    /// creatures of opponents that would die are exiled instead, tokens too
    pub exile_theirs: bool,
    /// the same as a way of its own, with a trigger (`goes_to_head`): the creature's controller chooses between it and any other
    pub hunts: bool,
    /// cards that would go to an opponent's graveyard are exiled with a void counter instead
    pub void: bool,
    /// creatures lose all abilities
    pub strips: bool,
    /// activated abilities of opponents' artifacts can't be activated
    pub rods_theirs: bool,
    /// may begin the game on the battlefield
    pub opening: bool,
    /// in each opponent's end step its controller may cast spells as though they had flash
    pub flash_end: bool,
    /// a creature with flash that does nothing in play for the others' turns: the pilot casts it in a fight that it changes, or else at the end
    /// of the turn before its own
    pub lurks: bool,
    /// disturb: the token that is its back face, the cost from the graveyard
    pub disturb: Option<(String, Cost)>,
    /// exiled if it would be put into a graveyard
    pub no_grave: bool,
    /// sneak is ninjutsu: an ability that puts it onto the battlefield tapped and attacking
    pub ninjutsu: bool,
    /// a number from 1 to this is chosen as it enters
    pub number: i32,
    /// what it counters is exiled with this many time counters and has suspend
    pub delays: i32,
    /// what it counters isn't countered if its controller discards their hand
    pub or_hand: bool,
    /// your noncreature spells can't be countered
    pub sure_noncreature: bool,
    // --- sephiroth
    /// a commander that its owner may leave in the graveyard when it dies (it can return from there by itself)
    pub rests: bool,
    /// storied: with three legendary permanents, artifacts and Sagas its controller has an enduring story, and only then `grant_ward` counts
    pub storied: bool,
    /// its "miracle" trigger is "whenever cards are put into exile from your library or graveyard" (`Game::hoarded`)
    pub hoards: bool,
    // --- blocks (src/blocks.rs)
    /// what matches the first can't be blocked by what matches the second
    pub evade: Vec<(Filter, Filter)>,
    /// tokens created under your control: so many times as many
    pub token_times: i32,
    pub growth: Vec<Growth>,
    pub damage: Vec<Harm>,
    /// a colour is chosen as it enters, none of these ("U"): 'H' in the `c` of its mana
    pub hue: Option<String>,
    /// (src/late.rs) not for mana: the colour of what the others have (true), or of the own deck's cards
    pub hue_for: Option<bool>,
    /// the first matching spell that you cast each turn costs this much less
    pub less_first: Vec<FNum>,
    /// spells that target a matching permanent cost that much less (below 0: more): this one, or with `of` those that its controller casts
    pub aim_less: Vec<AimLess>,
    /// this spell costs these symbols less, that many times ("U", "1 if ...")
    pub hue_less: Option<(String, Num)>,
    /// damage can't be prevented
    pub sure_hits: bool,
    /// nobody has a maximum hand size
    pub no_max_all: bool,
    /// a Mount: saddle N (it goes the way of `crew`, as a sorcery)
    pub saddle: bool,
    /// daybound (false) or nightbound (true): its other face
    pub bound: Option<(String, bool)>,
    /// as it enters it becomes day, if it is neither day nor night
    pub dawn: bool,
    pub flash_price: Option<Price>,
    pub lend: Vec<Loan>,
    /// matching spells you cast have convoke / improvise
    pub lend_convoke: Option<Filter>,
    pub lend_improvise: Option<Filter>,
    /// Aura: the creature can't attack its controller
    pub vow: bool,
    /// `less` counts while it is in the command zone, too
    pub less_home: bool,
    /// additional land drops for every player
    pub all_lands: i32,
    /// a split card without fuse: one half only
    pub one_half: bool,
    /// what it costs once it is foretold
    pub foretell: Option<Cost>,
    // (src/bloom.rs)
    /// lands and spells may be played from the top of the library while this holds
    pub from_top: Option<Cond>,
    /// your Treasures make two mana of one colour from this level of the Class on
    pub gold_level: i32,
    /// an emblem: spells cast from hand cost nothing
    pub free_hand: bool,
    /// ten permanents: its controller gets the city's blessing
    pub ascend: bool,
    /// creature spells you cast have offspring for this cost, too; what then happens is its `lend` for "kid"
    pub lend_kid: Option<Cost>,
    /// the token that comes with every token created under your control / one of each instead of a Clue, a Food or a Treasure
    pub token_with: Option<String>,
    pub token_trio: bool,
    /// tokens under your control are another instead (Fish: Shark), from this level of the Class on, one after the other
    pub swaps: Vec<(String, String, i32)>,
    /// castable from the graveyard for this, with so many other cards there exiled
    pub escape: Option<(Cost, i32)>,
    pub max_hand: i32,
    /// so many instances of myriad
    pub myriads: i32,
    /// matching permanents have the activated abilities of the creature cards exiled with this
    pub lend_kept: Option<Filter>,
    /// your creatures and creature spells and cards are every creature type, wherever they are
    pub nexus: bool,
    /// a player is chosen as it enters: an opponent ("enchant opponent")
    pub marks: bool,
    /// --- late: "self" / "foe": any player may be enchanted, and the pilot takes its own / the worst of the others ("" with `marks`: only an opponent, the least)
    pub cursed: String,
    pub no_gain_marked: bool,
    /// the enchanted player has one more upkeep each turn
    pub haze: bool,
    /// cast with X = 1 it gives a gift (where that is no `Fx::Give`)
    pub gift: bool,
    /// (a counterspell) what its first `counter` doesn't fit is countered with the gift promised
    pub gift_counter: bool,
    // --- axonil
    /// red sources of its controller deal noncombat damage equal to its power to opponents if it would be less (`Game::raised`)
    pub amplify: bool,
    /// whoever taps a matching land for mana is dealt 1 damage
    pub barbs: Option<Filter>,
    /// players can't gain life
    pub no_gain: bool,
    /// {1}, {T}: one mana, and a commander that it is spent on enters with +1/+1 counters (Opal Palace)
    pub palace: bool,
    /// so much generic mana more, unless it is cast for its other cost ("pay 5 life or pay {2}")
    pub surcharge: i32,
    /// some filter of it asks for modified creatures
    #[serde(skip)]
    pub asks_modified: bool,
    /// for the pilot: how often in a round this deals damage to each opponent, as a rule
    pub burns: f32,
    // --- moves
    // --- tally
    /// (a permanent) activated abilities of these cost n less mana, but not less than one (`all`: down to nothing)
    pub thrift: Option<Thrift>,
    /// as it enters its controller may sacrifice any number of these: n +1/+1 counters for each (devour)
    pub devour: Option<FNum>,
    /// what `price` asks for, or else `kicker` (x = 1)
    pub or_kick: bool,
    /// matching permanents have this mana ability with {T}, too
    pub lend_mana: Option<(Filter, ManaAb)>,
    /// it enters with so many counters of these kinds as well
    pub enters: Vec<(Counted, Num)>,
    /// what casting it costs besides mana, in the parts that an ability has (its mana is added)
    pub price: Option<Box<Act>>,
    // --- events
    pub arrivals: Vec<Arrival>,
    pub falls: Vec<Fall>,
    pub instead: Vec<Instead>,
    /// it never gets to a graveyard, from wherever: `exile`, or `tuck` (shuffled into the library)
    pub shuns: Option<How>,
    /// its controller's opponents can't gain life / the legend rule doesn't look at these permanents of yours
    pub no_gain_opps: bool,
    pub many: Option<Filter>,
    /// matching permanents of yours make so many times as much mana when they are tapped for it
    pub tap_times: Option<(Filter, i32)>,
    /// whoever taps a matching permanent for mana gets one more: of this colour, or of a type that it made ('=')
    pub tap_all: Option<(Filter, char)>,
    /// matching spells cost more
    pub dues: Vec<Dues>,
    // --- permits
    /// it enters prepared (`Fx::Prepare`) / a spell that returns to its owner's hand as it resolves if it was kicked
    pub prepared: bool,
    pub buyback: bool,
    // --- xyris and ivy
    /// cast for this it merges with a non-Human creature that its owner owns (702.140)
    pub mutate: Option<Cost>,
    /// a spell with a single creature as its target, not this one, may be copied for this one
    pub echoes: bool,
    /// an instant or sorcery with a single Golem as its target is copied for each other Golem
    pub golems: bool,
    /// spells that target this cost that much less / Auras you cast on what this is attached to, and equipping it
    pub cheap_aim: i32,
    pub cheap_auras: i32,
    /// it has a second target besides the one that is chosen as it is cast
    pub two_targets: bool,
    /// counters an activated or triggered ability (`Game::quashed`)
    pub quash: bool,
    /// other modes of a counterspell, instead of `spell`: X = 1..
    pub or_modes: Vec<Vec<Fx>>,
    // --- staples (src/staples.rs)
    pub bans: Vec<Ban>,
    /// this spell, or the ability of this permanent, saves what is yours: kept for an answer or a fight
    pub guard: bool,
    /// (a counterspell) it takes the spell off the stack without countering it, so also one that can't be countered
    pub banishes: bool,
    /// a spell of an opponent that no mana was spent on is countered
    pub no_free: bool,
    /// it enters only if its controller discards one of these
    pub pitch_in: Option<Filter>,
    /// in an opening hand of somebody who doesn't begin: it may start on the battlefield with a counter, for a card from hand
    pub luck: bool,
    /// these may be tapped for one mana of any colour, by an ability of this permanent
    pub taps_for: Option<Filter>,
    /// matching permanents may be tapped for one mana of any colour, too, while this holds
    pub lend_any_if: Option<(Filter, Cond)>,
    pub twice: Vec<Twice>,
    pub mints: Vec<Mint>,
    /// cards you draw except the first one of your own draw step / life you gain: so many times as many
    pub draw_times: i32,
    pub gain_times: i32,
    /// in your turn opponents lose so many times as much life
    pub lose_times: i32,
    /// a card drawn from an empty library wins the game
    pub wins_empty: bool,
    /// each opponent draws no more than one card each turn
    pub draw_cap: bool,
    /// opponents' searches are yours: what they find is exiled, and you may play it
    pub agent: bool,
    /// lands you control enter untapped / your opponents skip extra turns
    pub lands_ready: bool,
    pub no_extra: bool,
    /// matching permanents enter with a +1/+1 counter or haste
    pub riot: Option<Filter>,
    /// a card type is chosen as it enters: spells of that type cost so much less
    pub less_type: i32,
    /// matching spells you cast can't be countered
    pub sure_f: Option<Filter>,
    pub permits: Vec<Permit>,
    /// instead of drawing a card so many are milled, and this returns from the graveyard to hand / the same for each land card in your graveyard
    pub dredge: i32,
    pub dredge_lands: i32,
    /// its controller has no draw step
    pub no_draw_step: bool,
    /// Aura: when what it enchants dies or is exiled, that card returns under your control
    pub ghost: bool,
    /// it goes into the library as it resolves, seventh from the top
    pub seventh: bool,
    /// castable from the graveyard for this, less the power of a creature that is tapped for it; then it is exiled
    pub harmonize: Option<Cost>,
    /// each creature gets +1/+1 for each other one with which it shares a creature type
    pub coats: bool,
    /// ward: blight this many
    pub ward_blight: i32,
    /// `grant_ward` counts while this holds
    pub ward_if: Option<Cond>,
    /// whenever you tap a matching permanent for mana, one mana more: of this colour, of the chosen one if it made that ('H'), or of a type that it made ('=')
    pub tap_more: Option<(Filter, char)>,
    /// (a creature with flash) the pilot holds it for an opponent's "search" or "draw"
    pub springs: String,
    /// creatures can't attack you unless their controller pays so much for each / those that an Aura of yours enchants can't at all
    pub attack_tax_by: Option<Num>,
    pub spellbound: bool,
    pub besides: Option<Besides>,
    /// Equipment you control has equip {0} while this holds
    pub equip_free: Option<Cond>,
    /// these creatures can attack as though they didn't have defender
    pub walls_walk: Option<Filter>,
    /// spells of opponents that target this cost so much life more
    pub aim_life: i32,
    /// what `taps_for` makes, if that isn't any colour
    pub taps_color: Option<char>,
    /// a land that makes no mana: no land for an opening hand, and not the first one to play
    pub barren: bool,
    /// for the pilot: its worth is this for each card of the deck that matches, up to so much
    pub fed: Option<(Filter, f32, f32)>,
    // (commanders with rules of their own)
    /// for each {B} in a cost its controller may pay 2 life
    pub pips: bool,
    /// its ninjutsu works from the command zone, too
    pub home_ninja: bool,
    pub offer: Option<Offer>,
    /// ward: sacrifice one of these
    pub ward_sac: Option<Filter>,
    /// it crews as though its power were so much greater
    pub crews: i32,
    /// two of these, tapped, make one mana of any colour
    pub pair_mana: Option<Filter>,
    /// once each turn: a spell exiled with it this turn may be cast for nothing, if its mana value is at most the number of these
    pub one_free: Option<Filter>,
    // --- end
    // --- named (src/named.rs)
    /// a spell of anybody that no mana was spent on is countered
    pub no_free_all: bool,
    /// opponents' maximum hand size is so much less
    pub hand_less: i32,
    /// other spells that cost less, by another number (`less`)
    pub less_also: Vec<FNum>,
    /// opponents who would mill cards mill so many more
    pub mill_more: i32,
    /// if you would proliferate, you do so twice
    pub bloom_twice: bool,
    /// it has the activated abilities of matching permanents that have another name
    pub apes: Option<Filter>,
    /// ... and `lend_kept` and `apes` pass mana abilities on, too
    pub mana_too: bool,
    /// matching permanents have protection from these colours ("BR")
    pub prot_all: Option<(Filter, String)>,
    /// you may spend mana as though it were mana of any color: "all", or "acts" (only for abilities of creatures you control)
    pub dyes: String,
    /// what this says about the legend rule holds also while it is a copy of something else
    pub keeps_many: bool,
    /// for the pilot: what each of the counters that it entered with is worth once it is gone
    pub thaw: f32,
    /// matching creatures get +1/+1 for each other creature of their controller with the same name
    pub twins_bonus: Option<Filter>,
    /// a counterspell with `or_modes`: what each way costs more, and from which X on it counters as well
    pub mode_costs: Vec<Cost>,
    pub counter_modes: i32,
    /// its ability that counters works against abilities that aim at its controller's creatures, too
    pub wards_acts: bool,
    /// what the source (an Equipment) is attached to has first strike while it fights one of these
    pub stings: Option<Filter>,
    /// the spell it "counters" is its controller's from then on
    pub commandeers: bool,
    /// cards that its controller didn't control are exiled instead of going to an opponent's graveyard: in their turn they may play them, for life
    pub devours: bool,
    /// any number of these cards are exiled from hand: so much less for each
    pub marches: Option<(Filter, i32)>,
    /// each of these can block one creature more
    pub blocks_more: Option<Filter>,
    /// a planeswalker that can't be attacked while it is attached to something
    pub sheathed: bool,
    /// what it is attached to has these colours and no others ("U")
    pub tints: String,
    /// castable from the graveyard for this in the turn in which it was discarded
    pub mayhem: Option<Cost>,
    /// activated abilities (but mana abilities) of matching permanents of its controller are copied once more, for this cost if there is one
    pub echo_acts: Option<(Filter, Option<Cost>)>,
    /// its ability that copies a trigger copies an activated ability as well
    pub copies_acts: bool,
    /// effects that copy a spell make one copy more
    pub more_copies: bool,
    /// matching spells of opponents are countered, the first one each turn
    pub foils: Option<Filter>,
    /// matching spells cost less mana of each of these colours ("WUBRG")
    pub less_hues: Option<(Filter, String)>,
    /// for matching spells one mana of this colour may be 2 life
    pub defiles: Option<(Filter, char)>,
    /// matching lands are Mountains and nothing else
    pub reddens: Option<Filter>,
    /// lands you control are every basic land type as well, and your other permanents are all colours
    pub guildpact: bool,
    /// its mana cost in hybrid mana of several kinds ("GW GU BG RG"); `cost` is then all in one colour
    pub hybrids: String,
    /// if the Phyrexian mana of its cost was paid with life, it enters with two loyalty counters less
    pub compleated: bool,
    /// it may be paired with another creature: "paired" is it and that one
    pub soulbond: bool,
    /// so many permanents are what `ward_sac` asks for (0: one) / no more than one creature can attack this planeswalker each combat
    pub ward_sacs: i32,
    pub alone_at: bool,
    /// start your engines!
    pub engines: bool,
    /// more land drops while this holds (`extra_lands`)
    pub tills: Option<(i32, Cond)>,
    /// equip abilities can be activated at instant speed in its controller's turn
    pub equip_fast: bool,
    // --- names2
    /// opponents who would mill cards mill so many times as many
    pub mill_times: i32,
    /// combat damage can't be prevented / no spell can be countered / instants and sorceries in its controller's graveyard have flashback for their mana cost
    pub raw: bool,
    pub sure_all: bool,
    pub flashes: bool,
    /// matching permanents lose these keywords and can't have them / matching creatures have this base toughness
    pub denies: Option<(Filter, Kw)>,
    pub base_tough: Option<(Filter, i32)>,
    /// all permanents, spells and cards are colorless, and everybody may spend mana as though it were of any colour
    pub lattice: bool,
    /// creatures can't attack its controller unless {W/P} is paid for each, so many times
    pub attack_toll: i32,
    /// damage leaves its controller at least 1 life
    pub floor: bool,
    /// (with `hue`) a basic land type is chosen as it enters, not a colour: it is of that type
    pub typed: bool,
    /// it can't attack a player that it has attacked this turn
    pub once_each: bool,
    /// (an Equipment) what it becomes unattached from is sacrificed
    pub binds: bool,
    /// (an Equipment) the base power and toughness of what it is attached to are its controller's life total
    pub vital: bool,
    /// plotting costs so much less
    pub less_plot: i32,
    /// which triggers `copy_trigger` copies: those of matching permanents
    pub copy_src: Option<Filter>,
    /// a Room: the entries of its right half, of both together and of neither (it entered without having been cast)
    pub room: Option<[String; 3]>,
    // --- names3
    /// activated abilities of creatures of opponents can't be activated
    pub totem_theirs: bool,
    /// a card type is chosen as it enters: its controller and their creatures have protection from it
    pub emissary: bool,
    /// matching creatures get +2/+0 for each Equipment attached to them
    pub arms_bonus: Option<Filter>,
    /// loyalty abilities of its controller's planeswalkers can be activated twice each turn / its own at instant speed in any turn
    pub loyal_twice: bool,
    pub loyal_any: bool,
    /// equip abilities of its controller cost so much less
    pub less_equip: Option<Num>,
    /// (a counterspell) a coin decides whether the spell is countered or its controller's from then on
    pub flips: bool,
    /// it may be cast from exile whoever put it there
    pub returns: bool,
    /// what casting it from the graveyard (`gy_cast`) costs besides
    pub gy_price: Option<Box<Act>>,
    /// a permanent spell with {X} has twice the X, an instant, sorcery or ability with {X} is copied
    pub flourish: bool,
    /// it may enter tapped as a copy of a land card in a graveyard, and is one of these as well
    pub grave_land: Option<Filter>,
    /// where it isn't on the battlefield it is a 1/1 Insect creature as well
    pub hatched: bool,
    pub madness: Option<Cost>,
    /// its ward can be paid by tapping artifacts and creatures
    pub ward_bend: bool,
    /// an attacking creature of its controller makes an ability of its own trigger: a counter, and from four on a copy of that
    pub stokes: bool,
    /// cards that `Fx::Boneyard` has exiled may be played
    pub stashes: bool,
    /// its instant half (`adventure_half`) copies an ability and waits for one
    pub half_copies: bool,
    // --- named3
    /// a land that is every nonbasic land type
    pub wastes: bool,
    /// while it attacks no player can block with more than one creature / while this holds no more than one creature can attack its controller
    pub one_block: bool,
    pub crawl_if: Option<Cond>,
    /// combat damage of its controller's creatures can't be prevented (`sure_hits`: no damage at all)
    pub raw_own: bool,
    /// opponents can't search libraries by what they control themselves
    pub no_search: bool,
    /// hexproof of opponents' creatures stops nobody, and their ward doesn't trigger
    pub exposes: bool,
    /// a counterspell that puts the spell on top of its owner's library
    pub lapses: bool,
    /// ninjutsu abilities / unlocking a door cost so much less
    pub less_ninja: i32,
    pub less_unlock: i32,
    /// each player untaps no more than one nonbasic land in the untap step
    pub winter: bool,
    /// opponents can't cast noncreature spells with greater mana value than they have lands
    pub land_cap: bool,
    /// these spells have flash while that holds
    pub give_flash_if: Option<(Filter, Cond)>,
    /// so much of its cost may be paid with one mana of this colour in place of two
    pub twobrid: Option<(char, u8)>,
    // --- named5
    /// ... with one mana of each of these colours in place of two
    #[serde(default)]
    pub twobrids: String,
    /// its loyalty abilities work twice each turn
    #[serde(default)]
    pub loyal_self: bool,
    /// it notes which creatures were dealt damage this turn by these ("bitten")
    #[serde(default)]
    pub bites: Option<Filter>,
    /// an ability in the command zone that puts it onto the battlefield, for this
    pub from_home: Option<Cost>,
    /// your commander creatures give creature tokens of whoever controls them so much
    pub leads_tokens: i32,
    /// who has cast a spell that is no artifact this turn casts no other one
    pub one_nonartifact: bool,
    /// it enters under the control of an opponent whom its player chooses
    pub sent: bool,
    /// matching permanents enter as this creature type as well
    #[serde(deserialize_with = "as_type")]
    pub enter_sub: Option<(Filter, String)>,
    /// what is cast from the graveyard with its leave has this entry's abilities
    pub lets_with: Option<String>,
    /// if you would draw a card while this holds, you draw two
    pub draw_two_if: Option<Cond>,
    /// it can attack players that attacked its controller in their last turn, defender or not
    pub grudge: bool,
    /// (a counterspell) cast for its other cost it counters any spell
    pub cleave: bool,
    /// its controller's first instant or sorcery each turn costs {U}, or else {1}, less for each of their lands with a flood counter
    pub floods: bool,
    /// any number of these are sacrificed as it is cast (X): it costs {1} less for each
    pub sac_less: Option<Filter>,
    // --- names4
    /// its controller can't gain life (`no_gain_marked`: the player chosen for it can't)
    pub no_gain_me: bool,
    /// unspent mana of these colours stays as steps and phases end ("G") / all of it does, and becomes red
    pub pool_stays: String,
    pub pool_reddens: bool,
    /// spells you cast that target a creature cost so much less
    pub cheap_beasts: i32,
    /// while it is untapped, players untap no more than one land in their untap steps
    pub one_land: bool,
    /// creatures with counters on them can't attack its controller unless {1} is paid for each counter
    pub counter_toll: bool,
    /// whenever an opponent casts a spell its controller may reveal the top card of the library: with the same mana value the spell is countered
    pub balances: bool,
    /// (with `snatch`) it counters the spell, so it is of no use against one that can't be countered
    pub stutters: bool,
    /// matching creatures have so much more toxic
    pub lend_toxic: Option<(Filter, i32)>,
    /// instants that its controller casts from hand have rebound
    pub lend_rebound: bool,
    /// stun counters can't be removed from permanents of its controller's opponents
    pub no_wake: bool,
    /// creatures that its controller controls, casts or owns elsewhere are of the chosen type, too
    pub kindles: bool,
    /// cards that would be put into an opponent's graveyard are exiled
    pub leyline: bool,
    /// it has the loyalty abilities of all other planeswalkers
    pub sages: bool,
    /// creature cards in its controller's hand have ninjutsu for this
    pub ninjas: Option<Cost>,
    /// triggered abilities of its controller can't make them sacrifice or exile creature tokens they control
    pub keeps_tokens: bool,
    /// (an emblem) loyalty abilities can be activated at instant speed in any turn
    pub loyal_fast: bool,
    /// what a creature entering under an opponent's control triggers of its own may be copied by its controller
    pub echoes_foes: bool,
    /// (with `rebuffs`) the spell goes into its owner's library, second from the top, not to hand
    pub tucks: bool,
    /// a Siege: its other face, cast when it is defeated (`charges`: its defense)
    pub siege: Option<String>,
    /// matching creatures of its controller's may assign their combat damage as though they weren't blocked
    pub rams: Option<Filter>,
    /// it may enter as a copy of a creature card in a graveyard, but a 4/4 black Zombie as well
    pub embalmed: bool,
    /// a dungeon: its rooms, the first one is the entrance
    pub rooms: Vec<Room>,
    // --- named5 (src/named5.rs)
    /// matching spells and cards of its controller are of these card types and this subtype as well, wherever they are (on the battlefield a static says so)
    pub casts_as: Option<(Filter, String, String)>,
    /// (with `kindles`) and of no other creature type
    pub one_kind: bool,
    /// Auras on permanents of its controller have umbra armor
    pub umbras: bool,
    /// the life total of its controller can't change
    pub fixed_life: bool,
    /// one die more is rolled each time, and the lowest result ignored
    pub extra_die: bool,
    /// damage leaves its controller at least 1 life while this holds
    pub floor_if: Option<Cond>,
    /// matching permanents of its controller enter as this as well
    pub enter_shape: Option<EnterShape>,
    /// it only enters if its controller sacrifices so many of these
    pub sac_in: Option<FNum>,
    /// while it is untapped, no spell costs less than three mana
    pub min_three: bool,
    /// players can't pay life or sacrifice matching permanents to cast spells or activate abilities
    pub no_pay: Option<Filter>,
    /// spells and abilities of opponents can't make its controller sacrifice permanents
    pub no_edict: bool,
    /// loyalty abilities of its controller cost [+n] more
    pub loyal_plus: i32,
    /// its controller looks at so many cards more when they surveil
    pub surveil_more: i32,
    /// (an emblem) instants and sorceries in its owner's graveyard have retrace
    pub retraces: bool,
    /// Vehicles of its controller have crew N
    pub crew_to: Option<i32>,
    /// it enters with as many +1/+1 counters as X dice with so many sides show
    pub dice_counters: i32,
    /// `lend_mana` counts while this holds
    pub lend_mana_if: Option<Cond>,
    /// the first ability of a matching permanent that its controller activates each turn costs so much less
    pub first_act_less: Option<FNum>,
    /// opponents who have cast a spell this turn can't attack, those who have attacked can't cast spells
    pub arbiter: bool,
    /// (an Aura) what it enchants can't be the target of spells and abilities of the opponents of the Aura's controller
    pub keeps_off: bool,
    /// it can't attack or block alone
    pub no_solo: bool,
    /// commander creatures that its controller owns enter with a +1/+1 counter more
    pub leads_grow: bool,
    /// equipping this creature costs so much less
    pub equips_less: i32,
    /// the first player or permanent that becomes the target of an ability of its controller each turn: a card
    pub mischief: bool,
    /// cards and tokens that would go to its controller's graveyard are exiled
    pub voids_own: bool,
    /// spells cost {1} less for each card type that they share with the cards exiled with it
    pub shares_less: bool,
    /// planeswalkers of its controller stay without loyalty counters
    pub stays_loyal: bool,
    // (src/names5.rs)
    /// cards exiled with it, and when they may be played
    pub kept_play: Option<KeptPlay>,
    /// the first tokens that its controller creates in each of their own turns may be copies of another creature / in each turn: of the creature that it is attached to
    pub first_twin: bool,
    pub first_worn: bool,
    /// opponents' lands tap together, and their creatures attack together
    pub tolls: bool,
    /// its controller may pay this so that a spell of theirs can't be countered
    pub shushes: Option<Cost>,
    /// instants and sorceries that were cast from hand are exiled with it
    pub annals: bool,
    /// with an enduring story the first equip ability of each of its controller's turns is free
    pub first_equip: bool,
    /// its `other` cost is the mana cost less that of what is sacrificed, at any time
    pub offering: bool,
    /// as an additional cost X -1/-1 counters on a creature of yours, X up to the greatest toughness
    pub blight_x: bool,
    /// opponents play with their hands revealed / everybody plays with the top card revealed
    pub bares_hands: bool,
    pub bares_tops: bool,
    /// it can't be copied / X can't be 0
    pub uncopied: bool,
    pub no_zero: bool,
    // --- late
    /// riot of its own (`riot`: of others)
    pub riots: bool,
    /// the first spell or ability each turn that aims at one of these is countered (here: does nothing to it)
    pub first_aim: Option<Filter>,
    /// it may enter with a +1/+1 counter, and can't block while it has one
    pub unleash: bool,
    /// hexproof from sources of these colours ("WUBRG") and card types
    pub hex_from: Option<(String, String)>,
    /// matching permanents have protection from what fits this
    #[serde(default)]
    pub prot_lend: Vec<(Filter, Filter)>,
    /// the pilot's value of having it on the battlefield, on top of its P/T and mana (default: from its abilities)
    pub value: Option<f32>,
}

#[derive(Clone)]
pub struct Card {
    pub name: String,
    /// the oracle text (what a person reads at a choice)
    pub text: String,
    /// it asks what an effect or a cost has moved
    pub asks_moved: bool,
    // --- tally
    /// it asks for counters as they last were, or for counters of one kind; it changes what abilities cost
    pub tallies: bool,
    /// the kind of counter that `Perm::charge` counts on it
    pub kind: Option<Counted>,
    // --- moves
    /// an effect asks what lay in the graveyards before its price was paid, or which cards were exiled with the source
    pub looks_back: bool,
    /// it gives other lands a basic land type / its size or a condition of its statics counts lands of such a type
    pub sows: bool,
    pub reaps: bool,
    pub cost: Cost,
    pub mv: i32,
    pub types: u8,
    pub subs: u128,
    pub colors: u8,
    pub legendary: bool,
    pub world: bool,
    /// --- named5: it asks for cards that were milled
    pub mills: bool,
    pub token: bool,
    pub p: i32,
    pub t: i32,
    pub kw: u64,
    pub r: Rules,
    pub trig_mask: u128,
    /// bit k: its k-th trigger looks at its own power as it resolves
    pub sized: u32,
    pub gy: bool,
    pub engine: f32,
    /// lands that its own sacrifice puts onto the battlefield (Wayfarer's Bauble)
    pub fetches: u8,
    /// a permanent that does nothing as it enters and can't come at instant speed: nothing to wait for
    pub simple: bool,
    // --- moves
    /// a spell that takes one card out of another hand, and nothing more: one of three opponents has a card less
    pub nags: bool,
    /// a spell that only draws cards
    pub draws: bool,
    /// makes mana once (a Treasure)
    pub once: bool,
    /// kept for the right moment: counterspells and protective instants
    pub hold: bool,
    /// an instant that takes every attacking creature off the battlefield
    pub ambush: bool,
    /// copies or redirects a spell (a creature: as it enters): only cast in response to one
    pub copier: bool,
    /// nothing on the card changes its own or others' characteristics (`refresh` can be quick)
    pub plain: bool,
    /// it adds a combat phase
    pub extra: bool,
    /// the land it can be played as instead
    pub back: Option<CardId>,
    pub snow: bool,
    /// it goes round the table (`Fx::PassAround`)
    pub roams: bool,
    /// the other half of an adventurer card
    pub half: Option<CardId>,
    // --- vren
    /// the back face it is cast as from the graveyard (disturb)
    pub night: Option<CardId>,
    // --- sidisi
    pub omen: Option<CardId>,
    pub omen_of: Option<CardId>,
    /// creature types
    pub kinds: Vec<String>,
    // --- blocks
    /// for each of `Rules::lend`: the card in the database that stands for the triggers
    pub loans: Vec<CardId>,
    /// ... and of such a card: the one that gives them
    pub giver: Option<CardId>,
    // --- staples
    /// the other side of a card (Lost Vale): no token, but the pilot has no more than its `value` to go by
    pub face: bool,
    /// it asks what happened this turn / a filter of it compares with a number that varies
    pub asks: (bool, bool),
    /// (src/bloom.rs) for `Any`: it needs one of the rules there / asks for mana from Treasures / puts shield counters on others / forbids attacks for good
    /// (its subtypes that aren't creature types)
    pub others: Vec<String>,
    pub blooms: bool,
    pub golden: bool,
    pub shielding: bool,
    pub walls_off: bool,
    // --- staples
    /// what it makes for mana depends on what else is there (`Game::odd_mana`) / it can put creature cards from its player's graveyard onto the battlefield
    pub odd: bool,
    pub raiser: bool,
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
#[derive(Clone, Deserialize)]
struct TokenDef {
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    pt: [i32; 2],
    #[serde(default)]
    colors: String,
    #[serde(default)]
    cost: Cost,
    #[serde(flatten)]
    r: serde_json::Map<String, serde_json::Value>,
}
#[derive(Deserialize)]
struct Mapping {
    tokens: BTreeMap<String, TokenDef>,
    cards: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    combos: Vec<Combo>,
}
#[derive(Deserialize)]
struct DeckFile {
    commander: String,
    /// a second commander (both have partner)
    #[serde(default)]
    partner: Option<String>,
    /// creature cards of this mana value or more are better in the library than in hand (Polymorph brings them)
    #[serde(default)]
    stash: i32,
    /// mulligans an opening hand with more than this many of them (while the mulligan is free)
    #[serde(default)]
    stash_max: Option<usize>,
    /// the card that searches look for first
    #[serde(default)]
    seek: Option<String>,
    /// its creatures are worth more than its life: it blocks only when this combat could kill it (`Game::last_resort_blocks`)
    #[serde(default)]
    spare_blockers: bool,
    /// it plays its own turns against the last opponent by a few playouts (`Game::duel`)
    #[serde(default)]
    duel: bool,
    #[serde(default)]
    tribe: String,
    cards: BTreeMap<String, u32>,
    #[serde(default)]
    mulligan: Option<Hands>,
    /// the commander's colour identity ("WUB") where its mana cost doesn't say it all
    #[serde(default)]
    identity: Option<String>,
    /// the cards that a deck from elsewhere brings along (web/deck.js); entries of data/ go first
    #[serde(default)]
    with: Option<Brought>,
}
#[derive(Deserialize)]
struct Brought {
    #[serde(default)]
    oracle: BTreeMap<String, Oracle>,
    #[serde(default)]
    tokens: BTreeMap<String, TokenDef>,
    #[serde(default)]
    cards: BTreeMap<String, serde_json::Value>,
}
/// What opening hands are worth to a deck (`tools/mulligans.py` calibrates it).
#[derive(Clone, Debug, Deserialize)]
pub struct Hands {
    /// win %, by cards kept (7, 6, 5), lands (0-7), cheap spells (0-5), cheap mana sources (0-2)
    pub win: Vec<Vec<Vec<Vec<f32>>>>,
    /// win % of taking the first, second and third mulligan
    pub next: Vec<f32>,
}
impl Hands {
    pub fn of(&self, size: usize, (l, c, r): (usize, usize, usize)) -> f32 {
        self.win[7 - size.clamp(5, 7)][l.min(7)][c.min(5)][r.min(2)]
    }
    fn check(&self) -> bool {
        self.next.len() == 3 && self.win.len() == 3 && self.win.iter().all(|a| a.len() == 8 && a.iter().all(|b| b.len() == 6 && b.iter().all(|c| c.len() == 3)))
    }
}
pub struct Deck {
    /// what its cards bring
    pub any: Any,
    pub hands: Option<Hands>,
    pub slug: String,
    pub commander: CardId,
    /// the other commander of a deck with two
    pub partner: Option<CardId>,
    pub tribe: u128,
    pub colors: u8,
    pub cards: Vec<CardId>,
    /// how much it gets back from its graveyard: 0 (nothing) to 1 (a graveyard deck)
    pub recursion: f32,
    /// combos it has all the pieces for
    pub combos: Vec<usize>,
    /// by card: is it a piece of one of them?
    pub pieces: Vec<bool>,
    pub stash: i32,
    pub stash_max: usize,
    pub seek: Option<CardId>,
    // --- hermes
    /// Mirrorform, in a deck that turns small creatures into those of its library
    pub mirror: Option<CardId>,
    /// blocks only when this combat could kill it
    pub spare_blockers: bool,
    /// playouts against the last opponent (src/second.rs)
    pub duel: bool,
    /// its commander is Shigeki: it looks for the loop (src/shigeki.rs)
    pub looper: bool,
    // --- staples
    /// by card: what `Rules::fed` makes of it in this deck (empty: no such card)
    pub fed: Vec<f32>,
}
impl Deck {
    /// Is this card a commander of the deck?
    pub fn leads(&self, c: CardId) -> bool { self.commander == c || self.partner == Some(c) }
    /// Its commander, or both of them.
    pub fn both(&self) -> impl Iterator<Item = CardId> { std::iter::once(self.commander).chain(self.partner) }
}
pub struct Db {
    pub cards: Vec<Card>,
    /// by card, like `cards`
    pub hot: Vec<Hot>,
    pub index: HashMap<String, CardId>,
    /// the subtypes that have a bit, in their order
    pub sub_types: Vec<String>,
    pub decks: Vec<Deck>,
    pub combos: Vec<Combo>,
    pub treasure: CardId,
    /// the subtypes Island and Swamp
    pub island: u128,
    pub swamp: u128,
    pub unmapped: Vec<String>,
    // --- names4
    /// what is switched on at every table, whoever plays there (tokens that the engine makes by itself)
    pub floor: Any,
    // --- borg
    pub borg: u128,
    pub robot: u128,
    /// Coward, as a bit
    pub coward: u128,
    /// the subtype Wall
    pub wall: u128,
    /// subtypes of other cards than creatures: a new creature type leaves them
    pub other_types: u128,
    /// what the cards that are in no deck (tokens, other faces) bring: see `Any`
    pub any: Any,
    /// the subtypes Lizard and Forest; Mountain, Forest or Plains
    pub lizard: u128,
    pub forest: u128,
    pub keepable: u128,
    // --- xyris and ivy
    pub plains: u128,
    pub mountain: u128,
    pub human: u128,
    pub golem: u128,
}
/// What is asked of every permanent again and again, in one place (a `Card` is some thousand bytes).
#[derive(Clone, Copy)]
#[repr(C, align(64))]
pub struct Hot {
    pub subs: u128,
    pub trig_mask: u128,
    pub kw: u64,
    pub p: i32,
    pub t: i32,
    pub mv: i32,
    pub types: u8,
    pub colors: u8,
    pub legendary: bool,
    pub token: bool,
    pub plain: bool,
    pub has_x: bool,
    pub aura: bool,
    pub creature_if: bool,
    /// it has a trigger that works in the graveyard
    pub gy_trig: bool,
    /// see `Any::rare`
    pub rare: u32,
}
impl Hot {
    pub fn of(c: &Card) -> Hot {
        Hot { subs: c.subs, kw: c.kw, trig_mask: c.trig_mask, p: c.p, t: c.t, mv: c.mv, types: c.types, colors: c.colors, legendary: c.legendary, token: c.token, plain: c.plain, has_x: c.cost.x > 0,
              aura: c.r.equip.as_ref().is_some_and(|q| q.aura.is_some()), creature_if: c.r.creature_if.is_some(), gy_trig: c.r.trig.iter().any(|t| t.zone == Zone::Graveyard), rare: rare(&c.r) }
    }
}
/// Rules that few cards have and that are asked about all the time (`Game::rare`), as bits.
pub const CANT_LOSE: u32 = 1;
pub const KEEP_RED: u32 = 1 << 1;
pub const MANA_GRANT: u32 = 1 << 2;
pub const EXTRA_C: u32 = 1 << 3;
pub const MANA_LEND: u32 = 1 << 4;
pub const ENTERS: u32 = 1 << 5;
pub const ATTACK_TAX: u32 = 1 << 6;
pub const CAST_TOP: u32 = 1 << 7;
pub const ECHO: u32 = 1 << 8;
// --- staples (`HUSHES`: `Fx::Forbid`, `Fx::NextSure` in an ability)
pub const BANS: u32 = 1 << 9;
pub const TAPS_FOR: u32 = 1 << 10;
pub const NO_FREE: u32 = 1 << 11;
pub const LENDS_IF: u32 = 1 << 12;
pub const HUSHES: u32 = 1 << 13;
pub const TWICE: u32 = 1 << 14;
pub const PERMITS: u32 = 1 << 15;
pub const EQUIP_FREE: u32 = 1 << 16;
pub const PIPS: u32 = 1 << 17;
pub const OFFERS: u32 = 1 << 18;
pub const PAIRS: u32 = 1 << 19;
pub const ASCENDS: u32 = 1 << 20;
pub const DRAWS_TWICE: u32 = 1 << 21;
pub const STRIKES: u32 = 1 << 22;
fn rare(r: &Rules) -> u32 {
    [(PERMITS, !r.permits.is_empty()), (TWICE, !r.twice.is_empty()), (CANT_LOSE, r.cant_lose), (KEEP_RED, r.keep_red), (MANA_GRANT, r.mana_grant.is_some()), (EXTRA_C, r.extra_c), (MANA_LEND, r.mana_lend.is_some()), (ENTERS, r.enter_double.is_some() || r.enter_mute),
     (PIPS, r.pips), (OFFERS, r.offer.is_some()), (PAIRS, r.pair_mana.is_some()), (ASCENDS, r.ascend), (DRAWS_TWICE, r.draw_twice), (STRIKES, r.strike_bonus),
     (EQUIP_FREE, r.equip_free.is_some()), (ATTACK_TAX, r.attack_tax != 0 || r.attack_tax_by.is_some()), (CAST_TOP, r.cast_top.is_some()), (ECHO, r.echo),
     (BANS, !r.bans.is_empty()), (TAPS_FOR, r.taps_for.is_some()), (NO_FREE, r.no_free || r.no_free_all), (LENDS_IF, r.lend_any_if.is_some()),
     (HUSHES, r.act.iter().any(|a| a.fx.iter().any(|f| matches!(f, Fx::Forbid { .. } | Fx::NextSure { .. }))))].iter().filter(|x| x.1).fold(0, |a, x| a | x.0)
}
/// Some card of the pod has the rule, so it is worth looking for. It goes by the decks at the table, not by all that are loaded: a game must be
/// the same whatever other decks there are (`DeckInfo::any`, `Game::any`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Any {
    pub rare: u32,
    pub rush: bool,
    pub double: bool,
    pub totem: bool,
    pub hits: bool,
    // --- lightpaws
    /// some card has `laws` / an Equipment or Aura with more than P/T and keywords (protection, umbra armor...) / a voltron commander / toxic
    pub law: bool,
    pub wear: bool,
    pub voltron: bool,
    pub toxic: bool,
    /// (alexios.rs) limits on attacks and blocks, a creature on loan; multiplied combat damage; creatures that stay tapped
    pub limits: bool,
    pub combat_times: bool,
    pub stay: bool,
    pub rod: bool,
    pub lend: bool,
    /// (magar.rs) instants and sorceries become creatures / an Equipment that only makes small creatures unblockable
    pub notes: bool,
    pub sly: bool,
    /// ... one of the rules that change what lands make, or whose creatures can use {T} abilities at once
    pub land_mana: bool,
    pub shigeki: bool,
    // --- sidisi
    pub short: bool,
    pub fee: bool,
    pub extra: bool,
    // --- alena
    /// one of the rules in src/alena.rs that others have to ask for
    pub alena: bool,
    // --- xyris
    /// Zada / Krang / Spellskite / cards that everybody draws
    pub solo: bool,
    pub draw_twice: bool,
    pub takes_aim: bool,
    pub feast: bool,
    /// something makes lands Forests
    pub forests: bool,
    // --- loki
    /// a spell's target matters as it is cast; `mock`, `vex`; one of the other rules of loki.rs
    pub aims: bool,
    pub mock: bool,
    pub vex: bool,
    pub guile: bool,
    // --- irenicus
    /// creatures change hands for good, "can't lose", infect and the other rules of src/irenicus.rs
    pub gifts: bool,
    // --- kastral
    /// one of the rules of src/kastral.rs that has to be looked for
    pub birds: bool,
    // --- vren
    /// one of the rules of src/vren.rs that has to be looked for
    pub vren: bool,
    pub ring: bool,
    // --- sephiroth
    /// something asks for modified creatures, or one of the other rules of src/sephiroth.rs
    pub cells: bool,
    // --- hermes
    /// Mirrorform (src/mirror.rs)
    pub mirror: bool,
    // --- blocks (src/blocks.rs)
    /// something asks what happened this turn, or for cards that go to a graveyard
    pub past: bool,
    /// `evade` / `damage` / `growth` and `token_times` / `lend` and the other gifts to spells / a trigger in the command zone or for "becomes tapped"
    pub slips: bool,
    pub harms: bool,
    pub grows: bool,
    pub loans: bool,
    pub eminent: bool,
    pub taps: bool,
    pub expends: bool,
    /// a filter asks for a number that varies / something is in another shape
    pub varies: bool,
    /// (src/bloom.rs) one of its rules that has to be looked for / mana from Treasures / offspring for others / damage is counted by who dealt it / `nexus`
    pub bloom: bool,
    pub golds: bool,
    pub kids: bool,
    pub wounds: bool,
    pub nexus: bool,
    /// tokens bring other tokens
    pub others: bool,
    // --- axonil
    /// one of the rules of src/axonil.rs that has to be looked for
    pub burn: bool,
    /// something asks for modified creatures (`modify`)
    pub modified: bool,
    // --- sets (something asks which cards were moved: also for what a cost sacrifices)
    pub sets: bool,
    // --- moves (an ability chooses its target before it is paid for: `Game::before`)
    pub moves: bool,
    // --- tally (something asks which counters a permanent had, or abilities cost less)
    pub tally: bool,
    /// (something gives others a mana ability)
    pub lends: bool,
    // --- events (one of the rules of src/events.rs that has to be looked for / something asks for damage as it is dealt all at once / for a state)
    pub events: bool,
    pub blows: bool,
    pub states: bool,
    // --- lasting (one of the rules of src/lasting.rs that has to be looked for)
    pub lasting: bool,
    // --- permits (one of the rules of src/permits.rs that has to be looked for: none yet)
    pub permits: bool,
    // --- xyris and ivy
    /// one of the rules of src/ivy.rs
    pub ivy: bool,
    // --- staples
    /// one of the rules of src/staples.rs / something gives lands other types
    pub staples: bool,
    pub soils: bool,
    /// something gives lands a basic land type, and something is as big (or as good) as there are lands of one: `Game::refresh` looks twice
    pub sows: bool,
    pub reaps: bool,
    /// something watches or changes how players lose life / draw cards / create tokens / search / tap permanents for mana; cards that leave a graveyard; one of
    /// the other rules of src/staples.rs
    pub bleeds: bool,
    pub draws: bool,
    pub mints: bool,
    pub seeks: bool,
    pub pours: bool,
    pub exhumes: bool,
    pub watches: bool,
    /// the last part of src/staples.rs: the stack, combat, equipment and copies / permanents are lands besides
    pub arms: bool,
    pub grounds: bool,
    // --- named
    /// some rule of src/named.rs / something triggers when a permanent becomes untapped / when counters are put somewhere
    pub named: bool,
    /// there are world enchantments
    pub worlds: bool,
    /// some Equipment has a `prize`
    pub prized: bool,
    pub wakes: bool,
    pub puts: bool,
    /// cards played from the graveyard or the library, dredge, Auras that bring creatures back and the like
    pub zones: bool,
    /// one of the rules of commanders with rules of their own / something asks about cards that come from a library
    pub leaders: bool,
    pub mills: bool,
    // --- late (one of the rules of src/late.rs that has to be looked for)
    pub late: bool,
    /// it asks who dealt damage to what this turn, who blocks whom, or who crewed a Vehicle
    pub jots: bool,
    /// some trigger is on an event of src/late.rs
    pub tells: bool,
    /// some trigger works from the graveyard and has a condition
    pub buried: bool,
}
impl std::ops::BitOrAssign for Any {
    fn bitor_assign(&mut self, o: Any) {
        self.rare |= o.rare;
        self.rush |= o.rush;
        self.double |= o.double;
        self.totem |= o.totem;
        self.hits |= o.hits;
        self.law |= o.law;
        self.wear |= o.wear;
        self.voltron |= o.voltron;
        self.toxic |= o.toxic;
        self.limits |= o.limits;
        self.combat_times |= o.combat_times;
        self.stay |= o.stay;
        self.rod |= o.rod;
        self.lend |= o.lend;
        self.notes |= o.notes;
        self.sly |= o.sly;
        self.land_mana |= o.land_mana;
        self.shigeki |= o.shigeki;
        self.short |= o.short;
        self.fee |= o.fee;
        self.extra |= o.extra;
        self.alena |= o.alena;
        // --- xyris
        self.solo |= o.solo;
        self.draw_twice |= o.draw_twice;
        self.takes_aim |= o.takes_aim;
        self.feast |= o.feast;
        self.forests |= o.forests;
        self.aims |= o.aims;
        self.mock |= o.mock;
        self.vex |= o.vex;
        self.guile |= o.guile;
        // --- irenicus
        self.gifts |= o.gifts;
        // --- kastral
        self.birds |= o.birds;
        // --- vren
        self.vren |= o.vren;
        self.ring |= o.ring;
        // --- sephiroth
        self.cells |= o.cells;
        // --- hermes
        self.mirror |= o.mirror;
        // --- blocks
        self.past |= o.past;
        self.slips |= o.slips;
        self.harms |= o.harms;
        self.grows |= o.grows;
        self.loans |= o.loans;
        self.eminent |= o.eminent;
        self.taps |= o.taps;
        self.expends |= o.expends;
        self.varies |= o.varies;
        self.bloom |= o.bloom;
        self.golds |= o.golds;
        self.kids |= o.kids;
        self.wounds |= o.wounds;
        self.nexus |= o.nexus;
        self.others |= o.others;
        // --- axonil
        self.burn |= o.burn;
        self.modified |= o.modified;
        self.sets |= o.sets;
        self.moves |= o.moves;
        self.tally |= o.tally;
        self.lends |= o.lends;
        self.events |= o.events;
        self.blows |= o.blows;
        self.states |= o.states;
        self.lasting |= o.lasting;
        self.permits |= o.permits;
        // --- xyris and ivy
        self.ivy |= o.ivy;
        // --- staples
        self.staples |= o.staples;
        self.soils |= o.soils;
        self.sows |= o.sows;
        self.reaps |= o.reaps;
        self.bleeds |= o.bleeds;
        self.draws |= o.draws;
        self.mints |= o.mints;
        self.seeks |= o.seeks;
        self.pours |= o.pours;
        self.exhumes |= o.exhumes;
        self.watches |= o.watches;
        self.zones |= o.zones;
        self.arms |= o.arms;
        self.grounds |= o.grounds;
        // --- named
        self.named |= o.named;
        self.worlds |= o.worlds;
        self.prized |= o.prized;
        self.wakes |= o.wakes;
        self.puts |= o.puts;
        self.leaders |= o.leaders;
        self.mills |= o.mills;
        // --- late
        self.late |= o.late;
        self.jots |= o.jots;
        self.tells |= o.tells;
        self.buried |= o.buried;
    }
}
// --- names4
impl std::ops::BitOr for Any { type Output = Any; fn bitor(mut self, o: Any) -> Any { self |= o; self } }
impl Any {
    /// Each of these by itself, by its name in this struct (`rare` counts bit by bit).
    pub fn each(&self) -> impl Iterator<Item = (&'static str, Any)> + '_ {
        let words = format!("{self:?}");
        let names: Vec<String> = words.trim_start_matches("Any {").trim_end_matches('}').split(", ").filter_map(|w| w.trim().strip_suffix(": true").map(String::from)).collect();
        let none = Any::default();
        let rare = (0..32).filter(|k| self.rare >> k & 1 == 1).map(move |k| ("rare", Any { rare: 1 << k, ..none })).collect::<Vec<_>>();
        rare.into_iter().chain(names.into_iter().filter_map(Any::by_name))
    }
    pub fn by_name(n: String) -> Option<(&'static str, Any)> {
        let mut a = Any::default();
        macro_rules! set { ($($f:ident)*) => { match &n[..] { $(stringify!($f) => { a.$f = true; stringify!($f) })* _ => return None } } }
        let n = set!(rush double totem hits law wear voltron toxic limits combat_times stay rod lend notes sly land_mana shigeki short fee extra alena solo draw_twice takes_aim feast forests aims mock vex guile gifts birds vren ring cells mirror past slips harms grows loans eminent taps expends varies bloom golds kids wounds nexus others burn modified sets moves tally lends events blows states lasting permits ivy staples soils sows reaps bleeds draws mints seeks pours exhumes watches arms grounds named worlds prized wakes puts zones leaders mills late jots tells buried);
        Some((n, a))
    }
}
impl Any {
    /// (some token is replaced by others, not only doubled)
    pub fn bloom_tokens(&self) -> bool { self.others }
    pub fn of(c: &Card) -> Any {
        let said = words(&c.r);
        // --- named
        let wear = /* --- named5 */ c.r.umbras || c.r.prot_all.is_some() || c.r.equip.as_ref().is_some_and(|e| e.guards != 0 || e.alien || e.prot_choice || e.umbra || e.pariah || e.fresh_kw.0 != 0 || e.gild || e.artifact || e.land || e.ward.is_some() || e.needs_aura || e.tough_if_vigilant || e.yours || e.harm)
            || c.r.trig.iter().any(|t| t.fx.iter().any(|f| matches!(f, Fx::TakesDamage))) || c.r.spell.iter().any(|f| matches!(f, Fx::Shelter { .. }));
        Any {
            rare: rare(&c.r), rush: c.r.rush, double: c.r.double_damage, totem: c.r.totem, hits: matches!(c.r.other, Some(Other { cond: Some(Cond::HitWith(_)), .. })) || c.r.trig.iter().any(|t| matches!(t.cond, Some(Cond::HitWith(_)))),
            law: c.r.laws.0 != 0, wear, voltron: c.r.voltron, toxic: c.r.toxic > 0 || c.r.lend_toxic.is_some(),
            limits: /* --- names4 */ every(&c.r).into_iter().any(|f| matches!(f, Fx::Truce { .. } | /* --- named5 */ Fx::RollOff | Fx::Heading)) || c.r.no_solo || c.r.arbiter || c.r.tolls || c.r.once_each || c.r.emissary || c.walls_off || c.roams || c.r.one_fighter || c.r.goads || gives(c) || c.r.suit || c.r.crawl > 0 || c.r.crawl_if.is_some() || (c.kw | c.r.equip.as_ref().map_or(0, |q| q.kw.0)) & (NOT_ITS_OWNER | ALONE) != 0,
            combat_times: c.r.twice_combat || c.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Aim { fx, .. }) if matches!(fx.first(), Some(Fx::TripleHits)))),
            stay: c.r.one_untap || c.r.heavy_stay.is_some() || c.r.one_land, rod: c.r.null_rod, lend: c.r.lend_any.is_some(), notes: c.notes(), sly: c.r.equip.as_ref().is_some_and(|q| q.sly.is_some()),
            land_mana: c.r.keeper || c.r.land_mana > 0,
            shigeki: c.r.free_commander || c.r.activation_haste || c.r.shield || c.r.own_turn_spells || c.r.no_attack.is_some() || c.r.cumulative.is_some() || /* --- names4 */ c.r.level_grant.is_some() || every(&c.r).into_iter().any(|f| matches!(f, Fx::Owe { .. })),
            short: c.r.short_library, fee: c.r.mana.iter().any(|a| a.fee > 0), extra: c.r.tap_extra.is_some(),
            alena: c.r.tap_bonus.is_some() || c.r.opp_double || c.r.shields > 0 || c.shielding || c.r.strike_bonus || c.r.ram || c.r.vigor || c.r.foe || c.kw & LURES != 0 || /* late */ lures(c)
                || c.r.trig.iter().any(|t| t.on == Ev::ManaSpent || matches!(t.fx.first(), Some(Fx::AttackingTop { .. } | Fx::Follow | Fx::WakeCombat))),
            // --- xyris
            solo: c.r.copies_solo, draw_twice: c.r.draw_twice, takes_aim: c.r.takes_aim.is_some(), feast: c.r.feeds != 0, forests: c.r.stat.iter().any(|s| s.sub == "Forest"),
            aims: c.r.trig.iter().any(|t| t.on == Ev::Crime || matches!(t.fx.first(), Some(Fx::Seize))),
            mock: c.r.mock, vex: c.r.vex.is_some(),
            guile: c.r.pierce || c.r.cast_tapped || c.r.time_sac.is_some() || c.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Pierce))),
            // --- irenicus
            gifts: gifts(c),
            // --- kastral
            birds: /* named5 */ c.r.min_three || c.r.aim_tax.is_some() || c.r.far_tax > 0 || c.r.snatch.is_some() || c.r.moat || c.r.seal || c.r.outrider
                || c.r.spell.iter().chain(c.r.act.iter().flat_map(|a| &a.fx)).any(|f| matches!(f, Fx::Calm | Fx::Perch)),
            // --- vren
            ring: every(&c.r).into_iter().any(|f| matches!(f, Fx::Tempt { .. })) || /* named5 */ c.r.trig.iter().any(|t| t.on == Ev::Tempted && t.cond.is_some()),
            vren: c.r.voids_own || c.r.devours || c.r.exile_theirs || c.r.hunts || c.r.void || c.r.strips || c.r.rods_theirs || c.r.opening || c.r.flash_end || c.r.disturb.is_some() || c.r.ninjutsu || c.r.ninjas.is_some() || c.r.number > 0 || c.r.delays > 0 || c.r.or_hand
                || c.r.trig.iter().map(|t| &t.fx).chain(c.r.act.iter().map(|a| &a.fx)).any(|x| matches!(x.first(), Some(Fx::Strip { .. } | Fx::WakeArtifact | Fx::Silence))),
            // --- sephiroth
            cells: cells(c),
            // --- hermes
            mirror: matches!(c.r.spell.first(), Some(Fx::Aim { fx, .. }) if matches!(fx[..], [Fx::AllBecome])),
            // --- blocks
            past: c.asks.0, varies: c.asks.1 || /* named5 */ c.r.no_edict, slips: !c.r.evade.is_empty(), harms: !c.r.damage.is_empty() || c.r.emissary, grows: /* named5 */ c.r.first_twin || c.r.first_worn || !c.r.growth.is_empty() || !c.r.mints.is_empty() || c.r.token_times > 1 || c.r.token_with.is_some() || c.r.token_trio || !c.r.swaps.is_empty(),
            bloom: c.blooms, golds: c.golden, kids: c.r.lend_kid.is_some(), wounds: c.r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::WoundDraw))), nexus: c.r.nexus, others: c.r.token_with.is_some() || c.r.token_trio || !c.r.swaps.is_empty(),
            loans: /* named5 */ every(&c.r).into_iter().any(|f| matches!(f, Fx::Cocoon { .. })) || c.r.sages || !c.r.lend.is_empty() || c.r.lend_kept.is_some() || c.r.lend_convoke.is_some() || c.r.lend_improvise.is_some(), eminent: c.r.trig.iter().any(|t| t.zone == Zone::Command) || c.r.less_home,
            taps: c.r.trig.iter().any(|t| matches!(t.on, Ev::Tapped | Ev::AnyTapped | Ev::TapBy)), expends: c.r.trig.iter().any(|t| t.on == Ev::Expend),
            // --- axonil
            burn: burns(c), modified: c.r.asks_modified,
            // --- sets
            sets: c.asks_moved,
            // --- moves
            moves: c.looks_back,
            // --- tally
            tally: c.tallies || /* named5 */ c.r.first_act_less.is_some(),
            lends: c.r.lend_mana.is_some(),
            // --- events
            events: eventful(c), blows: c.r.trig.iter().any(|t| matches!(t.on, Ev::Deals | Ev::Struck | Ev::HurtOnce | Ev::HitAll)), states: c.r.trig.iter().any(|t| t.on == Ev::State),
            // --- named
            named: named_by(c, &said) || /* named5: an emblem */ c.token && c.r.untap_others.is_some(), prized: c.r.equip.as_ref().is_some_and(|q| q.prize > 0.0), worlds: c.world, wakes: c.r.trig.iter().any(|t| t.on == Ev::Woke), puts: c.r.trig.iter().any(|t| t.on == Ev::Puts),
            // --- lasting
            lasting: every(&c.r).into_iter().any(|f| matches!(f, Fx::Rule { .. } | Fx::Brand { .. } | Fx::Grant { .. } | Fx::Emblem { .. } | Fx::Prepare { .. } | Fx::CastCopy { .. } | Fx::CopyAs { .. } | /* --- names4 */ Fx::Nemesis | Fx::Slice { .. } | Fx::Mimic { .. } | Fx::CourtCopy { .. } | Fx::CastCopyX { .. } | Fx::Encode { .. })) || c.r.prepared,
            // --- permits
            permits: false,
            // --- xyris and ivy
            ivy: ivy(c),
            // --- staples
            staples: staples(c), soils: soils(c), sows: c.sows, reaps: c.reaps,
            bleeds: c.r.lose_times > 1 || c.r.trig.iter().any(|t| t.on == Ev::LostLife), draws: c.r.draw_times > 1 || c.r.wins_empty || c.r.draw_cap, mints: !c.r.mints.is_empty(),
            seeks: c.r.agent || c.r.no_search || c.r.trig.iter().any(|t| t.on == Ev::Searched), pours: c.r.tap_more.is_some() || c.r.tap_times.is_some() || c.r.tap_all.is_some() || c.r.spell.iter().any(|f| matches!(f, Fx::Tide | Fx::Muck)),
            exhumes: c.r.trig.iter().any(|t| matches!(t.on, Ev::CardsLeft | Ev::CardLeft)), watches: watches(c) || /* late */ c.r.riots || c.r.unleash, zones: zones(c), leaders: leaders(c), mills: mills(c), arms: arms(c), grounds: c.r.stat.iter().any(|s| s.types.contains("land")),
            // --- late
            late: late(c), jots: ["WoundedBy", "CrewedSrc", "BlocksSrc", "BlocksIt", "BlockedBySrc", "Unblocked", "Unblocking"].iter().any(|x| said.contains(x)), tells: c.r.mischief || c.r.trig.iter().any(|t| tells(t.on)), buried: c.r.trig.iter().any(|t| t.zone == Zone::Graveyard && t.cond.is_some() && t.on != Ev::Upkeep && t.on != Ev::End),
        }
    }
}
// --- late
/// Some rule of it is in src/late.rs and has to be looked for.
fn late(c: &Card) -> bool {
    let r = &c.r;
    r.first_aim.is_some() || r.haze || r.hue_less.is_some() || r.thrift.as_ref().is_some_and(|t| t.cycles.is_some()) || r.equip.as_ref().is_some_and(|q| q.less.is_some()) || r.hex_from.is_some() || !r.prot_lend.is_empty() || !r.less_first.is_empty() || r.sure_hits || r.no_max_all || r.saddle || suns(r) || c.legendary && r.sneak.is_some() && !r.ninjutsu
}
/// It asks what was cast last turn, or whether it is day.
fn suns(r: &Rules) -> bool { r.bound.is_some() || r.dawn || r.trig.iter().any(|t| t.on == Ev::Sky || matches!(t.cond, Some(Cond::QuietTurn | Cond::BusyTurn))) || every(r).into_iter().any(|f| matches!(f, Fx::Sky { .. })) }
/// It makes something that must be blocked.
fn lures(c: &Card) -> bool {
    c.r.stat.iter().any(|s| s.kw.0 & LURES != 0) || c.r.equip.as_ref().is_some_and(|q| q.kw.0 & LURES != 0) || every(&c.r).into_iter().any(|f| matches!(f, Fx::Pump { kw, .. } if kw.0 & LURES != 0))
}
fn tells(e: Ev) -> bool {
    matches!(e, Ev::Foreseen | Ev::Slips | Ev::CombatEnd | Ev::Touched | Ev::Cycled | Ev::Scried | Ev::Surveiled | Ev::Spread | Ev::Explored | Ev::Swollen | Ev::Transformed | Ev::Unmasked | Ev::Sky | Ev::Gone | Ev::TapBy)
}
// --- named
/// Some rule of it is in src/named.rs and has to be looked for.
fn named(c: &Card) -> bool { named_by(c, &words(&c.r)) }
/// (`words`: what `words` makes of its rules)
fn named_by(c: &Card, words: &str) -> bool {
    let r = &c.r;
    // --- names4
    let four = |f: &Fx| matches!(f, Fx::Truce { .. } | Fx::KindShield { .. } | Fx::Stutter { .. } | Fx::Unspell | Fx::Amulet | Fx::Nemesis | Fx::Voyage { .. } | Fx::LandCombat | Fx::Vanguard | Fx::Stray | Fx::Poach { .. } | Fx::Handy | Fx::Blooded | Fx::Initiative | Fx::Venture { .. } | Fx::Slice { .. } | Fx::AfterCombat | Fx::Second);
    if r.embalmed || words.contains("Unstruck") || words.contains("Dungeons(") || r.siege.is_some() || r.rams.is_some() || r.sages || r.ninjas.is_some() || r.keeps_tokens || r.loyal_fast || r.echoes_foes || r.tucks || !r.rooms.is_empty() || r.act.iter().any(|a| a.bends || a.unlike > 0) || r.price.as_ref().is_some_and(|a| a.behold.is_some()) || r.mana.iter().any(|a| a.pure)
        || r.trig.iter().any(|t| matches!(t.on, Ev::Ninja | Ev::Completed) || matches!(t.on, Ev::Enter | Ev::EnterSelf | Ev::Cast) && format!("{t:?}").contains("whence: Some"))
        || r.mayhem.is_some()
        // (one that copies permanent spells: `seers`)
        || r.spell.iter().any(|f| matches!(f, Fx::CopySpell { f: Some(f), .. } if r.flashback.is_some() || f.0.iter().any(|x| x.not_types & (INSTANT | SORCERY) != 0 || x.types & PERMANENT != 0)))
        // (named3: a creature that counters abilities; a counterspell that asks where the spell comes from; an emblem that lets cards be played from the graveyard)
        || r.quash && c.types & CREATURE != 0 || r.spell.iter().any(|f| matches!(f, Fx::Counter { f, .. } if f.0.iter().any(|x| x.more.as_ref().is_some_and(|m| m.elsewhere)))) || c.types == 0 && (!r.permits.is_empty() || !r.instead.is_empty()) { return true }
    // --- named5
    if fifth(r, words) { return true }
    if r.no_gain_me || !r.pool_stays.is_empty() || r.pool_reddens || r.cheap_beasts > 0 || r.one_land || r.counter_toll || r.balances || r.stutters || r.lend_toxic.is_some() || r.lend_rebound || r.no_wake || r.kindles || r.offer.as_ref().is_some_and(|o| o.life) || r.leyline
        || r.mana.iter().any(|a| a.roots || a.c == "kept") || r.trig.iter().any(|t| t.on == Ev::Foreseen) || every(r).into_iter().any(four) { return true }
    let own = |f: &Fx| matches!(f, Fx::Rampage | Fx::ForCame { .. } | Fx::RaiseSunk { .. } | Fx::Quiet { .. } | Fx::LastTurn
        | Fx::Convoked { .. } | Fx::Gate | Fx::Brisk { .. } | Fx::Nab | Fx::Airbend | Fx::Chant | Fx::Guarded { .. } | Fx::Gild | Fx::Blitzed { .. } | Fx::Acres
        | Fx::Vault | Fx::AddFor { .. } | Fx::NextGrown { .. } | Fx::VeilMore | Fx::Elk { .. } | Fx::StripAll { .. } | Fx::Glimpse { .. } | Fx::EndAgain | Fx::Marshal | Fx::Boneyard | Fx::Meld { .. } | Fx::LikeCard { .. } | Fx::LikeIt | Fx::GraveTurn | Fx::Compel | Fx::WalkOut | Fx::Liken { .. } | Fx::Vouch
        // --- named3
        | Fx::Pry | Fx::Betrayal | Fx::Will | Fx::HitMark | Fx::Collect { .. } | Fx::AirbendMany { .. } | Fx::Destiny | Fx::PreventNext { .. } | Fx::Comeuppance | Fx::CastOld | Fx::Reflect { .. } | Fx::BlockingToken { .. } | Fx::LateCombat | Fx::EndTurn | Fx::Muzzle { .. } | Fx::TopFree | Fx::Scar { .. }
        | Fx::Lasts { .. } | Fx::NextCopies { .. } | Fx::AirbendOne { .. } | Fx::AllLive | Fx::CallOver | Fx::Unlock { .. } | Fx::Cellar);

    // --- named3
    r.floods || r.permits.iter().any(|k| k.gone) || r.one_block || r.crawl_if.is_some() || r.raw_own || r.no_search || r.exposes || r.lapses || r.less_ninja > 0 || r.less_unlock > 0 || r.winter || r.land_cap || r.give_flash_if.is_some() || r.enter_sub.is_some() || r.one_nonartifact || r.from_home.is_some() || r.leads_tokens > 0 || r.twobrid.is_some() || r.sent || r.act.iter().any(|a| a.anyone) || r.mana.iter().any(|a| a.c == "gates") || r.lets_with.is_some() || r.draw_two_if.is_some() || r.grudge || r.cleave
        || r.stat.iter().any(|s| s.base_num.is_some()) || ["PlayedLand", "stung: true", "singular: true", "sunk: true"].iter().any(|w| words.contains(w))
    ||
    // --- names3
    r.totem_theirs || r.emissary || r.arms_bonus.is_some() || r.loyal_twice || r.loyal_any || r.less_equip.is_some() || r.flips || r.returns || r.gy_price.is_some() || r.flourish || r.grave_land.is_some() || r.madness.is_some() || r.ward_bend || r.stokes || r.stashes || r.half_copies || r.trig.iter().any(|t| t.sum)
        || r.equip.as_ref().is_some_and(|q| q.kind.is_some() || q.per_hue) || r.besides.as_ref().is_some_and(|b| !b.also.is_empty() || b.noble || b.mech) || words.contains("BeastMana") || words.contains("UsedLoyalty") || r.other.as_ref().is_some_and(|k| k.home) || r.act.iter().any(|a| a.untap || a.untap_f.is_some()) || r.trig.iter().any(|t| t.on == Ev::Averted)
        || ["borrowed: true", "akin: true", "imprinted: true", "unplayed: true", "this_cast: true"].iter().any(|w| words.contains(w)) || format!("{:?}", r.lend).contains("loyalty")
    ||
    // --- names2
    r.mill_times > 0 || r.raw || r.sure_all || r.flashes || r.denies.is_some() || r.base_tough.is_some() || r.lattice || r.attack_toll > 0 || r.floor || r.typed || r.once_each || r.binds || r.vital || r.less_plot > 0 || r.copy_src.is_some() || r.room.is_some()
        || r.bans.iter().any(|b| b.all) || r.offer.as_ref().is_some_and(|o| o.once) || r.permits.iter().any(|k| k.only_lands.is_some()) || ["Stormed", "OppGyTypes", "OppExcess"].iter().any(|w| words.contains(w)) || r.trig.iter().any(|t| matches!(t.on, Ev::Opened | Ev::Smitten)) || r.equip.as_ref().is_some_and(|q| q.wards.is_some()) || r.act.iter().any(|a| a.unattach)
    ||
    r.thaw != 0.0 || r.no_free_all || r.hand_less > 0 || !r.less_also.is_empty() || r.mill_more > 0 || r.bloom_twice || r.apes.is_some() || r.prot_all.is_some() || !r.dyes.is_empty() || r.keeps_many || r.twins_bonus.is_some()
        || r.besides.as_ref().is_some_and(|b| b.frail) || r.trig.iter().any(|t| matches!(t.on, Ev::Woke | Ev::Foils)) || words.contains("Came(") || r.counter_modes > 0 || !r.tints.is_empty() || r.wards_acts || r.stings.is_some() || r.commandeers || r.devours || r.marches.is_some() || r.blocks_more.is_some() || r.sheathed || r.trig.iter().any(|t| t.on == Ev::Puts) || r.echo_acts.is_some() || r.copies_acts || r.more_copies || r.foils.is_some() || r.less_hues.is_some() || r.defiles.is_some() || r.reddens.is_some() || r.guildpact || !r.hybrids.is_empty() || r.compleated || r.soulbond
        || r.other.as_ref().is_some_and(|k| k.blitz) || r.engines || r.tills.is_some() || r.equip_fast || ["Speed", "Equips", "ExileMv"].iter().any(|w| words.contains(w)) || words.replace("ManaSpent", "").contains("Spent") || r.mana_too || every(r).into_iter().any(own)
}
// --- named5
/// Some rule of it is in src/named5.rs and has to be looked for.
fn fifth(r: &Rules, words: &str) -> bool {
    let own = |f: &Fx| matches!(f, Fx::WalkIt | Fx::NextGuise | Fx::RollSome { .. } | Fx::RollOff | Fx::Suspect { .. } | Fx::Unspoken | Fx::HoldDown | Fx::NextFlash { .. } | Fx::NextConvoke | Fx::NextFree { .. } | Fx::TurnLess { .. } | Fx::Untouched | Fx::Plunderers | Fx::LetOne { .. } | Fx::Silver | Fx::SilverBack | Fx::Dust | Fx::GrowsByDamage | Fx::HitExiled
        | Fx::Mirrored { .. } | Fx::Relegate { .. } | Fx::Heading | Fx::Warcraft | Fx::Deadly | Fx::HasteSpell | Fx::Plume | Fx::LichCall | Fx::OnceAgain { .. } | Fx::Theorize | Fx::Wraith | Fx::Empower { .. } | Fx::Supernova);
    r.kept_play.is_some() || r.first_twin || r.first_worn || r.tolls || r.shushes.is_some() || r.annals || r.first_equip || !r.twobrids.is_empty() || r.bites.is_some() || r.loyal_self || r.trig.iter().any(|t| t.on == Ev::EnterSelf && matches!(t.cond, Some(Cond::FromGraveyard))) || words.contains("Freerunning") || r.offering || r.uncopied || r.trig.iter().any(|t| t.zone == Zone::Graveyard && t.on == Ev::AttackWith) || r.permits.iter().any(|k| k.forage) || r.besides.as_ref().is_some_and(|b| b.asleep) || every(r).into_iter().any(own) || r.casts_as.is_some() || r.one_kind || r.umbras || r.fixed_life || r.extra_die || r.floor_if.is_some() || r.enter_shape.is_some() || r.sac_in.is_some() || r.min_three || r.no_pay.is_some() || r.no_edict || r.loyal_plus != 0 || r.surveil_more > 0
        || r.bares_hands || r.lend_mana.is_some() && says(words, "has_x") || r.act.iter().any(|a| a.fx.iter().any(|f| matches!(f, Fx::CopySpell { f: Some(f), .. } if f.0.iter().any(|x| x.types & PERMANENT != 0))))
        || r.retraces || r.crew_to.is_some() || r.dice_counters > 0 || r.lend_mana_if.is_some() || r.first_act_less.is_some() || r.arbiter || r.keeps_off || r.no_solo || r.leads_grow || r.equips_less > 0 || r.mischief || r.voids_own || r.shares_less || r.stays_loyal || r.trig.iter().any(|t| matches!(t.on, Ev::Overspill | Ev::AnyMain))
        || ["Suspected", "Milled", "OppsStruck", "GrownTurn", "GoldPaid", "SnowPaid", "WokeTurn", "FirstTap", "UntapStep", "MarkedGy", "Hits"].iter().any(|w| says(words, w))
}
/// (`words`) This word is there as a whole, not as the end of another ("Hits" in "TripleHits").
fn says(words: &str, w: &str) -> bool { words.match_indices(w).any(|(i, _)| !words[..i].ends_with(|c: char| c.is_alphanumeric()) && !words[i + w.len()..].starts_with(|c: char| c.is_alphanumeric())) }
// --- events
/// Some rule of it is in src/events.rs.
fn eventful(c: &Card) -> bool {
    let r = &c.r;
    /* named5 */ c.mills || r.first_act_less.is_some() || !r.arrivals.is_empty() || r.no_gain_opps || r.many.is_some() || !r.dues.is_empty() || r.tap_times.is_some() || r.tap_all.is_some() || r.trig.iter().any(|t| matches!(t.on, Ev::Stopped | Ev::Sunk | Ev::Activates | Ev::State | Ev::TapsForMana | Ev::Deals | Ev::Struck | Ev::HurtOnce | Ev::HitAll) || t.on == Ev::Discards && t.batch) || !r.falls.is_empty() || !r.instead.is_empty() || r.shuns.is_some() || r.damage.iter().any(|h| !h.fx.is_empty()) || r.growth.iter().any(|g| g.wide || g.by != "" || g.half || g.who != "") || r.mints.iter().any(|m| m.swap.is_some())
        || r.modes > 0 && (/* named5 */ r.permits.iter().any(|k| k.cond.is_some()) || r.stat.iter().any(|s| s.cond.is_some()) || r.twice.iter().any(|t| t.cond.is_some()) || r.growth.iter().any(|g| g.cond.is_some()) || r.damage.iter().any(|h| h.cond.is_some()))
}
// --- staples
/// Some rule of it is in src/staples.rs.
fn staples(c: &Card) -> bool {
    let r = &c.r;
    let own = |f: &Fx| matches!(f, Fx::Tax { .. } | Fx::Haven | Fx::Fade | Fx::Steady | Fx::HexYou | Fx::Forbid { .. } | Fx::NextSure { .. } | Fx::Etch { .. } | Fx::Siphon | Fx::OnTop | Fx::Chant | /* --- names4 */ Fx::Airbend | Fx::AirbendOne { .. } | Fx::Seal | Fx::StealCast);
    let counters = r.spell.iter().any(|f| matches!(f, Fx::Counter { .. }));
    c.odd || /* --- named5 */ r.arbiter || every(r).into_iter().any(|f| matches!(f, Fx::Unspoken)) || r.foils.is_some() || /* --- named3 */ r.one_nonartifact || r.land_cap || arms(c) || !r.bans.is_empty() || r.guard || r.banishes || r.no_free || r.no_free_all || r.pitch_in.is_some() || r.luck || r.taps_for.is_some() || r.lend_any_if.is_some() || soils(c)
        || r.trig.iter().any(|t| t.on == Ev::TapMana) || matches!(r.other, Some(Other { cond: Some(Cond::ACommander), .. })) || counters && r.spell.iter().any(|f| matches!(f, Fx::Owe { .. }))
        || every(r).into_iter().any(own)
}
/// One of the rules of src/staples.rs that has to be looked for. (Ojer Axonil's return goes by `any.burn`: he alone doesn't change what a table does, see `widen`.)
fn watches(c: &Card) -> bool {
    let r = &c.r;
    r.agent || r.emissary || r.lands_ready || r.no_extra || r.riot.is_some() || r.less_type > 0 || r.sure_f.is_some() || r.coats || r.ward_blight > 0 || r.ward_if.is_some() || !r.springs.is_empty() || r.fed.is_some()
        || r.growth.iter().any(|g| g.all) || r.trig.iter().any(|t| matches!(t.on, Ev::Pinged)) || every(r).into_iter().any(|f| matches!(f, Fx::Earthbend { .. } | Fx::Harvest { .. } | Fx::AddMix { .. }) || matches!(f, Fx::Reborn { .. } | Fx::Arise { .. }) && !r.amplify)
}
/// The same for what is played from the library and the graveyard.
fn zones(c: &Card) -> bool {
    let r = &c.r;
    let own = |f: &Fx| matches!(f, Fx::Chant | Fx::Will | Fx::Muzzle { .. } | Fx::Haunt { .. } | Fx::TwoMore | Fx::Devout | Fx::Lay | Fx::ExileTossed | Fx::Seal | Fx::LookOver { .. } | Fx::OpenGrave { .. } | Fx::Boundless | Fx::Harness | Fx::CastEngraved | Fx::TaintedPact | Fx::Consult | Fx::Approach | Fx::TopOff
        | Fx::Refresh | Fx::BuryMany { .. } | Fx::OnceMay { .. } | Fx::RaiseSome { .. } | Fx::LivingDeath);
    !r.permits.is_empty() || r.mayhem.is_some() && c.types & LAND != 0 || r.dredge > 0 || r.dredge_lands > 0 || r.no_draw_step || r.ghost || r.seventh || r.harmonize.is_some() || r.equip.as_ref().is_some_and(|q| q.grave) || r.act.iter().any(|a| a.discard_hand)
        || every(r).into_iter().any(own)
}
/// The stack, combat, equipment and copies.
fn arms(c: &Card) -> bool {
    let r = &c.r;
    let own = |f: &Fx| matches!(f, Fx::Gather | Fx::Decant | Fx::EchoGrave | Fx::Maze | Fx::Inkshield { .. } | Fx::Ripples | Fx::Trickery | Fx::Revert | Fx::Repel | Fx::NextImprovise | Fx::Reaim | Fx::Sprout { .. });
    r.attack_tax_by.is_some() || r.spellbound || r.besides.is_some() || r.equip_free.is_some() || r.walls_walk.is_some() || r.aim_life > 0 || r.taps_color.is_some() || r.barren
        || r.equip.as_ref().is_some_and(|q| q.leader.is_some() || q.alien || q.loses.0 != 0 || q.bestow) || r.mana.iter().any(|a| a.wanes || a.only.as_ref().is_some_and(|f| f.0.iter().any(|f| f.more.as_ref().is_some_and(|m| m.hued))))
        || r.act.iter().any(|a| a.hued || a.fx.iter().any(|f| matches!(f, Fx::MoreCombats { .. }))) || r.spell.iter().any(|f| matches!(f, Fx::Shelter { .. })) || every(r).into_iter().any(own)
}
/// Commanders with rules of their own.
fn leaders(c: &Card) -> bool {
    let r = &c.r;
    let own = |f: &Fx| matches!(f, Fx::SecondLife { .. } | Fx::Shun { .. } | Fx::Dice | Fx::Rad { .. } | Fx::MoveOne | Fx::DiscardTypes | Fx::Fire { .. } | Fx::Exhume { .. } | Fx::Salvage { .. } | Fx::CopyCard { .. }) || matches!(f, Fx::Put { kind: Counted("decayed"), .. });
    let copies = |f: &Fx| matches!(f, Fx::CopyCast);
    r.mayhem.is_some() || r.pips || r.home_ninja || r.offer.is_some() || r.ward_sac.is_some() || r.crews > 0 || r.pair_mana.is_some() || r.one_free.is_some() || r.mayhem.is_some() || r.permits.iter().any(|k| k.tossed)
        || c.kw & DECAYED != 0 || c.token && r.trig.iter().any(|t| matches!(t.on, Ev::LostLife | Ev::ManaSpent)) || r.trig.iter().any(|t| matches!(t.on, Ev::Rolled | Ev::Tempted | Ev::ChapterDone | Ev::Bent) || t.fx.iter().any(copies) || matches!(t.cond, Some(Cond::LoneAttacker))) || r.act.iter().any(|a| a.sac_f.is_some()) && r.lend.iter().any(|l| l.act.iter().any(|a| a.to_string().contains("\"sac\":true")))
        || c.token && r.trig.iter().any(|t| t.on == Ev::Die) && c.types & PERMANENT == ENCHANTMENT || every(r).into_iter().any(own)
}
fn mills(c: &Card) -> bool { c.r.trig.iter().any(|t| matches!(t.on, Ev::Milled | Ev::Sunk)) || every(&c.r).into_iter().any(|f| matches!(f, Fx::Salvage { .. })) || /* named5 */ c.mills }
/// It gives lands a basic land type (Island and Forest had their rules before).
fn soils(c: &Card) -> bool {
    /* --- named5 */ every(&c.r).into_iter().any(|f| matches!(f, Fx::Shape { sub, .. } if ["Plains", "Swamp", "Mountain"].contains(&sub.as_str()))) || c.r.reddens.is_some() || c.r.guildpact || c.r.stat.iter().any(|s| ["Plains", "Swamp", "Mountain"].contains(&s.sub.as_str()) || s.types.contains("land"))
}
// --- axonil
fn burns(c: &Card) -> bool {
    let r = &c.r;
    r.amplify || r.barbs.is_some() || r.no_gain || r.no_gain_marked || r.no_gain_opps || r.palace || matches!(r.less_self, Some(Num::Scorched)) || r.equip.as_ref().is_some_and(|e| e.legend_kw.0 != 0)
        || r.trig.iter().any(|t| matches!(t.on, Ev::Burnt | Ev::Main2) || matches!(t.cond, Some(Cond::Unpaid)) || t.fx.iter().any(|f| matches!(f, Fx::Stoke | Fx::Bane | Fx::Imprison | Fx::Brawl)))
        || r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Parch)))
}

// --- xyris and ivy
fn ivy(c: &Card) -> bool {
    let r = &c.r;
    let own = |fx: &Vec<Fx>| fx.iter().any(|f| match f {
        Fx::Twist | Fx::Insight | Fx::Fist | Fx::PayDraw | Fx::EchoHall | Fx::EchoGrave | Fx::CopyUncast => true,
        Fx::AimTrick { fx, .. } => fx.iter().any(|f| matches!(f, Fx::Twist | Fx::Insight)),
        _ => false,
    });
    r.mutate.is_some() || r.echoes || !r.aim_less.is_empty() || r.golems || r.cheap_aim > 0 || r.cheap_beasts > 0 || r.cheap_auras > 0 || r.two_targets || r.quash || r.wards_acts || !r.or_modes.is_empty() || c.kw & PASSES != 0
        || r.equip.as_ref().is_some_and(|q| q.takes || q.walk || q.mutes || q.kw.0 & PASSES != 0) || r.trig.iter().any(|t| matches!(t.on, Ev::Aimed | Ev::Marked | Ev::Mutates) || own(&t.fx))
        || own(&r.spell) || r.act.iter().any(|a| own(&a.fx))
}
// --- sephiroth
fn cells(c: &Card) -> bool {
    let r = &c.r;
    let of = |f: &Filter| f.0.iter().any(|f| (f.kw | f.not_kw) & MODIFIED != 0);
    r.rests || r.storied || r.hoards || r.equip.as_ref().is_some_and(|q| q.aura.as_ref().is_some_and(|f| of(f))) || r.trig.iter().any(|t| of(&t.f)) || r.act.iter().any(|a| a.sac_f.as_ref().is_some_and(|f| of(&f.f)))
        || r.spell.iter().chain(r.trig.iter().flat_map(|t| &t.fx)).chain(r.act.iter().flat_map(|a| &a.fx)).any(|f| matches!(f, Fx::Cells { .. } | Fx::Palm | Fx::HandOn))
}
// --- irenicus
/// Gives creatures away for good.
fn gives(c: &Card) -> bool {
    let has = |fx: &Vec<Fx>| fx.iter().any(|f| matches!(f, Fx::Donate { .. } | Fx::Trade { .. } | Fx::GiveMany | Fx::MovesOn));
    has(&c.r.spell) || has(&c.r.turned_up) || c.r.trig.iter().any(|t| has(&t.fx)) || c.r.act.iter().any(|a| has(&a.fx))
}
fn gifts(c: &Card) -> bool {
    let r = &c.r;
    gives(c) || r.harm.is_some() || r.mercy || r.suit || r.no_creatures || r.dearer.is_some() || r.hastens || r.discord || r.morph.is_some() || c.kw & (INFECT | HEXPROOF_ABILITIES) != 0
        || r.trig.iter().any(|t| matches!(t.on, Ev::Hurt | Ev::Stung) || t.fx.iter().any(|f| matches!(f, Fx::LoseGame | Fx::SwapText { .. } | Fx::Hostage { .. })))
        || r.spell.iter().any(|f| matches!(f, Fx::Sculpt | Fx::Duplicate { .. } | Fx::TaintedStrike | Fx::SlipOut)) || r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::GoHome)))
}

impl DeckFile {
    /// Its cards and how many, a commander counted three times.
    fn names(&self) -> impl Iterator<Item = (&String, u32)> { self.cards.iter().map(|(n, k)| (n, *k)).chain([(&self.commander, 3)]).chain(self.partner.iter().map(|n| (n, 3))) }
}
/// The creature type that most of a deck's creatures have, as `tribe_of` in tools/from_forge.py and `tribe` in web/deck.js find it.
fn most_common_type<'a>(d: &DeckFile, ty: impl Fn(&String) -> Option<&'a str>) -> String {
    let mut n: BTreeMap<&str, u32> = BTreeMap::new();
    for (c, k) in d.names() {
        let Some((left, right)) = ty(c).and_then(|t| t.split_once(" — ")) else { continue };
        if left.split(' ').any(|w| w == "Creature") { for s in right.split_whitespace() { *n.entry(s).or_default() += k } }
    }
    let most = n.values().max().copied().unwrap_or(0);
    n.into_iter().find(|x| x.1 == most).map_or(String::new(), |x| x.0.to_string())
}

/// "Basic Land", "Basic Snow Land"
fn basic(ty: &str) -> bool { ty.starts_with("Basic ") && ty.split(' ').any(|w| w == "Land") }
/// Keyword-only lines of the oracle text ("Flying, haste"), so the mapping needn't repeat them.
fn text_keywords(text: &str) -> u64 {
    let mut out = 0;
    // (what the other face says isn't true of this one: Terra flew because Esper Terra does)
    let text = text.split(" // ").next().unwrap();
    for line in text.lines() {
        let line = line.split(" (").next().unwrap().trim();
        let ks: Vec<_> = line.split(", ").map(|w| keyword(&w.to_lowercase().replace(' ', "_"))).collect();
        if ks.iter().all(|k| k.is_some()) {
            let all = ks.into_iter().flatten().fold(0, |a, b| a | b);
            // --- staples (such a line was never read before, so the entries repeat what else it says)
            out |= if all & DEFENDER != 0 { DEFENDER } else { all };
        }
    }
    out
}

impl Rules {
    /// X is a way to pay for it or what is sacrificed for it
    pub fn has_choice(&self) -> bool {
        !self.or_modes.is_empty() || self.other.is_some() || self.sac_cost.is_some() || !self.spree.is_empty() || !self.pick_one.is_empty() || self.counter_or.is_some() || self.sac_x || self.sac_less.is_some() || self.blight_x
    }
}
impl Act {
    /// paying for it can't tap the source for mana
    /// it does nothing outside a fight
    pub fn fights(&self) -> bool { self.combat || self.before }
    pub fn uses_source(&self) -> bool {
        self.tap || self.sac || self.untapped || self.exile_self || self.sinks_self || matches!(self.fx.first(), Some(Fx::Animate { .. } | Fx::Shape { to: Sel::Src, .. }))
    }
}
impl Card {
    /// It has a mana ability.
    pub fn makes_mana(&self) -> bool {
        !self.r.mana.is_empty() || self.types & (BASIC | LAND) == BASIC | LAND || self.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::AddMana { .. } | Fx::AddAny { .. })))
    }
    pub fn kind_of(&self, s: &str) -> bool { self.others.iter().any(|x| x == s) }
    /// Its name in the game: ours for a token goes on with its size ("Squirrel 1/1").
    pub fn called(&self) -> &str {
        let size = |w: &str| w.split_once('/').is_some_and(|(a, b)| a.parse::<i32>().is_ok() && b.parse::<i32>().is_ok() || a == "X" && b.starts_with('X'));
        if !self.token { return &self.name }
        self.name.match_indices(' ').find(|(i, _)| self.name[i + 1..].split(' ').next().is_some_and(size)).map_or(&self.name, |(i, _)| &self.name[..i])
    }
    /// It notes the name of a card in the graveyard (Magar).
    pub fn notes(&self) -> bool { self.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::NoteDown))) }
    /// X for casting it the plain way: 0 where 1 means kicked or the alternative cost
    pub fn plain_x(&self) -> i32 {
        (self.r.kicker.is_none() && self.r.alt.is_none() && self.r.other.is_none()) as i32
    }
}
impl Db {
    pub fn load(root: &str, slugs: &[String]) -> Result<Db, String> { Db::load_with(root, slugs, vec![]) }
    /// ... and decks that aren't files: (name, JSON).
    pub fn load_with(root: &str, slugs: &[String], more: Vec<(String, String)>) -> Result<Db, String> {
        let read = |p: String| std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"));
        // (a deck of its own file, from anywhere: "x/mydeck.json")
        let file = |s: &String| if s.ends_with(".json") { s.clone() } else { format!("{root}/data/decks/{s}.json") };
        let maps = maps_of(root)?;
        let mut decks = slugs.iter().map(|s| Ok((s.rsplit('/').next().unwrap().trim_end_matches(".json").to_string(), read(file(s))?))).collect::<Result<Vec<_>, String>>()?;
        decks.extend(more);
        Db::build(&read(format!("{root}/data/oracle.json"))?, &maps, &decks)
    }
    /// From the contents of the files: (name, JSON) for the mappings and the decks.
    pub fn build(oracle: &str, maps: &[(String, String)], decks: &[(String, String)]) -> Result<Db, String> {
        let mut oracle: HashMap<String, Oracle> = serde_json::from_str(oracle).map_err(|e| e.to_string())?;
        let mut map = Mapping { tokens: BTreeMap::new(), cards: BTreeMap::new(), combos: vec![] };
        for (p, text) in maps {
            let m: Mapping = serde_json::from_str(text).map_err(|e| format!("{p}: {e}"))?;
            for (n, t) in m.tokens { if map.tokens.insert(n.clone(), t).is_some() { return Err(format!("{p}: token {n} is defined twice")) } }
            map.combos.extend(m.combos);
            for (n, t) in m.cards { if map.cards.insert(n.clone(), t).is_some() { return Err(format!("{p}: {n} is mapped twice")) } }
        }
        let (mut files, mut brought) = (vec![], vec![]);
        for (s, text) in decks {
            let mut d: DeckFile = serde_json::from_str(text).map_err(|e| format!("{s}: {e}"))?;
            if d.mulligan.as_ref().is_some_and(|h| !h.check()) { return Err(format!("{s}: the mulligan table has the wrong size")) }
            // --- moves (a deck that doesn't name its creature type, with a card that asks for one)
            if d.tribe.is_empty() {
                let more = d.with.as_ref();
                let asks = |n: &String| map.cards.get(n).or_else(|| more?.cards.get(n)).is_some_and(|v| v.to_string().contains("tribe"));
                if d.names().any(|x| asks(x.0)) { d.tribe = most_common_type(&d, |n| oracle.get(n).or_else(|| more?.oracle.get(n)).map(|o| o.ty.as_str())) }
            }
            if let Some(w) = d.with.take() { brought.push((files.len(), w)) }
            files.push((s.clone(), d));
        }
        // parse every rule first: filters intern the subtypes that matter
        // (in boxes: a `Rules` is large, and the maps move what they hold)
        let mut rules: HashMap<String, Box<Rules>> = HashMap::new();
        // (only the cards of these decks: what others ask for needs no bit)
        SUBS.with_borrow_mut(|v| v.clear());
        for (n, v) in map.cards.iter().filter(|(n, _)| files.iter().any(|(_, d)| d.cards.contains_key(*n) || d.commander == **n || d.partner.as_ref() == Some(n))) {
            rules.insert(n.clone(), Box::new(read_rules(v.clone()).map_err(|e| format!("{n}: {e}"))?));
        }
        let mut tokens: BTreeMap<String, (TokenDef, Box<Rules>)> = BTreeMap::new();
        for (n, t) in map.tokens {
            let r = read_rules(serde_json::Value::Object(t.r.clone())).map_err(|e| format!("{n}: {e}"))?;
            tokens.insert(n, (t, Box::new(r)));
        }
        let map_tokens: std::collections::HashSet<String> = tokens.keys().cloned().collect();
        // ("the chosen type" of a deck, which no filter needs to name, and what the engine itself asks for)
        for (_, d) in files.iter().filter(|(_, d)| !d.tribe.is_empty()) { sub_bit(&d.tribe); }
        for s in ["Island", "Swamp", "Mountain", "Plains", "Forest", "Borg", "Robot", "Coward", "Wall", "Lizard", "Human", "Golem"] { sub_bit(s); }
        if subs_over() { return Err(format!("these decks' cards ask for {} subtypes, more than 128: load fewer decks at once", SUBS.with_borrow(|v| v.len()))) }
        // Cards from elsewhere: what can't be read, or asks for a type more than there are bits, does nothing, and says so.
        let (mut guests, mut theirs, mut came) = (vec![], vec![], vec![]);
        for (deck, w) in brought {
            for (n, o) in w.oracle { oracle.entry(n).or_insert(o); }
            for (n, t) in w.tokens {
                if !map_tokens.contains(&n) { came.push((deck, n.clone())) }
                if tokens.contains_key(&n) { continue }
                let Ok(r) = try_subs(|| read_rules(serde_json::Value::Object(t.r.clone()))) else { continue };
                guests.push(n.clone());
                tokens.insert(n, (t, Box::new(r)));
            }
            for (n, v) in w.cards { if !map.cards.contains_key(&n) { theirs.push((n, v)) } }
        }
        // (a token that needs one that isn't there; it may name a card, which it turns back into)
        loop {
            let has = |n: &str| tokens.contains_key(n) || theirs.iter().any(|c| c.0 == n) || map.cards.contains_key(n);
            let Some(k) = guests.iter().position(|n| lacks(&tokens[n].1, &has).is_some()) else { break };
            tokens.remove(&guests.swap_remove(k));
        }
        for (n, v) in theirs {
            if rules.contains_key(&n) { continue }
            let r = try_subs(|| read_rules(v).and_then(|r| lacks(&r, &|n| tokens.contains_key(n)).map_or(Ok(r), Err)));
            rules.insert(n, Box::new(r.unwrap_or_else(|e| Rules { blank: true, note: e, ..Default::default() })));
        }
        let mut db = Db { cards: vec![], hot: vec![], index: HashMap::new(), sub_types: vec![], decks: vec![], combos: vec![], treasure: 0, unmapped: vec![], floor: Any::default(), island: sub_bit("Island"), swamp: sub_bit("Swamp"), borg: sub_bit("Borg"), robot: sub_bit("Robot"), coward: sub_bit("Coward"), wall: sub_bit("Wall"), other_types: 0, any: Any::default(), lizard: sub_bit("Lizard"), forest: sub_bit("Forest"), keepable: sub_bit("Forest") | sub_bit("Mountain") | sub_bit("Plains"), plains: sub_bit("Plains"), mountain: sub_bit("Mountain"), human: sub_bit("Human"), golem: sub_bit("Golem") };
        db.cards.reserve(tokens.len() + files.iter().map(|(_, d)| d.cards.len() + 2).sum::<usize>());
        for (n, (t, r)) in &tokens {
            let colors = COLORS.iter().enumerate().filter(|(_, c)| t.colors.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
            db.add(n, t.cost, &t.ty, t.pt[0], t.pt[1], colors, 0, (**r).clone(), true);
        }
        // By name: choices among equals go by the card's number, and a game must be the same whatever other decks are loaded, in whatever order.
        let mut names: Vec<(&String, &String)> = files.iter().flat_map(|(slug, d)| d.cards.keys().chain([&d.commander]).chain(&d.partner).map(move |n| (n, slug))).collect();
        names.sort();
        for (name, slug) in names {
            if db.index.contains_key(name) {
                continue;
            }
            let o = oracle.get(name).ok_or(format!("{name}: not in oracle.json"))?;
            let cost: Cost = o.cost.clone().try_into()?;
            let pt = |s: &Option<String>| s.as_deref().and_then(|x| x.parse().ok()).unwrap_or(0);
            let vanilla = o.text.is_empty() || basic(&o.ty);
            let mut r = rules.get(name).map(|r| (**r).clone());
            if r.is_none() && !vanilla {
                db.unmapped.push(format!("{slug}: {name}"));
            }
            if basic(&o.ty) {
                let c = o.text.split("Add {").nth(1).and_then(|x| x.chars().next()).ok_or("basic land")?;
                // (one that stands in for another card says so)
                let (note, blank) = r.take().map_or_else(Default::default, |r| (r.note, r.blank));
                r = Some(Rules { note, blank, mana: vec![ManaAb { n: 1, c: c.to_string(), ..Default::default() }], ..Default::default() });
            }
            let colors = (0..5).filter(|&i| cost.c[i] > 0 || cost.h.0 >> i & 1 == 1).fold(0, |a, i| a | 1 << i);
            // --- sephiroth
            let colors = if o.text.starts_with("Devoid") { 0 } else { colors };
            db.add(name, cost, &o.ty, pt(&o.power), pt(&o.toughness), colors, text_keywords(&o.text),
                   r.unwrap_or_default(), false);
            if let Some(c) = db.cards.last_mut() { c.text = o.text.clone(); c.kind = Counted::own(&o.text) }
        }
        // each basic land once more, entering tapped (for experiments: `--swap`)
        let mut basics: Vec<String> = db.index.keys().filter(|&n| oracle.get(n).is_some_and(|o| basic(&o.ty)) && !db.cards[db.index[n] as usize].r.blank).cloned().collect();
        basics.sort();
        for n in basics {
            let mut r = db.cards[db.index[&n] as usize].r.clone();
            r.tapped = true;
            db.add(&format!("{n} (tapped)"), Cost::default(), &oracle[&n].ty, 0, 0, 0, 0, r, false);
        }
        // --- blocks (triggers that a card gives to others: a card of their own that nobody plays)
        for k in 0..db.cards.len() {
            for (j, l) in db.cards[k].r.lend.clone().into_iter().enumerate() {
                let name = format!("{} (given{})", db.cards[k].name, if j > 0 { format!(" {}", j + 1) } else { String::new() });
                let r = lent_rules(&l).map_err(|e| format!("{name}: {e}"))?;
                let (ty, text) = ("Enchantment", db.cards[k].text.clone());
                db.add(&name, Cost::default(), ty, 0, 0, 0, 0, r, true);
                let id = db.cards.len() as CardId - 1;
                db.cards[id as usize].kind = Counted::own(&text);
                db.cards[id as usize].text = text;
                db.cards[id as usize].giver = Some(k as CardId);
                db.cards[k].loans.push(id);
            }
        }
        db.treasure = *db.index.get("Treasure").ok_or("no Treasure token")?;
        let backs: Vec<Option<CardId>> = db.cards.iter().map(|c| c.r.back.as_ref().map(|b| db.index.get(b).copied().ok_or(format!("{}: no back '{b}'", c.name))).transpose()).collect::<Result<_, _>>()?;
        for (c, b) in db.cards.iter_mut().zip(backs) { c.back = b }
        // --- sidisi
        for k in 0..db.cards.len() {
            let find = |n: &Option<String>| n.as_ref().map(|b| db.index.get(b).copied().ok_or(format!("{}: no '{b}'", db.cards[k].name))).transpose();
            let (a, b) = (find(&db.cards[k].r.omen)?, if slugs_have(&db, k) { find(&db.cards[k].r.omen_of)? } else { None });
            (db.cards[k].omen, db.cards[k].omen_of) = (a, b);
        }
        // --- vren
        let nights: Vec<Option<(CardId, Cost)>> = db.cards.iter().map(|c| c.r.disturb.as_ref().map(|(b, k)| db.index.get(b).copied().map(|i| (i, *k)).ok_or(format!("{}: no '{b}'", c.name))).transpose()).collect::<Result<_, _>>()?;
        for (k, h) in nights.into_iter().enumerate() {
            let Some((i, cost)) = h else { continue };
            db.cards[k].night = Some(i);
            // the back face has the mana value of the front
            let mv = db.cards[k].mv;
            let c = &mut db.cards[i as usize];
            // --- blocks (the half of a split card with aftermath is a spell of its own)
            let mv = if c.types & (INSTANT | SORCERY) != 0 { cost.mv() } else { mv };
            (c.mv, c.token, c.r.no_grave) = (mv, false, true);
            // (it is in the graveyard's place while it is cast)
            c.r.disturb = Some((c.name.clone(), cost));
        }
        let halves: Vec<Option<(CardId, Cost)>> = db.cards.iter().map(|c| c.r.adventure_half.as_ref().map(|(b, k)| db.index.get(b).copied().map(|i| (i, *k)).ok_or(format!("{}: no half '{b}'", c.name))).transpose()).collect::<Result<_, _>>()?;
        for (k, h) in halves.into_iter().enumerate() {
            let Some((i, cost)) = h else { continue };
            db.cards[k].half = Some(i);
            let c = &mut db.cards[i as usize];
            (c.cost, c.mv, c.token) = (cost, cost.mv(), false);
        }
        for (i, w) in SUBS.with_borrow(|v| v.clone()).iter().enumerate() {
            if NO_CREATURES.contains(&w.as_str()) { db.other_types |= 1 << i }
        }
        // (changelings are every creature type, not Islands)
        let other = db.other_types;
        for c in &mut db.cards { if c.kw & CHANGELING != 0 { c.subs &= !other } }
        for c in &db.cards {
            // (a face that turns back into its card is always here, the card only with its deck)
            let card = |e: &str| e.split_once('\'').and_then(|x| x.1.strip_suffix('\'')).is_some_and(|n| map.cards.contains_key(n) || rules.contains_key(n));
            check_tokens(&db, &c.name, effects(&c.r)).or_else(|e| if c.token && card(e.strip_prefix(&format!("{}: ", c.name)).unwrap_or(&e)) { Ok(()) } else { Err(e) })?;
        }
        for (slug, d) in files {
            let mut cards = vec![];
            for (n, k) in &d.cards {
                cards.extend(std::iter::repeat(db.index[n]).take(*k as usize));
            }
            let commander = db.index[&d.commander];
            let partner = d.partner.as_ref().map(|n| db.index[n]);
            let colors = db.cards[commander as usize].colors | partner.map_or(0, |k| db.cards[k as usize].colors) | d.identity.as_ref().map_or(0, |s| (0..5).filter(|&i| s.contains(COLORS[i])).fold(0, |a, i| a | 1 << i));
            let back = cards.iter().filter(|&&c| {
                let r = &db.cards[c as usize].r;
                r.trig.iter().map(|t| &t.fx).chain(r.act.iter().map(|a| &a.fx)).chain([&r.spell]).any(returns)
            }).count();
            db.decks.push(Deck { any: Any::default(), hands: d.mulligan, recursion: (back as f32 / 12.0).min(1.0), combos: vec![], pieces: vec![], stash: d.stash, stash_max: d.stash_max.unwrap_or(99), seek: d.seek.as_ref().map(|n| db.index.get(n).copied().ok_or(format!("{slug}: seek: no card {n}"))).transpose()?, mirror: cards.iter().copied().find(|&c| d.stash > 0 && Any::of(&db.cards[c as usize]).mirror), spare_blockers: d.spare_blockers, duel: d.duel, looper: db.cards[commander as usize].r.free_commander, fed: vec![], slug, commander, partner, colors, cards, tribe: if d.tribe.is_empty() { 0 } else { sub_bit(&d.tribe) } });
        }
        let mut nowhere = vec![true; db.cards.len()];
        // --- names4 (tokens and other faces; then what the cards of the decks name)
        let ours = |c: &Card| tokens.contains_key(&c.name);
        // (the other face of a Siege: cast like any card, by nobody but whoever plays that Siege)
        let backs: Vec<CardId> = db.cards.iter().filter_map(|c| c.r.siege.as_ref().and_then(|n| db.index.get(n).copied())).collect();
        let turned = |c: &Card| db.index.get(&c.name).is_some_and(|k| backs.contains(k));
        let mut reached = vec![false; db.cards.len()];
        for k in 0..db.decks.len() {
            let mut any = Any::default();
            for &c in db.decks[k].cards.iter().chain([&db.decks[k].commander]).chain(&db.decks[k].partner) {
                any |= Any::of(&db.cards[c as usize]);
                nowhere[c as usize] = false;
                // (an adventure is a card of this deck, not of every table)
                if let Some(h) = db.cards[c as usize].half { any |= Any::of(&db.cards[h as usize]); nowhere[h as usize] = false }
                // --- vren
                if let Some(h) = db.cards[c as usize].night { any |= Any::of(&db.cards[h as usize]); nowhere[h as usize] = false }
                // --- blocks
                for &h in &db.cards[c as usize].loans { any |= Any::of(&db.cards[h as usize]); nowhere[h as usize] = false }
            }
            // (what a token of its own asks for is its own business, too)
            for h in came.iter().filter(|x| x.0 == k).filter_map(|x| db.index.get(&x.1)) { any |= Any::of(&db.cards[*h as usize]); nowhere[*h as usize] = false }
            // --- staples (other faces and tokens with rules of their own count for the decks whose cards name them)
            let open: Vec<CardId> = db.decks[k].cards.iter().chain([&db.decks[k].commander]).chain(&db.decks[k].partner).copied().collect();
            let (own, done) = db.named_by(open, &turned);
            any |= own;
            for c in done { reached[c as usize] = true }
            db.decks[k].any = any;
            // --- staples
            if any.watches { let v = db.fed_by(k); db.decks[k].fed = v }
        }
        // (a spell among the tokens is the other half of some deck's card, which may not be loaded)
        // --- names4 (a token that only cards name which nobody here plays changes nothing for these decks: its rules count for those that do)
        let texts: std::cell::OnceCell<String> = Default::default();
        let foreign = |c: &Card| texts.get_or_init(|| map.cards.values().map(|v| v.to_string()).chain(tokens.values().map(|t| serde_json::Value::Object(t.0.r.clone()).to_string())).collect()).contains(&serde_json::Value::String(c.name.clone()).to_string());
        for ((c, _), there) in db.cards.iter().zip(nowhere).zip(&reached).filter(|x| x.0.1 && x.0.0.types & PERMANENT != 0) {
            // (`wear` has always been on because of such tokens, and Skrelv's player counts on it)
            if ours(c) && !*there && Any::of(c) != Any::default() && foreign(c) { db.any.wear |= Any::of(c).wear; db.floor.wear |= Any::of(c).wear; continue }
            // --- staples (whoever makes such a token has the card with these rules in the deck: Fanatic of Rhonas)
            // --- names2 (what is behind the doors of a Room is that card's business)
            if turned(c) || c.token && (leaders(c) || named(c)) { continue }
            db.any |= Any { staples: false, arms: false, ..Any::of(c) };
            if !*there { db.floor |= Any { staples: false, arms: false, ..Any::of(c) } }
        }
        let known: Vec<String> = map.cards.keys().chain(tokens.keys()).cloned().collect();
        for mut c in map.combos {
            check_tokens(&db, &c.name, vec![&c.fx])?;
            for n in c.need.iter().flat_map(|n| &n.names).chain(&c.casts) { if !known.contains(n) && !oracle.contains_key(n) { return Err(format!("combo {}: no card {n:?}", c.name)) } }
            for n in &mut c.need { n.cards = n.names.iter().filter_map(|x| db.index.get(x).copied()).collect() }
            let all = |d: &Deck| c.need.iter().all(|n| n.cards.iter().filter(|x| d.leads(**x) || d.cards.contains(x)).count() >= n.count);
            let has: Vec<usize> = (0..db.decks.len()).filter(|&k| all(&db.decks[k])).collect();
            if has.is_empty() { continue }
            for k in has {
                let q = &mut db.decks[k];
                q.combos.push(db.combos.len());
                q.pieces.resize(db.cards.len(), false);
                for &x in c.need.iter().flat_map(|n| &n.cards) { q.pieces[x as usize] = true }
            }
            db.combos.push(c);
        }
        // --- staples (the back of a card is no token, and has the mana value of the front)
        for k in 0..db.cards.len() {
            // (an Incubator token has a token on its other side)
            if db.cards[k].token { continue }
            // --- names2 (a Room is what its open doors say)
            for n in db.cards[k].r.room.clone().into_iter().flatten() { if let Some(&b) = db.index.get(&n) { let c = &mut db.cards[b as usize]; (c.token, c.face) = (false, true) } }
            let mv = db.cards[k].mv;
            let mut of = vec![];
            faces(effects(&db.cards[k].r), &mut of);
            // --- late
            if let Some((n, _)) = &db.cards[k].r.bound { of.push(n) }
            // --- names4 (a Siege)
            let of: Vec<CardId> = of.iter().filter_map(|n| db.index.get(*n).copied()).collect();
            // --- names4 (a Siege: its other face is a card like any other to the pilot)
            let turned = db.cards[k].r.siege.as_ref().and_then(|n| db.index.get(n).copied());
            for b in of.into_iter().map(|b| (b, true)).chain(turned.map(|b| (b, false))) {
                let c = &mut db.cards[b.0 as usize];
                if c.mv == 0 { c.mv = mv }
                (c.token, c.face) = (false, b.1);
            }
        }
        db.hot = db.cards.iter().map(Hot::of).collect();
        db.sub_types = SUBS.with_borrow_mut(std::mem::take);
        debug_assert!(db.sub_types.len() <= 128, "a type that was first asked for after the cards were read: {:?}", &db.sub_types[128..]);
        Ok(db)
    }
    // --- names4
    /// What the tokens and other faces that these cards name switch on for whoever plays them, and all that is named.
    fn named_by(&self, mut open: Vec<CardId>, turned: &dyn Fn(&Card) -> bool) -> (Any, Vec<CardId>) {
        let mut any = Any::default();
        open.sort();
        open.dedup();
        let mut done = open.clone();
        while let Some(c) = open.pop() {
            for h in self.named(c) {
                if done.contains(&h) { continue }
                done.push(h);
                open.push(h);
                let x = &self.cards[h as usize];
                let own = Any::of(x);
                // (an ability that is given for good)
                if x.kinds.is_empty() && !x.r.act.is_empty() && Any::of(&self.cards[c as usize]).lasting { any.loans = true }
                // --- named3 (what a copy has besides makes mana; the other spell on a card is an instant)
                if x.token && x.kinds.is_empty() && x.r.lend_mana.is_some() { any.tally = true }
                if x.types & INSTANT != 0 && self.cards[c as usize].r.omen.as_ref() == Some(&x.name) { any.named = true }
                if turned(x) || x.token && (leaders(x) || named(x) || own.events || own.blows || own.states || own.lasting || x.kinds.is_empty() && Any::of(&self.cards[c as usize]).lasting) { any |= own }
            }
        }
        (any, done)
    }
    /// What is switched on at a table where only this card has rules (`brought`: the token came along with a converted card).
    pub fn alone(&self, c: CardId, brought: &dyn Fn(&str) -> bool) -> Any {
        let backs: Vec<CardId> = self.cards.iter().filter_map(|c| c.r.siege.as_ref().and_then(|n| self.index.get(n).copied())).collect();
        let turned = |c: &Card| self.index.get(&c.name).is_some_and(|k| backs.contains(k));
        let x = &self.cards[c as usize];
        let mut any = self.floor;
        for h in [Some(c), x.half, x.night].into_iter().flatten().chain(x.loans.iter().copied()) { any |= Any::of(&self.cards[h as usize]) }
        let (own, done) = self.named_by(vec![c], &turned);
        any |= own;
        for &h in done.iter().filter(|&&h| h != c) {
            let x = &self.cards[h as usize];
            if brought(&x.name) { any |= Any::of(x) } else if x.types & PERMANENT != 0 && !turned(x) && !(x.token && (leaders(x) || named(x))) { any |= Any { staples: false, arms: false, ..Any::of(x) } }
        }
        any
    }
    // --- staples
    /// The tokens and other faces that this card names.
    fn named(&self, c: CardId) -> Vec<CardId> {
        let names = RefCell::new(vec![]);
        let r = &self.cards[c as usize].r;
        let _ = check_names(&|n| { names.borrow_mut().push(n.to_string()); true }, "", effects(r));
        names.into_inner().into_iter().chain(r.adventure_half.iter().map(|h| h.0.clone())).chain(r.siege.clone()).chain(r.room.iter().flatten().cloned())
            // --- named3, late (the other spell on a card, what a copy has besides, what a permanent cast with a card's leave has, the other face by night)
            .chain(r.omen.clone()).chain(r.besides.iter().map(|b| b.also.clone()).filter(|n| !n.is_empty())).chain(r.lets_with.clone()).chain(r.bound.iter().map(|b| b.0.clone()))
            .filter_map(|n| self.index.get(&n).copied()).collect()
    }
    /// What the permanents that do nothing by themselves are worth in deck k: by how many of its cards they work with. The commander, always at hand, counts for eight.
    fn fed_by(&self, k: usize) -> Vec<f32> {
        let d = &self.decks[k];
        let count = |f: &Filter| {
            let view = |c: CardId| { let x = &self.cards[c as usize]; crate::game::View { id: 0, card: c, ctrl: 0, owner: 0, types: x.types, subs: x.subs, kw: x.kw, colors: x.colors, p: x.p, t: x.t, mv: x.mv, token: false, tapped: false, attacking: false, attacked: false, counters: 0, charge: 0, commander: d.leads(c), from_hand: false, has_x: x.cost.x > 0, pairs: 0, legendary: x.legendary, noted: None, whence: None, real: c, laden: false } };
            let ok = |c: CardId| f.0.iter().any(|f| crate::game::matches_one(f, &view(c), 0, u32::MAX, d.tribe) && f.more.as_ref().is_none_or(|m| m.does.is_empty() || m.does.iter().any(|w| self.does(c, w))));
            d.cards.iter().filter(|&&c| ok(c)).count() as f32 + 8.0 * d.both().filter(|&c| ok(c)).count() as f32
        };
        self.cards.iter().map(|c| c.r.fed.as_ref().map_or(0.0, |(f, each, most)| (each * count(f)).min(*most))).collect()
    }
    /// Does the card do this ("does:draw"...)?
    fn does(&self, c: CardId, w: &str) -> bool {
        let c = &self.cards[c as usize];
        let has = |w: &str| format!("{:?}", effects(&c.r)).contains(w);
        match w {
            "trigger" => !c.r.trig.is_empty(),
            "enter" => c.r.trig.iter().any(|t| matches!(t.on, Ev::Enter | Ev::EnterSelf)),
            "land" => c.r.trig.iter().any(|t| t.on == Ev::Enter && t.f.0.iter().any(|f| f.types & LAND != 0)),
            "die" => c.r.trig.iter().any(|t| matches!(t.on, Ev::Die | Ev::DieSelf | Ev::Grave | Ev::GraveSelf)),
            "attack" => c.r.trig.iter().any(|t| matches!(t.on, Ev::Attack | Ev::AttackSelf | Ev::AttackGroup | Ev::AttackPlayer | Ev::AttackWith)),
            "draw" => has("Draw") || !c.r.trig.is_empty() && has("Connive"),
            "gain" => has("Life {") || has("Drain") || c.kw & LIFELINK != 0,
            "counters" => has("Counters {") || has("Amass") || has("Charge {") || c.r.counters.is_some() || c.r.charges.is_some() || c.r.loyalty > 0 || c.r.enter_with.is_some() || has("Proliferate"),
            "token" => has("Token {") || has("CopyOf") || has("Amass"),
            "treasure" => has("\"Treasure\""),
            "bleed" => has("LoseLife") || has("Drain") || has("Damage {"),
            "mana" => !c.r.mana.is_empty(),
            // --- named5
            "roll" => has("Roll") || has("Dice") || has("RollSome"),
            "surveil" => has("Surveil"),
            "artifacts" => format!("{:?}", c.r).contains("types: 4") || c.r.improvise || c.r.taps_for.is_some(),
            _ => false,
        }
    }
    /// What the engine can't read in a library of cards from elsewhere (tools/library.py): (name, why).
    pub fn check(maps: &[(String, String)], with: &str) -> Result<Vec<(String, String)>, String> {
        let mut w: Brought = serde_json::from_str(with).map_err(|e| e.to_string())?;
        let mut out: Vec<(String, String)> = vec![];
        // each by itself: the bits for the subtypes are for the cards that are loaded together
        let read = |v: serde_json::Value| { SUBS.with_borrow_mut(|v| v.clear()); try_subs(|| read_rules(v)) };
        let mut tokens: BTreeMap<String, Rules> = BTreeMap::new();
        for (n, t) in std::mem::take(&mut w.tokens) { match read(serde_json::Value::Object(t.r)) { Ok(r) => { tokens.insert(n, r); } Err(e) => out.push((n, e)) } }
        let mut ours: std::collections::HashSet<String> = Default::default();
        for (p, text) in maps { let m = serde_json::from_str::<Mapping>(text).map_err(|e| format!("{p}: {e}"))?; ours.extend(m.tokens.into_keys()); ours.extend(m.cards.into_keys()) }
        loop {
            let bad: Vec<(String, String)> = tokens.iter().filter_map(|(n, r)| lacks(r, &|x| ours.contains(x) || tokens.contains_key(x) || w.cards.contains_key(x)).map(|e| (n.clone(), e))).collect();
            if bad.is_empty() { break }
            for (n, _) in &bad { tokens.remove(n); }
            out.extend(bad);
        }
        for (n, v) in w.cards { if let Err(e) = read(v).and_then(|r| lacks(&r, &|x| ours.contains(x) || tokens.contains_key(x)).map_or(Ok(()), Err)) { out.push((n, e)) } }
        Ok(out)
    }
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, name: &str, cost: Cost, ty: &str, p: i32, t: i32, colors: u8, kw: u64, r: Rules, token: bool) {
        // --- borg
        let (mut cost, mut r) = (cost, r);
        if r.station.is_some() { r.act.push(Act { station: true, sorcery: true, fx: vec![Fx::Charge { n: Num::ItPower }], ..Act::default() }) }
        // loyalty abilities: only when their controller could cast a sorcery (606.3)
        let any = r.loyal_any;
        for a in r.act.iter_mut().filter(|a| a.loyalty.is_some()) { a.sorcery = !any }
        // (one that has only colours: `spell_cost` takes the generic mana off again)
        if let Some(k) = &r.multikicker { cost.x += k.g.max(1) }
        let (left, right) = ty.split_once(" — ").unwrap_or((ty, ""));
        let types = left.split(' ').filter_map(|w| type_bit(&w.to_lowercase())).fold(0, |a, b| a | b);
        let mut subs = 0;
        // --- names3 (Grist: wherever it isn't on the battlefield; `refresh` takes it off again)
        let (types, p, t) = if r.hatched { subs |= sub_bit("Insect"); (types | CREATURE, 1, 1) } else { (types, p, t) };
        let known = SUBS.with_borrow(|v| v.clone());
        for w in right.split(' ') {
            if let Some(i) = known.iter().position(|x| x == w) { subs |= 1u128 << i }
        }
        // the keywords of a card with levels are those of its levels
        let kw = if r.levels > 0 { 0 } else { kw } | r.kw.0;
        let colors = colors | COLORS.iter().enumerate().filter(|(_, c)| r.colors.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
        if kw & CHANGELING != 0 { subs = u128::MAX }
        // --- named3 (every nonbasic land type)
        if r.wastes { for w in ["Cave", "Desert", "Gate", "Lair", "Locus", "Mine", "Power-Plant", "Planet", "Sphere", "Tower", "Town", "Urza's"] { if let Some(i) = known.iter().position(|x| x == w) { subs |= 1u128 << i } } }
        // --- blocks
        for s in &mut r.stat { s.type_bits = s.types.split_whitespace().filter_map(type_bit).fold(0, |a, b| a | b) }
        let words = words(&r);
        let asks = (words.contains("Past(") || /* --- late, named3 */ words.contains("Recent") || words.contains("sunk: true") || !r.less_first.is_empty() || words.contains("Stormed") || words.contains("Converge") || r.trig.iter().any(|t| t.on == Ev::Buried || t.on == Ev::Sacrificed), words.contains("by: [(") || words.contains("theirs: true") || words.contains("at_that: true") || words.contains("notit: true") || words.contains("namesake: true") || /* --- late */ words.contains("KinIt") || words.contains("BlocksIt") || words.contains("YouPut") || r.growth.iter().any(|g| g.by != ""));
        let blooms = r.from_top.is_some() || r.gold_level > 0 || r.free_hand || r.ascend || r.max_hand > 0 || r.lend_kept.is_some() || r.marks || ["LevelUp", "Emblem {", "Hold {", "Control {", "Prize", "SureBeasts", "VowAll", "Gambit", "Tick"].iter().any(|w| words.contains(w));
        // (`shield` of `Fx::Hold`, not that of the rules: Shigeki's deck played by Alena's rules for it)
        let (golden, shielding, walls_off) = (r.gold_level > 0 || words.contains("Golden") || words.contains("Golds"), self::words(&effects(&r)).contains("shield: true") || words.contains("Counted(\"shield\")"), words.contains("VowAll") || words.contains("Gambit"));
        let sized = r.trig.iter().enumerate().filter(|(_, t)| format!("{:?}", t.fx).contains("SrcPower")).fold(0, |a, (k, _)| a | 1 << k);
        let trig_mask = r.trig.iter().filter(|t| t.zone == Zone::Battlefield).fold(0, |a, t| a | 1u128 << t.on as u32);
        let gy = r.mayhem.is_some() || r.retrace || r.harmonize.is_some() || r.flashback.is_some() || r.flashback_tap.is_some() || r.gy_cast.is_some() || r.escape.is_some() || r.disturb.is_some() || r.act.iter().any(|a| a.zone == Zone::Graveyard) || r.trig.iter().any(|t| t.zone == Zone::Graveyard) || r.stat.iter().any(|s| s.zone == Zone::Graveyard);
        let mut e = 0.0;
        for t in &r.trig {
            e += match t.on {
                Ev::EnterSelf | Ev::CastSelf => 0.0,
                Ev::DieSelf | Ev::Targeted | Ev::Block | Ev::GraveSelf | Ev::Unblocked | Ev::Excess => 0.7,
                Ev::Upkeep => 3.0,
                Ev::AttackSelf | Ev::HitSelf => 1.5,
                _ => 2.0,
            }
        }
        e += r.act.iter().filter(|a| !a.sac && !a.fights() && a.zone == Zone::Battlefield).count() as f32;
        if let Some(l) = &r.less { e += 1.5 * if let Num::Lit(n) = l.n { n as f32 } else { 1.0 } }
        if r.enter_with.is_some() || r.cast_top.is_some() || r.from_top.is_some() { e += 1.5 }
        // an anthem pays for what isn't on the battlefield yet
        e += r.stat.iter().filter(|s| s.f.is_some() && s.zone == Zone::Battlefield).count() as f32 * 2.0;
        if r.equip.as_ref().map_or(false, |q| q.aura.is_none()) { e += 1.0 }
        if r.crew.is_some() && !r.saddle { e += 0.45 * (p + t) as f32 }
        e += 1.5 * r.attack_tax as f32;
        if r.attack_tax_by.is_some() { e += 3.0 }
        let engine = r.value.unwrap_or(e);
        let fetches = r.act.iter().filter(|a| a.sac && a.zone == Zone::Battlefield).flat_map(|a| &a.fx)
            .map(|f| match f { Fx::Search { n: Num::Lit(n), to: To::Battlefield, .. } => *n as u8, _ => 0 }).max().unwrap_or(0);
        let simple = types & (LAND | INSTANT | SORCERY | PLANESWALKER) == 0 && kw & FLASH == 0 && r.station.is_none() && r.equip.as_ref().map_or(true, |q| q.aura.is_none()) && cost.x == 0 && r.pt.is_none()
            && r.chapters.is_empty() && !r.trig.iter().any(|t| t.on == Ev::EnterSelf) && r.gy_cast.is_none();
        let once = r.mana.first().is_some_and(|a| a.sac);
        let draws = types & (INSTANT | SORCERY) != 0 && !r.spell.is_empty() && only_draws(&r.spell);
        let ambush = types & INSTANT != 0 && matches!(r.spell.first(), Some(Fx::Remove { how: How::Bounce | How::TopOrBottom | How::Exile | How::Destroy, to: Sel::Each(f) }) if f.0.iter().all(|f| f.attacking));
        let hold = r.protect.0 != 0 && r.equip.is_none() || r.summer || r.guard && types & PERMANENT == 0 || r.snatch.is_some() || r.spell.iter().any(|f| matches!(f, Fx::Counter { .. } | Fx::Retarget));
        let plain = !r.hatched && r.pt.is_none() && r.station.is_none() && r.equip.as_ref().map_or(true, |e| e.reconfigure.is_none() && !e.bestow) && !r.is_tribe && !r.stat.iter().any(|s| s.zone == Zone::Battlefield);
        let copier = r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|f| matches!(f, Fx::CopySpell { .. } | Fx::CopyForOthers | Fx::Reaim)))
            || r.spell.iter().chain(r.spree.iter().flat_map(|m| &m.fx)).any(|f| matches!(f, Fx::CopySpell { f: Some(_), .. } | Fx::Retarget));
        let extra = adds_combat(&r.spell) || r.spree.iter().any(|m| adds_combat(&m.fx)) || r.trig.iter().any(|t| t.on == Ev::EnterSelf && adds_combat(&t.fx));
        // --- lightpaws
        if let Some(e) = &mut r.equip {
            e.colors = colors;
            e.guards = COLORS.iter().enumerate().filter(|(_, c)| e.prot.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
            // --- late
            if e.bestow { e.aura_sub = sub_bit("Aura") }
            e.yours = e.aura.as_ref().is_some_and(|f| f.0.iter().all(|f| f.who == Who::You));
        }
        // --- staples
        let odd = kw & CANT_UNTAP != 0 && !r.mana.is_empty() && types & CREATURE == 0 || r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Etch { .. })))
            || r.mana.iter().any(|a| a.among.is_some() || a.burst.is_some() || a.c == "lands") || r.mana.iter().any(|a| a.n >= 4 && a.cond.is_some()) || right.starts_with("Urza's ") && r.mana.len() > 1;
        let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
        let sows = r.stat.iter().any(|s| s.f.is_some() && basics.contains(&s.sub.as_str()));
        let reaps = { let k = basics.iter().fold(0, |k, b| k | sub_bit(b)); let mut w = format!("{:?}", r.pt); for s in &r.stat { w += &format!("{:?}{:?}{:?}", s.p, s.t, s.cond) } w.contains("Domain") || w.split("sub: ").skip(1).any(|x| x[..x.find(|c: char| !c.is_ascii_digit()).unwrap_or(x.len())].parse::<u128>().is_ok_and(|n| n & k != 0)) };
        let raiser = effects(&r).into_iter().any(raises_beasts);
        let roams = r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::PassAround)));
        self.index.insert(name.to_string(), self.cards.len() as CardId);
        self.cards.push(Card { name: name.to_string(), text: String::new(), kind: own_by_entry(&words), tallies: words.contains("Heir {") || words.contains("tallied: [(") || words.contains("ItMark(") || words.contains("SrcMark(") || r.thrift.is_some() || r.lend_mana.is_some(), mv: cost.mv(), cost, types, subs, colors, p, t, kw, trig_mask, sized, gy, engine, fetches, simple, nags: matches!(&r.spell[..], [Fx::TargetPlayer { fx, .. }, rest @ ..] if matches!(&fx[..], [Fx::Move { from: Zones(Zones::HAND), to: Goal::Discard | Goal::Exile | Goal::Top | Goal::Third, every: false, .. }]) && rest.iter().all(|f| matches!(f, Fx::LoseLife { .. }))), draws, once, hold, ambush, copier, plain, extra, back: None, snow: left.contains("Snow"), world: left.split(' ').any(|w| w == "World"), mills: says(&words, "Milled"), half: None, night: None, roams, omen: None, omen_of: None, loans: vec![], giver: None, face: false, sows, reaps, asks, asks_moved: words.contains("Moved(") || words.contains("Excess") || words.contains("moved: Some"), looks_back: words.contains("old: true") || words.contains("to: Kept") || r.price.as_ref().is_some_and(|a| a.behold.is_some()), others: if types & CREATURE == 0 { right.split(' ').map(String::from).collect() } else { vec![] }, blooms, golden, shielding, walls_off, odd, raiser, kinds: if types & CREATURE != 0 { right.split(' ').filter(|w| !w.is_empty()).map(String::from).collect() } else { vec![] },
                               legendary: left.contains("Legendary"), token, r });
    }
}
/// Is the card that this spell belongs to in one of the decks?
fn slugs_have(db: &Db, k: usize) -> bool {
    db.cards[k].r.omen_of.as_ref().is_some_and(|n| db.index.contains_key(n))
}
/// Does it get other creature cards back from the graveyard?
fn returns(fx: &Vec<Fx>) -> bool {
    fx.iter().any(|f| match f {
        Fx::Regrow { .. } | Fx::CastFromGraveyard { .. } | Fx::ExileSelfRegrow { .. } | Fx::GraveyardToTop { .. } => true,
        Fx::If { then, other, .. } => returns(then) || returns(other),
        Fx::Choose { of, .. } => of.iter().any(returns),
        Fx::ReturnForEnergy { .. } | Fx::RegrowAll { .. } | Fx::Reanimate => true,
        Fx::May { fx } => returns(fx),
        Fx::Recover { .. } => true,
        Fx::Raise { .. } | Fx::RaiseTapped { .. } => true,
        // --- wort (a search in the graveyard for creatures of a type)
        Fx::Tutor { f, gy: true, .. } => f.0.iter().any(|f| f.sub != 0),
        Fx::ReturnTotal { .. } => true,
        // --- kastral
        Fx::Roost { .. } | Fx::RaiseLess { .. } => true,
        // --- vren
        Fx::RaiseX { .. } => true,
        // --- blocks
        Fx::Revive { whose: Sel::You, .. } => true,
        // --- moves
        Fx::Move { from, whose: Sel::You, card: None, to: Goal::Battlefield | Goal::Hand | Goal::Top, .. } => from.0 & Zones::GRAVEYARD != 0,
        // --- staples
        Fx::RaiseSome { f, .. } => !f.0.iter().all(|f| f.types == LAND),
        Fx::LivingDeath | Fx::Haunt { .. } | Fx::ExperiencedReturn => true,
        _ => false,
    })
}
/// Does it put creature cards from the graveyard onto the battlefield?
fn raises_beasts(fx: &Vec<Fx>) -> bool {
    let beasts = |f: &Filter| f.0.iter().any(|f| f.types == 0 || f.types & CREATURE != 0) && f.0.iter().any(|f| f.sub == 0);
    fx.iter().any(|x| match x {
        Fx::Raise { f, to: To::Battlefield } | Fx::RaiseTapped { f } | Fx::RaiseX { f } | Fx::RaiseSome { f, .. } | Fx::Haunt { f } | Fx::ReturnTotal { f, .. } | Fx::RegrowAll { f } | Fx::RaiseEverything { f } | Fx::Regrow { f, to: To::Battlefield, .. } => beasts(f),
        Fx::Revive { f, whose: Sel::You | Sel::Players, .. } => beasts(f),
        Fx::LivingDeath | Fx::Reanimate | Fx::ExperiencedReturn => true,
        x => inner(x).into_iter().any(raises_beasts),
    })
}
/// Draws two cards or more and does nothing else that has to wait for the right moment?
fn only_draws(fx: &[Fx]) -> bool {
    fx.iter().any(|f| matches!(f, Fx::Draw { n, .. } if !matches!(n, Num::Lit(0 | 1))) || matches!(f, Fx::Choose { of, .. } if of.iter().any(|x| only_draws(x))))
        && fx.iter().all(|f| matches!(f, Fx::Draw { .. } | Fx::Scry { .. } | Fx::LoseLife { .. } | Fx::Life { .. } | Fx::Choose { .. }))
}
fn adds_combat(fx: &[Fx]) -> bool {
    fx.iter().any(|f| match f {
        Fx::MoreCombats { .. } | Fx::Onslaught | Fx::LateCombat => true,
        Fx::If { then, other, .. } => adds_combat(then) || adds_combat(other),
        _ => false,
    })
}
/// An entry of data/, or of a card from elsewhere, what it gives to others included (their filters name creature types, too).
fn read_rules(v: serde_json::Value) -> Result<Rules, String> {
    let modified = says_modified(&v);
    let mut r: Rules = serde_json::from_value(v).map_err(|e| e.to_string())?;
    for l in &r.lend { lent_rules(l)?; }
    r.asks_modified = modified;
    Ok(r)
}
/// Does some filter of it ask for modified creatures?
fn says_modified(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::String(s) => s.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "modified"),
        serde_json::Value::Array(l) => l.iter().any(says_modified),
        serde_json::Value::Object(o) => o.iter().any(|(k, v)| k != "note" && k != "play" && says_modified(v)),
        _ => false,
    }
}
/// What a card gives to others, as the entry of a card of its own.
fn lent_rules(l: &Loan) -> Result<Rules, String> {
    fn all<T: serde::de::DeserializeOwned>(v: &[serde_json::Value]) -> Result<Vec<T>, String> { v.iter().map(|x| serde_json::from_value(x.clone()).map_err(|e| e.to_string())).collect() }
    Ok(Rules { trig: all(&l.trig)?, act: all(&l.act)?, ..Default::default() })
}
/// A token or another face that this entry names and that isn't there.
fn lacks(r: &Rules, has: &dyn Fn(&str) -> bool) -> Option<String> {
    let two = |x: &Option<(String, Cost)>| x.as_ref().map(|x| x.0.clone());
    let faces = r.back.iter().chain(&r.siege).chain(&r.omen).cloned().chain(two(&r.disturb)).chain(two(&r.adventure_half)).chain(two(&r.morph)).chain(r.bound.iter().map(|b| b.0.clone()));
    for n in faces { if !has(&n) { return Some(format!("no other face '{n}'")) } }
    for n in r.token_with.iter().chain(r.swaps.iter().flat_map(|x| [&x.0, &x.1])) { if !has(n) { return Some(format!("no token '{n}'")) } }
    for n in r.mints.iter().filter_map(|m| m.name.as_ref()) { if !has(n) { return Some(format!("no token '{n}'")) } }
    for l in &r.lend { if let Some(e) = lent_rules(l).map_or_else(Some, |r| lacks(&r, has)) { return Some(e) } }
    check_names(has, "", effects(r)).err().map(|e| e.trim_start_matches(": ").to_string())
}
/// What `{:?}` writes, without the fields that say nothing (None, false, 0, an empty list or text): there are hundreds, and every card is searched for some sixty words.
pub(crate) fn words(r: &impl std::fmt::Debug) -> String {
    struct Brief { text: String, piece: usize, field: usize, value: usize }
    impl std::fmt::Write for Brief {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let at = self.text.len();
            if s.len() == 2 { match s {
                // (the piece before it was the name of the field)
                ": " => (self.field, self.value) = (self.piece, at + 2),
                ", " | " }" if self.value > 0 => {
                    let empty = matches!(&self.text[self.value..], "None" | "false" | "0" | "[]" | "\"\"");
                    self.value = 0;
                    if empty { self.text.truncate(self.field); if s == ", " { return Ok(()) } }
                }
                _ => {}
            } }
            self.piece = at.min(self.text.len());
            self.text += s;
            Ok(())
        }
    }
    let mut b = Brief { text: String::new(), piece: 0, field: 0, value: 0 };
    std::fmt::Write::write_fmt(&mut b, format_args!("{r:?}")).unwrap();
    b.text
}
pub(crate) fn effects(r: &Rules) -> Vec<&Vec<Fx>> {
    let mut fxs: Vec<&Vec<Fx>> = vec![&r.spell];
    fxs.extend(r.trig.iter().map(|t| &t.fx));
    fxs.extend(r.act.iter().map(|t| &t.fx));
    fxs.extend(r.chapters.iter());
    fxs.push(&r.cycle_do);
    fxs.extend(r.spree.iter().map(|m| &m.fx));
    fxs.extend(&r.pick_one);
    fxs.extend(&r.or_modes);
    fxs.extend([&r.turned_up, &r.protect_do]);
    // --- names4
    fxs.extend(r.rooms.iter().map(|x| &x.fx));
    // --- events
    fxs.extend(r.falls.iter().map(|x| &x.fx).chain(r.instead.iter().map(|x| &x.fx)).chain(r.damage.iter().map(|x| &x.fx)));
    fxs
}
/// All effects of a card, also those inside others (a converted card has them in a `track`, a `may` or a mode).
fn every(r: &Rules) -> Vec<&Fx> {
    let mut out: Vec<&Fx> = effects(r).into_iter().flatten().collect();
    let mut k = 0;
    while k < out.len() { out.extend(inner(out[k]).into_iter().flatten()); k += 1 }
    out
}
fn check_tokens(db: &Db, card: &str, fxs: Vec<&Vec<Fx>>) -> Result<(), String> { check_names(&|n| db.index.contains_key(n), card, fxs) }
/// The lists of effects that an effect contains.
fn inner(fx: &Fx) -> Vec<&Vec<Fx>> {
    match fx {
        Fx::Choose { of, .. } => of.iter().collect(),
        Fx::EachOpp { fx } | Fx::AimTrick { fx, .. } | Fx::AimFighter { fx } | Fx::Aim { fx, .. } | Fx::Counter { paid: fx, .. } | Fx::May { fx } | Fx::As { fx, .. } | Fx::UnlessPays { fx, .. } | Fx::Tally { fx, .. } | Fx::DiscardThen { then: fx, .. } => vec![fx],
        Fx::PayEnergy { then, .. } | Fx::Spare { then } => vec![then],
        Fx::SacSelfThen { then } | Fx::Expend { then } | Fx::PayFor { then, .. } => vec![then],
        Fx::Exploit { then: fx, .. } | Fx::TargetPlayer { fx, .. } | Fx::PaySpare { fx, .. } => vec![fx],
        Fx::Blight { then: fx } | Fx::MayPay { fx, .. } | Fx::Kinship { fx } => vec![fx],
        Fx::MayGive { then, .. } => vec![then],
        Fx::OppChooses { of } | Fx::ChooseTwo { of } | Fx::ChooseAny { of } | Fx::ChooseFight { of } => of.iter().collect(),
        Fx::AsPlayer { fx } => vec![fx],
        Fx::HomeThen { then } => vec![then],
        Fx::Mark { fx, .. } | Fx::MayPitch { then: fx } => vec![fx],
        Fx::Later { fx, .. } | Fx::Times { fx, .. } | Fx::Watch { fx } => vec![fx],
        Fx::Tempt { then: fx } | Fx::Tribute { fx, .. } | Fx::Offer { fx } | Fx::Refeed { fx, .. } | Fx::Give { fx } => vec![fx],
        Fx::TopIs { fx, other, .. } => vec![fx, other],
        Fx::Flip { win, lose } => vec![win, lose],
        Fx::Roll { of, .. } => of.iter().map(|x| &x.1).collect(),
        // --- sets
        Fx::Track { fx, .. } | Fx::ForEach { fx, .. } | Fx::ForAll { fx, .. } | Fx::TargetPlayers { fx, .. } => vec![fx],
        // --- moves
        Fx::Move { fx, .. } | Fx::Elect { fx, .. } | Fx::Control { fx, .. } | Fx::Until { fx, .. } => vec![fx],
        Fx::Modes { of, .. } => of.iter().collect(),
        // --- tally
        Fx::Pays { fx, .. } | Fx::Unless { fx, .. } => vec![fx],
        // --- staples
        Fx::Tax { fx, .. } | Fx::ToWeak { fx } | Fx::OnceMay { fx } | Fx::MaySac { then: fx, .. } => vec![fx],
        // --- names4
        Fx::Stutter { other, .. } => vec![other],
        // --- named5
        Fx::Distinct { of } | Fx::Versed { of } => of.iter().collect(),
        // --- named
        Fx::TapOr { fx } | Fx::PayUpTo { fx, .. } | Fx::ForCame { fx, .. } | Fx::Repeat { fx } | Fx::Convoked { fx } | Fx::Active { fx } | Fx::WithKept { fx } => vec![fx],
        // --- named3
        Fx::TargetOther { fx } | Fx::Collect { fx } | Fx::LetX { fx, .. } => vec![fx],
        // --- named5
        Fx::OwnerDoes { fx } | Fx::Streak { fx } | Fx::Rehost { fx } | Fx::ShowHand { fx, .. } => vec![fx],
        Fx::RollSome { odd, even, sum, .. } => vec![odd, even, sum],
        Fx::AtRandom { of } => of.iter().collect(),
        Fx::Charms { of } | Fx::EachPicks { of } => of.iter().collect(),
        Fx::Pawprints { of, .. } => of.iter().map(|m| &m.1).collect(),
        Fx::If { then, other, .. } | Fx::Trade { then, neither: other, .. } => vec![then, other],
        _ => vec![],
    }
}
/// The other faces of a card that its permanent turns into or returns as.
fn faces<'a>(fxs: Vec<&'a Vec<Fx>>, out: &mut Vec<&'a str>) {
    for fx in fxs.into_iter().flatten() {
        if let Fx::TurnInto { name, to: Sel::Src } | Fx::FlipOver { name, .. } | Fx::Reborn { name } | Fx::BackAs { name, .. } | Fx::Arise { name, .. } = fx { out.push(name) }
        faces(inner(fx), out);
    }
}
pub(crate) fn other_faces(r: &Rules) -> Vec<&str> { let mut v = vec![]; faces(effects(r), &mut v); v }
fn check_names(has: &dyn Fn(&str) -> bool, card: &str, fxs: Vec<&Vec<Fx>>) -> Result<(), String> {
    for fx in fxs.into_iter().flatten() {
        check_names(has, card, inner(fx))?;
        match fx {
            Fx::Token { name, .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::TokenX { name, .. } | Fx::LivingWeapon { token: name } | Fx::Predation { name } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::AttackingToken { name, .. } | Fx::Rally { name } | Fx::SizedToken { name, .. } | Fx::TurnInto { name, .. } | Fx::OweToken { name } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Herd { name } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Swarm { name, .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Rebound { role: Some(name), .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Amass { name, .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::FlipOver { name, .. } | Fx::BackAs { name, .. } if !has(name) => return Err(format!("{card}: no '{name}'")),
            // --- moves and tally (what is inside others: `inner`)
            Fx::Dress { name, .. } | Fx::TurnToken { name } | Fx::Incubate { name, .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            // --- lasting
            // --- named3
            // --- named5
            Fx::Rehang { name } | Fx::SwapLives { name } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            Fx::Reflect { name, .. } | Fx::BlockingToken { name } | Fx::Shelve { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            Fx::Rule { name, .. } | Fx::Grant { name, .. } | Fx::CastCopy { name } | Fx::Encode { name } | Fx::CastCipher { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            // --- names2
            Fx::Empower { .. } if !has("Jace") => return Err(format!("{card}: no token Jace")),
            Fx::Glimpse { name, .. } | Fx::Brand { name } | /* --- named5 */ Fx::Cocoon { name } | Fx::Meld { name, .. } | Fx::LikeCard { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            Fx::Unlock { name, .. } if !has(name) => return Err(format!("{card}: no '{name}'")),
            Fx::Emblem { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            // --- names4
            Fx::Root { name } | Fx::Arise { name, .. } | Fx::Mimic { name } | Fx::CastCopyX { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            Fx::CourtCopy { name } | Fx::Slice { name } if !has(name) => return Err(format!("{card}: no '{name}'")),
            Fx::Initiative | Fx::Venture { undercity: true } if !has("Undercity") => return Err(format!("{card}: no Undercity")),
            Fx::Venture { undercity: false } if ["Lost Mine of Phandelver", "Dungeon of the Mad Mage", "Tomb of Annihilation"].iter().filter(|n| !has(n)).count() > 0 => return Err(format!("{card}: no dungeons")),
            Fx::Reborn { name } | Fx::Inkshield { name } | Fx::Sprout { name, .. } if !has(name) => return Err(format!("{card}: no token '{name}'")),
            _ => {}
        }
    }
    Ok(())
}
