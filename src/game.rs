//! Game state and rules: mana, casting, triggers, effects, combat, turns. Decisions live in pilot.rs.
//!
//! Simplifications (README, "What the engine leaves out"): no real stack (a spell resolves after each opponent had
//! one chance to counter it; triggers resolve in order), targets are picked on resolution.
use crate::db::*;
use crate::human::{cost_text, no_yes, or_none, yes_no, Pick, COLOUR_NAMES};

#[path = "spells.rs"]
mod spells;
pub use spells::*;
#[path = "respond.rs"]
mod respond;
#[path = "warriors.rs"]
mod warriors;
#[path = "lightpaws.rs"]
mod lightpaws;
pub use lightpaws::hits_for;
#[path = "combos.rs"]
mod combos;
pub use combos::*;
#[path = "wort.rs"]
mod wort;
#[path = "morph.rs"]
mod morph;
#[path = "answers.rs"]
mod answers;
#[path = "brago.rs"]
mod brago;
pub use morph::*;
#[path = "alexios.rs"]
mod alexios;
#[path = "hapatra.rs"]
mod hapatra;
#[path = "shigeki.rs"]
pub(crate) mod shigeki;
pub use shigeki::*;
#[path = "sidisi.rs"]
mod sidisi;
// --- xyris
#[path = "xyris.rs"]
mod xyris;
// --- xyris and ivy
#[path = "ivy.rs"]
mod ivy;
// --- staples
#[path = "staples.rs"]
mod staples;
// --- named
#[path = "named.rs"]
mod named;
#[path = "names2.rs"]
mod names2;
#[path = "names3.rs"]
mod names3;
// --- named3
#[path = "named3.rs"]
mod named3;
#[path = "names4.rs"]
mod names4;
// --- named5
#[path = "named5.rs"]
mod named5;
#[path = "names5.rs"]
mod names5;
#[path = "dungeons.rs"]
mod dungeons;
#[path = "battles.rs"]
mod battles;
pub(crate) use battles::is_battle;
pub use ivy::{Piece, MUTATE};
#[path = "loki.rs"]
mod loki;
#[path = "magar.rs"]
mod magar;
pub use sidisi::*;
#[path = "alena.rs"]
mod alena;
#[path = "irenicus.rs"]
mod irenicus;
#[path = "kastral.rs"]
mod kastral;
// --- vren
#[path = "vren.rs"]
mod vren;
pub use vren::*;
// --- sephiroth
#[path = "sephiroth.rs"]
pub(crate) mod sephiroth;
// --- hermes
#[path = "mirror.rs"]
mod mirror;
// --- blocks
#[path = "blocks.rs"]
mod blocks;
#[path = "bloom.rs"]
mod bloom;
pub use bloom::KID;
pub use staples::{GLEANED, GLEANED_BY, OFFERED};
pub use named3::SUMMON;
// --- named
pub use named::STASHED;
pub use blocks::{Moment, Shape, FORETOLD, FORETOLD_TURN, LENT};
// --- axonil
#[path = "axonil.rs"]
pub(crate) mod axonil;
// --- sets
#[path = "sets.rs"]
mod sets;
// --- moves
#[path = "moves.rs"]
mod moves;
// --- tally
#[path = "tally.rs"]
mod tally;
// --- events
#[path = "events.rs"]
mod events;
// --- lasting
#[path = "lasting.rs"]
mod lasting;
// --- permits
#[path = "permits.rs"]
mod permits;
// --- late
#[path = "late.rs"]
mod late;

/// marks a player in `Ctx::used`
pub const PLAYER: u32 = 1 << 31;
/// X in `Action::Cast`: the instant or sorcery half of an adventurer card
pub const HALF: i32 = -77;
/// So many copies of one permanent, on a board of 150, are enough (`swarms`).
const SWARM: usize = 20;

#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// Where a card comes from that enters or is cast (Grafdigger's Cage and the like ask).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place { Library, Graveyard, Exile, Command }
// (in this order: what every look at the battlefield asks for lies in the first 64 bytes)
#[derive(Clone)]
#[repr(C, align(64))]
pub struct Perm {
    pub subs: u128,
    pub kw: u64,
    pub id: u32,
    pub attached: u32,
    pub p: i32,
    pub t: i32,
    pub dmg: i32,
    pub counters: i32,
    pub charge: i32,
    pub card: CardId,
    pub ctrl: u8,
    pub owner: u8,
    pub types: u8,
    pub tapped: bool,
    pub sick: bool,
    /// an Aura took its abilities
    pub blank: bool,
    pub attacking: Option<u8>,
    /// an Aura made it a colourless land
    pub moon: bool,
    pub deathtouched: bool,
    // (then what `refresh` asks of each)
    /// Duplicant: base P/T of the exiled creature
    pub imprint: Option<([i32; 2], u128)>,
    /// its creature types, set by an effect; what they are again after this turn (both: for good)
    pub csub: Option<u128>,
    pub tsub: u128,
    pub tkw: u64,
    /// keywords until end of turn that the pilot doesn't count as value
    pub tsafe: u64,
    /// keywords from counters
    pub ckw: u64,
    /// keywords it has lost until end of turn
    pub lost: u64,
    /// keywords until this player's next turn
    pub guise: (u64, u8),
    base: [i32; 2],
    /// added to its base power and toughness until end of turn (a new base P/T: no lasting value)
    pub tset: [i32; 2],
    pub tbase: Option<[i32; 2]>,
    /// `tset` by a spell, and what entered since then (an Aura that sets them too)
    pub sized: Option<([i32; 2], u32)>,
    pub tp: i32,
    pub tt: i32,
    /// it can't be blocked until this player's next turn
    pub goad: Option<u8>,
    /// detained by this player, until that player's next turn
    pub detained: Option<u8>,
    pub crewed: bool,
    /// assimilated: a Borg artifact creature
    pub borg: bool,
    /// Shore Leave Planet as a copy (`orig`: the land)
    pub robot: bool,
    /// it lost its abilities and is a 4/4 Lizard
    pub lizard: bool,
    /// without abilities until end of turn
    pub spoiled: bool,
    /// derived: protection from these colours (32: colourless), given by Auras
    pub aprot: u8,
    /// derived: an Aura made it a Treasure
    pub gilded: bool,
    /// it became a God
    pub god: bool,
    /// it returned as an enchantment that is no creature
    pub husk: bool,
    /// protection from these colours until end of turn
    pub tprot: u8,
    // (and the rest)
    /// it has another creature's text box: what it was
    pub skin: Option<Box<irenicus::Skin>>,
    /// a Saga: the creature it assimilated
    pub linked: u32,
    /// times it would regenerate this turn
    pub shield: i32,
    /// +1/+1 and -1/-1 counters that cancel at the next state-based action (`counters` is their difference)
    pub pairs: i32,
    pub also: Option<CardId>,
    // --- lasting (triggers from elsewhere, as cards of their own; for good)
    pub given: Option<Box<Vec<(CardId, bool)>>>,
    /// (permits) it is prepared
    pub ready: bool,
    /// what happens to it at the next end step
    pub until: Option<How>,
    pub myriad: bool,
    /// a token copy of a card
    pub copy: bool,
    /// a token copy that isn't legendary
    pub common: bool,
    /// the card whose name was noted: this is it, face down as a 3/3
    pub noted: Option<CardId>,
    pub attacked: bool,
    pub hidden: Option<CardId>,
    /// and whose card that is (whoever controlled the permanent then; it may be somebody else's)
    pub hid_of: u8,
    /// Cursed Mirror: the real card, back at end of turn
    pub orig: Option<CardId>,
    // derived (refresh)
    /// X, or 1 for kicked
    pub x: i32,
    /// `once` abilities used this turn: bit k for triggers, 16 + k for activated ones
    pub used: u32,
    /// cards exiled until this leaves
    pub exiled: Vec<(CardId, u8)>,
    /// players it dealt combat damage to this turn (bits)
    pub hit: u8,
    // --- gisa
    // --- ghalta
    pub stun: i32,
    // --- zaffai
    /// the planeswalker it attacks (0: the player)
    pub at: u32,
    pub from_hand: bool,
    /// taken from the battlefield: it goes back when this controller leaves the game
    pub stolen: bool,
    /// cards exiled with it
    pub kept: Vec<(CardId, u8)>,
    /// the keywords it has only until end of turn and that are no lasting value
    pub brief: u64,
    // --- satya
    /// `until` doesn't happen if its controller pays energy equal to its mana value
    pub ransom: bool,
    /// a copy for good (`orig` is the real card), which also has this card's triggers
    pub stays: bool,
    /// players who goaded it (bits), each until their next turn
    pub goaded: u8,
    /// tokens these players get when it leaves (Skyclave Apparition)
    pub owed: Vec<(u8, CardId, i32)>,
    pub unearthed: bool,
    pub csub_after: Option<u128>,
    /// won't untap in its controller's next untap step
    pub exerted: bool,
    /// a creature blocks it
    pub blocked: bool,
    // --- hermes
    /// `card` stands for the real one, `orig`, for good: face down, or the other side
    pub turned: bool,
    // --- wort
    /// the turn it entered in
    pub born: u32,
    // --- sidisi
    pub was_cast: bool,
    /// a finality counter: exiled instead of dying
    pub finality: bool,
    /// returns when it dies this turn: with this Role, or with a +1/+1 counter
    pub rebound: Option<Option<CardId>>,
    /// Thespian's Stage as a copy (`orig`): it still has its own ability, number `STAGE`
    pub stage: bool,
    // --- brago
    // --- hapatra
    /// cast for its warp cost (2: exiled by that)
    pub warped: u8,
    // --- alexios
    /// control effects on it, the oldest first: whose, and does it end with the turn? (its owner's without any)
    pub claims: Vec<(u8, bool)>,
    /// these players' opponents take triple combat damage from it, each until that player's next turn
    pub triple: Vec<u8>,
    /// goaded by an Aura (bits; derived)
    pub urged: u8,
    /// back to hand at end of combat
    pub bounced: bool,
    // --- lightpaws
    /// the colour (bit) chosen for its protection
    pub chosen: u8,
    /// it blocks
    pub blocking: bool,
    /// until end of turn: hexproof from these colours and can't be blocked by them; toxic
    pub tshun: u8,
    pub ttoxic: i32,
    // --- shigeki
    /// more mana when it is tapped for mana (derived), its {T} abilities can be used at once (derived)
    pub plus: i32,
    pub swift: bool,
    /// its controller has a Joraga Treespeaker
    pub levels: bool,
    /// age counters
    pub age: i32,
    // --- irenicus
    /// it can't be sacrificed; goaded by this player for the rest of the game (or while that player controls it)
    pub bound: bool,
    pub prodded: Vec<(u8, Option<u8>)>,
    /// the two players chosen for it, as bits
    pub pair: u8,
    /// a card (whose) that this player may cast while it stays exiled with this
    pub hostage: Option<(CardId, u8, u8)>,
    // --- loki
    /// {R} each time it attacks, until end of turn
    pub fire: i32,
    /// exiled if it would die this turn
    pub singed: bool,
    // --- magar
    // --- xyris
    // --- alena
    /// shield counters; times it was declared as an attacker this turn
    pub shields: i32,
    pub strikes: i32,
    /// the opponent chosen in secret as it entered
    pub foe: Option<u8>,
    // --- kastral
    /// what its enter trigger exiled from the stack: the spell's card, its owner
    pub quelled: Vec<(CardId, u8)>,
    /// the colours chosen for it (a Seal)
    pub seal: u8,
    // --- vren
    /// until this player's next turn: without abilities (a creature is 2/2) / an artifact creature as big as its mana value
    pub numb: Option<u8>,
    pub woken: Option<u8>,
    /// it is this player's Ring-bearer / it blocked a Ring-bearer and is sacrificed at end of combat
    pub ring: Option<u8>,
    pub fated: bool,
    /// the number chosen as it entered
    pub number: i32,
    // --- sephiroth
    /// cell counters / the card that a Saga's first chapter exiled
    pub cells: i32,
    pub chain: Option<CardId>,
    // --- blocks
    /// what else it is, for the turn or for good
    pub shapes: Vec<Shape>,
    /// it was tapped when that was last looked at (`Ev::Tapped`)
    pub was_tapped: bool,
    /// the mana spent on it as it was cast
    pub paid: i32,
    // (bloom.rs)
    /// a Class: levels above the first; how often `Fx::Tick` has resolved this turn
    pub level: i32,
    pub ticks: i32,
    /// players it can't attack (bits): for good, this turn; players who draw when it deals combat damage, until their next turn
    pub vowed: u8,
    pub shy: u8,
    pub prized: u8,
    /// the player chosen for it
    pub mark: Option<u8>,
    // --- axonil
    /// the card exiled with it: lands with its name make one more mana
    pub lens: Option<CardId>,
    // --- moves
    /// modes that `Fx::Modes` has chosen for it (bits)
    pub taken: u32,
    /// where it was cast from, if not from hand
    pub cast_from: Option<Place>,
    // --- tally
    /// counters of other kinds (src/tally.rs: `kind_on`)
    pub marks: Vec<(crate::db::Counted, i32)>,
    /// a land that was made a creature for good: it comes back tapped when it dies or is exiled
    pub rooted: Option<u8>,
    /// abilities that can be used only once have been (bits)
    pub worn_out: u64,
    // --- lasting
    // --- xyris and ivy
    /// a merged permanent (mutate): what it is made of, the top one first; `card` then stands for all of them together (`Game::piles`)
    pub pile: Vec<Piece>,
    /// Auras that give its control to somebody: the Aura, whose
    pub leashes: Vec<(u32, u8)>,
    /// until end of turn: base power as many as the cards in hand / power and toughness switched / cards for combat damage to a player (how often)
    pub fist: bool,
    pub twist: bool,
    pub insight: i32,
    /// an Aura: the landwalk chosen for it
    pub walk: u64,
    /// Hall of Echoes as a copy
    pub echoing: bool,
    /// derived: its activated abilities can't be activated
    pub stilled: bool,
    // --- named
    /// how often it has become untapped since anybody asked / its activated abilities can't be activated this turn
    pub woke: u8,
    pub quiet: bool,
    /// this turn it can't be blocked by creatures of these players / but by creatures with haste
    pub past: u8,
    pub brisk: bool,
    /// its additional land drops count already this turn (`tills`)
    pub tilled: bool,
    /// what it is paired with / a spell was countered by it this turn (`foils`) / it is drawn for when it dies / the colours that it has now, if something says so
    pub mate: u32,
    pub foiled: bool,
    pub blitzed: bool,
    pub motley: u8,
    /// its size is the number of lands of its controller
    pub acres: bool,
    /// what it was last seen attached to, and since when (`Game::moment`) / since when its base power and toughness are those of `tbase`
    pub hung: (u32, Moment),
    pub tbase_at: Moment,
    // --- staples
    /// what the rules for playing from the graveyard, and Auras that bring creatures back, note about it
    pub zoned: staples::Zoned,
    /// (`Any::leaders`) what the last part of src/staples.rs notes about it
    pub court: staples::Guest,
    // --- end
}
impl Perm {
    // --- xyris and ivy
    /// The card itself, whatever it is a copy of or shows; of a merged permanent the uppermost one.
    pub fn real(&self) -> CardId {
        if self.pile.is_empty() { self.orig.unwrap_or(self.card) } else { self.pile.iter().find_map(|x| x.real).unwrap_or(self.card) }
    }
    // --- tally
    /// An effect untaps it: a stun counter comes off instead, if it has one (701.21b, 122.1d).
    pub fn wake(&mut self) { if self.tapped && self.stun > 0 { self.stun -= 1 } else { self.woke = self.woke.saturating_add(self.tapped as u8); self.tapped = false } }
    /// Keywords until end of turn. `brief`: they are no lasting value to the pilot, as hexproof and indestructible never are.
    pub fn lend(&mut self, kw: u64, brief: bool) {
        self.brief |= if brief { kw } else { kw & (HEXPROOF | SHROUD | INDESTRUCTIBLE) } & !self.kw;
        if brief { self.tsafe |= kw } else { self.tkw |= kw }
    }
}

/// What filters and triggers see of a card or permanent; a snapshot outlives the permanent.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub id: u32,
    pub card: CardId,
    pub ctrl: u8,
    pub owner: u8,
    pub types: u8,
    pub subs: u128,
    pub kw: u64,
    pub colors: u8,
    pub p: i32,
    pub t: i32,
    pub mv: i32,
    pub token: bool,
    pub tapped: bool,
    pub attacking: bool,
    pub attacked: bool,
    pub counters: i32,
    pub charge: i32,
    pub commander: bool,
    /// it was cast from hand; it has {X} in its mana cost
    pub from_hand: bool,
    pub has_x: bool,
    /// see `Perm::pairs`
    pub pairs: i32,
    pub legendary: bool,
    /// see `Perm::noted`: its trigger casts the copy even if the creature is gone by then
    pub noted: Option<CardId>,
    // --- blocks
    /// where the spell was cast from, if not from hand or the command zone
    pub whence: Option<Place>,
    // --- moves
    /// the card itself, for whoever looks for it in a zone: of a clone not what it copies, of a token `NO_CARD`
    pub real: CardId,
    // --- tally
    /// a counter of some kind lies on it
    pub laden: bool,
}
/// (No card has this number.)
pub const NO_CARD: CardId = CardId::MAX;

#[derive(Clone)]
pub struct Playable {
    pub card: CardId,
    /// playable while `turn <= until`
    pub until: u32,
    pub burn: i32,
    /// without paying its mana cost
    pub free: bool,
    /// whose card it is
    pub owner: u8,
    /// castable with mana of any colour
    pub any: bool,
    /// goes when this permanent exiles another card
    pub by: u32,
}

#[derive(Clone)]
pub struct Player {
    pub deck: u8,
    pub alive: bool,
    pub life: i32,
    pub hand: Vec<CardId>,
    pub library: Vec<CardId>, // top = end
    pub gy: Vec<CardId>,
    pub exile: Vec<Playable>,
    pub pool: [i32; 6],
    pub land_drops: i32,
    pub cmd_zone: bool,
    pub tax: i32,
    pub cmd_dmg: [i32; 4],
    /// the same for the second commander of a deck with two
    pub partner_zone: bool,
    pub partner_tax: i32,
    pub partner_dmg: [i32; 4],
    pub dmg_turn: i32,
    pub entered: i32,
    pub gy_cards: bool,
    pub out_turn: u32,
    /// the pilot looks at one card at a time (for comparison)
    pub greedy: bool,
    pub mull: Mull,
    pub drawn: i32,
    /// the top card is known (a peek): copies draw it and not a random one
    pub known_top: bool,
    // --- giada
    /// this player's spell lost its target: the rest of it does nothing
    pub no_target: bool,
    // --- sai
    // --- gisa
    /// an effect allows casting any card from the graveyard right now
    pub gy_open: bool,
    // --- ghalta
    // --- zaffai
    /// red mana only for instants and sorceries; red mana in the pool that stays until end of turn
    pub pool_spells: i32,
    pub pool_stays: i32,
    /// instants and sorceries cast this turn
    pub spells: i32,
    pub suspended: Vec<(CardId, i32)>,
    /// cards this player owns in exile, for good
    pub gone: Vec<CardId>,
    /// cards exiled by Surge to Victory this turn
    pub surge: Vec<CardId>,
    /// may cast instants and sorceries from the graveyard
    pub emblem: bool,
    // --- borg
    /// creature cards that went from the battlefield to this graveyard this turn
    pub fallen: Vec<CardId>,
    /// what the next matching spell this turn costs less
    pub next_less: Vec<(&'static Filter, &'static Num)>,
    /// players attacked this turn (bits)
    pub attacked: u8,
    /// the known top card was put there on purpose
    pub topped: bool,
    // --- satya
    pub energy: i32,
    /// energy paid or lost this turn
    pub energy_paid: i32,
    /// cards in the graveyard with jump-start this turn
    pub jump: Vec<CardId>,
    // --- gornog
    /// "deals triple damage" this turn
    pub times: i32,
    /// opponents that give a Treasure for each creature that deals combat damage to them this turn
    pub loot: Vec<u8>,
    /// creatures that dealt combat damage to a player this turn
    pub hits: Vec<View>,
    // --- hermes
    /// a card this player put near the top of the library
    pub plan: Option<CardId>,
    /// the deck has a card that goes from the graveyard into the library
    pub reshuffle: bool,
    // --- wort
    /// cards this player put on top of the library, the last one on top (they count while they are still there)
    pub stacked: Vec<CardId>,
    // --- sidisi
    /// spells with paradigm in exile
    pub paradigm: Vec<CardId>,
    /// the deck has a land like Cabal Coffers
    pub fees: bool,
    /// in a trial: what a card found with a tutor is worth above any other
    pub sought: f32,
    /// on a copy, once this player has discarded: how much more the hand is worth than the number of its cards tells (`Game::unseen`)
    pub masked: Option<f32>,
    /// on a copy: cards of the hand that got a void counter; nobody knows which
    pub voided: usize,
    // --- brago
    /// what opponents' spells cost more until this player's next turn
    pub levy: i32,
    /// may cast spells as though they had flash this turn
    pub flash: bool,
    /// a pilot's trial found a loop without end
    pub spinning: bool,
    // --- hapatra
    pub poison: i32,
    /// this turn blue and black spells can't counter this player's spells or target their creatures
    pub veiled: bool,
    /// something of this deck triggers on creature cards that leave the graveyard: those that were there
    pub watches_grave: bool,
    pub grave_seen: Vec<CardId>,
    // --- alexios
    // --- lightpaws
    /// spells / noncreature spells cast this turn
    pub cast_all: i32,
    pub cast_non: i32,
    /// what this player may not do now (`Laws`), kept by `refresh`
    pub law: u32,
    /// this turn: the creature that takes the damage dealt to this player and their permanents
    pub grace: Option<u32>,
    /// this turn: hexproof; damage from these colours to their creatures is prevented
    pub hexed: bool,
    pub no_dmg: u8,
    // --- shigeki
    /// to be paid at the next upkeep, or the game is lost
    pub owes: Vec<Cost>,
    /// spells can't be countered this turn
    pub veil: bool,
    /// colours of the spells cast this turn
    pub cast_colors: u8,
    /// the commander stays in the graveyard
    pub stays_down: bool,
    /// tries at the loop this turn; it has endless mana this turn
    pub loops: u8,
    pub endless: bool,
    // --- irenicus
    /// an effect made them lose the game; they gained life this turn; {C} at their next main phase
    pub beaten: bool,
    pub healed: bool,
    pub sculpt: i32,
    // --- loki
    /// this turn hexproof of opponents and their creatures doesn't stop this player
    pub pierce: bool,
    /// cards in the graveyard with flashback for their mana cost until end of turn
    pub flashy: Vec<CardId>,
    // --- magar
    /// total mana value of the spells cast this turn
    pub cast_mv: i32,
    // --- xyris
    /// lands that entered under this player's control this turn
    pub landed: i32,
    // --- alena
    /// this turn: the greatest mana value among the spells cast, creatures that entered under this player's control
    pub cast_peak: i32,
    pub newcomers: i32,
    // --- kastral
    /// (Perch Protection) protection from everything until the next turn, and the life total that can't change
    pub aegis: Option<i32>,
    /// all damage to this player is prevented this turn
    pub calm: bool,
    /// of the cards in `gone`: those that are face down, so that nobody knows them and they do nothing (Doomsday Excruciator)
    pub face_down: Vec<CardId>,
    // --- vren
    /// cards this player owns that are exiled with a void counter
    pub void: Vec<CardId>,
    /// the city's blessing
    pub blessed: bool,
    /// cards in `exile` of which only one of each group may be played (Nashi)
    pub moon: Vec<(CardId, u32)>,
    /// whose next turn it waits for to cast noncreature spells again, by bit
    pub hushed: u8,
    /// how often the Ring has tempted this player (four times at most)
    pub ring: u8,
    // --- sephiroth
    /// the commander stays in the graveyard, by its owner's choice / an enduring story, for the rest of the game
    pub rests: bool,
    pub story: bool,
    /// this turn: different creatures declared as attackers / the next creature spell has haste
    pub raiders: i32,
    pub haste_next: bool,
    /// the next damage from these is prevented and sent back: source (0: a spell), its card, the card that does it
    pub palms: Vec<(u32, CardId, CardId)>,
    /// cards in `gone` that a Saga's next chapter makes playable again
    pub chained: Vec<CardId>,
    // --- blocks
    /// experience counters
    pub experience: i32,
    /// mana spent on spells this turn (if some card asks)
    pub expended: i32,
    // (bloom.rs) emblems; spells cast this turn with mana from a Treasure; its creature spells can't be countered this turn
    pub emblems: Vec<CardId>,
    // --- lasting
    pub(super) rules: Vec<lasting::Rule>,
    pub golds: i32,
    pub sure_beasts: bool,
    // --- axonil
    /// this turn: life at its beginning, life gained, noncombat damage taken from sources of others, noncombat damage that red sources of this
    /// player have dealt / no life can be gained
    pub woke_at: i32,
    pub gained: i32,
    pub scorched: i32,
    pub seared: i32,
    pub parched: bool,
    // --- tally
    /// so much of the pool stays until the turn ends
    pub pool_keeps: [i32; 6],
    /// mana left over that is only for something, besides `pool`
    pub(crate) tied: Vec<Tied>,
    // --- events
    // --- permits
    // --- xyris and ivy
    /// the "legend rule" doesn't apply to this player's permanents this turn
    pub many_legends: bool,
    // --- staples
    /// protection from everything until the next turn / this turn a life total that can't change / the next spell can't be countered
    pub haven: bool,
    pub fixed: Option<i32>,
    pub sure_next: bool,
    /// the graveyard at the last look (`Any::exhumes`)
    pile_seen: Vec<CardId>,
    /// (`Any::zones`) cards drawn this turn / exiled face down until its next end step / in the graveyard and castable this turn
    pub fresh: Vec<CardId>,
    pub laid: Vec<CardId>,
    pub opened: Vec<CardId>,
    /// no maximum hand size any more / no more spells this turn / how often it has cast Approach of the Second Sun
    pub boundless: bool,
    pub sealed: bool,
    pub approaches: i32,
    /// the pilot empties its library now, for an Oracle whose trigger waits
    pub emptying: bool,
    /// in somebody else's trial: nobody knows what is in this hand (`Game::empty_first`)
    pub unread: bool,
    /// (`Any::arms`) the next spell has improvise / this turn combat damage is prevented, and so many of these tokens come instead
    pub tinker: bool,
    pub ink: Option<CardId>,
    /// rad counters / (`Any::leaders`) cards discarded this turn / (`Any::mills`) cards put from the library into the graveyard this turn / ways of bending this turn, as bits
    pub rad: i32,
    pub pitched: Vec<CardId>,
    pub sunk: Vec<CardId>,
    pub bent: u8,
    // --- end
}

#[derive(Clone)]
struct Pending {
    src: View,
    ctrl: u8,
    idx: u8,
    it: View,
    that: u8,
    n: i32,
    x: i32,
}

/// `Ctx::n` while a permanent's own counters are counted: it isn't there yet.
const BEFORE: i32 = i32::MIN;

// --- xyris and ivy
impl Pending {
    fn trig(&self, db: &'static Db, piles: &[ivy::Pile]) -> &'static Trig {
        &ivy::card_in(db, piles, self.src.card).r.trig[self.idx as usize]
    }
}
/// In `Ctx.used`: a removal found no target.
const MISSED: u32 = u32::MAX;
pub struct Ctx {
    pub ctrl: u8,
    pub src: View,
    pub it: View,
    pub that: u8,
    pub x: i32,
    /// the event's amount
    pub n: i32,
    pub used: Vec<u32>,
    /// leave `used` out of counts (counters a permanent enters with don't count itself)
    pub counting: bool,
    // --- sets (its memory: empty for old tables, so that a copy costs nothing)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Hand(usize),
    Cmd,
    /// the command zone, the second commander
    Partner,
    Exile(usize),
    Top,
    Gy(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass,
    Land(From),
    /// x, or the first chapter of a read-ahead Saga
    Cast(From, i32),
    /// permanent, ability, and X or the permanent to sacrifice
    Ability(u32, u8, i32),
    /// from the graveyard
    GyAbility(usize, u8),
    Equip(u32, u32),
    Cycle(usize),
    /// another ability of a card in hand
    HandAbility(usize, u8),
    /// a protective instant from hand on a permanent
    Protect(usize, u32),
    /// an index into the database's combos
    Combo(usize),
    /// an ability of a card in hand with this X
    HandAbilityX(usize, u8, i32),
    /// A commander with a {T} ability that returns it to hand, with haste: cast (if it isn't there), equip if needed, use it.
    Swift,
    /// Shigeki's loop, played out (src/shigeki.rs)
    Loop,
    /// a person crews this Vehicle (pilots do it as their combat begins)
    Crew(u32),
    /// `Cast` with its only target chosen now (a permanent, or `PLAYER` | seat): something looks at it as the spell is cast
    At(From, i32, u32),
    /// a sacrifice for a time counter of the suspended card at this place
    Hasten(usize, u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Main1,
    Combat,
    Main2,
}

/// Counted for the reports.
#[derive(Clone, Default)]
pub struct Stats {
    pub mana_spent: [i32; 4],
    pub cards_drawn: [i32; 4],
    pub dmg_dealt: [i32; 4],
    pub cmd_cast: [u32; 4], // turn first cast
    pub partner_cast: [u32; 4],
    /// see `Game::marks`; filled in when the game is over
    pub marks: Vec<(u8, &'static str, u32)>,
    /// Shigeki's loop: the turn it first ran, and what came of it (1: mana, 2: the libraries milled, 3: everybody drawn out)
    pub looped: [(u32, u8); 4],
    /// turns each player has had (the number of the turn counts only the players still there, so it doesn't tell the round)
    pub turns: [u32; 4],
    /// who last damaged each player this turn, 255: nobody (a commander that somebody else attacks with counts for its owner)
    pub hit: [u8; 4],
    /// who took each player out, and in which turn of their own (0: still there). By their damage, else in their turn; (255, own turn) for who
    /// lost in their own turn without it (an empty library, their own life paid)
    pub outs: [(u8, u32); 4],
}

/// How a player decides on opening hands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mull {
    /// the deck's calibrated table, or the land count if it has none
    Table,
    /// 3-5 lands, or 2 with three cheap spells
    Count,
    /// keep the first hand, at this many cards (for calibration)
    Force(u8),
}
pub struct Settings {
    /// how much more a strong opponent's resources count than a weak one's (0: all alike)
    pub focus: f32,
    pub max_turns: u32,
}

#[derive(Clone)]
pub struct Game {
    pub db: &'static Db,
    pub any: Any,
    pub set: &'static Settings,
    pub rng: Rng,
    pub pl: Vec<Player>,
    pub bf: Vec<Perm>,
    pub turn: u32, // counts every player's turn
    pub active: u8,
    pub phase: Phase,
    pub monarch: Option<u8>,
    pub extra_combat: i32,
    pub next_id: u32,
    pub depth: u8,
    /// copies: the library order and opponents' hands aren't known, so cards are drawn at random
    pub hidden: bool,
    queue: Vec<Pending>,
    /// respond.rs: the person whose cast triggers `settle` is about to resolve (`next_window`)
    between: Option<(u8, bool, bool)>,
    pub log: Option<Vec<String>>,
    pub stats: Stats,
    pub mc: Option<crate::pilot::Mc>,
    /// Monte Carlo looks over the shoulder of one seat (src/second.rs)
    pub second: Option<crate::second::Second>,
    pub over: bool,
    /// Monte Carlo passed in the second main phase: nothing more this turn
    pub passed: bool,
    /// the last spell cast was countered
    pub fizzled: bool,
    copy_choice: Option<CardId>,
    /// the next permanent to enter is a token copy, with what happens to it at the end step
    token_copy: Option<Option<How>>,
    /// attackers are declared, blockers aren't
    pub declaring: bool,
    /// the web page: the table as it was at each line of the log
    pub snaps: Option<Vec<crate::human::Snap>>,
    pub human: Option<Box<crate::human::Human>>,
    pub tape: Option<Box<crate::human::Tape>>,
    /// a Monte Carlo playout: the quicker attack search
    pub playout: bool,
    /// spells cast that haven't resolved, the last one on top
    pub stack: Vec<OnStack>,
    /// spells cast this turn, by everyone
    pub casts: i32,
    /// how often mana that copies spells was spent on the one being cast
    copies_paid: i32,
    /// the card that resolves now was cast from hand
    from_hand: bool,
    /// a copy's target is this one (`PLAYER` | seat for a player)
    pub force: Option<u32>,
    /// a volley: whatever the first player may aim at any player hits the second one
    pub volley_at: Option<(u8, u8)>,
    /// a combo that was started is being answered: it can't be started again in response
    pub breaking: bool,
    /// (player, opponent): whom this player's drains with one target are for, while a chain runs
    pub hunt: Option<(u8, u8)>,
    /// the permanent that the next spell is aimed at
    pub aim: Option<u32>,
    /// the permanent about to be sacrificed as a cost: it can't also be sacrificed for mana
    keep: std::cell::Cell<u32>,
    /// (tally) what other parts of the price that is being paid need: not to be sacrificed for mana, or (true) not to be tapped either
    /// (tally) what is exiled now comes straight back
    pub(crate) flicked: bool,
    pub(crate) apart: std::cell::RefCell<Vec<(u32, bool)>>,
    /// what is cast now is paid for with a creature's mana for some spells only, if it can be
    pub(crate) lean: bool,
    // --- borg
    /// the next permanent to enter is assimilated
    assimilating: bool,
    // --- satya
    /// base P/T of the next token
    token_pt: Option<[i32; 2]>,
    /// attackers are declared and their triggers resolve
    pub before_blocks: bool,
    /// what resolves is a spell (and not an ability)
    pub(crate) by_spell: bool,
    /// extra turns to come, and whose turn they interrupted
    pub extra_turns: Vec<u8>,
    resume: Option<u8>,
    // --- gornog
    /// additional phases after this one, and the regular phase they interrupt
    pub more: Vec<Phase>,
    pub back: Option<Phase>,
    /// this turn: attackers untap at the beginning of each combat; creatures that can't block; a creature died
    pub throttle: bool,
    pub no_block: Vec<&'static Filter>,
    pub died: bool,
    // --- hermes
    /// the next permanent to enter is this card, face down
    face_down: Option<CardId>,
    pub phased: Vec<Phased>,
    /// creatures that come back at the next end step: player, how many
    pub returns: Vec<(u8, i32)>,
    /// who draws a card at the next upkeep
    pub draws: Vec<u8>,
    /// who countered the last spell, and whether it is exiled
    countered_by: Option<(u8, bool)>,
    /// attackers without blockers, while abilities can be used after blocks
    pub(crate) unblocked: Vec<u32>,
    /// the end step is about to begin
    pub ending: bool,
    // --- wort
    /// everyone may use instants in the end step
    pub end_step: bool,
    /// after blocks: attackers and what blocks them
    pub fights: Vec<(u32, Vec<u32>)>,
    /// what is about to be destroyed, while its controller responds
    pub(crate) doomed: Vec<u32>,
    // --- sidisi
    /// what enters next was cast
    cast_now: bool,
    /// the card just sacrificed for the spell that resolves
    sacked: Option<CardId>,
    /// the land that the next `copy_land` copies
    land_choice: Option<CardId>,
    /// somebody has a permanent that gives more mana for lands (Crypt Ghast)
    more_mana: bool,
    /// how many moments were noted; (worked out by `refresh`) what has lost its abilities, since when, and by what permanent (`cut_off`)
    moments: u32,
    /// how much of the last spell's cost was paid by tapping creatures or artifacts, not with mana
    pub(super) helped: i32,
    cuts: Vec<(usize, Moment, u32)>,
    /// (with `cuts`) what rules without a permanent say, of which it isn't known how old they are
    ageless: Vec<usize>,
    // --- brago
    /// permanents that their controllers are about to sacrifice (Reality Acid left)
    dying: Vec<u32>,
    /// The source (permanent, card) that Deflecting Palm is cast against, if that is settled.
    palm_at: Option<(u32, CardId)>,
    /// The person's seat, known to copies too (`human` isn't there).
    seated: Option<u8>,
    /// cards on their way back at the next end step: card, owner, controller
    pub comeback: Vec<(CardId, u8, u8)>,
    /// what the next flicker is for: only these permanents
    flick_only: Option<Vec<u32>>,
    /// a flicker of any number is cast to save this one, which is aimed at (Eerie Interlude)
    flick_saves: Option<u32>,
    /// the next permanent that an effect of p's own loop returns to hand
    pub(crate) send_home: Option<u32>,
    /// a trick is being cast in a fight with these blocks (None: before blocks): what it chooses is judged after the fight
    pub(crate) fighting: Option<Option<Vec<(u32, u8, Vec<u32>)>>>,
    /// a card in the active player's hand that waits for the second main phase: its mana isn't for tricks in combat
    pub(crate) awaits: Option<CardId>,
    /// the same for an ability that takes away creatures
    pub(crate) awaits_use: Option<Action>,
    /// whose graveyard an ability used in response exiles
    pub(crate) prey: Option<u8>,
    /// copies of a trigger resolve: what triggers now isn't copied
    pub(crate) copying: bool,
    /// a loop of p's that has no end is running: what it returns to hand, it returns from everybody
    pub(crate) no_end: Option<u8>,
    /// life that what was aimed at within this round of a loop will cost
    pub(crate) owing: i32,
    /// what came back since then has a higher id
    pub(crate) endless_from: u32,
    /// a sweeper is about to resolve: flickering is no answer
    sweeping: bool,
    /// flickers that resolved within this trial
    flicks: u32,
    // --- hapatra
    /// colours of the spell or ability that resolves; it is choosing a target
    by_colors: u8,
    aiming: bool,
    /// the target of the next `Fx::Wane` (0: none), chosen already
    wane_to: Option<u32>,
    /// sacrifices to Yawgmoth left in Scurry Oak's loop
    oak_steps: i32,
    /// how much Blowfly Infestation has done this turn (a counter on an opponent's creature 1, on one's own 4; a combo 1000)
    infested: i32,
    // --- alexios
    // --- lightpaws
    /// the laws in force for everybody
    pub law: u32,
    /// where the next permanent comes from, if a card in play asks; and whether it was cast
    pub place: Option<Place>,
    casting: bool,
    /// the next Aura enters attached to this, with protection from this colour
    aura_to: Option<u32>,
    aura_color: Option<u8>,
    /// colours and types of the source of the effect that is happening
    pub src_of: Option<(u8, u8)>,
    /// how the creature about to be saved would go; `sweep`: to something that doesn't target it
    doom: Option<How>,
    sweep: bool,
    /// the damage that would do it (0: something else)
    hurt: i32,
    /// this creature is being saved from a source of these colours and types: the next search looks for what does it
    peril: Option<(u32, (u8, u8))>,
    // --- shigeki
    /// no combat damage this turn
    pub fog: bool,
    /// what the next effect returns from the graveyard
    chosen: Vec<CardId>,
    pub(crate) in_loop: bool,
    /// turns in a row that began with a crowd on the battlefield
    crowd: u32,
    /// a combo is being started: whoever can counter it does
    pub(crate) in_combo: bool,
    /// what an effect "for each opponent" takes, until all of it goes at once
    held: Option<(u32, Vec<u32>)>,
    /// a commander has been put into a hand or library (stays set)
    pub(crate) astray: bool,
    /// the card whose own trigger, as it enters, a combo does itself
    silent: Option<CardId>,
    /// in a trial: the card that a search is to find (`last_steps`)
    pub(crate) quest: Option<CardId>,
    /// in a trial: energy is paid for each combat it can pay for (`runs_on`)
    pub(crate) chain: bool,
    /// the spell being cast can't be countered
    sure: bool,
    // --- irenicus
    /// cards that come back at the beginning of a player's upkeep under their control: card, owner, player
    back_to: Vec<(CardId, u8, u8)>,
    /// mana spent on the spells cast this turn: card, player, mana
    spent: Vec<(CardId, u8, i32)>,
    /// the counterspell returns the spell to hand
    rebuffed: bool,
    // --- loki
    /// the next cast's target was chosen with it (`Action::At`)
    aimed: bool,
    // --- blocks
    /// how many "you may" have come up since triggers began to resolve
    mays: u32,
    /// the spell that resolves and its only target
    lone: Option<(CardId, u32)>,
    /// opponents answer only with what takes the target away
    snatch: bool,
    /// for the log: what the last payment sacrificed for mana (`say_burnt`)
    burnt: Vec<CardId>,
    /// on a copy: how this permanent has left the battlefield (`last_moment`)
    pub(crate) parted: Option<(u32, Option<How>)>,
    /// combat damage is being dealt
    pub hitting: bool,
    // --- magar
    /// the turn of the last search by playouts, and how many there were in it (`far_choice`)
    searched: (u32, u8),
    /// noted spells cast within this copy (`cast_noted`)
    tried: u8,
    /// creatures that died this turn / the card last discarded
    pub deaths: i32,
    tossed: Option<CardId>,
    /// what the resolving spell destroys can't be regenerated
    buries: bool,
    // --- xyris
    /// whose draw step begins with the next card (that one makes no "except the first" trigger)
    step_draw: Option<u8>,
    /// a card is being cast for its miracle cost
    wondrous: bool,
    /// what enters next is no creature
    husk_now: bool,
    /// what the spell that targets something now could target
    aim_sel: Option<&'static Sel>,
    // --- alena
    /// permanents put onto the battlefield by `Fx::Follow` this turn
    followed: Vec<u32>,
    /// so many of the next additional combat phases begin with untapping the player's creatures
    wake: i32,
    /// upkeep, draw step or end step: no main phase, whatever `phase` says
    pub(crate) aside: bool,
    /// a card that is entering straight from a hand still counts as one there
    entering: i32,
    /// what happened when, for the reports: player, what, turn
    pub marks: Vec<(u8, &'static str, u32)>,
    // --- vren
    /// creatures that were exiled this turn, by who controlled them; those of them that left by a trigger of the end step
    pub vanish: [i32; 4],
    pub leaving: [i32; 4],
    leaves_late: bool,
    /// creatures have no abilities (derived)
    pub bare: bool,
    /// the triggers of this turn's end step have resolved / the end step has begun
    pub rung: bool,
    /// On a copy: this player takes all abilities away once the attackers are declared.
    pub(crate) dresser: Option<u8>,
    pub in_end: bool,
    /// a discard is being tried (`unseen`)
    pub(crate) veiling: bool,
    // --- moves
    /// what is being chosen isn't a target (`Fx::Aim` with `free`)
    pub(super) no_aim: bool,
    /// time counters for the spell that was just countered
    delayed: i32,
    // --- kastral
    /// spells that may be cast now that what exiled them has left: card, owner
    freed: Vec<(CardId, u8)>,
    /// the spell on the stack was exiled by this permanent (`plot`: and is plotted)
    snatched: Option<(u32, bool)>,
    /// a permanent is about to be taken for good, and its controller may still do something about it
    pub(crate) for_good: bool,
    /// `Rules::aim_tax` for all targets of a spell is paid
    pub(crate) aim_covered: bool,
    /// only what exiles a spell is an answer now: it can't be countered
    pub(crate) only_snatch: bool,
    // --- sephiroth
    /// what was on the permanent that left last
    relic: Option<sephiroth::Relic>,
    // --- blocks (src/blocks.rs)
    /// what the effect that happens knows: X, the event's amount and "it", for filters with a number that varies
    now: Option<(i32, i32, View, u8, View)>,
    /// the last attached permanent that left the battlefield, and what it was on
    was_on: Vec<(u32, u32)>,
    /// abilities that wait for a step
    later: Vec<blocks::Later>,
    /// what happened this turn (kept if some card asks: `Any::past`)
    pub past: Vec<(Ev, View)>,
    /// where the spell that is being cast comes from
    whence: Option<Place>,
    /// where the spell that resolves was cast from
    came: Option<Place>,
    /// more tokens instead of one are being made / the mana spent on the spell that resolves
    twin: bool,
    spent_now: i32,
    /// what enters next is the other face of this card / how much `Fx::Watch` saw move / colours of the mana paid last
    back_of: Option<CardId>,
    done: i32,
    /// creatures that died during it: a commander does so on its way to the command zone, and what is exiled instead doesn't
    slain: i32,
    hues: i32,
    // (bloom.rs)
    /// what is controlled only while something else is there: it, by what, by whom, while it has a shield counter?
    holds: Vec<(u32, u32, u8, bool)>,
    /// damage dealt to permanents this turn, by who controlled its source
    wounds: Vec<(u32, [i32; 4])>,
    /// the last payment took mana from a Treasure / it was for the spell cast last
    golden: bool,
    gold_now: bool,
    /// the spell being cast is cast for `lend_kid` as well: the card that stands for its trigger
    kid: Option<CardId>,
    // --- axonil
    /// lands tapped for mana hurt (1: only nonbasic ones), some lands make more mana (both derived)
    pub(crate) barbed: u8,
    pub(crate) lensed: bool,
    /// what runs next is a whole ability or spell, whose one target can be changed (Bolt Bend)
    pub(super) bendable: bool,
    /// the targets that such a spell may change it to, and what it has become
    pub(super) bending: Option<axonil::Bend>,
    pub(super) bent: Option<u32>,
    /// no mana was spent on the spell that is being cast
    unpaid: bool,
    /// Opal Palace's mana is in the commander that is being cast: so many counters more
    crown: i32,
    // --- sets
    /// what the last `Fx::Track` moved, as it was
    moved: Vec<View>,
    // --- moves
    /// the graveyards as they were before what resolves now was paid for, or triggered (`Any::moves`)
    before: Option<Vec<Vec<CardId>>>,
    /// cards from the top of a library that somebody is looking at, the top one last, and whose
    seen: Vec<(u8, CardId)>,
    /// what `Fx::Elect` chose
    picked: Vec<u32>,
    /// the card that was looked at on top of a library (`Goal::Stay`) has gone somewhere since
    looked: bool,
    /// the permanents that left with cards exiled with them, and those (they are in exile now)
    was_kept: Vec<(u32, Vec<(CardId, u8)>)>,
    // --- tally
    /// the counters of permanents that have left (`Any::tally`)
    was_marked: Vec<tally::Marked>,
    /// damage beyond what was lethal, since the last `Fx::Track` of that kind began
    excess: i32,
    // --- staples
    /// while something gives lands a basic land type: what each of them (by its place in `bf`) is besides (`refresh`)
    sown: Vec<u128>,
    // --- events
    /// what replaced events still do / what is shuffled into the library instead of dying / permanents whose effect replaces a card just now
    meanwhile: Vec<events::Meant>,
    /// damage as it was dealt, until everything that comes at once has been
    blows: Vec<events::Blow>,
    /// what the token copy that enters now is besides, and whether it isn't legendary
    garb: Option<Box<events::Garb>>,
    /// more than one permanent enters at the same time just now (`Game::as_one`)
    arriving: bool,
    /// the copy that is cast now has been paid for
    prepaid: bool,
    shunning: Vec<u32>,
    replacing: Vec<u32>,
    // --- xyris and ivy
    /// merged permanents: what cards they are made of, as one card each (their numbers go on where the database ends)
    piles: std::sync::Arc<Vec<ivy::Pile>>,
    /// while a play is judged: the target it would have (0: none), for what it costs
    aim_at: std::cell::Cell<u32>,
    // --- staples
    /// what whose opponents can't cast this turn
    forbidden: Vec<(u8, &'static Filter)>,
    /// High Tides this turn / permanents that have added a token to what is being created now (`Rules::mints`)
    tides: i32,
    minted: Vec<u32>,
    /// the last creature that died / a card is on its way from the battlefield into a graveyard: a creature that died?
    last_dead: u32,
    falling: Option<bool>,
    /// a Saga that got several lore counters at once: the chapter that is read
    reading: Option<i32>,
    /// losses of life since the last play or turn began
    bleeding: i32,
    /// how the card that is being cast or priced may be played (`Game::ways`)
    via: std::cell::Cell<Option<staples::Way>>,
    /// cards on their way back by Kaya's Ghostform: card, owner, for whom
    ghosts: Vec<(CardId, u8, u8)>,
    /// a counterspell has resolved (asked right after an Isochron Scepter cast one)
    struck: bool,
    /// (`Any::arms`) what the last part of src/staples.rs has to remember
    arms: staples::Arms,
    /// ... and what the part about commanders has to
    court: staples::Court,
    // --- named
    pub(crate) named: named::State,
    // --- late
    pub(crate) late: late::State,
    // --- end
}

#[macro_export]
macro_rules! say { ($g:expr, $($a:tt)*) => { if $g.log.is_some() { let s = format!($($a)*); $g.put_line(s); } } }

pub fn matches(f: &Filter, v: &View, me: u8, me_id: u32, tribe: u128) -> bool {
    f.0.is_empty() || f.0.iter().any(|f| matches_one(f, v, me, me_id, tribe))
}
#[inline]
pub(crate) fn matches_one(f: &F, v: &View, me: u8, me_id: u32, tribe: u128) -> bool {
        // --- names4 (a battle is no planeswalker)
        battles::kinds_fit(f.types, f.not_types, v.types)
            // --- sets
            && (f.sub == 0 || f.sub & v.subs != 0)
            && f.not_sub & v.subs == 0
            && f.kw & v.kw == f.kw
            && f.not_kw & v.kw == 0
            && match f.who { Who::Any => true, Who::You => v.ctrl == me, Who::Opp => v.ctrl != me }
            && !(f.other && v.id == me_id)
            && (!f.this || v.id == me_id)
            && f.token.map_or(true, |t| t == v.token)
            && f.tapped.map_or(true, |t| t == v.tapped)
            && (!f.attacking || v.attacking)
            && (!f.attacked || v.attacked)
            && (!f.commander || v.commander)
            && (!f.tribe || tribe & v.subs != 0)
            && (!f.counters || v.laden)
            && (f.colors == 0 || f.colors & v.colors != 0)
            && (!f.colorless || v.colors == 0)
            && (!f.colored || v.colors != 0)
            && (f.pow.0..=f.pow.1).contains(&v.p)
            && (f.tough.0..=f.tough.1).contains(&v.t)
            && (f.mv.0..=f.mv.1).contains(&v.mv)
            && (!f.from_hand || v.from_hand)
            && (!f.has_x || v.has_x)
            && (!f.waned || v.counters < 0 || v.pairs > 0)
            && (!f.multi || v.colors.count_ones() > 1)
            && f.legendary.map_or(true, |l| l == v.legendary)
}

#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) i: usize,
    mask: u8,
    n: i32,
    sac: bool,
    creature: bool,
    haste: bool,
    /// better saved for a spell that gets haste from it
    keep: bool,
    /// one mana of each colour instead of a choice
    each: bool,
    /// one mana of these kinds has to be paid for it from elsewhere
    filter: Option<u8>,
    /// what it can do instead, for `filter` mana
    gate: Option<Gate>,
    /// life it costs to use it for a kind of mana that isn't in `soft`
    life: i32,
    /// what it makes instead for energy or another price
    alt: Option<Other>,
    spent: i32,
    /// all of it one colour
    same: bool,
    // --- alena
    /// it does something when it pays for this spell
    first: bool,
    /// what tapping the land adds: green mana, mana of any colour
    more: (i32, i32),
    // --- blocks
    /// the price of `alt` is a charge counter from it (2: it is used)
    wear: u8,
    // --- tally
    /// how much mana `filter` asks for (0 stands for one), life for each opponent when it is used for a colour
    toll: u8,
    gift: i32,
    /// what it makes without paying life or giving any away
    soft: u8,
    /// what using it does to it and to its controller
    due: Due,
    /// what is left over of its mana is for this only
    tied: Option<&'static ManaAb>,
    // --- names4
    /// no generic mana can be paid with it
    pure: bool,
    // --- staples
    /// what tapping it adds (`Rules::tap_more`): mana of these colours, and then how much of what it can make
    adds: [u8; 8],
}
/// Another ability of a permanent that makes mana: used if the plain one won't do.
#[derive(Clone, Copy)]
pub(crate) struct Other { mask: u8, n: i32, each: bool, energy: i32, due: Due }
/// An ability that costs mana (`filter`, `toll` as in `Source`).
#[derive(Clone, Copy)]
struct Gate { mask: u8, n: i32, filter: u8, toll: u8, each: bool, due: Due }
/// What a mana ability costs or does besides its mana.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Due { sac: bool, drum: bool, minus: bool, charge: i32, gain: i32, mill: i32 }
impl Due {
    fn of(a: &ManaAb) -> Due { Due { sac: a.sac, drum: a.taps_creature, minus: a.minus, charge: a.charge, gain: a.gain, mill: a.mill } }
    fn and(self, o: Due) -> Due { Due { sac: self.sac | o.sac, drum: self.drum | o.drum, minus: self.minus | o.minus, charge: self.charge + o.charge, gain: self.gain + o.gain, mill: self.mill + o.mill } }
}
/// Mana that is only for something: its colour, how much, for what (`only`).
pub(crate) type Tied = (u8, i32, &'static ManaAb);
fn spend_tied(t: &mut Vec<Tied>, c: usize, mut n: i32) {
    for x in t.iter_mut().filter(|x| x.0 as usize == c) { let k = x.1.min(n); x.1 -= k; n -= k }
    t.retain(|x| x.1 > 0);
}
impl Source {
    /// One that makes this and costs nothing else.
    fn plain(i: usize, mask: u8) -> Source {
        Source { i, mask, n: 1, sac: false, creature: false, haste: false, keep: false, each: false, filter: None, gate: None, life: 0, alt: None, spent: 0, same: false, first: false, more: (0, 0), wear: 0, toll: 0, gift: 0, soft: 63, due: Due::default(), tied: None, adds: [0; 8], pure: false }
    }
    /// It is used in the other way. How it was used before comes back.
    fn switch(&mut self, w: Other) -> Other {
        let was = Other { mask: self.mask, n: self.n, each: self.each, energy: self.spent, due: self.due };
        (self.mask, self.n, self.each, self.spent, self.due) = (w.mask, w.n, w.each, w.energy, w.due);
        was
    }
    /// Mana that has to be paid for its own.
    fn asks(&self) -> i32 { if self.filter.is_some() { self.toll.max(1) as i32 } else { 0 } }
    /// What it can make more than that if it is used for its `gate`.
    fn gated(&self) -> i32 { self.gate.filter(|g| g.toll > 1).map_or(0, |g| (g.n - g.toll as i32 - self.all()).max(0)) }
}
impl Source {
    // --- names4 (what `Fx::Cube` leaves alone: it costs something, or needs mana itself)
    fn awkward(&self) -> bool { self.sac || self.filter.is_some() || self.life > 0 || self.due != Due::default() || self.tied.is_some() || self.each }
    fn mask(&self) -> u8 { self.mask }
    fn all(&self) -> i32 { self.n + self.more.0 + self.more.1 + if self.pours() { self.adds.iter().map(|&x| x as i32).sum::<i32>() } else { 0 } }
    // --- staples (one look: this is asked for every source of every play)
    fn pours(&self) -> bool { u64::from_ne_bytes(self.adds) != 0 }
}
/// Colours as bits, W U B R G and 32 for colourless.
pub fn mask_of(c: &str) -> u8 {
    c.chars().filter(|&c| c != 'H').fold(0, |a, c| a | COLORS.iter().position(|x| *x == c).map_or(32, |i| 1 << i))
}
/// How a cost gets paid.
pub(crate) struct Paid {
    pub(crate) used: Vec<usize>,
    pool: [i32; 6],
    haste: bool,
    pub(crate) life: i32,
    energy: i32,
    // --- blocks
    /// these lose a charge counter
    worn: Vec<u32>,
    // --- tally
    /// life that each opponent gains
    gave: i32,
    /// what comes with the mana of those that `used` names, where it isn't what the card says
    due: Vec<(usize, Due)>,
    /// (part of `pool`)
    tied: Vec<Tied>,
}
/// A power or toughness that nothing needs to double any more.
pub(crate) const HUGE: i32 = 500_000;
/// So many turns with more than 150 permanents: nobody will win this.
const CROWD: u32 = 80;
/// Is there a unit of its own for each demand (`assign` without saying which)?
fn covers(units: &[(u8, u8)], demands: &[(u8, u8)]) -> bool {
    fn try_(d: usize, units: &[(u8, u8)], demands: &[(u8, u8)], owner: &mut [u8; 128], seen: &mut u128) -> bool {
        for (u, &(m, l)) in units.iter().enumerate() {
            if m & demands[d].0 == 0 || l >= demands[d].1 || *seen >> u & 1 == 1 { continue }
            *seen |= 1 << u;
            if owner[u] == u8::MAX || try_(owner[u] as usize, units, demands, owner, seen) {
                owner[u] = d as u8;
                return true;
            }
        }
        false
    }
    let mut owner = [u8::MAX; 128];
    (0..demands.len()).all(|d| try_(d, units, demands, &mut owner, &mut 0))
}
/// Gives each demand (what may pay for it, below which level) its own unit of mana (what it can be, level).
fn assign(units: &[(u8, u8)], demands: &[(u8, u8)]) -> Option<Vec<usize>> {
    fn try_(d: usize, units: &[(u8, u8)], demands: &[(u8, u8)], owner: &mut [usize], seen: &mut u128) -> bool {
        for (u, &(m, l)) in units.iter().enumerate() {
            if m & demands[d].0 == 0 || l >= demands[d].1 || *seen >> u & 1 == 1 { continue }
            *seen |= 1 << u;
            if owner[u] == usize::MAX || try_(owner[u], units, demands, owner, seen) {
                owner[u] = d;
                return true;
            }
        }
        false
    }
    let mut owner = vec![usize::MAX; units.len()];
    for d in 0..demands.len() { if !try_(d, units, demands, &mut owner, &mut 0) { return None } }
    let mut out = vec![0; demands.len()];
    for (u, &d) in owner.iter().enumerate() { if d != usize::MAX { out[d] = u } }
    Some(out)
}

impl Game {
    pub fn new(db: &'static Db, set: &'static Settings, decks: &[usize], seed: u64) -> Game {
        let mut rng = Rng(seed.wrapping_mul(0x2545F4914F6CDD1D) ^ 0xA5A5);
        let mut any = db.any;
        for &d in decks { any |= db.decks[d].any }
        // --- names4
        #[cfg(test)]
        let any = crate::tests::alone::narrow(db, any);
        let pl = decks.iter().map(|&d| {
            let dk = &db.decks[d];
            let mut library = dk.cards.clone();
            rng.shuffle(&mut library);
            Player { experience: 0, expended: 0, emblems: vec![], rules: vec![], golds: 0, sure_beasts: false,
                deck: d as u8, alive: true, life: 40, hand: vec![], library, gy: vec![], exile: vec![], pool: [0; 6],
                land_drops: 0, cmd_zone: true, tax: 0, cmd_dmg: [0; 4], partner_zone: dk.partner.is_some(), partner_tax: 0, partner_dmg: [0; 4], dmg_turn: 0, entered: 0,
                gy_cards: dk.cards.iter().any(|&c| db.cards[c as usize].gy) || db.cards[dk.commander as usize].r.rests, out_turn: 0, greedy: false, mull: Mull::Table, drawn: 0, known_top: false,
                // --- giada
                no_target: false,
                // --- sai
                // --- gisa
                gy_open: false,
                // --- ghalta
                // --- zaffai
                pool_spells: 0, pool_stays: 0, pool_keeps: [0; 6], tied: vec![], spells: 0, suspended: vec![], gone: vec![], surge: vec![], emblem: false,
                // --- borg
                fallen: vec![], next_less: vec![], attacked: 0, topped: false,
                // --- satya
                energy: 0, energy_paid: 0, jump: vec![],
                // --- gornog
                times: 1, loot: vec![], hits: vec![],
                // --- hermes
                plan: None, reshuffle: dk.cards.iter().any(|&c| db.cards[c as usize].r.reshuffle || db.cards[c as usize].r.reshuffle_all),
                // --- wort
                stacked: vec![],
                // --- sidisi
                paradigm: vec![], sought: 0.0, masked: None, voided: 0, fees: dk.cards.iter().any(|&c| db.cards[c as usize].r.mana.iter().any(|a| a.fee > 0)),
                // --- brago
                levy: 0, flash: false, spinning: false,
                // --- hapatra
                poison: 0, veiled: false, watches_grave: dk.cards.iter().any(|&c| db.cards[c as usize].trig_mask & 1 << Ev::LeaveGrave as u32 != 0), grave_seen: vec![],
                // --- alexios
                // --- lightpaws
                cast_all: 0, cast_non: 0, law: 0, grace: None, hexed: false, no_dmg: 0,
                // --- shigeki
                owes: vec![], veil: false, cast_colors: 0, stays_down: false, loops: 0, endless: false,
                // --- irenicus
                beaten: false, healed: false, sculpt: 0,
                // --- loki
                pierce: false, flashy: vec![],
                // --- magar
                cast_mv: 0,
                // --- xyris
                landed: 0,
                // --- alena
                cast_peak: 0, newcomers: 0,
                // --- kastral
                aegis: None, calm: false, face_down: vec![],
                // --- vren
                void: vec![], blessed: false, moon: vec![], hushed: 0, ring: 0,
                // --- sephiroth
                rests: false, story: false, raiders: 0, haste_next: false, palms: vec![], chained: vec![],
                // --- axonil
                woke_at: 40, gained: 0, scorched: 0, seared: 0, parched: false,
                // --- xyris and ivy
                many_legends: false,
                // --- staples
                haven: false, fixed: None, sure_next: false, pile_seen: vec![], fresh: vec![], laid: vec![], opened: vec![], boundless: false, sealed: false, approaches: 0, emptying: false, unread: false, tinker: false, ink: None, rad: 0, pitched: vec![], sunk: vec![], bent: 0,
                // --- end
            }
        }).collect();
        Game {
            fog: false, chosen: vec![], no_end: None, endless_from: 0, owing: 0, in_loop: false, crowd: 0, in_combo: false, held: None, astray: false, silent: None, quest: None, chain: false, sure: false, followed: vec![], wake: 0, aside: false, entering: 0, marks: vec![],
            assimilating: false,
            db, any, set, rng, pl, bf: vec![], turn: 0, active: 0, phase: Phase::Main1, monarch: None, extra_combat: 0,
            next_id: 1, depth: 0, hidden: false, tape: None, playout: false, queue: vec![], between: None, log: None, stats: Stats::default(), mc: None, second: None, over: false, passed: false, fizzled: false, copy_choice: None, token_copy: None, declaring: false, snaps: None, human: None,
            stack: vec![], casts: 0, copies_paid: 0, from_hand: false, force: None, volley_at: None, hunt: None, breaking: false, aim: None, keep: Default::default(), apart: Default::default(), flicked: false, lean: false,
            token_pt: None, before_blocks: false, by_spell: false, extra_turns: vec![], resume: None,
            more: vec![], back: None, throttle: false, no_block: vec![], died: false,
            cast_now: false, sacked: None, land_choice: None, more_mana: false, moments: 0, helped: 0, cuts: vec![], ageless: vec![],
            face_down: None, phased: vec![], returns: vec![], draws: vec![], countered_by: None, unblocked: vec![], ending: false,
            // --- lightpaws
            law: 0, place: None, casting: false, aura_to: None, aura_color: None, src_of: None, doom: None, sweep: false, hurt: 0, peril: None,
            by_colors: 0, aiming: false, wane_to: None, infested: 0, oak_steps: 0,
            freed: vec![], snatched: None, for_good: false, aim_covered: false, only_snatch: false,
            // --- sephiroth
            relic: None,
            // --- blocks
            now: None, was_on: vec![], was_marked: vec![], later: vec![], past: vec![], whence: None, came: None, twin: false, spent_now: 0, back_of: None, done: 0, slain: 0, moved: vec![], before: None, seen: vec![], picked: vec![], looked: false, was_kept: vec![], excess: 0, sown: vec![], hues: 0,
            // --- xyris and ivy
            piles: Default::default(), aim_at: Default::default(),
            // --- staples
            blows: vec![], prepaid: false, garb: None, arriving: false, meanwhile: vec![], shunning: vec![], replacing: vec![], forbidden: vec![], tides: 0, minted: vec![], last_dead: 0, falling: None, reading: None, bleeding: 0, via: Default::default(), ghosts: vec![], struck: false, arms: Default::default(), court: Default::default(), named: Default::default(), late: Default::default(),
            doomed: vec![], comeback: vec![], flick_only: None, flick_saves: None, send_home: None, fighting: None, awaits: None, awaits_use: None, prey: None, copying: false, sweeping: false, flicks: 0,
            end_step: false, fights: vec![], dying: vec![], palm_at: None, seated: None,
            holds: vec![], wounds: vec![], golden: false, gold_now: false, kid: None,
            // --- xyris
            step_draw: None, wondrous: false, husk_now: false, aim_sel: None,
            // --- loki
            aimed: false, mays: 0, lone: None, snatch: false, burnt: vec![], parted: None, hitting: false,
            // --- magar
            searched: (0, 0), tried: 0, deaths: 0, tossed: None, buries: false,
            // --- irenicus
            back_to: vec![], spent: vec![], rebuffed: false,
            // --- vren
            vanish: [0; 4], leaving: [0; 4], leaves_late: false, bare: false, rung: false, dresser: None, in_end: false, veiling: false, no_aim: false, delayed: 0,
            // --- axonil
            barbed: 0, lensed: false, unpaid: false, crown: 0, bendable: false, bending: None, bent: None,
        }
    }
    /// Turns k random cards of p's library that are among `cut` into random ones of `add`, in place: the shuffle stays the same,
    /// and a larger k changes the same cards and more.
    pub fn swap_cards(&mut self, p: usize, cut: &[CardId], add: &[CardId], k: usize, seed: u64) {
        let mut r = Rng(seed ^ 0x5AFE_CA2D);
        let mut at: Vec<usize> = (0..self.pl[p].library.len()).filter(|&i| cut.contains(&self.pl[p].library[i])).collect();
        r.shuffle(&mut at);
        at.reverse();
        for i in at.into_iter().take(k) { self.pl[p].library[i] = add[r.below(add.len())] }
    }
    pub fn put_line(&mut self, s: String) {
        if self.snaps.is_some() { let x = self.snap(); self.snaps.as_mut().unwrap().push(x) }
        if let Some(l) = &mut self.log { l.push(s) }
    }
    /// A copy without the log.
    pub fn shallow(&self) -> Game {
        Game {
            holds: self.holds.clone(), wounds: self.wounds.clone(), golden: self.golden, gold_now: self.gold_now, kid: None,
            now: self.now, was_on: self.was_on.clone(), was_marked: self.was_marked.clone(), later: self.later.clone(), past: self.past.clone(), whence: self.whence, came: self.came, twin: self.twin, spent_now: self.spent_now, back_of: self.back_of, done: self.done, slain: self.slain, moved: self.moved.clone(), before: self.before.clone(), seen: self.seen.clone(), picked: self.picked.clone(), looked: self.looked, was_kept: self.was_kept.clone(), excess: self.excess, sown: self.sown.clone(), hues: self.hues,
            fog: self.fog, chosen: vec![], no_end: self.no_end, endless_from: self.endless_from, owing: self.owing, in_loop: false, crowd: 0, in_combo: false, held: None, astray: self.astray, silent: None, quest: self.quest, chain: self.chain, sure: false, followed: vec![], wake: self.wake, aside: self.aside, entering: self.entering, marks: vec![],
            aimed: false, mays: self.mays, lone: self.lone, snatch: false, burnt: vec![], parted: None, hitting: self.hitting,
            assimilating: false,
            db: self.db, any: self.any, set: self.set, rng: self.rng.clone(), pl: self.pl.clone(), bf: self.bf.clone(), turn: self.turn,
            active: self.active, phase: self.phase, monarch: self.monarch, extra_combat: self.extra_combat, next_id: self.next_id,
            depth: self.depth, hidden: self.hidden, queue: self.queue.clone(), between: None, log: None, stats: self.stats.clone(), mc: self.mc, second: None,
            tape: None, playout: self.playout, over: self.over, passed: self.passed, fizzled: self.fizzled, copy_choice: None, token_copy: None, declaring: self.declaring, snaps: None, human: None,
            stack: self.stack.clone(), casts: self.casts, copies_paid: 0, from_hand: false, force: None, volley_at: None, hunt: self.hunt, breaking: self.breaking, aim: None, keep: Default::default(), apart: Default::default(), flicked: false, lean: false,
            token_pt: None, before_blocks: self.before_blocks, by_spell: self.by_spell, extra_turns: self.extra_turns.clone(), resume: self.resume,
            more: self.more.clone(), back: self.back, throttle: self.throttle, no_block: self.no_block.clone(), died: self.died,
            cast_now: false, sacked: self.sacked, land_choice: None, more_mana: self.more_mana, moments: self.moments, helped: self.helped, cuts: self.cuts.clone(), ageless: self.ageless.clone(),
            face_down: None, phased: self.phased.clone(), returns: self.returns.clone(), draws: self.draws.clone(), countered_by: None, unblocked: self.unblocked.clone(), ending: false,
            // --- lightpaws
            law: self.law, place: None, casting: false, aura_to: self.aura_to, aura_color: self.aura_color, src_of: self.src_of, doom: self.doom, sweep: self.sweep, hurt: self.hurt, peril: self.peril,
            by_colors: self.by_colors, aiming: false, wane_to: None, infested: self.infested, oak_steps: self.oak_steps,
            // --- xyris
            step_draw: self.step_draw, wondrous: self.wondrous, husk_now: false, aim_sel: None,
            freed: self.freed.clone(), snatched: None, for_good: false, aim_covered: self.aim_covered, only_snatch: false,
            // --- sephiroth
            relic: self.relic.clone(),
            // --- xyris and ivy
            piles: self.piles.clone(), aim_at: self.aim_at.clone(),
            // --- staples
            blows: self.blows.clone(), prepaid: false, garb: None, arriving: false, meanwhile: self.meanwhile.clone(), shunning: vec![], replacing: self.replacing.clone(), forbidden: self.forbidden.clone(), tides: self.tides, minted: self.minted.clone(), last_dead: self.last_dead, falling: self.falling, reading: self.reading, bleeding: self.bleeding, via: Default::default(), ghosts: self.ghosts.clone(), struck: false, arms: self.arms.clone(), court: self.court.clone(), named: self.named.clone(), late: self.late.clone(),
            doomed: self.doomed.clone(), comeback: self.comeback.clone(), flick_only: None, flick_saves: None, send_home: None, fighting: None, awaits: None, awaits_use: None, prey: None, copying: self.copying, sweeping: false, flicks: 0,
            end_step: self.end_step, fights: self.fights.clone(), dying: self.dying.clone(), palm_at: self.palm_at, seated: self.human.as_ref().map(|h| h.seat).or(self.seated),
            // --- magar
            searched: self.searched, tried: if self.depth == 0 { 0 } else { self.tried }, deaths: self.deaths, tossed: self.tossed, buries: self.buries,
            // --- irenicus
            back_to: self.back_to.clone(), spent: self.spent.clone(), rebuffed: self.rebuffed,
            // --- vren
            vanish: self.vanish, leaving: self.leaving, leaves_late: self.leaves_late, bare: self.bare, rung: self.rung, dresser: self.dresser, in_end: self.in_end, veiling: self.veiling, no_aim: self.no_aim, delayed: 0,
            // --- axonil
            barbed: self.barbed, lensed: self.lensed, unpaid: self.unpaid, crown: 0, bendable: false, bending: None, bent: None,
        }
    }
    pub fn def(&self, c: CardId) -> &'static Card {
        match self.db.cards.get(c as usize) { Some(d) => d, None => self.pile(c).card }
    }
    pub fn hot(&self, c: CardId) -> &'static Hot {
        match self.db.hot.get(c as usize) { Some(d) => d, None => self.pile(c).hot }
    }
    /// The permanents (with their abilities) that have this rare rule, a bit of `Hot::rare`.
    pub fn rare(&self, bit: u32) -> impl Iterator<Item = &Perm> {
        self.bf[..if self.any.rare & bit == 0 { 0 } else { self.bf.len() }].iter().filter(move |m| !m.blank && self.hot(m.card).rare & bit != 0)
    }
    pub fn name(&self, p: u8) -> String {
        format!("P{} {}", p + 1, self.db.decks[self.pl[p as usize].deck as usize].slug)
    }
    pub fn deck(&self, p: u8) -> &'static Deck {
        &self.db.decks[self.pl[p as usize].deck as usize]
    }
    pub fn opps(&self, p: u8) -> Vec<u8> {
        // in turn order after p
        let n = self.pl.len() as u8;
        (1..n).map(|k| (p + k) % n).filter(|&q| self.pl[q as usize].alive).collect()
    }
    pub fn view(&self, i: usize) -> View {
        let m = &self.bf[i];
        let d = self.hot(self.looks(m));
        View { id: m.id, card: m.card, ctrl: m.ctrl, owner: m.owner, types: m.types, subs: m.subs, kw: m.kw, colors: if self.named.drab { 0 } else if m.motley != 0 { m.motley } else if let Some(k) = m.shapes.iter().rev().find_map(|s| s.colors) { k } else if m.moon { 0 } else if m.lizard { 16 } else { d.colors }, p: m.p,
               t: m.t, mv: d.mv, token: self.hot(m.real()).token || m.myriad || m.copy, tapped: m.tapped, attacking: m.attacking.is_some(), attacked: m.attacked,
               counters: m.counters, charge: m.charge, commander: self.is_commander(m), from_hand: m.from_hand, has_x: d.has_x, pairs: m.pairs, legendary: d.legendary && !m.common || m.shapes.iter().any(|s| s.noble) || m.ring.is_some(), noted: m.noted, whence: None, real: self.card_of(m), laden: Self::marked(m) }
    }
    /// See `View::real`; of a merged permanent all of it, as one card (`parts`).
    fn card_of(&self, m: &Perm) -> CardId {
        if !m.pile.is_empty() { return if m.pile.iter().any(|x| x.real.is_some()) { m.card } else { NO_CARD } }
        let k = m.real();
        if m.myriad || m.copy || self.hot(k).token { NO_CARD } else { k }
    }
    /// A card that isn't on the battlefield, its */* not counted.
    pub(crate) fn plain_view(&self, c: CardId, p: u8) -> View {
        let d = self.def(c);
        View { id: 0, card: c, ctrl: p, owner: p, types: d.types, subs: d.subs, kw: d.kw, colors: if self.named.drab { 0 } else { d.colors }, p: d.p, t: d.t,
               mv: d.mv, token: false, tapped: false, attacking: false, attacked: false, counters: 0, charge: 0, commander: self.deck(p).leads(c), from_hand: false, has_x: d.cost.x > 0, pairs: 0, legendary: d.legendary, noted: None, whence: None, real: if d.token { NO_CARD } else { c }, laden: false }
    }
    pub fn card_view(&self, c: CardId, p: u8) -> View {
        let mut v = self.plain_view(c, p);
        // */* counts everywhere, not only on the battlefield
        if let Some(k) = &self.def(c).r.pt {
            let k = self.num(k, &self.ctx(p, v));
            (v.p, v.t) = (k, k);
        }
        // --- blocks (creature spells and cards that are every creature type)
        if self.any.nexus && v.types & CREATURE != 0 && self.has(p, |r| r.nexus) { v.subs |= !self.db.other_types }
        // --- names4
        if self.any.named && v.types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.kindles) { v.subs |= self.deck(p).tribe }
        // --- named5
        if self.any.named { self.seen_as(&mut v, p) }
        v
    }
    pub fn is_commander(&self, m: &Perm) -> bool {
        if !m.pile.is_empty() { return m.pile.iter().any(|x| x.real.is_some_and(|c| self.deck(m.owner).leads(c))) }
        !m.myriad && !m.copy && self.deck(m.owner).leads(m.real())
    }
    pub fn idx(&self, id: u32) -> Option<usize> {
        self.bf.iter().position(|m| m.id == id)
    }
    pub fn fits(&self, f: &Filter, v: &View, me: u8, me_id: u32) -> bool {
        // --- blocks
        if f.0.iter().any(|x| x.more.is_some()) { return f.0.iter().any(|x| self.fits_more(x, v, me, me_id)) }
        if !matches(f, v, me, me_id, self.deck(me).tribe) { return false }
        // (each line below asks for one of these)
        if !f.0.iter().any(|x| x.bearer | x.fighting | x.snow | x.ours | x.foe | x.blocking | x.at_you | x.fresh | x.drowns | x.kin | x.led_color) { return true }
        (!f.0.iter().any(|x| x.bearer) || self.bearer_of(me_id) == Some(v.id))
            && (!f.0.iter().any(|x| x.fighting) || self.idx(v.id).is_some_and(|i| self.bf[i].attacking.is_some() || self.bf[i].blocking))
            && (!f.0.iter().any(|x| x.snow) || self.def(v.card).snow)
            // --- kastral
            && (!f.0.iter().any(|x| x.ours) || v.ctrl == me || self.is_human(me))
            && (!f.0.iter().any(|x| x.foe) || self.is_human(me) || self.aim.is_some() || self.idx(v.id).is_some_and(|i| self.unwanted(i, me)))
            && (!f.0.iter().any(|x| x.blocking) || self.idx(v.id).is_some_and(|i| self.bf[i].blocking))
            && (!f.0.iter().any(|x| x.at_you) || self.idx(v.id).is_some_and(|i| self.bf[i].attacking == Some(me)))
            // --- vren
            && (!f.0.iter().any(|x| x.fresh) || self.idx(v.id).is_some_and(|i| self.bf[i].born == self.turn))
            && (!f.0.iter().any(|x| x.drowns) || self.pl[v.ctrl as usize].gy.len() as i32 >= v.mv)
            && (!f.0.iter().any(|x| x.kin) || v.colors & self.legend_colours(me) != 0)
            // --- axonil
            && (!f.0.iter().any(|x| x.led_color) || v.colors & self.deck(me).colors != 0)
    }
    /// `fits` for the permanent at i; most are ruled out without making a view.
    pub fn fits_at(&self, f: &Filter, i: usize, me: u8, me_id: u32) -> bool {
        let m = &self.bf[i];
        let near = |f: &F| battles::kinds_fit(f.types, f.not_types, m.types) && (f.sub == 0 || f.sub & m.subs != 0)
            && match f.who { Who::Any => true, Who::You => m.ctrl == me, Who::Opp => m.ctrl != me } && !(f.other && m.id == me_id);
        // (a loop: `any` isn't inlined here, and this is asked more often than anything else)
        let mut fits = f.0.is_empty();
        for x in &f.0 { if near(x) { fits = true; break } }
        if !fits { return false }
        // (nothing else is asked)
        if f.0.iter().all(|f| f.plain) {
            // (more than a million power, or less than minus a million, is out of the range that stands for "any")
            if cfg!(test) { assert!(self.fits(f, &self.view(i), me, me_id) || m.p.max(m.t) > 1_000_000 || m.p.min(m.t) < -1_000_000, "{f:?} {:?}", self.view(i)) }
            return true;
        }
        self.fits(f, &self.view(i), me, me_id)
    }
    pub fn count(&self, f: &Filter, me: u8, me_id: u32) -> i32 {
        (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, me_id)).count() as i32
    }

    // ---- numbers and conditions
    pub fn num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::Lit(k) => *k,
            Num::X => c.x,
            Num::Count(f) => self.count(f, c.ctrl, c.src.id)
                - c.used.iter().filter(|&&u| self.idx(u).map_or(false, |i| (c.src.id != u && c.x == 0 || c.n == BEFORE) && c.counting && self.fits_at(f, i, c.ctrl, c.src.id))).count() as i32,
            Num::GyCount(f) => self.lying(f, c.ctrl, c),
            Num::MaxPower => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & CREATURE != 0).map(|m| m.p).max().unwrap_or(0).max(0),
            // (a removal found no target: there is no "it")
            Num::ItPower | Num::ItTough | Num::ItMv if c.used.last() == Some(&MISSED) => 0,
            Num::ItPower => self.idx(c.it.id).map_or(c.it.p, |i| self.bf[i].p).max(0),
            Num::ItTough => self.idx(c.it.id).map_or(c.it.t, |i| self.bf[i].t).max(0),
            Num::SrcPower => self.idx(c.src.id).map_or(c.src.p, |i| self.bf[i].p).max(0),
            Num::OppTappedLands => self.bf.iter().filter(|m| m.ctrl != c.ctrl && m.tapped && self.def(m.card).types & LAND != 0).count() as i32,
            Num::Life => self.pl[c.ctrl as usize].life,
            Num::Hand => self.pl[c.ctrl as usize].hand.len() as i32,
            Num::AttackPower => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.attacking.is_some()).map(|m| m.p).sum(),
            Num::Half(k) => self.num(k, c) / 2,
            Num::Times(k, n) => k * self.num(n, c),
            Num::Plus(a, b) => self.num(a, c) + self.num(b, c),
            Num::PowerSum(f) => (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].p.max(0)).sum(),
            Num::Amount => c.n,
            Num::ItCounters => self.idx(c.it.id).map_or(c.it.counters, |i| self.bf[i].counters),
            Num::SrcCounters => self.idx(c.src.id).map_or(c.src.counters, |i| self.bf[i].counters),
            Num::Charge => self.idx(c.src.id).map_or(c.src.charge, |i| self.bf[i].charge),
            Num::Attackers => self.bf.iter().filter(|m| m.attacking.is_some()).count() as i32,
            Num::Drawn => self.pl[c.that as usize].drawn,
            Num::Opps => self.opps(c.ctrl).len() as i32,
            // --- giada
            Num::OppsMoreCards => self.opps(c.ctrl).iter().filter(|&&q| self.pl[q as usize].hand.len() > self.pl[c.ctrl as usize].hand.len()).count() as i32,
            Num::SameLands => {
                let l: Vec<CardId> = self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & LAND != 0).map(|m| m.card).collect();
                l.iter().map(|x| l.iter().filter(|y| *y == x).count()).max().unwrap_or(0) as i32
            }
            // --- sai
            // --- gisa
            Num::AllGyCount(f) => (0..self.pl.len() as u8).map(|q| self.lying(f, q, c)).sum(),
            Num::OppGyCount(f) => self.opps(c.ctrl).iter().map(|&q| self.lying(f, q, c)).sum(),
            Num::DevotionBlack => self.bf.iter().filter(|m| m.ctrl == c.ctrl).map(|m| self.def(m.card).cost.c[2] as i32).sum(),
            Num::NonbasicDiscount => {
                let basic = |m: &Perm| self.def(m.card).types & BASIC != 0;
                let many = self.opps(c.ctrl).iter().any(|&q| self.bf.iter().filter(|m| m.ctrl == q && m.types & LAND != 0 && !basic(m)).count() >= 4);
                if many { 4 } else { 0 }
            }
            // --- ghalta
            Num::AttackingYou => self.bf.iter().filter(|m| m.attacking == Some(c.ctrl)).count() as i32,
            Num::Removed => c.used.iter().filter(|&&u| self.idx(u).is_none()).count() as i32,
            Num::CommanderMv => self.deck(c.ctrl).both().map(|k| self.def(k).mv).max().unwrap_or(0),
            // --- zaffai
            Num::ItMv => c.it.mv,
            Num::OppHand => self.opps(c.ctrl).iter().map(|&q| self.pl[q as usize].hand.len() as i32).max().unwrap_or(0),
            Num::GyMv(f) => self.pl[c.ctrl as usize].gy.iter().filter(|&&k| self.fits(f, &self.plain_view(k, c.ctrl), c.ctrl, 0)).map(|&k| self.def(k).mv).sum(),
            Num::Exiled(f) => {
                let q = &self.pl[c.ctrl as usize];
                let own = q.gone.iter().chain(q.exile.iter().map(|e| &e.card)).chain(q.suspended.iter().map(|s| &s.0)).chain(self.bf.iter().filter(|m| m.owner == c.ctrl).filter_map(|m| m.hidden.as_ref()));
                own.filter(|&&k| self.fits(f, &self.plain_view(k, c.ctrl), c.ctrl, 0)).count() as i32
            }
            Num::Spells => self.pl[c.ctrl as usize].spells,
            Num::HiddenMv => self.idx(c.src.id).and_then(|i| self.bf[i].hidden).map_or(0, |k| self.def(k).mv),
            Num::TargetMv => self.stack.iter().rev().find(|s| s.card != c.src.card).map_or(0, |s| s.mv),
            Num::When(n, k) => if self.cond(k, c) { *n } else { 0 },
            // --- borg
            Num::OppsAttacked => self.pl[c.ctrl as usize].attacked.count_ones() as i32,
            // --- satya
            Num::Energy => self.pl[c.ctrl as usize].energy,
            Num::EnergyPaid => self.pl[c.ctrl as usize].energy_paid,
            // --- gornog
            // --- hermes
            // --- wort
            // --- sidisi
            Num::SameType => self.same_type(c.that),
            Num::LegendCreatures => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & CREATURE != 0 && self.is_legend(m)).count() as i32,
            // --- brago
            Num::DevotionBlue => self.bf.iter().filter(|m| m.ctrl == c.ctrl && !m.moon).map(|m| self.def(m.card).cost.c[1] as i32).sum(),
            Num::LegendaryCreatures => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & CREATURE != 0 && self.is_legend(m)).count() as i32,
            // --- hapatra
            Num::ItPlus => { let v = self.idx(c.it.id).map_or(c.it, |i| self.view(i)); v.counters.max(0) + v.pairs }
            Num::ItMinus => { let v = self.idx(c.it.id).map_or(c.it, |i| self.view(i)); (-v.counters).max(0) + v.pairs }
            Num::SrcCharge => c.src.charge,
            // --- alexios
            Num::CommanderCasts => { let q = &self.pl[c.ctrl as usize]; (q.tax + q.partner_tax) / 2 }
            // --- lightpaws
            // --- shigeki
            Num::HandCount(f) => self.pl[c.ctrl as usize].hand.iter().filter(|&&k| self.fits(f, &self.plain_view(k, c.ctrl), c.ctrl, 0)).count() as i32,
            Num::BlackPerms => self.opps(c.ctrl).iter().map(|&q| (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.view(i).colors & 4 != 0).count() as i32).max().unwrap_or(0),
            // --- irenicus
            // --- loki
            Num::Namesakes => self.pl[c.ctrl as usize].gy.iter().filter(|&&k| k == c.src.card).count() as i32,
            // --- magar
            Num::Deaths => self.deaths,
            Num::OthersMv => (self.pl[c.ctrl as usize].cast_mv - c.src.mv).max(0),
            // --- xyris
            Num::DevotionRed => self.bf.iter().filter(|m| m.ctrl == c.ctrl && !m.moon).map(|m| self.def(m.card).cost.c[3] as i32).sum(),
            Num::RockMana => self.rock_mana(c.ctrl),
            Num::Twins(f) => self.same_names(f, c),
            Num::Lore(f) => (0..self.bf.len()).filter(|&i| !self.def(self.bf[i].card).r.chapters.is_empty() && self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].charge).sum(),
            Num::Tempted => self.pl[c.ctrl as usize].ring as i32,
            Num::MaxPowerOf(f) => (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].p).max().unwrap_or(0).max(0),
            Num::AttackingKin => self.attacking_kin(c.it.id),
            // --- alena
            Num::FreshPower => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & CREATURE != 0 && m.born == self.turn).map(|m| m.p).max().unwrap_or(0).max(0),
            Num::AttackMax => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.attacking.is_some()).map(|m| m.p).max().unwrap_or(0).max(0),
            // (one that entered attacking was never declared)
            Num::DeclaredMax => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.attacking.is_some() && m.attacked).map(|m| m.p).max().unwrap_or(0).max(0),
            Num::OppCreatures => self.opps(c.ctrl).iter().map(|&q| self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).count() as i32).max().unwrap_or(0),
            Num::AllHands => self.pl.iter().filter(|q| q.alive).map(|q| q.hand.len() as i32).sum::<i32>() + self.entering,
            Num::CastMv => self.pl[c.ctrl as usize].cast_peak,
            Num::Newcomers => self.pl[c.ctrl as usize].newcomers,
            Num::ToughSum(f) => (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].t.max(0)).sum(),
            // --- kastral
            Num::SpellsCast => self.pl[c.ctrl as usize].cast_all,
            // --- vren
            Num::Vanished => self.vanished(c.ctrl),
            // --- sephiroth
            Num::Raiders => self.pl[c.ctrl as usize].raiders,
            // --- blocks
            // --- named3, names4, late
            Num::ItGrowth => self.third_num(n, c),
            // --- named5
            Num::ThirdUp(_) | Num::Pow2(_) | Num::ItGap | Num::SrcKinds | Num::Rad | Num::AllRad | Num::Hits | Num::OppsStruck | Num::HurtTurn | Num::Mutated | Num::GrownTurn | Num::GoldPaid | Num::SnowPaid | Num::WokeTurn | Num::MarkedGy | Num::UnderMv | Num::Silvers => self.fifth_num(n, c),
            Num::HandPower(_) | Num::Pool(_) | Num::Dungeons(_) => self.names4_num(n, c),
            Num::Kept(_) | Num::Warps | Num::ExiledOpp(_) => self.num_late(n, c),
            Num::BeastMana | Num::TopTo(_) | Num::Stormed | Num::OppGyTypes | Num::OppExcess | Num::MaxMv(_) | Num::MvSum(_) | Num::Past(..) | Num::LifeGained | Num::Experience | Num::ManaSpent | Num::ThatLife | Num::OppsWith(_) | Num::HalfUp(_) | Num::Most(..) | Num::Names(_) | Num::ColorsOf(_) | Num::Domain | Num::OppsMoreLands | Num::CommanderMvHere | Num::Done | Num::Converge | Num::Came(..) | Num::BeforePast(_) | Num::Spent | Num::Speed | Num::Equips | Num::ExileMv => self.num_blocks(n, c),
            Num::Level | Num::Ticks | Num::Golds | Num::ThatHand | Num::Attacked => self.num_bloom(n, c),
            // --- axonil
            Num::Scorched => (0..self.pl.len()).filter(|&q| q != c.ctrl as usize).map(|q| self.pl[q].scorched).sum(),
            Num::Seared => self.pl[c.ctrl as usize].seared,
            Num::OppsLost => (0..self.pl.len()).filter(|&q| q != c.ctrl as usize).map(|q| self.life_lost(q)).sum(),
            // --- sets
            Num::Of(..) | Num::OppsIf(_) | Num::Pick(_) | Num::Devotion(_) | Num::Library | Num::Poison | Num::LifeLost | Num::SrcTough | Num::SrcMarks | Num::ItMarks | Num::MaxTough(_) | Num::GyTypes(_) | Num::AllGyTypes(_) | Num::Kinds(..) | Num::ItColors | Num::Party | Num::Excess | Num::Moved(..) => self.num_sets(n, c),
            // --- moves
            // --- tally
            Num::SrcMark(_) | Num::ItMark(_) | Num::MarksOn(..) => self.num_tally(n, c),
            // --- xyris and ivy
            Num::AurasOn => self.worn_by(c.src.id, false),
            Num::GearOn => self.worn_by(c.src.id, true),
            // --- staples
            Num::MyTurns => self.stats.turns[c.ctrl as usize] as i32,
            Num::OppLost => self.opps(c.ctrl).into_iter().map(|q| self.life_lost(q as usize)).max().unwrap_or(0),
            Num::MostLost => (0..self.pl.len()).filter(|&q| self.pl[q].alive).map(|q| self.life_lost(q)).max().unwrap_or(0),
            Num::OppCasts => self.opps(c.ctrl).into_iter().map(|q| self.pl[q as usize].cast_all).max().unwrap_or(0),
            Num::BearerCounters => self.idx(c.src.id).and_then(|i| self.idx(self.bf[i].attached)).map_or(0, |i| self.bf[i].counters.max(0)),
            // --- end
        }
    }
    /// A trigger's condition as it resolves. What it asked about the event itself (the second card this turn) isn't asked again.
    fn still(&self, k: &Cond, c: &Ctx) -> bool {
        let once = |k: &Cond| matches!(k, Cond::FirstAttack | Cond::AtPlayer | Cond::AtBattle | Cond::MostLife | Cond::ItIsYours | Cond::SecondCard | Cond::IntoYours | Cond::SecondSpell | Cond::ThatMoreLands | Cond::CombatDamage | Cond::Golden | Cond::FirstGain | Cond::Unpaid | Cond::FirstNoncreature | Cond::FirstLoss | Cond::FromElsewhere | Cond::FirstCombat | Cond::FirstSpell | Cond::SrcAttacking);
        match k {
            Cond::And(a, b) => self.still(a, c) && self.still(b, c),
            Cond::Not(a) if once(a) => true,
            // --- events
            Cond::AsItWas(_) | Cond::SpellIs(_) | Cond::YouPut => true,
            // --- sets (what the source was as it left isn't asked again: nothing is attached to it any more)
            Cond::SrcIs(_) if c.src.id != 0 && self.idx(c.src.id).is_none() => true,
            Cond::Not(a) if matches!(**a, Cond::SrcIs(_)) && c.src.id != 0 && self.idx(c.src.id).is_none() => true,
            _ => once(k) || self.cond(k, c),
        }
    }
    pub fn cond(&self, k: &Cond, c: &Ctx) -> bool {
        let me = c.ctrl;
        match k {
            Cond::Ge(n, k) => self.num(n, c) >= *k,
            Cond::Le(n, k) => self.num(n, c) <= *k,
            Cond::Monarch => self.monarch == Some(me),
            Cond::Commander => self.bf.iter().any(|m| m.ctrl == me && m.owner == me && self.is_commander(m)),
            Cond::Celebration => self.pl[me as usize].entered >= 2,
            Cond::InHand(f) => self.pl[me as usize].hand.iter().any(|&h| self.fits(f, &self.card_view(h, me), me, 0)),
            Cond::Behold(f) => self.count(f, me, c.src.id) > 0
                || self.pl[me as usize].hand.iter().any(|&h| self.fits(f, &self.card_view(h, me), me, 0)),
            Cond::MostLife => self.most_life(c.that),
            Cond::FirstAttack => self.most_life(c.that) && self.idx(c.src.id).map_or(false, |i| !self.bf[i].attacked),
            Cond::OppDamaged(n) => (0..self.pl.len()).any(|q| q as u8 != me && self.pl[q].dmg_turn >= *n),
            Cond::Not(k) => !self.cond(k, c),
            Cond::Both(k) => self.cond(&k[0], c) && self.cond(&k[1], c),
            Cond::And(a, b) => self.cond(a, c) && self.cond(b, c),
            Cond::ThatIsYou => c.that == me,
            // --- names4
            Cond::AtPlayer => self.idx(if c.it.id != 0 { c.it.id } else { c.src.id }).is_some_and(|i| self.bf[i].at == 0),
            Cond::AtBattle => self.idx(if c.it.id != 0 { c.it.id } else { c.src.id }).and_then(|i| self.idx(self.bf[i].at)).is_some_and(|k| is_battle(self.bf[k].types)),
            Cond::YourTurn => self.active == me,
            // --- giada
            Cond::ItIs(f) => c.it.id != crate::game::blocks::NOTHING && self.fits(f, &self.idx(c.it.id).map_or(c.it, |i| self.view(i)), me, c.src.id),
            Cond::ItIsSelf => c.it.id == c.src.id,
            Cond::OppMoreLife => self.opps(me).iter().any(|&q| self.pl[q as usize].life > self.pl[me as usize].life),
            Cond::OppMoreCreatures => {
                let n = |q: u8| self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).count();
                self.opps(me).iter().any(|&q| n(q) > n(me))
            }
            Cond::YouNotAttacked => !self.bf.iter().any(|m| m.attacking == Some(me)),
            // --- sai
            Cond::GreatestMv => {
                let mut best = (-1, false);
                for m in self.bf.iter().filter(|m| m.types & ARTIFACT != 0) {
                    let v = self.def(m.card).mv;
                    if v > best.0 { best = (v, m.ctrl == me) } else if v == best.0 { best.1 |= m.ctrl == me }
                }
                best.1
            }
            Cond::BeforeCombat => self.active == me && self.phase == Phase::Main1,
            Cond::HitSomeone => self.idx(c.src.id).map_or(false, |i| self.bf[i].hit != 0),
            // --- gisa
            Cond::SrcUntapped => self.idx(c.src.id).map_or(false, |i| !self.bf[i].tapped),
            // --- ghalta
            Cond::GreatestPower => {
                let top = |mine: bool| self.bf.iter().filter(|m| m.types & CREATURE != 0 && (m.ctrl == me) == mine).map(|m| m.p).max();
                top(true).map_or(false, |a| top(false).map_or(true, |b| a >= b))
            }
            Cond::CreatureInGy => self.pl.iter().any(|q| q.alive && q.gy.iter().any(|&k| self.def(k).types & CREATURE != 0)),
            // --- zaffai
            Cond::FromHand => c.src.from_hand,
            // --- borg
            Cond::MainPhase => self.active == me && self.phase != Phase::Combat,
            // --- satya
            Cond::CastFromHand => self.idx(c.src.id).map_or(false, |i| self.bf[i].from_hand),
            // --- gornog
            Cond::CreatureDied => self.died,
            Cond::YourMain => self.active == me && self.phase != Phase::Combat && !self.aside,
            Cond::YourCombat => self.active == me && self.phase == Phase::Combat,
            Cond::HitWith(f) => self.pl[me as usize].hits.iter().any(|v| self.fits(f, v, me, 0)),
            // --- hermes
            Cond::EnoughCreatures(n) => {
                let have = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0).count() as i32;
                let left = self.pl[me as usize].library.iter().filter(|&&k| self.def(k).types & CREATURE != 0).count() as i32;
                left > 0 && have >= left.min(*n)
            }
            // --- wort
            Cond::JustEntered => self.idx(c.src.id).is_some_and(|i| self.bf[i].born == self.turn),
            Cond::LastEndStep => self.end_step && self.extra_turns.is_empty() && self.opps(self.active).first() == Some(&me),
            Cond::SrcBlocking => self.fights.iter().any(|f| f.1.contains(&c.src.id)),
            // --- sidisi
            Cond::ItDamaged => self.idx(c.it.id).is_some_and(|i| self.bf[i].dmg > 0),
            Cond::ItIsTheirs => self.idx(c.it.id).is_some_and(|i| self.bf[i].owner != me),
            // (asked while it is there, and again when the trigger resolves)
            Cond::WasCast => self.idx(c.src.id).map_or(true, |i| self.bf[i].was_cast),
            // --- brago
            Cond::FaceDown => self.idx(c.it.id).map_or(false, |i| self.bf[i].turned && self.def(self.looks(&self.bf[i])).token && self.bf[i].types & CREATURE != 0),
            // --- hapatra
            Cond::SpareTarget => self.spare_target(me, c.n as u32),
            Cond::Outgrows => {
                let (a, b) = (self.idx(c.it.id).map_or(c.it, |i| self.view(i)), self.idx(c.src.id));
                b.is_some_and(|i| a.p > self.bf[i].p || a.t > self.bf[i].t)
            }
            // --- alexios
            Cond::CommanderWaits => self.pl[me as usize].cmd_zone || self.pl[me as usize].partner_zone,
            Cond::BlockedBySelf => c.n as u32 == c.src.id && c.src.id != 0,
            Cond::AimedAtMine(n) => self.aimed_at_mine(me, *n),
            Cond::AimedAtBeast => self.aimed_at_beast(me),
            Cond::CanChain(names) => self.can_chain(me, names),
            // --- lightpaws
            Cond::ItWasCast => self.idx(c.it.id).map_or(true, |i| self.bf[i].was_cast),
            Cond::AttacksAlone => self.bf.iter().filter(|m| m.attacking.is_some()).count() == 1,
            Cond::OppMoreLands => {
                let n = |q: u8| self.bf.iter().filter(|m| m.ctrl == q && m.types & LAND != 0).count();
                self.opps(me).iter().any(|&q| n(q) > n(me))
            }
            // --- shigeki
            Cond::OppCastDark => self.opps(me).iter().any(|&q| self.pl[q as usize].cast_colors & 6 != 0),
            Cond::Delirium => self.pl[me as usize].gy.iter().fold(0u8, |a, &k| a | self.def(k).types & !BASIC).count_ones() >= 4,
            // --- irenicus
            Cond::ItIsYours => self.idx(c.it.id).is_some_and(|i| self.bf[i].owner == me),
            Cond::SrcMarked => self.idx(c.src.id).is_some_and(|i| { let m = &self.bf[i]; m.counters != 0 || m.charge > 0 || m.stun > 0 || m.age > 0 }),
            Cond::SrcBound => self.idx(c.src.id).is_some_and(|i| self.bound(i)),
            Cond::GainedLife => self.pl[me as usize].healed,
            // --- loki
            Cond::LoneTarget => self.stack.last().is_some_and(|s| s.ctrl == me && s.target.and_then(|t| self.idx(t)).is_some_and(|i| self.bf[i].types & CREATURE != 0)),
            // --- magar
            Cond::TossedNonland => self.tossed.is_some_and(|k| self.def(k).types & LAND == 0),
            // --- xyris
            Cond::Landfall => self.pl[me as usize].landed > 0,
            Cond::NthDraw(n) => c.n.abs() == *n,
            Cond::ExtraDraw => c.n >= 0,
            Cond::Miracle => self.wondrous,
            // --- alena
            Cond::ItCascades => self.def(c.it.card).r.trig.iter().any(|t| t.on == Ev::CastSelf && matches!(t.fx.first(), Some(Fx::Cascade))),
            Cond::ItStrongest => { let p = self.idx(c.it.id).map_or(c.it.p, |i| self.bf[i].p); !self.bf.iter().any(|m| m.id != c.it.id && m.types & CREATURE != 0 && m.p >= p) }
            Cond::NotFollowed => !self.followed.contains(&c.it.id),
            Cond::FoeAims => self.foe_aims(c),
            // --- vren
            Cond::HasNumber => self.has_number(c),
            // --- blocks
            Cond::FirstUpkeep => self.idx(c.src.id).is_some_and(|i| self.first_upkeep(i)),
            Cond::CombatDamage => self.hitting,
            // --- named3 (as it enters, "it" says so)
            Cond::FromGraveyard => c.src.whence == Some(Place::Graveyard) || self.any.named && c.it.id == c.src.id && c.it.whence == Some(Place::Graveyard),
            Cond::Did => self.done > 0,
            Cond::Blessed | Cond::Golden | Cond::FirstGain | Cond::ThatIsMarked | Cond::ItIsMarked | Cond::AfterBlocks => self.cond_bloom(k, c),
            // --- axonil
            Cond::Unpaid => self.unpaid,
            // --- staples
            Cond::ACommander => self.bf.iter().any(|m| m.ctrl == me && self.is_commander(m)),
            Cond::FirstNoncreature => c.it.types & CREATURE == 0 && self.pl[c.that as usize].cast_non == 1,
            Cond::NewName => self.new_name(c),
            Cond::OppMonarch => self.monarch.is_some_and(|q| q != me),
            Cond::TheirTurn => self.active == c.that,
            Cond::FirstLoss => self.life_lost(c.that as usize) == c.n,
            Cond::FromElsewhere => c.n == 0,
            // --- late
            Cond::Renowned => self.idx(c.src.id).is_some_and(|i| self.bf[i].worn_out >> 62 & 1 == 1),
            Cond::QuietTurn | Cond::BusyTurn | Cond::Night => self.late_cond(k),
            Cond::IsMonstrous => self.idx(c.src.id).is_some_and(|i| self.bf[i].worn_out >> 63 == 1),
            Cond::FromTheGrave => self.late.place == Some(Place::Graveyard),
            Cond::OppLifeAt(n) => self.opps(c.ctrl).into_iter().any(|q| self.pl[q as usize].life <= *n),
            Cond::Unfought => self.arms.combats == 0,
            Cond::FirstCombat => self.arms.combats <= 1,
            Cond::SrcAttacking => self.idx(c.src.id).is_some_and(|i| self.bf[i].attacking.is_some()),
            Cond::FirstSpell => self.pl[c.that as usize].cast_all == 1,
            Cond::LoneAttacker => !self.bf.iter().any(|m| m.id != c.it.id && m.attacking == Some(c.that) && m.at == 0) && !self.idx(c.it.id).is_some_and(|i| self.bf[i].at != 0),
            Cond::NoTwins => { let mut l: Vec<&str> = self.pl[c.ctrl as usize].library.iter().map(|&k| self.def(k).name.as_str()).collect(); l.sort(); l.windows(2).all(|w| w[0] != w[1]) }
            // --- kastral
            Cond::NoCost => false,
            Cond::SecondCard => self.pl[c.that as usize].drawn == 2,
            Cond::IntoYours => if c.it.token || self.deck(c.it.ctrl).leads(c.it.real) { c.it.ctrl == me } else { self.pl[me as usize].gy.contains(&c.it.real) },
            Cond::SecondSpell => self.pl[c.that as usize].cast_all == 2,
            Cond::ThatMoreLands => self.lands(c.that) > self.lands(me),
            // --- names4
            Cond::BeforeDamage | Cond::LegendHit | Cond::ItFree | Cond::Completed | Cond::Initiative | Cond::Unstruck => self.names4_cond(k, c),
            Cond::AfterCombat => self.active != me || self.phase == Phase::Main2 || self.pl[me as usize].attacked != 0 || !self.bf.iter().any(|m| self.can_attack(m)),
            // --- sets
            Cond::Cmp(..) | Cond::SrcIs(_) | Cond::FromExile | Cond::FromLibrary => self.cond_sets(k, c),
            // --- events
            Cond::AsItWas(_) | Cond::SpellIs(_) | Cond::YouPut => self.cond_events(k, c),
            // --- permits
            // --- named3
            // --- named5
            Cond::FirstTap | Cond::UntapStep | Cond::InCombat | Cond::PoisonedAttacked | Cond::Creatureless => self.fifth_cond(k),
            Cond::PlayedLand => self.named.third.landed >> (c.ctrl & 7) & 1 == 1,
            Cond::UsedLoyalty => self.named.more.used >> (c.ctrl & 7) & 1 == 1,
            Cond::Prepared => self.idx(c.src.id).is_some_and(|i| self.bf[i].ready),
            // --- end
        }
    }
    fn most_life(&self, q: u8) -> bool {
        let l = self.pl[q as usize].life;
        self.pl.iter().all(|p| !p.alive || p.life <= l)
    }
    pub fn ctx(&self, ctrl: u8, src: View) -> Ctx {
        Ctx { ctrl, src, it: src, that: ctrl, x: if self.any.events { self.mode_of(&src) } else { 0 }, n: 0, used: vec![], counting: false }
    }

    fn add_static(&mut self, ctrl: u8, id: u32, s: &'static Static, p: i32, t: i32) {
        let kw_only = s.kw.0 != 0 && p == 0 && t == 0 && s.base.is_none() && !s.base_mv && s.base_num.is_none();
        let sub = self.db.sub_bit(&s.sub);
        // --- blocks (artifacts that are Foods)
        let lands = !s.sub.is_empty() && self.any.bloom || !s.sub.is_empty() && s.f.as_ref().unwrap().0.iter().any(|f| f.types & (LAND | ARTIFACT) != 0);
        for i in 0..self.bf.len() {
            // keywords (hexproof) also go to what isn't a creature
            if (self.bf[i].types & CREATURE != 0 || kw_only || lands || s.type_bits != 0) && self.fits_at(s.f.as_ref().unwrap(), i, ctrl, id) {
                // --- names3
                if let Some(b) = s.base.or(s.base_mv.then(|| [self.view(i).mv; 2])).or(s.base_num.as_ref().map(|n| [self.num(n, &self.ctx(ctrl, self.idx(id).map_or_else(|| self.view(i), |j| self.view(j)))); 2])) {
                    let m = &mut self.bf[i];
                    m.p += b[0] - m.base[0];
                    m.t += b[1] - m.base[1];
                    m.base = b;
                }
                // --- tally
                let (p, t) = s.by_mark.map_or((p, t), |k| { let n = self.kind_on(&self.bf[i], k); (p * n, t * n) });
                let kw = if self.cut_off(i, id) && !self.ageless.contains(&(s as *const Static as usize)) { 0 } else { s.kw.0 };
                let m = &mut self.bf[i];
                m.p += p;
                m.t += t;
                m.kw |= kw;
                if !s.sub.is_empty() { m.subs |= sub }
                // --- blocks
                m.types |= s.type_bits;
                if s.every { m.subs |= !self.db.other_types }
            }
        }
    }
    // ---- the order in time (613.7), as far as something asks for it
    /// Now, among the moments at which permanents entered: (the last number that was given, how many moments were noted before).
    pub(super) fn moment(&mut self) -> Moment { self.moments += 1; (self.next_id - 1, self.moments) }
    /// Since when this permanent does what it does: since it entered, or was attached.
    pub(super) fn since(&self, id: u32) -> Moment { match self.idx(id) { Some(i) if self.bf[i].attached != 0 => self.bf[i].hung.1, _ => (id, 0) } }
    /// What this permanent gives to the one at i is older than what has taken all abilities away from that. (Of an emblem nobody knows how old it is: it is never cut off.)
    pub(super) fn cut_off(&self, i: usize, by: u32) -> bool {
        by != 0 && !self.cuts.is_empty() && self.cuts.iter().any(|c| c.0 == i && c.2 != by && self.since(by) < c.1)
    }
    // ---- derived characteristics
    pub fn refresh(&mut self) {
        // --- names4
        #[cfg(test)]
        crate::tests::alone::note(self);
        // --- staples (what counts lands has to know which creatures are lands)
        if self.any.grounds { self.clear_grounds() }
        let sows = self.any.sows && self.any.reaps && self.bf.iter().any(|m| self.def(m.card).sows);
        if self.any.grounds || sows || !self.sown.is_empty() {
            self.sown.clear();
            self.refresh_now();
            if self.any.grounds { self.mark_grounds() }
            if sows { self.sown = self.bf.iter().map(|m| if m.types & LAND != 0 { m.subs & self.db.basics() } else { 0 }).collect() }
        }
        self.refresh_now()
    }
    fn refresh_now(&mut self) {
        // --- lasting (what has left the graveyard is another object if it comes back)
        for q in self.pl.iter_mut().filter(|q| !q.flashy.is_empty() || !q.jump.is_empty()) {
            q.jump.retain(|k| q.gy.contains(k));
            let l = std::mem::take(&mut q.flashy);
            for k in l { if q.flashy.iter().filter(|&&x| x == k).count() < q.gy.iter().filter(|&&x| x == k).count() { q.flashy.push(k) } }
        }
        let n = self.bf.len();
        crate::pilot::WORKED.with(|t| t.set(t.get() + n as u64));
        // --- sidisi
        if self.any.extra { self.more_mana = self.bf.iter().any(|m| self.def(m.card).r.tap_extra.is_some()) }
        // --- vren
        if self.any.vren { self.bare = self.bf.iter().any(|m| self.def(m.card).r.strips && !m.blank) }
        // what is attached to what
        let mut worn: Vec<(usize, usize, &'static Equip)> = vec![];
        let (mut goaded, mut odd, mut shaped, mut hung) = (false, false, false, false);
        if self.any.wear { self.loosen() }
        for i in 0..n {
            // (in one look, what few permanents are: the passes below that ask for it are left out otherwise)
            let m = &self.bf[i];
            goaded |= m.goad.is_some();
            odd |= m.lost != 0 || m.god || m.husk || m.numb.is_some();
            shaped |= !m.shapes.is_empty();
            if m.attached == 0 { continue }
            hung = true;
            if self.bf[i].hung.0 != self.bf[i].attached { self.bf[i].hung = (self.bf[i].attached, self.moment()) }
            let Some(e) = &self.def(self.bf[i].card).r.equip else { continue };
            match self.idx(self.bf[i].attached) {
                Some(j) if (self.bf[j].types & CREATURE != 0 || e.moon || e.land || e.gild || e.doom || e.any || self.def(self.bf[i].card).r.land_mana > 0 && self.bf[j].types & LAND != 0) && self.bf[j].tprot & self.def(self.bf[i].card).colors == 0 => worn.push((i, j, e)),
                _ => self.bf[i].attached = 0,
            }
        }
        // --- named3 (what took the abilities of something has left)
        if shaped && self.any.named && self.bf.iter().any(|m| m.shapes.iter().any(|s| s.tie.is_some())) { let ids: Vec<u32> = self.bf.iter().map(|m| m.id).collect(); for m in &mut self.bf { m.shapes.retain(|s| s.tie.is_none_or(|t| ids.contains(&t))) } }
        // --- names3
        self.cuts.clear();
        self.ageless.clear();
        for &(i, j, e) in &worn { if e.blank || e.gild || e.moon { self.cuts.push((j, self.bf[i].hung.1, self.bf[i].id)) } }
        for i in 0..if shaped { n } else { 0 } {
            for k in 0..self.bf[i].shapes.len() {
                let s = &self.bf[i].shapes[k];
                if s.ground || s.copied || !(s.stripped || s.gild || s.waste || s.pt.is_some()) { continue }
                let cuts = s.stripped || s.gild || s.waste && !s.scar.is_some_and(|k| self.kind_on(&self.bf[i], k) == 0);
                if s.at == (0, 0) { let now = self.moment(); self.bf[i].shapes[k].at = now }
                if cuts { let at = self.bf[i].shapes[k].at; self.cuts.push((i, at, 0)) }
            }
        }
        // --- named
        let ruddy = self.any.named && self.bf.iter().any(|m| self.def(m.card).r.reddens.is_some());
        let mut statics: Vec<(u8, u32, &'static Static, i32, i32)> = vec![];
        let mut grounded = false;
        for i in 0..n {
            let d = self.hot(self.bf[i].card);
            let m = &mut self.bf[i];
            let (card, ctrl, id) = (m.card, m.ctrl, m.id);
            (m.aprot, m.gilded) = (0, false);
            // the quick way for most permanents; tests compare it with the long way below, so extend both
            let quick = d.plain && !(ruddy && d.types & LAND != 0) && m.skin.is_none() && m.imprint.is_none() && !m.borg && !m.robot && m.csub.is_none() && m.ckw == 0 && !m.lizard && !m.spoiled && m.numb.is_none() && m.woken.is_none() && m.shapes.is_empty() && !m.fist && !(self.bare && (d.types & CREATURE != 0 || m.crewed)) && !worn.iter().any(|w| w.1 == i);
            if quick {
                let base = m.tbase.unwrap_or([d.p, d.t]);
                m.base = base;
                (m.p, m.t) = (base[0] + m.counters + m.tp + m.tset[0], base[1] + m.counters + m.tt + m.tset[1]);
                m.kw = d.kw | m.tkw | m.tsafe | m.guise.0;
                m.subs = d.subs | m.tsub | self.sown.get(i).unwrap_or(&0);
                m.types = d.types | if m.crewed { CREATURE } else { 0 };
                (m.blank, m.moon) = (false, false);
                if !cfg!(test) { continue }
            }
            let d = self.def(card);
            let m = &self.bf[i];
            let was = (m.base, m.p, m.t, m.kw, m.subs, m.types, m.blank, m.moon);
            let (mut base, mut subs, mut kw) = ([d.p, d.t], d.subs | m.tsub | self.sown.get(i).unwrap_or(&0), d.kw);
            let (mut p, mut t) = (m.counters + m.tp + m.tset[0], m.counters + m.tt + m.tset[1]);
            if d.r.is_tribe { subs |= self.deck(ctrl).tribe }
            let mut types = d.types | if m.crewed { CREATURE } else { 0 };
            let tkw = m.tkw;
            let tbase = m.tbase;
            if let Some(k) = &d.r.pt {
                let k = self.num(k, &self.ctx(ctrl, self.view(i)));
                base = [k, k];
            }
            if d.r.equip.as_ref().map_or(false, |q| q.reconfigure.is_some() || q.bestow) && worn.iter().any(|w| w.0 == i) { types &= !CREATURE; /* --- late */ subs |= d.r.equip.as_ref().map_or(0, |q| q.aura_sub) }
            // --- names3
            if d.r.hatched { types &= !CREATURE; subs &= self.db.other_types }
            if let Some((b, s)) = m.imprint { (base, subs) = (b, subs | s) }
            if let Some(k) = m.csub { subs = k | m.tsub }
            if let Some(s) = &m.skin { types = self.def(s.card).types | if m.crewed { CREATURE } else { 0 } }
            kw |= m.ckw;
            // (a decayed counter: it can't block either)
            if m.ckw & DECAYED != 0 { kw |= CANT_BLOCK }
            let (mut blank, mut moon) = (m.spoiled, false);
            if self.bf[i].lizard { (blank, kw, subs, base, types) = (true, 0, self.db.lizard, [4, 4], types | CREATURE) }
            if m.spoiled { kw = 0 }
            // --- vren
            if let (true, None) = (self.any.vren && m.woken.is_some(), m.skin.as_ref()) { let mv = d.mv; (types, base) = (types | CREATURE, [mv, mv]) }
            if self.any.vren && self.numbed(i, types) {
                // (a */* is an ability as well)
                if !blank && d.r.pt.is_some() { base = [0, 0] }
                (blank, kw) = (true, 0);
                if self.bf[i].numb.is_some() && types & CREATURE != 0 { base = [2, 2] }
            }
            // --- named
            if ruddy && types & LAND != 0 && self.reddened(i, types) { (blank, kw) = (true, kw & m.tkw); subs = subs & !self.db.soil_types() | self.db.mountain }
            // --- blocks
            for s in &self.bf[i].shapes {
                // --- named3
                if s.scar.is_some_and(|k| self.kind_on(&self.bf[i], k) == 0) { continue }
                if s.waste { (moon, blank, kw, subs) = (true, true, 0, 0) }
                // --- names3
                if s.stripped { (blank, kw) = (true, /* --- late: what it was given afterwards */ s.lost.map_or(0, |l| m.tkw | m.ckw & !l)) }
                if s.sole { subs &= self.db.other_types }
                if s.only { types = if m.crewed { CREATURE } else { 0 } }
                (types, subs, kw) = (types | s.types, subs | s.subs, kw | s.kw);
                if let Some(b) = s.pt { base = b }
                // --- named
                if s.gild { (blank, kw, subs, types) = (true, 0, self.db.sub_bit("Treasure"), ARTIFACT) }
            }
            for (_, _, e) in worn.iter().filter(|w| w.1 == i) {
                if let Some(b) = e.base { base = b }
                if e.blank { (blank, kw, subs) = (true, 0, 0) }
                if e.blank && !e.sub.is_empty() && !e.still { types = CREATURE }
                // --- names4
                if e.alone { subs &= self.db.other_types }
                if !e.sub.is_empty() { subs |= self.db.sub_bit(&e.sub) }
                if e.artifact { types |= ARTIFACT }
                if e.gild { (blank, kw, subs, types) = (true, 0, self.db.sub_bit(&e.sub), ARTIFACT) }
                if e.moon { (moon, blank, kw, subs, types) = (true, true, 0, if e.sub.is_empty() { 0 } else { self.db.sub_bit(&e.sub) }, LAND) }
            }
            if !blank {
                grounded |= d.r.grounded;
                for s in &d.r.stat {
                    if s.zone != Zone::Battlefield { continue }
                    let (sp, st) = if let (None, Num::Lit(a), Num::Lit(b)) = (&s.cond, &s.p, &s.t) { (*a, *b) } else {
                        // (rules about modified creatures: marked afresh, what isn't looked at yet with its types of before)
                        if d.r.asks_modified { for m in &mut self.bf { m.kw &= !MODIFIED } self.modify() }
                        let c = self.ctx(ctrl, self.view(i));
                        if !s.cond.as_ref().map_or(true, |k| self.cond(k, &c)) { continue }
                        (self.num(&s.p, &c), self.num(&s.t, &c))
                    };
                    if s.f.is_some() {
                        statics.push((ctrl, id, s, sp, st));
                    } else {
                        // --- staples (a printed */4: that is the base, not a bonus)
                        if s.star { base = [base[0] + sp, base[1] + st] } else { p += sp; t += st }
                        kw |= s.kw.0;
                        if let Some(b) = s.base { base = b }
                        if !s.sub.is_empty() { subs |= self.db.sub_bit(&s.sub) }
                    }
                }
            }
            if let Some(b) = tbase { base = b }
            // --- xyris and ivy
            if self.bf[i].fist { base[0] = self.pl[ctrl as usize].hand.len() as i32 }
            // --- borg
            if d.r.station.as_ref().is_some_and(|s| !s.never_creature && self.bf[i].charge >= s.n) { types |= CREATURE }
            if self.bf[i].robot { (types, subs) = (types | ARTIFACT, subs | self.db.robot) }
            if self.bf[i].borg { (types, subs) = (types | ARTIFACT | CREATURE, self.db.borg) }
            if !self.bf[i].dulled() || /* --- late (what came later: `strip` has cleared the rest) */ self.bf[i].shapes.iter().all(|s| !s.stripped || s.lost.is_some()) { kw |= self.bf[i].tsafe | self.bf[i].guise.0 }
            let m = &mut self.bf[i];
            m.base = base;
            m.p = base[0] + p;
            m.t = base[1] + t;
            m.kw = kw | tkw;
            m.subs = subs;
            m.types = types;
            m.blank = blank;
            m.moon = moon;
            assert!(!quick || was == (m.base, m.p, m.t, m.kw, m.subs, m.types, m.blank, m.moon), "{}: quick and long refresh differ", d.name);
        }
        // --- staples
        if self.any.arms { self.lift_walls(&worn) }
        // --- blocks (emblems)
        if self.any.bloom {
            for q in 0..self.pl.len() {
                if !self.pl[q].alive { continue }
                for k in 0..self.pl[q].emblems.len() {
                    let c = self.pl[q].emblems[k];
                    let x = self.ctx(q as u8, self.plain_view(c, q as u8));
                    for s in &self.def(c).r.stat { statics.push((q as u8, 0, s, self.num(&s.p, &x), self.num(&s.t, &x))) }
                }
            }
        }
        // --- lasting
        if self.any.lasting {
            for (q, c, id, emblem) in self.rulings() {
                // (emblems are done)
                if emblem && self.any.bloom { continue }
                let x = self.ruling_ctx(q, c, id);
                if !self.cuts.is_empty() { self.ageless.extend(self.def(c).r.stat.iter().map(|s| s as *const Static as usize)) }
                for s in &self.def(c).r.stat { if s.cond.as_ref().is_none_or(|k| self.cond(k, &x)) { statics.push((q, id, s, self.num(&s.p, &x), self.num(&s.t, &x))) } }
            }
        }
        for q in 0..self.pl.len() {
            if !self.pl[q].gy_cards || !self.pl[q].alive { continue }
            for k in 0..self.pl[q].gy.len() {
                let c = self.pl[q].gy[k];
                for s in &self.def(c).r.stat {
                    if s.zone != Zone::Graveyard { continue }
                    let x = self.ctx(q as u8, self.card_view(c, q as u8));
                    if s.cond.as_ref().map_or(true, |k| self.cond(k, &x)) {
                        statics.push((q as u8, 0, s, self.num(&s.p, &x), self.num(&s.t, &x)));
                    }
                }
            }
        }
        // new base P/T and types first, then bonuses
        statics.sort_by_key(|s| s.2.base.is_none() && !s.2.base_mv && s.2.base_num.is_none() && s.2.sub.is_empty() && s.2.type_bits == 0 && !s.2.every);
        // many copies of one lord count as one with a multiple of its bonus (each leaves itself out where the card says "other")
        let mut many: Vec<(u8, &'static Static, i32, i32, Vec<u32>)> = vec![];
        if statics.len() > 8 {
            let sums = |s: &Static| s.base.is_none() && !s.base_mv && s.base_num.is_none() && s.sub.is_empty() && s.type_bits == 0 && !s.every && s.f.as_ref().unwrap().0.iter().all(|f| f.sums());
            statics.retain(|&(ctrl, id, s, p, t)| {
                if !sums(s) { return true }
                match many.iter_mut().find(|m| m.0 == ctrl && std::ptr::eq(m.1, s) && m.2 == p && m.3 == t) {
                    Some(m) => m.4.push(id),
                    None => many.push((ctrl, s, p, t, vec![id])),
                }
                false
            });
        }
        // those that ask for power or keywords come after the lords
        let late = if many.is_empty() { vec![] } else { let k = statics.partition_point(|s| s.2.base.is_some() || s.2.base_mv || s.2.base_num.is_some() || !s.2.sub.is_empty() || s.2.type_bits != 0 || s.2.every); statics.split_off(k) };
        // (rules about modified creatures ask for it here already)
        if self.any.modified && !statics.is_empty() { self.modify() }
        for (ctrl, id, s, p, t) in statics { self.add_static(ctrl, id, s, p, t) }
        for (ctrl, s, p, t, ids) in many {
            let f = s.f.as_ref().unwrap();
            let kw_only = s.kw.0 != 0 && p == 0 && t == 0;
            for i in 0..n {
                if self.bf[i].types & CREATURE == 0 && !kw_only { continue }
                let mut k = if self.fits_at(f, i, ctrl, u32::MAX) { ids.len() as i32 } else { 0 };
                let id = self.bf[i].id;
                if k > 0 && ids.contains(&id) && !self.fits_at(f, i, ctrl, id) { k -= 1 }
                if k > 0 {
                    let kw = if s.kw.0 != 0 && ids.iter().all(|&x| self.cut_off(i, x)) && !self.ageless.contains(&(s as *const Static as usize)) { 0 } else { s.kw.0 };
                    let m = &mut self.bf[i];
                    m.p += k * p;
                    m.t += k * t;
                    m.kw |= kw;
                }
            }
        }
        for (ctrl, id, s, p, t) in late { self.add_static(ctrl, id, s, p, t) }
        for (i, j, e) in worn {
            let c = self.ctx(self.bf[i].ctrl, self.view(i));
            let (p, t) = (self.num(&e.p, &c), self.num(&e.t, &c));
            self.bf[j].p += p;
            self.bf[j].t += t;
            if self.cut_off(j, self.bf[i].id) { continue }
            self.bf[j].kw |= e.kw.0;
            // --- axonil
            if self.any.burn && e.legend_kw.0 != 0 && self.def(self.bf[j].card).legendary { self.bf[j].kw |= e.legend_kw.0 }
        }
        // --- vren
        if self.any.vren && (self.bare || odd && self.bf.iter().any(|m| m.numb.is_some())) { self.strip_kws() }
        if self.any.ring { self.show_bearer() }
        // --- giada
        // --- sai
        for i in 0..if hung { n } else { 0 } {
            let q = self.bf[i].attached;
            if q == 0 || self.bf[i].blank || !self.def(self.bf[i].card).r.frozen { continue }
            if let Some(j) = self.idx(q) {
                let m = &mut self.bf[j];
                // it stays tapped: no threat and no blocker
                if m.tapped && self.monarch != Some(m.ctrl) { m.kw |= CANT_ATTACK | CANT_BLOCK }
            }
        }
        // --- gisa
        // --- ghalta
        // --- zaffai
        if goaded { for m in &mut self.bf { if m.goad.is_some() { m.kw |= UNBLOCKABLE } } }
        // --- borg
        // --- satya
        // --- gornog
        // --- hermes
        if grounded { for m in &mut self.bf { if m.types & CREATURE != 0 && m.kw & (FLYING | ISLANDWALK) == 0 { m.kw |= CANT_ATTACK } } }
        // --- wort
        // --- sidisi
        // --- brago
        for i in 0..n {
            let m = &mut self.bf[i];
            if m.kw & PRO_RED != 0 { m.tprot |= 1 << 3 }
            if m.detained.is_some() { m.kw |= CANT_ATTACK | CANT_BLOCK }
            let card = m.card;
            if !self.hot(card).creature_if { continue }
            if let Some(k) = self.def(self.bf[i].card).r.creature_if.as_ref() {
                if !self.cond(k, &self.ctx(self.bf[i].ctrl, self.view(i))) { self.bf[i].types &= !CREATURE }
            }
        }
        // --- hapatra
        // --- alexios
        if self.any.limits { self.urge() }
        if self.any.gifts { self.prod() }
        if odd { for m in self.bf.iter_mut().filter(|m| m.lost != 0) { m.kw &= !m.lost } }
        // --- staples
        if self.any.arms { self.take_keywords() }
        // --- lightpaws
        if self.any.wear { self.worn_extras() }
        if self.any.law { self.find_laws() }
        // --- shigeki
        if self.any.land_mana || self.any.shigeki { self.refresh_shigeki() }
        // --- irenicus
        
        // --- loki
        if odd && self.bf.iter().any(|m| m.god) { let g = self.db.sub_bit("God"); for m in self.bf.iter_mut().filter(|m| m.god) { m.subs |= g } }
        // --- magar
        if self.any.sly { self.slip_by() }
        // --- xyris
        if odd { for m in self.bf.iter_mut().filter(|m| m.husk) { m.types &= !CREATURE } }
        // --- alena
        if self.any.alena { self.refresh_alena() }
        // --- kastral
        if self.any.birds { self.moats() }
        // --- sephiroth
        if self.any.cells || self.any.modified { self.modify() }
        // --- axonil
        if self.any.burn { self.look_for_barbs() }
        // --- lasting
        if self.any.lasting { self.refresh_lasting() }
        // --- xyris and ivy
        if self.any.ivy { self.refresh_ivy() }
        // --- named
        if self.any.named { self.refresh_named() }
        // --- staples
        if self.any.watches { self.coats() }
        // --- end
    }

    // ---- mana
    /// `spell`: what the mana is for (None: abilities).
    pub(crate) fn sources(&self, p: u8, spell: Option<&View>, skip: u32) -> Vec<Source> {
        let mut out = vec![];
        let id_mask = self.deck(p).colors;
        let grants: Vec<(u32, &(Filter, char))> = self.rare(MANA_GRANT).filter(|m| m.ctrl == p)
            .filter_map(|m| self.def(m.card).r.mana_grant.as_ref().map(|g| (m.id, g))).collect();
        let extra_c = self.rare(EXTRA_C).filter(|m| m.ctrl == p).count() as i32;
        let totem = self.totem();
        let improvise = spell.map_or(false, |v| v.id == 0 && (self.def(v.card).r.improvise || self.pl[p as usize].tinker || self.any.loans && self.lent_way(p, v, |r| &r.lend_improvise)));
        // --- borg
        let lends: Vec<(u32, &Lend)> = self.rare(MANA_LEND).filter(|m| m.ctrl == p).filter_map(|m| self.def(m.card).r.mana_lend.as_ref().map(|l| (m.id, l)))
            .filter(|(_, l)| spell.map_or(false, |v| self.fits(&l.only, v, p, 0))).collect();
        let convoke = spell.map_or(false, |v| v.id == 0 && (self.def(v.card).r.convoke || self.any.loans && self.lent_way(p, v, |r| &r.lend_convoke) || /* --- named5 */ self.any.named && self.named.fifth.convoke >> (p & 7) & 1 == 1));
        let rod = self.rodded(p);
        let any: Vec<(u32, &Filter)> = if self.any.lend { self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.lend_any.as_ref().map(|f| (m.id, f))).collect() } else { vec![] };
        // --- tally
        let lent: Vec<(u32, &(Filter, ManaAb))> = if self.any.tally { self.bf.iter().filter(|m| m.ctrl == p && !m.blank && /* --- named5 */ (!self.any.named || self.holds_for(m, &self.def(m.card).r.lend_mana_if))).filter_map(|m| self.def(m.card).r.lend_mana.as_ref().map(|l| (m.id, l))).chain(self.pl[p as usize].emblems.iter().filter_map(|&k| self.def(k).r.lend_mana.as_ref().map(|l| (0, l)))).chain(self.lenders(p))
            .filter(|(_, l)| l.1.only.as_ref().is_none_or(|f| spell.is_some_and(|v| (v.id == 0 || /* --- named5 */ l.1.abil) && self.fits(f, v, p, 0)))).collect() } else { vec![] };
        // (asked once, not for every Treasure)
        let (mut drums, mut two) = (usize::MAX, None);
        let apart = self.apart.borrow();
        let mut deep = self.pl[p as usize].library.len() as i32;
        let stony = self.law & STONY != 0;
        // --- staples
        let (stopped, relics) = if self.any.staples { (self.acts_banned(p), if rod || stony || self.acts_banned(p) & ARTIFACT != 0 { vec![] } else { self.relics(p) }) } else { (0, vec![]) };
        for (i, m) in self.bf.iter().enumerate() {
            if m.types & stopped != 0 { continue }
            if m.ctrl != p || self.skipped(m, skip) || m.detained.is_some() || m.stilled { continue }
            let d = self.def(m.card);
            let idle = !m.blank && d.r.mana.iter().any(|a| a.no_tap) || self.any.named && !m.blank && d.r.mana.iter().any(|a| a.roots);
            if m.tapped && !idle { continue }
            if improvise && m.types & ARTIFACT != 0 && d.r.mana.iter().all(|a| a.only.is_some()) {
                out.push(Source { creature: m.types & CREATURE != 0, ..Source::plain(i, 32) });
                continue;
            }
            if rod && m.types & ARTIFACT != 0 { continue }
            let any = any.iter().any(|(id, f)| self.fits_at(f, i, p, *id));
            let grant = grants.iter().find(|(id, g)| self.fits_at(&g.0, i, p, *id)).map(|(_, g)| g.1);
            let lend = lends.iter().find(|(id, l)| self.fits_at(&l.f, i, p, *id)).map(|(_, l)| l.c);
            // Stormtide Leviathan: every land is an Island as well
            let island = m.types & LAND != 0 && m.subs & self.db.island != 0;
            // --- xyris
            let forest = m.types & LAND != 0 && !m.moon && self.any.forests && m.subs & self.db.forest != 0 && self.def(m.card).subs & self.db.forest == 0;
            if m.moon {
                // --- names2 (a colorless Forest: Song of the Dryads)
                let own = if m.subs & self.db.forest != 0 { 16 } else { 32 };
                // --- named3 (what gives more mana for tapping a land gives it for this one, too)
                let (mut mask, mut n, mut same, mut alt, mut adds) = (if island { own | 2 } else { own }, 1, false, None, [0; 8]);
                if self.any.named && self.any.pours { self.pour(p, i, &mut mask, &mut n, &mut same, false, Due::default(), &mut alt, &mut adds) }
                out.push(Source { n, same, alt, adds, ..Source::plain(i, mask) });
                continue;
            }
            if convoke && m.types & CREATURE != 0 && (d.r.mana.is_empty() || m.sick) {
                let k = self.view(i).colors;
                // in someone else's turn creatures before lands, which may still pay for something
                let own = self.active == p;
                out.push(Source { creature: own, haste: !own, ..Source::plain(i, if k == 0 { 32 } else { k }) });
                continue;
            }
            // --- staples (what is tapped for something else's ability needn't be ready)
            let relic = if relics.is_empty() { 0 } else { relics.iter().filter(|(id, f, _)| self.fits_at(f, i, p, *id)).fold(0, |k, r| k | r.2) };
            if relic != 0 && (d.r.mana.is_empty() || m.blank || totem || m.sick && m.kw & HASTE == 0) {
                // (one with a {T} ability of its own last)
                out.push(Source { creature: m.types & CREATURE != 0, keep: d.r.act.iter().any(|a| a.tap && a.zone == Zone::Battlefield), ..Source::plain(i, relic) });
                continue;
            }
            // --- named3 (Chromatic Lantern: a Forest makes any colour, too)
            let soil = if self.any.staples && m.types & LAND != 0 { self.soil(i) } else { 0 } | if any { id_mask } else { 0 };
            let more = if self.any.shigeki { self.level_mana(i) } else { 0 };
            let gift_of = lent.iter().find(|(id, l)| self.fits_at(&l.0, i, p, *id)).map(|(_, l)| &l.1);
            // --- named
            let gift_of = if gift_of.is_none() && self.any.named { self.borrowed_mana(i) } else { gift_of };
            let elf = if d.r.arbor && !m.blank { self.best_forest(p) } else { 0 };
            if stony && m.types & ARTIFACT != 0 { continue }
            if m.gilded {
                out.push(Source { sac: true, ..Source::plain(i, id_mask) });
                continue;
            }
            if grant.is_none() && lend.is_none() && !any && gift_of.is_none() && !island && !forest && soil == 0 && more == 0 && elf == 0 && (d.r.mana.is_empty() || m.blank) { continue }
            let creature = m.types & CREATURE != 0;
            // --- sephiroth (a land that was made a creature to attack isn't tapped for mana before it has; a person may)
            if self.saved_land(p, m) && !self.seated.or(self.human.as_ref().map(|h| h.seat)).is_some_and(|s| s == p) { continue }
            if creature && (totem || m.sick && m.kw & HASTE == 0 && !m.swift && !idle) { continue }
            let (mut mask, mut n, mut sac, mut haste, mut keep) = (0u8, 0, false, false, false);
            let (mut each, mut filter, mut life) = (false, None, 0);
            let mut gate = None;
            let (mut alt, mut same): (Option<Other>, bool) = (None, false);
            let mut wear = 0;
            let (mut toll, mut gift, mut soft, mut due, mut tied) = (0, 0, 0u8, Due::default(), None);
            for a in d.r.mana.iter().filter(|_| !m.blank) {
                // --- blocks
                let hues = |c: &str| if c == "any" { id_mask } else { mask_of(c) | if c.contains('H') { m.chosen } else { 0 } };
                if a.wears { if m.charge > 0 { (alt, wear) = (Some(Other { mask: hues(&a.c), n: a.n, each: a.each, energy: 0, due: Due::default() }), 1) } continue }
                if a.exert { haste |= self.exert_for(p, i, a, spell); continue }
                // --- tally
                if a.mill > deep || m.tapped && !a.no_tap { continue }
                // (it would be the last of it: `can_pay` looks at the sum)
                if a.life > 0 && a.life >= self.pl[p as usize].life { continue }
                // --- staples (`bursts`)
                if a.burst.is_some() { continue }
                // --- names4
                if a.roots && (m.t <= 1 || m.used >> 30 & 1 == 1) { continue }
                if a.wanes { if m.t > 1 { (alt, wear) = (Some(Other { mask: hues(&a.c), n: a.n, each: a.each, energy: 0, due: Due::default() }), 1) } continue }
                if a.feed || a.fee > 0 || a.charge < 0 && m.charge <= 0 || a.minus && m.counters >= 0 { continue }
                if a.taps_creature {
                    if drums == usize::MAX { drums = self.drummers(p).len() }
                    if drums == 0 { continue }
                    drums -= 1;
                }
                if a.abil_only || a.sac && !self.sacrificable(i) { continue }
                if let Some(f) = &a.only {
                    // a view with an id is a permanent whose ability is paid for
                    if !(a.any_abil && spell.is_none_or(|v| v.id != 0)) && !spell.map_or(false, |v| (v.id == 0 || a.abil) && self.fits(f, v, p, if self.any.arms { m.id } else { 0 })) { continue }
                }
                if let Some(k) = &a.cond {
                    if !self.cond(k, &self.ctx(p, self.view(i))) { continue }
                }
                if a.energy > 0 {
                    alt = Some(Other { mask: hues(&a.c), n: a.n, each: a.each, energy: a.energy, due: Due::of(a) });
                    continue;
                }
                // --- tally (it makes mana without this price, too)
                if (a.sac || a.taps_creature) && a.count.is_none() && !a.per_charge && d.r.mana.iter().any(|b| !b.sac && !b.taps_creature && !b.feed && !b.exert && !b.abil_only) {
                    (alt, wear) = (Some(Other { mask: hues(&a.c), n: a.n, each: a.each, energy: 0, due: Due::of(a) }), 0);
                    continue;
                }
                // --- names3 (... and it is sacrificed for that)
                if a.per_charge && a.sac && d.r.mana.len() > 1 { if m.charge > 0 { (alt, wear) = (Some(Other { mask: hues(&a.c), n: a.n.max(1) * m.charge, each: false, energy: 0, due: Due::of(a) }), 0) } continue }
                // one of several abilities: used when it makes more than the others
                if a.per_charge && d.r.mana.len() > 1 {
                    if m.charge > 1 { (mask, n) = (if a.c == "C" { 32 } else if a.c == "any" { id_mask } else { mask_of(&a.c) }, a.n.max(1) * m.charge); same |= a.same }
                    continue;
                }
                if a.per_charge && m.charge <= 0 { continue }
                let an = a.count.as_ref().map_or(a.n, |k| a.n * self.num(k, &self.ctx(p, self.view(i))));
                if an <= 0 { continue }
                let was = mask;
                let hue = match a.c.as_str() {
                    "any" => id_mask,
                    "C" => 32,
                    "fallen" => { let k = self.fallen_colors(p); if k == 0 { continue } k }
                    "opp" => {
                        let k = self.opp_colors(p);
                        if k == 0 { continue }
                        k
                    }
                    "own" => { let k = self.hues_here(p); if k == 0 { continue } k }
                    // --- names4
                    "kept" => { let k = m.kept.iter().fold(0, |k, x| k | self.def(x.0).colors) & 31; if k == 0 { continue } k }
                    // --- staples
                    "lands" => { let k = self.land_types(p, true); if k == 0 { continue } k }
                    // --- named3
                    "gates" => { let k = self.gate_colors(p); if k == 0 { continue } k }
                    "among" => { let k = self.hues_among(p, a, m.id); if k == 0 { continue } k }
                    c => mask_of(c) | if c.contains('H') { m.chosen } else { 0 },
                };
                mask |= hue;
                if a.life == 0 && a.gift == 0 { soft |= hue }
                let pay = if a.toll > 0 { Some(63) } else { a.filter.map(|k| if k.h.1 > 0 { k.h.0 } else { 63 }) };
                if a.toll > 0 {
                    // (with more than one such ability: the one that brings more)
                    let own = match a.c.as_str() { "any" => id_mask, "C" => 32, c => mask_of(c) };
                    same |= a.same;
                    if was != 0 { if gate.is_none_or(|g: Gate| an - a.toll as i32 > g.n - g.toll as i32) { gate = Some(Gate { mask: own, n: an, filter: 63, toll: a.toll, each: a.each, due: Due::of(a) }) } mask = was; continue }
                    toll = a.toll;
                }
                if let (Some(f), true) = (pay, was != 0) {
                    gate = Some(Gate { mask: mask & !was, n: a.n, filter: f, toll: 1, each: a.each, due: Due::of(a) });
                    mask = was;
                    continue;
                }
                (each, filter, life) = (a.each, pay, life.max(a.life));
                gift = gift.max(a.gift);
                let most = if a.per_charge { a.n * m.charge } else { an };
                if most > n { (n, tied) = (most, a.only.is_some().then_some(a)) }
                due = due.and(Due::of(a));
                same |= a.same;
                sac = a.sac;
                haste |= a.haste.as_ref().map_or(false, |f| spell.map_or(false, |v| v.id == 0 && self.fits(f, v, p, 0)));
                keep |= a.haste.is_some();
                // mana that copies the spell is spent like mana that gives haste: first on such a spell, else last
                haste |= a.copy.as_ref().map_or(false, |f| spell.map_or(false, |v| v.id == 0 && self.fits(f, v, p, 0)));
                keep |= a.copy.is_some();
            }
            // --- names4 (Jeweled Amulet: it has nothing else)
            if mask == 0 && wear == 1 { if let Some(w) = alt.take() { (mask, n, each, soft, wear) = (w.mask, w.n, w.each, w.mask, 2) } }
            if mask == 0 { if let Some(w) = alt.filter(|w| w.energy == 0 && wear == 0) { (mask, n, each, due, sac, soft, alt) = (w.mask, w.n, w.each, w.due, w.due.sac, w.mask, None) } }
            if let (Some(g), true) = (grant, mask == 0) {
                mask = 1 << COLORS.iter().position(|x| *x == g).unwrap();
                n = 1;
            }
            if any && mask == 0 { (mask, n) = (id_mask, 1) }
            if let (Some(k), true) = (lend, mask == 0) { (mask, n) = (mask_of(k.encode_utf8(&mut [0; 4])), 1) }
            if island && filter.is_none() && n <= 1 { (mask, n) = (mask | 2, 1) }
            if forest && filter.is_none() && n <= 1 { (mask, n) = (mask | 16, 1) }
            // --- named5 (Nexos: two colourless for some spells, or what it makes by itself)
            let (gift_of, twain) = match gift_of { Some(a) if self.any.named && a.c == "C" && a.only.is_some() && a.n > n && mask & 31 != 0 && alt.is_none() && filter.is_none() && !sac => { alt = Some(Other { mask: 32, n: a.n, each: false, energy: 0, due: Due::default() }); (None, true) } _ => (gift_of, false) };
            if let Some(a) = gift_of.filter(|a| a.n > n || mask == 0 || sac || a.n == n && (due.charge < 0 || life > a.life) && a.c == "any") { 
                // (its own abilities and what they cost are not used)
                (mask, n, each, filter, gate, same, sac) = (if a.c == "any" { id_mask } else if /* --- named5 */ a.c == "own" { self.view(i).colors & 31 } else { mask_of(&a.c) }, a.n, a.each, None, None, a.same, a.sac);
                (life, gift, toll, alt, wear, due, tied) = (a.life, a.gift, 0, None, 0, Due::of(a), a.only.is_some().then_some(a));
                soft = if a.life == 0 && a.gift == 0 { mask } else { 0 };
            // --- named5 (Tyvar Kell: a Llanowar Elves makes either)
            } else if let Some(a) = gift_of.filter(|a| self.any.named && mask != 0 && a.n == 1 && a.life == 0 && a.gift == 0 && a.only.is_none() && !a.sac && !a.each && a.charge == 0 && filter.is_none()) {
                let k = if a.c == "any" { id_mask } else { mask_of(&a.c) };
                if k & !mask != 0 {
                    soft |= k;
                    if n <= 1 && life == 0 && !sac && due == Due::default() { mask |= k } else if alt.is_none() { alt = Some(Other { mask: k, n: 1, each: false, energy: 0, due: Due::default() }) }
                }
            }
            // --- staples (what makes mana by itself may be tapped for something else's ability instead: that costs nothing of its own)
            if relic != 0 && mask != 0 && mask & relic == 0 && filter.is_none() && !sac {
                soft |= relic;
                if n <= 1 && life == 0 && due == Due::default() { mask |= relic } else if alt.is_none() { alt = Some(Other { mask: relic, n: 1, each: false, energy: 0, due: Due::default() }) }
            }
            // (a land that makes more than one mana may make one of its other type instead)
            if soil != 0 && filter.is_none() {
                soft |= soil;
                if n <= 1 && !sac && (mask == 0 || due == Due::default()) {
                    if mask & 31 & !soil == 0 { life = 0 }
                    (mask, n) = (mask | soil, 1)
                } else if (sac || n > 1 || due != Due::default()) && alt.is_none() { alt = Some(Other { mask: soil, n: 1, each: false, energy: 0, due: Due::default() }) }
            }
            if mask == 32 { n += extra_c }
            if elf > 0 { (mask, n) = (16, elf) }
            if more > n { (mask, n) = (mask | 16, more) }
            if m.plus > 0 && mask != 0 && !sac { n += m.plus; same |= mask.count_ones() > 1 }
            if self.any.extra && mask != 0 { n += self.tap_extra(i) }
            // --- axonil
            if self.lensed && mask != 0 { n += self.lens_mana(i) }
            if sac && m.card == self.db.treasure && *two.get_or_insert_with(|| self.has(p, |r| r.treasure_two) || self.any.golds && self.gold_twice(p)) { (n, same) = (2, true) }
            if m.id == self.keep.get() { if sac { continue } alt = alt.filter(|w| !w.due.sac) }
            // (Sandstone Needle wears out: used last, like what is sacrificed)
            sac |= due.charge < 0;
            deep -= due.mill;
            // --- tally (what is given or tapped for another part of the price)
            if let Some(h) = apart.iter().find(|h| h.0 == m.id) {
                if h.1 || due.sac || due.charge < 0 && m.charge + due.charge <= 0 { continue }
                alt = alt.filter(|w| !w.due.sac);
            }
            // (nothing but what its own abilities say costs life)
            if life == 0 && gift == 0 { soft = 63 } else { soft |= mask & !d.r.mana.iter().fold(0, |k, a| k | if a.c == "any" { id_mask } else { mask_of(&a.c) }) & if gift_of.is_some() || twain { 0 } else { 63 } }
            // --- staples (Mana Vault stays tapped; Forbidden Orchard makes a creature for somebody)
            if self.any.staples { sac |= d.odd && m.kw & CANT_UNTAP != 0 && !creature; keep |= d.trig_mask & 1 << Ev::TapMana as u32 != 0 }
            let mut adds = [0; 8];
            if self.any.pours && mask != 0 && !idle { self.pour(p, i, &mut mask, &mut n, &mut same, each, due, &mut alt, &mut adds) }
            if mask != 0 { out.push(Source { i, mask, n, sac, creature, haste, keep: keep && !haste, each, filter, gate, life, alt, spent: 0, same, first: false, more: (0, 0), wear, toll, gift, soft, due, tied, adds, pure: self.any.named && !m.blank && d.r.mana.iter().any(|a| a.pure) }) }
        }
        if self.any.alena { self.source_extras(p, spell, &mut out) }
        // --- staples
        if self.any.leaders {
            let colors = self.deck(p).colors;
            for (i, _) in self.pairs(p, spell, skip) { if !out.iter().any(|s| s.i == i) { out.push(Source { creature: true, keep: true, ..Source::plain(i, colors) }) } }
        }
        out
    }
    /// A land that made itself a creature to attack, and hasn't yet (not all lands at once: Rude Awakening untaps them for their mana).
    fn saved_land(&self, p: u8, m: &Perm) -> bool {
        m.ctrl == p && m.crewed && m.types & LAND != 0 && !m.tapped && self.def(m.card).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Animate { .. } | Fx::Shape { to: Sel::Src, .. }))) && self.attack_ahead() && self.can_attack(m)
    }
    /// (for a person's hint) Can it be paid without the land that is about to attack?
    pub(crate) fn legal_without_it(&self, p: u8, a: Action) -> bool {
        if !self.bf.iter().any(|m| self.saved_land(p, m)) { return true }
        let mut g = self.shallow();
        g.seated = None;
        g.legal(p, a)
    }
    pub fn mana_available(&self, p: u8) -> i32 {
        let fees = if self.pl[p as usize].fees { self.fee_mana(p) } else { 0 };
        let fees = fees + if self.any.staples { self.burst_gain(p) } else { 0 };
        let src = self.sources(p, None, 0);
        let plain = src.iter().map(|s| if s.pure { 2 } else { (s.all() - s.asks()).max(0) }).sum::<i32>();
        // --- tally (what costs mana and brings more, if the rest pays for it: Crypt of Agadeem)
        let tolls: i32 = src.iter().filter(|s| s.gate.is_some_and(|g| g.toll > 1 && plain - s.all() >= g.toll as i32)).map(|s| s.gated()).sum();
        fees + plain + tolls + self.pl[p as usize].pool.iter().sum::<i32>() + self.pl[p as usize].pool_spells
    }
    /// Which sources pay `cost`, and the pool afterwards.
    pub(crate) fn plan(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32, best: bool) -> Option<Paid> {
        // --- staples ({B} for 2 life)
        // --- named
        if let Some(k) = self.dyed(p, cost, spell) { return self.plan_mana(p, &k, spell, skip, best) }
        if self.any.named { if let Some(r) = self.plan_defiled(p, cost, spell, skip, best) { return r } }
        if self.any.leaders && self.pays_pips(p, cost) { return self.plan_pips(p, cost, spell, skip, best) }
        self.plan_mana(p, cost, spell, skip, best)
    }
    fn plan_mana(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32, best: bool) -> Option<Paid> {
        if self.any.shigeki {
            if let Some((rest, used)) = self.creature_mana(p, cost, spell, skip) {
                return self.plan_rest(p, &rest, spell, skip, best).map(|mut r| { r.used.extend(used); r });
            }
        }
        // --- staples
        if self.any.staples { return self.plan_rest(p, cost, spell, skip, best).or_else(|| self.plan_burst(p, cost, spell, skip, best)) }
        self.plan_rest(p, cost, spell, skip, best)
    }
    /// All its mana is for some spells only.
    pub(crate) fn narrow(&self, i: usize) -> bool {
        let m = &self.bf[i];
        let r = &self.def(m.card).r;
        !m.blank && !r.mana.is_empty() && r.mana.iter().all(|a| a.only.is_some() && !a.abil_only && !a.feed && !a.sac)
    }
    /// What pays first: lands for a spell that untaps lands again, and mana that pays for this and for little else. A creature's only when the pilot says so
    /// (`lean`): it can't attack or block afterwards.
    fn first_to_pay(&self, spell: &View, src: &mut [Source]) {
        if spell.id == 0 && self.def(spell.card).r.spell.iter().any(|f| matches!(f, Fx::UntapLands { .. })) {
            for s in src.iter_mut().filter(|s| !s.sac && self.bf[s.i].types & LAND != 0) { s.first = true }
        }
        for s in src.iter_mut().filter(|s| (!s.creature || self.lean && !s.sac) && self.narrow(s.i)) { (s.first, s.creature) = (true, false) }
    }
    fn plan_rest(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32, best: bool) -> Option<Paid> {
        let mut pool = self.pl[p as usize].pool;
        if cost.e as i32 > self.pl[p as usize].energy { return None }
        if spell.is_some_and(|v| v.id == 0 && v.types & (INSTANT | SORCERY) != 0) { pool[3] += self.pl[p as usize].pool_spells }
        // --- tally
        for t in &self.pl[p as usize].tied { if self.serves(t.2, spell, p) { pool[t.0 as usize] += t.1 } }
        if self.deck(p).colors.count_ones() > 1 || cost.h.1 > 0 || self.any.alena && self.land_bonus(p) != (0, 0) || self.any.pours && self.poured(p) {
            let mut src = self.sources(p, spell, skip);
            self.widen(p, cost, spell, &mut src);
            if let (true, Some(v)) = (best, spell) { self.first_to_pay(v, &mut src) }
            return self.plan_colors(p, src, pool, cost, best)
        }
        // Orb of Dragonkind: {1} from elsewhere, then two mana for this only (so not for a cost of 1)
        if let (true, Some(v)) = (cost.mv() >= 2, spell) {
            let orb = self.bf.iter().position(|m| m.ctrl == p && !self.rodded(p) && !m.tapped && !m.blank && !self.skipped(m, skip) && self.def(m.card).r.mana.iter()
                .any(|a| a.feed && self.law & STONY == 0 && (v.id == 0 || a.abil) && a.only.as_ref().map_or(true, |f| self.fits(f, v, p, 0))));
            if let Some(o) = orb {
                let one = Cost { g: 1, ..Cost::default() };
                if let Some(Paid { mut used, pool, life: l, mut due, .. }) = self.plan_from(self.sources(p, None, skip), pool, &one) {
                    let (mut rest, mut two) = (*cost, 2);
                    let id = self.deck(p).colors;
                    for c in 0..5 {
                        while two > 0 && rest.c[c] > 0 && id >> c & 1 == 1 { rest.c[c] -= 1; two -= 1 }
                    }
                    rest.g = rest.g.saturating_sub(two);
                    let mut src = self.sources(p, spell, skip);
                    src.retain(|s| !used.contains(&s.i));
                    if let Some(Paid { used: more, pool, haste, life, due: d, tied, .. }) = self.plan_from(src, pool, &rest) {
                        used.push(o);
                        due.extend(d);
                        used.extend(more);
                        return Some(Paid { used, pool, haste, life: life + l, energy: 0, worn: vec![], gave: 0, due, tied });
                    }
                }
            }
        }
        let mut src = self.sources(p, spell, skip);
        self.widen(p, cost, spell, &mut src);
        if let (true, Some(v)) = (best, spell) { self.first_to_pay(v, &mut src) }
        let gated = src.iter().any(|s| s.gate.is_some());
        let tolls = src.iter().any(|s| s.toll > 0 || s.alt.is_some() || s.wear == 2);
        if self.pl[p as usize].fees { return self.plan_fees(p, src, pool, cost, skip, best) }
        let r = self.plan_from(src, pool, cost);
        // Prismatic Lens: {1} for a colour, only if there is no other way
        if r.is_none() && (gated || tolls) { return self.plan_colors(p, self.sources(p, spell, skip), pool, cost, best) }
        // (what should go first may be needed for a colour that nothing else makes)
        if r.is_none() && best && spell.is_some() { return self.plan_rest(p, cost, spell, skip, false) }
        r
    }
    fn plan_from(&self, mut src: Vec<Source>, mut pool: [i32; 6], cost: &Cost) -> Option<Paid> {
        src.retain(|s| s.filter.is_none());
        if src.iter().map(|s| s.n).sum::<i32>() + pool.iter().sum::<i32>() < cost.mv() { return None }
        // colourless first, lands before creatures, Treasures last
        src.sort_by_key(|s| (s.sac, self.pricks(s.i), !s.first, s.mask & 31 != 0 && s.mask.count_ones() > 1, s.creature, s.life, s.n, s.keep, !s.haste));
        let mut used = vec![];
        let mut haste = false;
        // (life only for sources without another way to give mana)
        let mut life = 0;
        let hurts = |s: &Source| if s.mask & s.soft == 0 { s.life } else { 0 };
        let mut gave = 0;
        let (mut due, mut tied): (Vec<(usize, Due)>, Vec<Tied>) = (vec![], vec![]);
        for c in 0..5 {
            for _ in 0..cost.c[c] {
                if pool[c] > 0 {
                    pool[c] -= 1;
                    if !tied.is_empty() { spend_tied(&mut tied, c, 1) }
                    continue;
                }
                let k = src.iter().position(|s| s.mask >> c & 1 == 1)?;
                let s = src.remove(k);
                pool[c] += s.n - 1;
                haste |= s.haste;
                if s.soft >> c & 1 == 0 { life += s.life; gave += s.gift }
                due.push((s.i, s.due));
                if let (Some(a), true) = (s.tied, s.n > 1) { tied.push((c as u8, s.n - 1, a)) }
                used.push(s.i);
            }
        }
        let mut g = cost.g as i32;
        for c in [5, 0, 1, 2, 3, 4] {
            let k = pool[c].min(g);
            pool[c] -= k;
            g -= k;
            if !tied.is_empty() { spend_tied(&mut tied, c, k) }
        }
        src.sort_by_key(|s| (s.sac, self.pricks(s.i), !s.first, s.mask & 31 != 0, s.creature, hurts(s), -s.n, s.keep, !s.haste));
        for s in src {
            if g <= 0 { break }
            haste |= s.haste;
            life += hurts(&s);
            if s.mask & s.soft == 0 { gave += s.gift }
            due.push((s.i, s.due));
            used.push(s.i);
            let c = if s.mask & 31 == 0 { 5 } else { s.mask.trailing_zeros() as usize };
            pool[c] += (s.n - g).max(0);
            if let (Some(a), true) = (s.tied, s.n > g) { tied.push((c as u8, s.n - g, a)) }
            g -= s.n;
        }
        (g <= 0).then_some(Paid { used, pool, haste, life, energy: 0, worn: vec![], gave, due, tied })
    }
    /// The same with several colours: exact, and it keeps what the hand needs most. `best` false: any way to pay will do.
    fn plan_colors(&self, p: u8, mut src: Vec<Source>, pool: [i32; 6], cost: &Cost, best: bool) -> Option<Paid> {
        // --- names4 (one mana of each colour that isn't for generic costs: it makes only what the cost asks for by colour, so that nothing of it is ever needed elsewhere)
        if self.any.named && src.iter().any(|s| s.pure) {
            let asked = (0..5).filter(|&c| cost.c[c] > 0).fold(cost.h.0 & 31, |k, c| k | 1 << c);
            for s in src.iter_mut().filter(|s| s.pure) { s.mask &= asked; s.n = s.mask.count_ones() as i32 }
            src.retain(|s| s.mask != 0);
        }
        let mut have = pool.iter().sum::<i32>();
        have += src.iter().map(|s| (s.all() - s.asks()).max(0) + s.gated()).sum::<i32>();
        let bank = self.pl[p as usize].energy - cost.e as i32;
        have += src.iter().filter_map(|s| s.alt.filter(|w| w.energy == 0 || bank > 0).map(|w| (w.n - s.n).max(0))).sum::<i32>();
        let or_life = cost.h.0 & 64 != 0;
        if have + if or_life { cost.h.1 as i32 } else { 0 } < cost.mv() { return None }
        let pips: Vec<(u8, u8)> = (0..5).flat_map(|c| std::iter::repeat((1u8 << c, 255)).take(cost.c[c] as usize)).collect();
        let try_ = |src: &[Source], life: u8| {
            // (`assign` looks at no more: a creature with a million power taps for a million mana)
            const MOST: i32 = 128;
            let mut units: Vec<(u8, u8)> = vec![];
            let mut of: Vec<usize> = vec![];
            for c in 0..6 { for _ in 0..pool[c].min(MOST) { units.push((1 << c, 0)); of.push(usize::MAX) } }
            let mut demands = pips.clone();
            for _ in life..cost.h.1 { demands.push((cost.h.0 & 63, 255)) }
            let mut level = 0;
            for (k, s) in src.iter().enumerate() {
                let l = if let Some(m) = s.filter {
                    level += 1;
                    for _ in 0..s.asks() { demands.push((m, level)) }
                    level
                } else { 0 };
                if s.each {
                    for c in (0..6).filter(|c| s.mask >> c & 1 == 1) { units.push((1 << c, l)); of.push(k) }
                } else {
                    for _ in 0..s.n.min(MOST) { units.push((s.mask, l)); of.push(k) }
                }
                for _ in 0..s.more.0 { units.push((16, 0)); of.push(k) }
                for _ in 0..s.more.1 { units.push((self.deck(p).colors, 0)); of.push(k) }
                if s.pours() { for c in 0..6 { for _ in 0..s.adds[c] { units.push((if c < 5 { 1 << c } else { s.mask }, l)); of.push(k) } } }
            }
            for _ in 0..cost.g { demands.push((63, 255)) }
            units.truncate(128);
            of.truncate(128);
            Some((assign(&units, &demands)?, units, of, demands))
        };
        // Only whether it can be paid (asked thousands of times): the same units in the same order without lists. Of units that are alike no more count
        // than there are demands with a colour, and generic mana takes whatever is left.
        let fits = |src: &[Source], life: u8| {
            let mut asks = [(0u8, 0u8); 64];
            let mut d = 0;
            let quick = pips.len() + cost.h.1 as usize + src.iter().map(|s| s.toll.max(1) as usize).sum::<usize>() <= 64;
            let ok = quick && {
                for &x in &pips { asks[d] = x; d += 1 }
                for _ in life..cost.h.1 { asks[d] = (cost.h.0 & 63, 255); d += 1 }
                let mut level = 0;
                for s in src { if let Some(m) = s.filter { level += 1; for _ in 0..s.asks() { asks[d] = (m, level); d += 1 } } }
                let mut units = [(0u8, 0u8); 128];
                let (mut k, mut room, mut all) = (0, 128usize, 0);
                let mut add = |mask: u8, l: u8, n: i32| {
                    let n = (n.max(0) as usize).min(room);
                    room -= n;
                    if mask & 63 == 0 { return }
                    all += n;
                    for _ in 0..n.min(d) { units[k] = (mask, l); k += 1 }
                };
                for c in 0..6 { add(1 << c, 0, pool[c]) }
                level = 0;
                for s in src {
                    let l = if s.filter.is_some() { level += 1; level } else { 0 };
                    if s.each { for c in (0..6).filter(|c| s.mask >> c & 1 == 1) { add(1 << c, l, 1) } } else { add(s.mask, l, s.n) }
                    if s.more.0 > 0 { add(16, 0, s.more.0 as i32) }
                    if s.more.1 > 0 { add(self.deck(p).colors, 0, s.more.1 as i32) }
                    if s.pours() { for c in 0..6 { add(if c < 5 { 1 << c } else { s.mask }, l, s.adds[c] as i32) } }
                }
                all >= d + cost.g as usize && covers(&units[..k], &asks[..d])
            };
            let r = if quick { ok } else { try_(src, life).is_some() };
            if cfg!(test) { assert_eq!(r, try_(src, life).is_some(), "whether it can be paid") }
            r
        };
        // Phyrexian mana: with life only if the mana isn't there
        let any = |src: &[Source]| (0..=if or_life { cost.h.1 } else { 0 }).find(|&l| fits(src, l));
        // a filter that nothing can feed stays untapped, the fewest of them
        let fed = |src: &mut Vec<Source>| {
            let l = any(src);
            let f: Vec<usize> = (0..src.len()).filter(|&k| src[k].filter.is_some()).take(4).collect();
            if l.is_some() || f.is_empty() { return l }
            let mut sets: Vec<u32> = (1..1u32 << f.len()).collect();
            sets.sort_by_key(|x| x.count_ones());
            sets.into_iter().find_map(|x| {
                let rest: Vec<Source> = (0..src.len()).filter(|k| !f.iter().enumerate().any(|(j, i)| i == k && x >> j & 1 == 1)).map(|k| src[k].clone()).collect();
                let l = any(&rest)?;
                *src = rest;
                Some(l)
            })
        };
        let mut life = fed(&mut src);
        // --- tally (lands that cost mana: some of them, not all)
        if life.is_none() {
            let gates: Vec<usize> = (0..src.len()).filter(|&k| src[k].gate.is_some_and(|g| g.toll > 1)).take(4).collect();
            let mut sets: Vec<u32> = (1..1u32 << gates.len()).collect();
            sets.sort_by_key(|x| x.count_ones());
            for set in sets {
                let mut with = src.clone();
                for (j, &k) in gates.iter().enumerate() { if set >> j & 1 == 1 { let s = &mut with[k]; let g = s.gate.unwrap(); (s.mask, s.n, s.filter, s.toll, s.each, s.due, s.gate) = (g.mask, g.n, Some(g.filter), g.toll, g.each, g.due, None) } }
                life = fed(&mut with);
                if life.is_some() { src = with; break }
            }
        }
        for k in 0..src.len() {
            if life.is_some() { break }
            if let Some(g) = src[k].gate.filter(|g| g.toll <= 1) {
                (src[k].mask, src[k].n, src[k].filter, src[k].each, src[k].due) = (g.mask, g.n, Some(g.filter), g.each, g.due);
                life = any(&src);
            }
        }
        if life.is_none() { life = fed(&mut src) }
        // mana for energy: only if nothing else will do, the cheapest first
        let mut base: Vec<(usize, Other)> = vec![];
        if life.is_none() && src.iter().any(|s| s.alt.is_some_and(|w| w.energy == 0 || bank > 0)) {
            let mut left = bank;
            let mut ks: Vec<usize> = (0..src.len()).filter(|&k| src[k].alt.is_some()).collect();
            // (--- staples: of those that cost nothing the ones that lose least by it)
            ks.sort_by_key(|&k| { let w = src[k].alt.unwrap(); (w.energy, w.due.sac, if w.energy == 0 { src[k].n } else { 0 }) });
            for k in ks {
                let w = src[k].alt.unwrap();
                if life.is_some() || w.energy > left.max(0) { break }
                left -= w.energy;
                let i = src[k].i;
                base.push((i, src[k].switch(w)));
                if src[k].wear > 0 { src[k].wear = 2 }
                life = any(&src);
            }
        }
        let life = life?;
        // sources that make several mana of one colour: which one (the first three; more hardly ever matter)
        let same: Vec<usize> = (0..src.len()).filter(|&k| src[k].same && src[k].n > 1 && src[k].mask.count_ones() > 1).take(3).collect();
        if !same.is_empty() {
            let masks: Vec<u8> = same.iter().map(|&k| src[k].mask).collect();
            let all = (0..6usize.pow(same.len() as u32)).any(|code| {
                let mut x = code;
                for (j, &k) in same.iter().enumerate() {
                    if masks[j] >> (x % 6) & 1 == 0 { return false }
                    src[k].mask = 1 << (x % 6);
                    x /= 6;
                }
                fits(&src, life)
            });
            if !all { return None }
        }
        if !best { return Some(Paid { used: vec![], pool, haste: false, life: 0, energy: 0, worn: vec![], gave: 0, due: vec![], tied: vec![] }) }
        // what the rest of the hand wants of each colour, against what there is of it
        let mut want = [0.1f32; 6];
        let q = &self.pl[p as usize];
        for c in q.hand.iter().copied().chain(self.at_home(p).map(|x| x.1)) {
            for k in 0..5 { want[k] += self.def(c).cost.c[k] as f32 }
        }
        for k in 0..5 { want[k] /= 1.0 + src.iter().filter(|s| s.mask >> k & 1 == 1).count() as f32 }
        want[5] = 0.0;
        let worth = |s: &Source| (0..6).filter(|k| s.mask >> k & 1 == 1).map(|k| want[k]).sum::<f32>();
        // leave out what can be spared, the most useful first
        let found = src.clone();
        let found_filter = src.iter().any(|s| s.filter.is_some());
        src.sort_by(|a, b| (!a.first, a.sac, self.pricks(a.i), a.keep, a.creature, a.life, !a.haste).cmp(&(!b.first, b.sac, self.pricks(b.i), b.keep, b.creature, b.life, !b.haste)).then(worth(a).total_cmp(&worth(b))).then(b.n.cmp(&a.n)));
        // (more mana than `assign` looks at)
        if !fits(&src, life) { src = found }
        let mut k = src.len();
        while k > 0 {
            k -= 1;
            let s = src.remove(k);
            if !fits(&src, life) { src.insert(k, s) }
        }
        // a Treasure that only fed a filter, which has gone since, can be spared too
        if found_filter {
            let mut k = src.len();
            while k > 0 {
                k -= 1;
                if !src[k].sac { continue }
                let s = src.remove(k);
                if !fits(&src, life) { src.insert(k, s) }
            }
        }
        for (i, way) in base {
            let Some(k) = src.iter().position(|s| s.i == i) else { continue };
            let was = src[k].switch(way);
            if !fits(&src, life) { src[k].switch(was); } else if src[k].wear > 0 { src[k].wear = 1 }
        }
        let (mut paid, units, of, demands) = try_(&src, life).unwrap();
        // --- tally (mana that is only for this goes before mana in the pool that is for anything)
        for u in (0..of.len()).filter(|&u| of[u] != usize::MAX && src[of[u]].tied.is_some()) {
            if paid.contains(&u) { continue }
            if let Some(d) = (0..demands.len()).find(|&d| of[paid[d]] == usize::MAX && demands[d].1 == 255 && demands[d].0 & units[u].0 != 0) { paid[d] = u }
        }
        let (mut paid_life, mut tied) = (vec![false; src.len()], vec![]);
        let mut left = [0; 6];
        let mut hurt = 2 * life as i32;
        let mut gave = 0;
        for (u, &k) in of.iter().enumerate() {
            match paid.iter().position(|&x| x == u) {
                Some(d) => if k != usize::MAX && (src[k].life > 0 || src[k].gift > 0) && demands[d].0 & units[u].0 & src[k].soft == 0 && !std::mem::replace(&mut paid_life[k], true) { hurt += src[k].life; gave += src[k].gift },
                None => {
                    let c = (0..6).filter(|c| units[u].0 >> c & 1 == 1).max_by(|&a, &b| want[a].total_cmp(&want[b])).unwrap();
                    left[c] += 1;
                    if let Some(a) = (k != usize::MAX).then(|| src[k].tied).flatten() { tied.push((c as u8, 1, a)) }
                }
            }
        }
        Some(Paid { haste: src.iter().any(|s| s.haste), used: src.iter().map(|s| s.i).collect(), pool: left, life: hurt, energy: src.iter().map(|s| s.spent).sum(), worn: src.iter().filter(|s| s.wear == 2).map(|s| self.bf[s.i].id).collect(), gave, due: src.iter().map(|s| (s.i, s.due)).collect(), tied })
    }
    /// Untapped creatures that make no mana themselves, the ones best tapped for Springleaf Drum first: in one's own turn those that can't attack.
    fn drummers(&self, p: u8) -> Vec<usize> {
        let mut l: Vec<usize> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && !m.tapped && m.types & CREATURE != 0 && (m.sick && m.kw & HASTE == 0 || self.def(m.card).r.mana.is_empty()) }).collect();
        l.sort_by_key(|&i| { let m = &self.bf[i]; (!(m.sick && m.kw & HASTE == 0), m.p + m.t, m.id) });
        l
    }
    /// The colours that lands of p's opponents could make.
    fn opp_colors(&self, p: u8) -> u8 {
        self.bf.iter().filter(|m| m.ctrl != p && m.types & LAND != 0).flat_map(|m| self.def(m.card).r.mana.iter().map(move |a| (m, a)))
            .fold(0, |k, (m, a)| k | match a.c.as_str() { "any" => self.deck(m.ctrl).colors, "opp" => 0, "fallen" => self.fallen_colors(m.ctrl), "lands" => self.land_types(m.ctrl, false) & 31, "gates" => self.gate_colors(m.ctrl), c => mask_of(c) & 31 })
            // --- staples
            | if self.any.staples { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != p && self.bf[i].types & LAND != 0).fold(0, |k, i| k | self.soil(i)) } else { 0 }
    }
    /// Does something with this permanent kept from being sacrificed for mana.
    fn keeping<T>(&self, id: i32, f: impl FnOnce() -> T) -> T {
        let was = self.keep.replace(id.max(0) as u32);
        let r = f();
        self.keep.set(was);
        r
    }
    pub fn can_pay(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        // --- tally
        // --- permits
        self.plan(p, cost, spell, skip, false).is_some() && self.outlives(p, cost, spell, skip) && (self.barbed == 0 || !self.dies_of_paying(p, cost, spell, skip))
    }
    /// Pays (panics if it can't); true if the spell gains haste from the mana.
    pub(crate) fn pay(&mut self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        let Paid { used, mut pool, haste, life, energy, worn, gave, due, tied } = self.plan(p, cost, spell, skip, true).unwrap_or_else(|| panic!("pay: checked by can_pay: {cost:?} for {:?}, skip {skip}, turn {}", spell.map(|v| &self.def(v.card).name), self.turn));
        self.stats.mana_spent[p as usize] += cost.mv();
        let had = self.pl[p as usize].pool[3];
        // --- tally
        if !tied.is_empty() || !self.pl[p as usize].tied.is_empty() { self.untie(p, &mut pool, tied, spell) }
        // --- axonil
        // --- names3
        if self.any.named && spell.is_some_and(|v| v.id == 0) { self.named.more.beasts = used.iter().filter(|&&i| self.bf[i].types & CREATURE != 0).map(|&i| self.def(self.bf[i].card).r.mana.iter().map(|a| a.n).max().unwrap_or(1).max(1)).sum() }
        // (a creature tapped for convoke, or an artifact for improvise, is no mana)
        self.helped = if spell.is_some_and(|v| v.id == 0) { used.iter().filter(|&&i| self.convokes(i, spell)).count() as i32 } else { 0 };
        if self.unpaid && (cost.mv() > 0 && (pool != self.pl[p as usize].pool || used.iter().any(|&i| !self.convokes(i, spell)))) { self.unpaid = false }
        // --- named
        if self.any.named { if let Some(v) = spell.filter(|v| v.id == 0) { self.named.convoked = (v.card, used.iter().filter(|&&i| self.bf[i].types & CREATURE != 0 && self.convokes(i, spell)).map(|&i| self.bf[i].id).collect()) } }
        self.pl[p as usize].pool = pool;
        let only = self.pl[p as usize].pool_spells;
        if only > 0 && spell.is_some_and(|v| v.id == 0 && v.types & (INSTANT | SORCERY) != 0) {
            // the restricted mana goes first
            let q = &mut self.pl[p as usize];
            q.pool_spells = (only - (had + only - pool[3]).max(0)).clamp(0, pool[3]);
            q.pool[3] -= q.pool_spells;
        }
        let q = &mut self.pl[p as usize];
        q.pool_stays = q.pool_stays.min(q.pool[3]);
        // --- tally
        for k in 0..6 { q.pool_keeps[k] = q.pool_keeps[k].min(q.pool[k]) }
        if let Some(v) = spell.filter(|v| v.id == 0) {
            self.sure = used.iter().any(|&i| self.def(self.bf[i].card).r.mana.iter().any(|a| a.sure && a.only.as_ref().map_or(true, |f| self.fits(f, v, p, 0)) && a.sure_f.as_ref().is_none_or(|f| self.fits(f, v, p, 0))));
            let n = used.iter().filter(|&&i| self.def(self.bf[i].card).r.mana.iter().any(|a| a.copy.as_ref().map_or(false, |f| self.fits(f, v, p, 0)))).count();
            self.copies_paid += n as i32;
        }
        if haste { self.exert_lands(&used) }
        // --- blocks
        if self.any.past && spell.is_some_and(|v| v.id == 0) { self.hues = self.hues_of(p, &used, cost) }
        if self.any.expends && spell.is_some_and(|v| v.id == 0) { self.expend(p, cost.mv()) }
        if let (true, Some(v)) = (self.any.alena, spell.filter(|v| v.id == 0)) { self.mana_spent(p, v, &used) }
        self.lose_life(p, life);
        // --- tally
        if gave > 0 { for q in self.opps(p) { self.gain(q, gave) } }
        let due: Vec<Due> = used.iter().map(|&i| due.iter().find(|x| x.0 == i).map_or_else(|| self.def(self.bf[i].card).r.mana.iter().fold(Due::default(), |d, a| d.and(Due::of(a))), |x| x.1)).collect();
        let (gain, mill) = due.iter().fold((0, 0), |s, d| (s.0 + d.gain, s.1 + d.mill));
        // --- axonil
        let pricks = if self.barbed > 0 { self.pricks_of(&used) } else { vec![] };
        // --- named5
        let tolled = self.any.named && used.iter().any(|&i| self.bf[i].types & LAND != 0);
        // --- staples
        // --- events
        let all: Vec<View> = if self.any.events && self.bf.iter().any(|m| self.hot(m.card).trig_mask & 1 << Ev::TapsForMana as u32 != 0) { used.iter().map(|&i| self.view(i)).collect() } else { vec![] };
        let tapped: Vec<View> = if self.any.staples { used.iter().filter(|&&i| self.hot(self.bf[i].card).trig_mask & 1 << Ev::TapMana as u32 != 0).map(|&i| self.view(i)).collect() } else { vec![] };
        self.pl[p as usize].energy -= cost.e as i32 + energy;
        self.pl[p as usize].energy_paid += cost.e as i32 + energy;
        // --- tally
        if gain > 0 { self.gain(p, gain) }
        // --- names4 (a counter for the mana: it isn't tapped for it)
        if self.any.named { for &i in &used { if self.def(self.bf[i].card).r.mana.iter().any(|a| a.roots) && !self.bf[i].blank { self.bf[i].used |= 1 << 30; self.put_kind(i, Counted::of("-0/-1"), 1, p); } } }
        // --- blocks
        for id in worn { if let Some(i) = self.idx(id) { if self.any.arms && self.def(self.bf[i].card).r.mana.iter().any(|a| a.wanes) { self.put_minus(i, 1, p) } else { self.bf[i].charge -= 1 } } }
        // --- staples
        if self.any.leaders { for (i, j) in self.pairs(p, spell, skip) { if used.contains(&i) { self.bf[j].tapped = true } } }
        let (mut gone, mut drums) = (vec![], 0);
        // --- named5
        let snow: Vec<u32> = if self.any.named { used.iter().filter(|&&i| self.def(self.bf[i].card).snow).map(|&i| self.bf[i].id).collect() } else { vec![] };
        for (i, d) in used.into_iter().zip(due) {
            self.bf[i].tapped = true;
            self.bf[i].charge += d.charge;
            if self.bf[i].gilded { gone.push(self.bf[i].id); continue }
            if d.sac || d.charge < 0 && self.bf[i].charge <= 0 { gone.push(self.bf[i].id) }
            if d.drum { drums += 1 }
            if d.minus { self.bf[i].counters += 1 }
        }
        // --- blocks
        if self.any.golds { self.golden = spell.is_some_and(|v| v.id == 0) && gone.iter().filter_map(|&id| self.idx(id)).any(|i| self.bf[i].gilded || self.def(self.bf[i].card).kind_of("Treasure")) }
        if self.any.leaders { self.court.golds = gone.iter().filter_map(|&id| self.idx(id)).filter(|&i| self.bf[i].gilded || self.def(self.bf[i].card).kind_of("Treasure")).count() as i32 }
        // --- named5
        if self.any.named && spell.is_some_and(|v| v.id == 0) { self.paid_with(p, &gone, &snow) }
        if self.log.is_some() { self.burnt = gone.iter().filter_map(|&id| self.idx(id)).map(|i| self.bf[i].card).collect() }
        for _ in 0..drums { if let Some(&i) = self.drummers(p).first() { self.bf[i].tapped = true } }
        // (like any other sacrifice: what isn't a token lies in the graveyard then)
        if !gone.is_empty() { self.go_together(&gone, How::Sacrifice, true) }
        // --- named5
        if tolled { self.toll_lands(p) }
        // --- axonil
        for v in pricks { self.dmg_player(p, 1, &v, false) }
        // --- tally
        if mill > 0 { self.mill(p, mill) }
        // --- staples
        for v in tapped { self.emit(Ev::TapMana, v, p) }
        // --- events
        for v in all { self.emit(Ev::TapsForMana, v, p) }
        haste
    }
    pub fn from_card(&self, p: u8, f: From) -> Option<CardId> {
        let q = &self.pl[p as usize];
        match f {
            From::Hand(i) => q.hand.get(i).copied(),
            From::Cmd => q.cmd_zone.then(|| self.deck(p).commander),
            From::Partner => self.deck(p).partner.filter(|_| q.partner_zone),
            From::Exile(i) => q.exile.get(i).filter(|e| e.until >= self.turn && self.can_play(p, e)).map(|e| e.card),
            From::Top => q.library.last().copied(),
            From::Gy(i) => q.gy.get(i).copied().filter(|&c| {
                self.own_gy(p, c) || self.any.zones && self.lets_out(p, c)
            }),
        }
    }
    /// The card itself, or an older rule, lets p cast it from the graveyard.
    pub(super) fn own_gy(&self, p: u8, c: CardId) -> bool {
        let (q, d) = (&self.pl[p as usize], self.def(c));
        q.gy_open || self.any.named && d.r.mayhem.is_some() && q.pitched.contains(&c) || q.jump.contains(&c) || q.flashy.contains(&c) || self.flashes(p, c) || self.any.named && d.types & LAND == 0 && self.named.cellar.contains(&p) || (q.emblem && d.types & (INSTANT | SORCERY) != 0) || ((d.r.retrace || self.retraced(p, c)) && q.hand.iter().any(|&h| self.def(h).types & LAND != 0)) || d.r.flashback.is_some() || d.r.harmonize.is_some() || d.r.disturb.is_some() || d.r.flashback_tap.is_some() || d.r.escape.as_ref().is_some_and(|k| q.gy.len() as i32 > k.1) || d.r.gy_cast.as_ref().map_or(false, |k| self.cond(k, &self.ctx(p, self.card_view(c, p))))
    }
    pub fn spell_cost(&self, p: u8, card: CardId, from: From, x: i32) -> Cost {
        // --- named5
        if self.any.named { let k = self.spell_cost_of(p, card, from, x); return self.last_word(p, card, from, x, k) }
        self.spell_cost_of(p, card, from, x)
    }
    fn spell_cost_of(&self, p: u8, card: CardId, from: From, x: i32) -> Cost {
        let d = self.def(card);
        // --- staples
        if self.any.leaders { if let Some(k) = self.court.price.get() { return k } if x == OFFERED { return self.offer_for(p, card, from).map_or(d.cost, |o| o.1) } }
        // --- blocks
        if x <= KID { let k = self.spell_cost(p, card, from, KID - x); return self.kid_of(p).map_or(k, |b| bloom::both(k, b.1)) }
        if let From::Exile(i) = from { if self.pl[p as usize].exile.get(i).is_some_and(|e| e.free) { return Cost { g: (self.far_tax(p, from) + if self.any.events { self.dues(p, &self.view_from(card, p, from)) } else { 0 }).max(0) as u8, ..Cost::default() } } }
        let v = self.view_from(card, p, from);
        let mut cost = d.cost;
        // --- named
        if let From::Exile(i) = from { if self.any.named && self.pl[p as usize].exile.get(i).is_some_and(|e| e.by == named::AIRBENT) { cost = Cost { g: 2, ..Cost::default() } } }
        // --- names4
        if let From::Exile(i) = from { if self.any.named && self.pl[p as usize].exile.get(i).is_some_and(|e| e.by == names4::IMPOUNDED) { cost.g += 2 } }
        // --- blocks
        if let From::Hand(_) = from { if self.any.bloom && self.plays_free(p, card, x) { cost = Cost { x: if d.r.multikicker.is_some() { cost.x } else { 0 }, ..Cost::default() } } }
        // --- staples (an effect lets p play it from there: not for the card's own price)
        let way = if self.any.zones && matches!(from, From::Gy(_) | From::Top) { self.way(p, card, from, x) } else { None };
        let ruled = way.is_some_and(|w| w.rule.is_some());
        if let (From::Gy(_), Some((k, _)), false) = (from, &d.r.escape, ruled) { cost = *k }
        if let (From::Exile(i), Some(k)) = (from, &d.r.foretell) { if self.pl[p as usize].exile.get(i).is_some_and(|e| e.by & !FORETOLD_TURN == FORETOLD) { cost = *k } }
        if let (From::Gy(_), Some(k), false) = (from, &d.r.flashback, ruled) { cost = *k }
        // --- blocks
        if let (From::Gy(_), Some(n), false) = (from, &d.r.flashback_less, ruled) { cost.g = (cost.g as i32 - self.num(n, &self.ctx(p, v))).max(0) as u8 }
        // --- staples
        if let (From::Gy(_), Some(k), false) = (from, &d.r.harmonize, ruled) { cost = *k }
        // --- named
        if let (From::Gy(_), Some(k), false) = (from, &d.r.mayhem, ruled) { cost = *k }
        if way.is_some_and(|w| w.rule.is_some_and(|r| r.life)) { cost = Cost::default() }
        if let (From::Gy(_), Some((_, k)), false) = (from, &d.r.disturb, ruled) { cost = *k }
        if let (From::Gy(_), Some(_), false) = (from, &d.r.flashback_tap, ruled) { cost = Cost::default() }
        if let (1, Some(k)) = (x, &d.r.alt) { cost = k.cost; }
        if let (SNEAK, Some(k)) = (x, &d.r.sneak) {
            if d.r.ninjutsu { return self.ninja_cost(p, from, card).unwrap_or(*k) }
            // --- late (a commander, too, for its tax)
            if let From::Cmd | From::Partner = from { let q = &self.pl[p as usize]; return Cost { g: k.g + if from == From::Cmd { q.tax } else { q.partner_tax } as u8, ..*k } }
            return *k
        }
        // --- xyris and ivy
        if let (MUTATE, Some(k)) = (x, &d.r.mutate) { cost = *k }
        if let (1, Some(k)) = (x, &d.r.kicker) {
            for i in 0..5 { cost.c[i] += k.c[i] }
            if k.h.1 > 0 { cost.h = (k.h.0, cost.h.1 + k.h.1) }
            cost.g += k.g;
        }
        // --- blocks (each kick has its colours too: `cost.x` is only the rest of it)
        if let Some(k) = &d.r.multikicker { for i in 0..5 { cost.c[i] = cost.c[i].saturating_add((k.c[i] as i32 * x.clamp(0, 60)) as u8) } }
        let mut g = cost.g as i32 + cost.x as i32 * x;
        if d.r.multikicker.as_ref().is_some_and(|k| k.g == 0) { g -= x }
        if from == From::Cmd { g += self.pl[p as usize].tax }
        if from == From::Partner { g += self.pl[p as usize].partner_tax }
        for m in &self.bf {
            if m.ctrl != p { continue }
            if let Some(l) = &self.def(m.card).r.less {
                // --- names4 (X counts for the mana value of the spell)
                let v = if d.cost.x > 0 && d.r.multikicker.is_none() && (1..100).contains(&x) { View { mv: v.mv + d.cost.x as i32 * x, ..v } } else { v };
                if !m.blank && self.fits(&l.f, &v, p, m.id) { g -= self.num(&l.n, &Ctx { src: View { id: m.id, counters: m.counters, ..v }, ..self.ctx(p, v) }) }
            }
        }
        if let Some(n) = &d.r.less_self { g -= self.num(n, &self.ctx(p, v)) }
        // --- named3
        if d.r.sac_less.is_some() { g -= x.max(0) }
        // --- late
        if self.any.late { g -= self.less_for_first(p, &v) }
        if let Some((hues, n)) = &d.r.hue_less { for _ in 0..self.num(n, &self.ctx(p, v)).clamp(0, 20) { g -= late::hues_off(&mut cost, hues) } }
        // --- named
        if self.any.named { g -= self.less_also(p, &v) }
        // --- blocks
        if self.any.eminent { g -= self.less_from_home(p, &v) }
        // --- giada
        // --- sai
        // --- gisa
        // --- ghalta
        // --- zaffai
        if d.r.delve { g -= g.clamp(0, (self.pl[p as usize].gy.len() as i32 - matches!(from, From::Gy(_)) as i32).max(0)) }
        // --- borg
        for (f, n) in &self.pl[p as usize].next_less { if self.fits(f, &v, p, 0) { g -= self.num(n, &self.ctx(p, v)) } }
        // --- satya
        if let From::Exile(i) = from {
            if self.pl[p as usize].exile.get(i).map_or(false, |e| e.any) {
                g += cost.c.iter().map(|&k| k as i32).sum::<i32>() + cost.h.1 as i32;
                (cost.c, cost.h) = ([0; 5], (0, 0));
            }
        }
        // --- gornog
        if let (1, Some(k)) = (x, &d.r.other) { g += k.cost.g as i32 - d.cost.g as i32; (cost.c, cost.h) = (k.cost.c, k.cost.h) }
        // --- axonil
        if x != 1 { g += d.r.surcharge }
        for (k, m) in d.r.spree.iter().enumerate() {
            if x >> k & 1 == 1 { g += m.cost.g as i32; for i in 0..5 { cost.c[i] += m.cost.c[i] } }
        }
        // --- hermes
        // --- wort
        // --- sidisi
        // --- brago
        g += self.pl.iter().enumerate().filter(|(q, o)| *q != p as usize && o.alive).map(|(_, o)| o.levy).sum::<i32>();
        // --- events
        if self.any.events { g += self.dues(p, &v) }
        // --- hapatra
        // --- alexios
        // --- lightpaws
        // --- shigeki
        // --- irenicus
        if self.any.gifts {
            for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
                if let Some((f, k)) = &self.def(m.card).r.dearer { if self.fits(f, &v, p, m.id) { cost.c[COLORS.iter().position(|c| c == k).unwrap()] += 1 } }
            }
        }
        // --- loki
        // --- magar
        // --- xyris
        if d.r.split {
            g -= d.cost.g as i32;
            for i in 0..5 { cost.c[i] = cost.c[i].saturating_sub(d.cost.c[i]) }
        }
        // --- alena
        // --- kastral
        if self.any.birds { g += self.far_tax(p, from) - self.seal_less(p, card) }
        // --- permits
        if self.any.permits { g += self.permit_cost(p, card, from, x) }
        // --- xyris and ivy
        if self.any.ivy { g -= self.aimed_less(p, card) }
        // --- staples
        if self.any.watches { g -= self.less_by_type(p, &v) }
        if let (From::Gy(_), true, false) = (from, d.r.harmonize.is_some(), ruled) { g -= self.harmonizer(p, g).map_or(0, |h| h.1) }
        // --- end
        // --- named
        if let Some(k) = d.r.mode_costs.get(x.max(0) as usize) { g += k.g as i32; for i in 0..5 { cost.c[i] += k.c[i] } }
        if self.any.named { self.less_hues(p, &v, &mut cost) }
        if let Some((f, n)) = &d.r.marches { g -= n * self.marchers(p, card, from, f, *n, &Cost { g: g.clamp(0, 200) as u8, x: 0, ..cost }, &v) }
        cost.g = g.clamp(0, 200) as u8;
        cost.x = 0;
        // --- named3
        if self.any.named { self.less_flood(p, card, &mut cost) }
        if let Some((c, n)) = d.r.twobrid.filter(|_| self.any.named) { return self.two_or_one(p, c, n, cost, &v) }
        // --- named5
        if self.any.named && !d.r.twobrids.is_empty() { return self.twos_or_ones(p, &d.r.twobrids, cost, &v) }
        // --- named
        if self.any.named && !d.r.hybrids.is_empty() && cost.c[4] > 0 { return self.hybrids(p, &d.r.hybrids, cost, &v) }
        cost
    }
    /// The largest X payable.
    pub fn max_x(&self, p: u8, card: CardId, from: From) -> i32 {
        if let From::Exile(i) = from { if self.pl[p as usize].exile[i].free { return 0 } }
        // --- staples (it costs life, so X is 0)
        if self.any.zones && self.way(p, card, from, 0).is_some_and(|w| w.rule.is_some_and(|r| r.life)) { return 0 }
        let v = self.view_from(card, p, from);
        let mut x = 0;
        while x < 60 && self.can_pay(p, &self.spell_cost(p, card, from, x + 1), Some(&v), 0) { x += 1 }
        x
    }

    // ---- zones
    fn pop_top(&mut self, p: u8) -> Option<CardId> {
        let n = self.pl[p as usize].library.len();
        if n == 0 { return None }
        if self.hidden && !self.top_known(p) {
            let k = self.rng.below(n);
            self.pl[p as usize].library.swap(k, n - 1);
        }
        let c = self.pl[p as usize].library.pop();
        // --- staples
        if self.any.mills { if let Some(c) = c { self.court.popped.push((p, c)) } }
        self.unstack(p, c);
        self.top_gone(p);
        if self.pl[p as usize].plan.is_some() { self.plan_gone(p, c) }
        c
    }
    pub(crate) fn top_known(&self, p: u8) -> bool {
        self.pl[p as usize].known_top || self.known(p) > 0 || self.looks_at_top(p) || (self.pl[p as usize].plan.is_some() && self.planned(p) == Some(0))
    }
    fn looks_at_top(&self, p: u8) -> bool {
        self.any.zones && self.sees_top(p) || self.rare(CAST_TOP).any(|m| m.ctrl == p) || self.any.bloom && self.has(p, |r| r.from_top.is_some())
    }
    /// The top card left. In a copy the next one isn't known, so nothing may look at the real one.
    fn top_gone(&mut self, p: u8) {
        let looks = self.looks_at_top(p);
        if self.hidden && looks && self.known(p) == 0 { self.top_unknown(p) }
        self.pl[p as usize].topped = false;
        self.pl[p as usize].known_top = looks;
    }
    fn top_unknown(&mut self, p: u8) {
        let n = self.pl[p as usize].library.len();
        if n > 0 {
            let k = self.rng.below(n);
            self.pl[p as usize].library.swap(k, n - 1);
        }
    }
    fn to_bottom(&mut self, p: u8, mut cards: Vec<CardId>) {
        self.rng.shuffle(&mut cards);
        cards.append(&mut self.pl[p as usize].library);
        self.pl[p as usize].library = cards;
    }
    pub fn draw(&mut self, p: u8, n: i32) {
        // (whoever is out draws nothing: a trigger of the damage that did it)
        if !self.pl[p as usize].alive { return }
        // --- staples
        let n = if self.any.draws { self.drawn_out(p, n) } else { n };
        // --- named3
        let n = if self.any.named { self.drawn_twice(p, n) } else { n };
        for _ in 0..n {
            if self.any.draws && self.no_more(p) { return }
            // --- staples
            if self.any.zones && self.dredged(p) { continue }
            // --- events
            if self.any.events && self.draws_otherwise(p) { continue }
            match self.pop_top(p) {
                Some(c) => {
                    self.pl[p as usize].hand.push(c);
                    if self.any.mills { self.court.popped.pop(); }
                    if self.any.zones { self.pl[p as usize].fresh.push(c) }
                    self.unseen_draw(p);
                    self.pl[p as usize].drawn += 1;
                    self.stats.cards_drawn[p as usize] += 1;
                    let v = self.card_view(c, p);
                    // --- xyris (the number of the card this turn, negative for the first one of the player's own draw step)
                    let own = self.step_draw.take_if(|q| *q == p).is_some();
                    let k = self.pl[p as usize].drawn;
                    self.emit_n(Ev::Draw, v, p, if own { -k } else { k });
                    if k == 1 { self.wonder(p, c) }
                }
                None if self.any.draws && self.has(p, |r| r.wins_empty) => return self.wins_by_drawing(p),
                None if self.cant_be_out(p) => return,
                None => {
                    say!(self, "{} draws from an empty library", self.name(p));
                    self.pl[p as usize].life = -999;
                    return;
                }
            }
        }
    }
    /// Does p control a permanent with this rule?
    pub fn has(&self, p: u8, f: impl Fn(&Rules) -> bool) -> bool {
        // --- names4 (and what a permanent was given for good)
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && (f(&self.def(m.card).r) || self.any.lasting && m.gifts().iter().any(|g| f(&self.def(g.0).r)))) || self.any.lasting && self.rulings().iter().any(|x| x.0 == p && f(&self.def(x.1).r))
    }
    pub fn gain(&mut self, p: u8, n: i32) {
        if n <= 0 || !self.pl[p as usize].alive { return }
        // --- axonil
        if self.any.burn && self.no_gain(p) { return }
        // --- names4
        if self.never_heals(p) { return }
        #[allow(unused_mut)]
        let mut n = n;
        // --- giada
        n += self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.life_bonus).sum::<i32>();
        // --- staples (first what adds)
        n = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.gain_times).filter(|&k| k > 1).fold(n, |a, k| a.saturating_mul(k).min(HUGE));
        // --- sai
        // --- gisa
        // --- ghalta
        // --- zaffai
        // --- borg
        // --- satya
        // --- gornog
        // --- hermes
        // --- wort
        // --- sidisi
        // --- brago
        // --- hapatra
        // --- alexios
        // --- lightpaws
        // --- shigeki
        // --- irenicus
        self.pl[p as usize].healed = true;
        // --- loki
        // --- magar
        // --- xyris
        // --- alena
        // --- kastral
        if self.pl[p as usize].aegis.is_some() || self.pl[p as usize].fixed.is_some() { return }
        // --- end
        self.pl[p as usize].life += n;
        // --- axonil
        self.pl[p as usize].gained += n;
        let v = self.card_view(self.deck(p).commander, p);
        self.emit_n(Ev::GainLife, v, p, n);
    }
    // --- satya
    pub fn gain_energy(&mut self, p: u8, n: i32) { self.gain_energies(p, &[n]) }
    /// So many times that much, one after the other.
    fn gain_energies(&mut self, p: u8, all: &[i32]) {
        // --- named
        if self.any.puts { self.puts_on(p, all.iter().sum()) }
        // the player chooses the order: first what adds, then what doubles
        let (mut plus, mut twice) = (0, 0);
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) { plus += self.def(m.card).r.energy_plus; twice += self.def(m.card).r.energy_double as u32 }
        let got: i64 = all.iter().filter(|n| **n > 0).map(|&n| { let mut n = n + plus; for _ in 0..twice { n = (2 * n).min(9999) } n as i64 }).sum();
        let got = if self.any.events { self.swells(p, p, got.min(HUGE as i64) as i32) as i64 } else { got * self.swells(p, p, 1) as i64 };
        if got == 0 { return }
        // (more than enough for anything, and it can't overflow)
        self.pl[p as usize].energy = (self.pl[p as usize].energy as i64 + got).min(10_000_000) as i32;
        say!(self, "    {} gets {got} energy ({})", self.name(p), self.pl[p as usize].energy);
    }
    pub fn spend_energy(&mut self, p: u8, n: i32) {
        if n <= 0 { return }
        self.pl[p as usize].energy -= n;
        self.pl[p as usize].energy_paid += n;
        say!(self, "    {} pays {n} energy ({} left)", self.name(p), self.pl[p as usize].energy);
    }
    /// Logs the energy that went into a cost (`had` before).
    fn say_energy(&mut self, p: u8, had: i32) {
        let n = self.pl[p as usize].energy;
        if n < had { say!(self, "    {} pays {} energy ({n} left)", self.name(p), had - n) }
        self.say_burnt(p);
    }
    /// What p has just sacrificed to pay (a Treasure): else a spell seems to cost more than there are lands.
    pub(crate) fn say_burnt(&mut self, p: u8) {
        let mut l = std::mem::take(&mut self.burnt);
        while let Some(&c) = l.first() {
            let n = l.len();
            l.retain(|&x| x != c);
            say!(self, "    {} sacrifices {} {} for mana", self.name(p), n - l.len(), self.def(c).name);
        }
    }
    /// p is about to gain control of permanent `id`: its controller may still do with it what they can (a sacrifice, Magar's noting). False: it is gone.
    pub(crate) fn before_theft(&mut self, id: u32, p: u8, eot: bool) -> bool {
        let Some(q) = self.idx(id).map(|i| self.bf[i].ctrl) else { return false };
        let take = |g: &mut Game| if let Some(i) = g.idx(id) { g.claim(i, p, eot) };
        self.for_good = !eot;
        if q != p { self.respond_sac(q, &[id], &take) }
        self.for_good = false;
        if q != p && !eot { self.denies(q, id, &take) }
        self.idx(id).is_some()
    }
    /// `by` targets permanent i to gain control of it: one question for a person, about both. Where it is then, or None.
    pub(crate) fn aim_theft(&mut self, i: usize, by: u8, eot: bool) -> Option<usize> {
        let id = self.bf[i].id;
        if self.is_human(self.bf[i].ctrl) {
            if !self.before_theft(id, by, eot) { return None }
            return self.targeted(self.idx(id)?, by)
        }
        let i = self.targeted(i, by)?;
        let id = self.bf[i].id;
        if self.before_theft(id, by, eot) { self.idx(id) } else { None }
    }
    /// Permanent i gets a new controller.
    pub(crate) fn take_control(&mut self, i: usize, p: u8) {
        say!(self, "    {} gains control of {} ({})", self.name(p), self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
        self.claim(i, p, false);
    }
    pub(crate) fn again(c: &Ctx) -> Ctx {
        Ctx { ctrl: c.ctrl, src: c.src, it: c.it, that: c.that, x: c.x, n: c.n, used: c.used.clone(), counting: c.counting }
    }
    /// Does q have something to aim an Aura at, is it no counterspell...: may this card be cast for nothing now?
    pub(crate) fn free_ok(&self, p: u8, card: CardId) -> bool {
        let d = self.def(card);
        let aura = d.r.equip.as_ref().filter(|q| q.aura.is_some());
        d.types & LAND == 0 && !d.r.spell.iter().any(|f| matches!(f, Fx::Counter { .. })) && !self.ways(p, card).is_empty() && aura.map_or(true, |q| self.pick_aura_target(p, q, 0).is_some())
    }
    // --- wort
    // --- sidisi
    // --- brago
    // --- hapatra
    // --- alexios
    /// Permanent i can be sacrificed.
    pub fn sacrificable(&self, i: usize) -> bool { !(self.any.named && self.keeps_it(i)) && (self.bf[i].blank || !self.def(self.bf[i].card).r.no_sacrifice) && !self.bound(i) && !(self.any.named && self.named.four.spared.contains(&self.bf[i].id)) }
    /// An effect sacrifices permanent i for something. False: it can't be sacrificed, so there is nothing for it.
    pub(crate) fn sacrificed(&mut self, i: usize) -> bool {
        let (id, card) = (self.bf[i].id, self.bf[i].card);
        if !self.sacrificable(i) { say!(self, "    {} can't be sacrificed", self.def(card).name); return false }
        say!(self, "    sacrifices {}", self.def(card).name);
        self.leave(i, How::Sacrifice);
        self.idx(id).is_none()
    }
    // --- lightpaws
    // --- shigeki
    // --- irenicus
    // --- loki
    // --- magar
    // --- xyris
    // --- alena
    // --- kastral
    // --- end
    pub fn add_counters(&mut self, i: usize, n: i32) {
        // --- blocks
        let n = if self.any.grows { self.grown(i, n) } else { n };
        let m = &mut self.bf[i];
        if m.counters < 0 { m.pairs += n.min(-m.counters) }
        m.counters += n;
        if n > 0 {
            // --- named5
            if self.any.named { self.grew(i, n) }
            // --- named
            if self.any.puts { self.puts(i, n, None) }
            let v = self.view(i);
            self.emit_n(Ev::CountersPut, v, v.ctrl, n);
        }
    }
    // --- borg
    pub fn add_charge(&mut self, i: usize, n: i32) {
        if n <= 0 { self.bf[i].charge += n; return }
        let more: i32 = if self.bf[i].types & ARTIFACT == 0 { 0 } else {
            self.bf.iter().filter(|m| m.ctrl == self.bf[i].ctrl && !m.blank).map(|m| self.def(m.card).r.extra_charge).sum()
        };
        // --- staples
        let n = self.swelled(i, n + more, false);
        self.bf[i].charge += n;
        // --- named
        if self.any.puts { self.puts(i, n, None) }
    }
    /// A creature card enters under p's control as a Borg.
    fn assimilate(&mut self, card: CardId, owner: u8, p: u8) -> u32 {
        say!(self, "    {} assimilates {}", self.name(p), self.def(card).name);
        self.assimilating = true;
        self.enter(card, owner, p, 0, false, false, None)
    }
    /// Cards from the top of q's library until a creature card, and those skipped.
    fn until_creature(&mut self, q: u8) -> (Option<CardId>, Vec<CardId>) {
        let mut rest = vec![];
        while let Some(card) = self.pop_top(q) {
            if self.def(card).types & CREATURE != 0 { return (Some(card), rest) }
            rest.push(card);
        }
        (None, rest)
    }
    /// The source becomes a copy of a creature card until end of turn.
    fn become_copy(&mut self, id: u32, of: CardId) {
        let Some(i) = self.idx(id) else { return };
        let m = &mut self.bf[i];
        m.orig = m.orig.or(Some(m.card));
        m.card = of;
        m.robot = true;
        self.refresh();
    }
    pub fn end_copies(&mut self) {
        for m in self.bf.iter_mut().filter(|m| m.robot) {
            m.robot = false;
            if let Some(o) = m.orig.take() { m.card = o }
        }
        self.refresh();
    }
    /// n token copies of a spell for its replicate cost.
    pub fn replicate(&mut self, p: u8, cost: &Cost, n: i32, card: CardId, x: i32) {
        // all at once: in parts, the first could take the colours of the next
        let mut all = *cost;
        for c in &mut all.c { *c *= n as u8 }
        all.g *= n as u8;
        if n > 0 { self.pay(p, &all, None, 0); }
        for _ in 0..n {
            say!(self, "    replicates {}", self.def(card).name);
            self.token_copy = Some(None);
            self.enter(card, p, p, x, false, false, None);
        }
    }
    /// A discount for the next spell is used up.
    fn use_discounts(&mut self, p: u8, v: &View) {
        let mut l = std::mem::take(&mut self.pl[p as usize].next_less);
        l.retain(|(f, _)| !self.fits(f, v, p, 0));
        self.pl[p as usize].next_less = l;
    }
    /// What has to be paid to target it.
    pub fn ward_of(&self, i: usize) -> Option<Cost> {
        // --- named3
        if self.unwarded(i) { return None }
        let own = if self.bf[i].blank { None } else { self.def(self.bf[i].card).r.ward };
        let q = self.bf[i].ctrl;
        self.bf.iter().filter(|m| (m.ctrl == q || m.attached == self.bf[i].id) && !m.blank).filter_map(|m| self.def(m.card).r.grant_ward.as_ref().map(|g| (m.id, g)))
            // --- staples
            .filter(|(id, _)| !self.any.watches || self.idx(*id).is_some_and(|k| self.def(self.bf[k].card).r.ward_if.as_ref().is_none_or(|c| self.cond(c, &self.ctx(self.bf[k].ctrl, self.view(k))))))
            // --- sephiroth
            .filter(|(id, _)| !self.any.cells || self.pl[q as usize].story || !self.idx(*id).is_some_and(|k| self.def(self.bf[k].card).r.storied))
            // --- names4 (an emblem)
            .chain(self.rulings_for(q).into_iter().filter_map(|k| self.def(k).r.grant_ward.as_ref().map(|g| (0, g))))
            .filter(|(id, g)| self.fits(&g.0, &self.view(i), q, *id)).map(|(_, g)| g.1)
            .chain(self.bf.iter().filter(|m| self.any.wear && m.attached == self.bf[i].id && !m.blank).filter_map(|m| self.def(m.card).r.equip.as_ref().and_then(|e| e.ward))).fold(own, |a, b| Some(match a {
                Some(mut k) => { for c in 0..5 { k.c[c] += b.c[c] } k.g += b.g; k }
                None => b,
            }))
    }
    pub fn discard_worst(&mut self, p: u8) -> Option<CardId> {
        let i = self.choose_hand(p, "Discard a card", None, false, |_, _| true, |g| g.best_embalmed(p).or_else(|| g.worst_card(p)))?;
        self.discard_at(p, i)
    }
    pub(crate) fn discard_at(&mut self, p: u8, i: usize) -> Option<CardId> {
        let c = self.pl[p as usize].hand.remove(i);
        self.to_gy(p, c);
        say!(self, "    {} discards {}", self.name(p), self.def(c).name);
        self.discarded(p, c);
        Some(c)
    }
    pub fn enter(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>) -> u32 {
        // --- named3
        let ctrl = if self.any.named && self.def(card).r.sent && self.face_down.is_none() { self.sent_to(card, ctrl) } else { ctrl };
        // --- blocks
        if self.any.grows && !self.twin && self.face_down.is_none() && (self.def(card).token || self.token_copy.is_some()) {
            let mut id = 0;
            self.as_one(|g| id = g.enter_more(card, owner, ctrl, x, tapped, haste, attacking));
            return id
        }
        self.enter_as(card, owner, ctrl, x, tapped, haste, attacking, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn enter_as(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>, myriad: bool) -> u32 {
        // --- late (cast for its sneak cost: tapped and attacking)
        let (tapped, attacking) = match self.late.sneaks.take() { Some((q, _)) if self.phase == Phase::Combat && self.pl[q as usize].alive => (true, Some(q)), _ => (tapped, attacking) };
        // --- moves
        let id = self.next_id;
        self.next_id += 1;
        let mut def = self.def(card);
        let mut card = card;
        if let (1, true, Some((name, _)), true) = (x, self.cast_now, &def.r.morph, def.cost.x == 0) { self.face_down = Some(card); card = self.db.index[name]; def = self.def(card) }
        let as_copy = self.token_copy.take();
        let garb = self.garb.take().filter(|_| as_copy.is_some());
        // --- staples (a Mox Diamond without a land for it never enters)
        if self.any.staples && self.face_down.is_none() && !self.pitch_in(ctrl, card) {
            self.from_hand = false;
            if as_copy.is_none() && !def.token && !myriad { self.to_gy(owner, card) }
            return id;
        }
        // --- named5 (Lotus Vale without two lands for it neither)
        if self.any.named && self.face_down.is_none() && !self.sac_in(ctrl, card) {
            self.from_hand = false;
            if as_copy.is_none() && !def.token && !myriad { self.to_gy(owner, card) }
            return id;
        }
        let borg = std::mem::take(&mut self.assimilating);
        let face_down = self.face_down.take();
        // --- blocks
        // --- names4 (the other face of a Siege)
        if let Some((back, front)) = self.named.four.siege.filter(|x| x.0 == card && as_copy.is_none() && !myriad) { let _ = back; self.back_of = Some(front); self.named.four.siege = None }
        let back_of = self.back_of.take();
        let (place, cast) = (self.place.take(), std::mem::take(&mut self.casting));
        if self.law & (CAGED | JAILED | PRIEST) != 0 && as_copy.is_none() && !myriad && self.barred(card, face_down, back_of, owner, place, cast) { self.from_hand = false; return id }
        // an instant or sorcery card (one that was face down) can't enter: it stays in exile
        if face_down.is_none() && as_copy.is_none() && !def.token && !myriad && def.types & PERMANENT == 0 { self.pl[owner as usize].gone.push(card); return id }
        let tapped = tapped || self.law_taps(ctrl, def.types) || self.any.guile && cast && def.types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl != ctrl && !m.blank && self.def(m.card).r.cast_tapped);
        // --- named (it is a Mountain at once, without the abilities that it has)
        let red = self.any.named && def.types & LAND != 0 && self.reddens(ctrl, card);
        let mut m = Perm {
            id, card, owner, ctrl, tapped: tapped || def.r.tapped && !red, sick: true, counters: 0, charge: 0, dmg: 0,
            deathtouched: false, attached: 0, attacking, attacked: false, myriad, copy: as_copy.is_some(), until: as_copy.flatten(), hidden: None, hid_of: owner, orig: face_down.or(back_of), tp: 0,
            tt: 0, tkw: if haste { HASTE } else { 0 }, tbase: None, sized: None, tsub: 0, base: [0, 0], p: 0, t: 0, kw: 0, subs: 0, types: def.types, blank: false, x, used: 0, crewed: false, exiled: vec![],
            // --- giada
            // --- sai
            imprint: self.token_pt.take().map(|b| (b, 0)), hit: 0,
            // --- gisa
            // --- ghalta
            stun: 0,
            // --- zaffai
            at: 0, goad: None, tset: [0, 0], from_hand: std::mem::take(&mut self.from_hand),
            // --- borg
            borg, stolen: false, linked: 0, kept: vec![], tprot: 0, tsafe: 0, brief: 0, robot: false,
            // --- satya
            ransom: false, stays: false, also: None, given: None, ready: def.r.prepared, goaded: 0, owed: vec![], unearthed: false,
            // --- gornog
            csub: None, csub_after: None, ckw: 0, exerted: false, blocked: false,
            // --- hermes
            turned: face_down.is_some() || back_of.is_some(), moon: false,
            // --- wort
            born: self.turn, shield: 0,
            // --- sidisi
            was_cast: std::mem::take(&mut self.cast_now), finality: false, rebound: None, spoiled: false, stage: false,
            // --- brago
            detained: None,
            // --- hapatra
            pairs: 0, warped: 0,
            // --- alexios
            claims: vec![], triple: vec![], urged: 0, lost: 0, bounced: false,
            // --- lightpaws
            chosen: 0, aprot: 0, blocking: false, gilded: false, tshun: 0, ttoxic: 0,
            // --- shigeki
            plus: 0, swift: false, levels: false, age: 0, lizard: false,
            // --- irenicus
            bound: false, prodded: vec![], pair: 0, hostage: None, skin: None, common: false,
            // --- loki
            fire: 0, singed: false, god: false,
            // --- magar
            noted: None,
            // --- xyris
            husk: std::mem::take(&mut self.husk_now),
            // --- alena
            shields: def.r.shields, strikes: 0, guise: (0, 0), foe: None,
            // --- kastral
            quelled: vec![], seal: 0,
            // --- vren
            numb: None, woken: None, ring: None, fated: false, number: 0,
            // --- sephiroth
            cells: 0, chain: None,
            // --- blocks
            shapes: vec![], was_tapped: false, paid: 0, level: 0, ticks: 0, vowed: 0, shy: 0, prized: 0, mark: None,
            // --- axonil
            lens: None,
            // --- moves
            taken: 0, cast_from: None,
            // --- tally
            marks: vec![], rooted: None, worn_out: 0,
            // --- xyris and ivy
            pile: vec![], leashes: vec![], fist: false, twist: false, insight: 0, walk: 0, echoing: false, stilled: false, woke: 0, quiet: false, past: 0, brisk: false, tilled: false, mate: 0, foiled: false, blitzed: false, motley: 0, acres: false, hung: (0, (0, 0)), tbase_at: (0, 0),
            // --- staples
            zoned: Default::default(), court: Default::default(),
            // --- end
        };
        // --- staples (a copy that is something else, before anything sees it enter)
        // --- lasting
        let also = garb.as_ref().and_then(|g| g.also);
        if let Some(g) = garb { m.copy &= !g.other; m.common |= g.common; m.shapes.extend(g.shapes); if g.sub.is_some() { (m.csub, m.csub_after) = (g.sub, g.sub) } }
        // --- named5
        if self.any.named && self.enters_mirrored(&mut m) { def = self.def(m.card) }
        if self.any.named && self.final_card(card) { m.finality = true }
        if def.r.copy_eot {
            let choice = self.copy_choice.take();
            if let Some(copy) = choice.or_else(|| self.aim_copy(ctrl, card)) {
                m.orig = Some(card);
                m.card = copy;
                m.tkw |= HASTE;
                say!(self, "    {} copies {}", def.name, self.def(m.card).name);
                def = self.def(m.card);
            }
        }
        // --- sidisi
        let as_land = if def.r.copy_land { self.aim_land_copy(ctrl, &m) } else if def.r.grave_land.is_some() { self.buried_land(ctrl, card) } else if def.r.embalmed { self.buried_body(ctrl) } else { None };
        // --- names3
        if let (Some(_), Some(f)) = (as_land, &def.r.grave_land) { m.shapes.push(blocks::Shape { subs: f.0[0].sub, lasting: true, copied: true, ..Default::default() }) }
        // --- names4 (Lazotep Convert)
        if let (Some(k), true) = (as_land, def.r.embalmed) { m.shapes.push(blocks::Shape { pt: Some([4, 4]), colors: Some(self.def(k).colors | 4), subs: self.db.sub_bit("Zombie"), lasting: true, copied: true, ..Default::default() }) }
        if let Some(copy) = as_land {
            say!(self, "    {} copies {}", def.name, self.def(copy).name);
            (m.card, def) = (copy, self.def(copy));
        }
        let as_land = as_land.is_some();
        // --- staples
        let mut extra = 0;
        if let (Some(f), Some(b)) = (&def.r.clone, &def.r.besides) {
            let was = self.arms.copy_id.take();
            if let Some(j) = was.and_then(|t| self.idx(t)).or_else(|| self.aim_besides(ctrl, card, f, b, x)) {
                self.enter_besides(&mut m, j, b);
                def = self.def(m.card);
                if def.r.pitch_in.is_some() && !self.pitch_in(ctrl, m.card) {
                    if !m.copy && !self.def(card).token && !myriad { self.to_gy(owner, card) }
                    return id;
                }
                extra = b.counters;
            }
        } else if let Some(f) = &def.r.clone {
            let choice = self.copy_choice.take();
            if let Some(copy) = choice.or_else(|| self.aim_clone(ctrl, card, f)) {
                (m.orig, m.card, m.stays) = (Some(card), copy, true);
                say!(self, "    {} copies {}", def.name, self.def(copy).name);
                def = self.def(copy);
                (m.types, m.tapped) = (def.types, m.tapped || def.r.tapped);
                // --- late (what was cast as a prototype is copied in that size)
                if let Some(b) = def.r.prototype { if self.bf.iter().any(|o| o.card == copy && o.imprint.is_some_and(|k| k.0 == b)) && self.bf.iter().all(|o| o.card != copy || o.imprint.is_some()) { m.imprint = Some((b, 0)) } }
            }
        }
        if let (1, Some(b)) = (x, def.r.prototype) { m.imprint = Some((b, 0)) }
        if borg { m.counters = 1 }
        // --- tally
        if let Some(f) = &def.r.devour { m.counters += self.devours(ctrl, card, f, def.t <= 0) }
        // --- moves
        if m.was_cast { m.cast_from = self.came }
        // the first look at the top card: a copy must not see the real one
        if self.hidden && (def.r.cast_top.is_some() || def.r.permits.iter().any(|k| k.top)) && !self.top_known(ctrl) { self.top_unknown(ctrl) }
        self.bf.push(m);
        self.refresh();
        let i = self.bf.len() - 1;
        let v = self.view(i);
        if let Some(n) = &def.r.counters {
            // --- blocks (it knows where it was cast from)
            let mut c = self.ctx(ctrl, View { whence: self.came, ..v });
            c.x = x;
            if self.bf[i].was_cast { self.bf[i].paid = self.spent_now }
            // (counted before it is there)
            (c.counting, c.n) = (true, BEFORE);
            c.used.push(id);
            self.bf[i].counters += self.num(n, &c);
        }
        // --- staples
        if extra > 0 && self.bf[i].types & CREATURE != 0 { self.bf[i].counters += extra }
        // --- axonil
        if self.crown > 0 && v.commander { self.bf[i].counters += std::mem::take(&mut self.crown) }
        // --- names3
        if cast && self.any.named && def.types & CREATURE != 0 { let n = std::mem::take(&mut self.named.more.grown[ctrl as usize & 7]); if n > 0 { self.bf[i].counters += n } self.guised(i) }
        if self.any.named && v.commander && def.types & CREATURE != 0 && self.has(ctrl, |r| r.leads_grow) { self.bf[i].counters += 1 }
        if def.types & CREATURE != 0 {
            for j in 0..i {
                if self.bf[j].ctrl != ctrl { continue }
                if let Some(w) = &self.def(self.bf[j].card).r.enter_with {
                    if !self.bf[j].blank && self.fits(&w.f, &v, ctrl, self.bf[j].id) {
                        // counted before the newcomer is there
                        let mut c = self.ctx(ctrl, self.view(j));
                        c.used.push(id);
                        c.counting = true;
                        self.bf[i].counters += self.num(&w.n, &c);
                    }
                }
            }
        }
        // --- blocks
        if self.any.grows { self.bf[i].counters = if self.bf[i].counters < 0 { -self.swelled(i, -self.bf[i].counters, false) } else { self.grown(i, self.bf[i].counters) } }
        if def.types & LAND == 0 { self.pl[ctrl as usize].entered += 1 }
        if !def.r.chapters.is_empty() {
            // --- late (read ahead, also for one that wasn't cast: the pilot begins at the beginning)
            let most = def.r.chapters.len() as i32;
            let x = if x == 0 && !def.r.in_order && most > 1 && self.is_human(ctrl) { 1 + self.choose_number(ctrl, "Begin with which chapter?", Some(card), &(1..=most).collect::<Vec<_>>(), |_| 0) as i32 } else { x };
            self.bf[i].charge = self.swelled(i, x.max(1), false)
        }
        if let Some(q) = def.r.equip.as_ref().filter(|q| q.aura.is_some() && !q.grave) {
            // --- late (a second Role or Contract by a doubler goes onto the same creature; an illusion that is gone moves the others up)
            let cast = self.bf[i].was_cast;
            let on = match self.aura_to.take().or(self.late.dressing) { None => self.aim_aura(ctrl, card, q, id), Some(t) => self.idx(t).filter(|&j| self.wearable(q, j, ctrl)) };
            // --- named (an Aura that is cast aims at it: an illusion is gone before that)
            let on = if self.any.named && cast { on.filter(|&j| !self.shatters(j)) } else { on };
            // --- late
            let on = if (self.any.tells || self.any.late) && cast { on.and_then(|j| self.touched(j, ctrl, 2)) } else { on };
            let Some(i) = self.idx(id) else { return id };
            match on {
                Some(j) => {
                    say!(self, "    {} enchants {} ({})", def.name, self.def(self.bf[j].card).name, self.name(self.bf[j].ctrl));
                    self.bf[i].attached = self.bf[j].id;
                }
                None => {
                    let m = self.bf.remove(i);
                    self.put(&m, How::Destroy);
                    return id;
                }
            }
        }
        // --- staples
        if x == 1 && def.r.equip.as_ref().is_some_and(|q| q.bestow) { self.bestow(id) }
        // --- names2
        if def.r.room.is_some() { if let Some(i) = self.idx(id) { self.room_enters(i, cast, x) } }
        // --- names4
        if self.named.four.beheld.is_some() && def.r.price.as_ref().is_some_and(|a| a.behold.is_some()) { self.beholds(id, cast) }
        // --- giada
        // --- sai
        // --- gisa
        if let Some(k) = def.r.tapped_unless.as_ref().filter(|_| !red) {
            let v = self.view(i);
            if !self.cond(k, &self.ctx(ctrl, v)) { self.bf[i].tapped = true }
        }
        // --- ghalta
        if def.r.extra_lands > 0 && ctrl == self.active { self.pl[ctrl as usize].land_drops += def.r.extra_lands }
        // --- blocks
        if def.r.marks { self.choose_mark(id) }
        if def.r.all_lands > 0 { self.pl[self.active as usize].land_drops += def.r.all_lands }
        // --- zaffai
        if def.r.loyalty > 0 { self.bf[i].charge = self.swelled(i, def.r.loyalty + extra - if def.r.compleated && self.named.bled && cast { 2 } else { 0 }, false) }
        if let Some(f) = &def.r.enter_exile {
            let gy = self.pl[ctrl as usize].gy.clone();
            let best = |g: &Game| (0..gy.len()).filter(|&k| g.fits(f, &g.card_view(gy[k], ctrl), ctrl, 0)).max_by_key(|&k| (g.def(gy[k]).mv, !g.def(gy[k]).hold));
            if let Some(k) = self.choose_seen(ctrl, "Exile which card from your graveyard?", Some(card), false, &gy, |g, k| g.fits(f, &g.card_view(k, ctrl), ctrl, 0), best) {
                let card = self.pl[ctrl as usize].gy.remove(k);
                say!(self, "    exiles {} from the graveyard", self.def(card).name);
                (self.bf[i].hidden, self.bf[i].hid_of) = (Some(card), ctrl);
            }
        }
        // --- borg
        if let Some(n) = def.r.charges.as_ref().filter(|_| !red) {
            let v = self.view(i);
            let n = self.num(n, &Ctx { x, ..self.ctx(ctrl, v) });
            self.add_charge(i, n);
        }
        // --- tally
        for (k, n) in def.r.enters.iter().filter(|_| !red) { let v = self.view(i); let n = self.num(n, &Ctx { x, ..self.ctx(ctrl, v) }); self.put_kind(i, *k, n, ctrl) }
        // --- satya
        // --- gornog
        // --- staples
        let ready = self.any.watches && self.bf[i].types & LAND != 0 && self.has(ctrl, |r| r.lands_ready);
        // --- events
        let ready = if self.any.events || self.def(self.bf[i].card).r.modes > 1 { self.arrives(i, ready) } else { ready };
        if ready { self.bf[i].tapped = false }
        if def.r.pay_untapped > 0 && !self.bf[i].tapped && !ready && !red { self.pay_or_tapped(i, def.r.pay_untapped) }
        // --- hermes
        // --- wort
        // --- sidisi
        // --- names4 (it isn't tapped, and may be the other face of another card)
        if as_land && self.def(card).r.embalmed { self.bf[i].orig = self.bf[i].orig.or(Some(card)); self.bf[i].stays = true } else
        if as_land { (self.bf[i].orig, self.bf[i].stays, self.bf[i].tapped) = (Some(card), true, true) }
        // --- brago
        // --- hapatra
        // --- alexios
        // --- lightpaws
        if let (Some(q), true) = (&def.r.equip, self.bf[i].attached != 0) { if q.prot_choice { self.choose_guard(id) } }
        let i = self.idx(id).unwrap();
        // --- named3
        if self.any.named && self.bf[i].types & CREATURE != 0 { self.enters_as_well(i) }
        // --- named5
        if self.any.named { self.enters_shaped(i); self.dice_grow(i, x) }
        // --- xyris and ivy
        if let (Some(q), true) = (&def.r.equip, self.bf[i].attached != 0) { if q.walk { self.choose_walk(id) } if q.takes { self.leash(id) } }
        let Some(i) = self.idx(id) else { return id };
        // --- shigeki
        // --- irenicus
        if self.def(self.bf[i].card).r.discord { self.choose_pair(id) }
        // --- loki
        // --- magar
        // --- xyris
        if self.bf[i].types & LAND != 0 { self.pl[ctrl as usize].landed += 1 }
        // --- alena
        if def.types & CREATURE != 0 { self.pl[ctrl as usize].newcomers += 1 }
        if def.r.foe { self.choose_foe(id) }
        // --- kastral
        if def.r.seal { self.choose_seal(id) }
        // --- late
        if self.any.late && (def.r.bound.is_some() || def.r.dawn) { self.under_the_sky(id) }
        // --- blocks
        if let Some(not) = &def.r.hue { self.choose_hue(id, not) }
        if let Some(i) = self.idx(id) { self.bf[i].was_tapped = self.bf[i].tapped; self.bf[i].paid = if self.bf[i].was_cast { self.spent_now } else { 0 } }
        // --- vren
        if def.r.number > 0 && !(self.bare && def.types & CREATURE != 0) { self.choose_number_for(id, def.r.number) }
        if self.any.birds && self.bf[i].was_cast && self.bf[i].attached != 0 { self.aura_price(id) }
        // --- staples
        if self.any.watches { self.enters(id); if self.idx(id).is_none() { return id } }
        let i = self.idx(id).unwrap();
        // --- end
        self.refresh();
        let v = self.view(i);
        // --- late
        self.late.place = place;
        // --- names2 ("entered or was cast from a graveyard")
        let v = if self.any.named { View { whence: place.or(if cast { self.came } else { None }), ..v } } else { v };
        let from = self.queue.len();
        let quiet = v.types & CREATURE != 0 && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.quiet_entries);
        if !quiet && self.silent != Some(v.card) { self.emit(Ev::EnterSelf, v, ctrl) }
        // --- names2
        if def.r.room.is_some() && cast { self.room_opened(id, x) }
        // counters it enters with are put on it too
        if v.counters > 0 { self.emit_n(Ev::CountersPut, v, ctrl, v.counters) }
        // --- named
        if self.any.puts { let n = v.counters.abs() + if def.r.loyalty > 0 || !def.r.chapters.is_empty() { v.charge } else { 0 }; self.puts(i, n, Some(ctrl)) }
        if !quiet { if v.counters < 0 { self.emit_n(Ev::MinusPut, v, ctrl, -v.counters) }
        self.emit(Ev::Enter, v, ctrl) }
        // the controller chooses the order: tokens first, so that the others can count them
        let (db, piles) = (self.db, self.piles.clone());
        self.queue[from..].sort_by_key(|q| !(q.ctrl == ctrl && matches!(q.trig(db, &piles).fx.first(), Some(Fx::Token { .. }))));
        if !def.r.chapters.is_empty() { self.chapters(id, if x > 1 { self.bf[i].charge } else { 1 }) }
        if let (Some(_), Some(i)) = (also, self.idx(id)) { self.bf[i].also = also }
        // --- named3
        if let (Some((k, n)), Some(i)) = (self.named.third.vanish.take(), self.idx(id)) { self.put_kind(i, crate::db::Counted::of(k), n, ctrl); }
        id
    }
    /// Cursed Mirror entering as a copy of this card (the pilot tries it).
    pub fn enter_copy(&mut self, mirror: CardId, of: CardId, p: u8) -> u32 {
        self.copy_choice = Some(of);
        self.enter(mirror, p, p, 0, false, false, None)
    }
    /// Has p so many permanents, and so many of this card among them, that one more copy is one too many?
    pub(super) fn swarms(&self, p: u8, card: CardId) -> bool {
        self.bf.iter().filter(|m| m.ctrl == p).count() >= 150 && self.bf.iter().filter(|m| m.ctrl == p && m.card == card).count() >= SWARM
    }
    /// n tokens that are copies of a permanent.
    pub fn copy_token(&mut self, id: u32, p: u8, n: i32, haste: bool, attacking: Option<u8>, until: Option<How>) {
        let Some(i) = self.idx(id) else { return };
        let card = self.bf[i].card;
        // (that a token isn't legendary is copied as well)
        let common = self.bf[i].common;
        // --- staples (nor what else a copy is)
        let besides: Vec<blocks::Shape> = if self.any.arms || self.any.named { self.bf[i].shapes.iter().filter(|s| s.copied).cloned().collect() } else { vec![] };
        let (also, pt) = (self.bf[i].also.filter(|&k| self.def(k).giver.is_none()), self.bf[i].imprint.filter(|x| self.def(card).r.prototype == Some(x.0) || self.def(card).token || self.bf[i].copy && self.bf[i].csub_after.is_some()).map(|x| x.0));
        let garb = (also.is_some() || common || !besides.is_empty()).then(|| Box::new(events::Garb { shapes: besides, common, also, ..Default::default() }));
        self.as_one(|g| for _ in 0..n {
            // --- staples (what doubles again and again stops, as other tokens do: Scute Swarm with every land; one copy more on a large board is no such thing)
            if g.swarms(p, card) { break }
            say!(g, "    {} gets a copy of {}", g.name(p), g.def(card).name);
            (g.token_copy, g.token_pt, g.garb) = (Some(until), pt, garb.clone());
            g.enter(card, p, p, 0, attacking.is_some(), haste, attacking);
        })
    }
    /// The best matching card in the library; `kind`: only lands making one of these colours.
    fn search_choice(&self, p: u8, f: &Filter, kind: u8, there: bool) -> Option<usize> {
        let l = &self.pl[p as usize].library;
        let mut seen: Vec<CardId> = vec![];
        let mut all: Vec<(f32, usize)> = vec![];
        for (k, &card) in l.iter().enumerate().skip(self.search_from(p)) {
            if seen.contains(&card) { continue }
            seen.push(card);
            if !self.fits(f, &self.card_view(card, p), p, 0) { continue }
            let d = self.def(card);
            let mask = d.r.mana.iter().fold(0, |a, m| a | mask_of(&m.c));
            if kind != 0 && mask & kind == 0 { continue }
            let bog = if self.is_bog(card) && self.bog_worth(p).is_some_and(|v| v < 0.5) { 0.3 } else { 0.0 };
            all.push((if d.types & LAND != 0 { self.color_gain(p, mask) - bog + if self.pl[p as usize].fees { self.land_worth(p, card) } else { 0.0 } } else { d.mv as f32 + 3.0 * self.combo_gain(p, card) }, k));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        if self.quest.is_some() || self.depth == 0 {
            let l = &self.pl[p as usize].library;
            let heads: Vec<Option<CardId>> = all.iter().map(|x| Some(l[x.1])).collect();
            let put = |g: &mut Game, k: usize| {
                let c = g.pl[p as usize].library.remove(all[k].1);
                g.shuffle_library(p);
                if there { g.place = Some(Place::Library); g.enter(c, p, p, 0, false, false, None); } else { g.pl[p as usize].hand.push(c) }
            };
            if let Some(k) = self.winning_find(p, &heads, &put) { return Some(all[k].1) }
        }
        // of pieces that go straight onto the battlefield, the one with which a combo wins at once
        if there && self.depth == 0 && !self.playout && all.len() > 1 && !self.deck(p).combos.is_empty() {
            if let Some(x) = all.iter().take(12).find(|x| self.wins_with(p, x.1)) { return Some(x.1) }
        }
        all.first().map(|x| x.1)
    }
    /// Does a combo that p can start at once win with this card from the library on the battlefield?
    fn wins_with(&self, p: u8, k: usize) -> bool {
        let card = self.pl[p as usize].library[k];
        let mut l = self.deck(p).combos.iter().copied().filter(|&k| { let c = &self.db.combos[k]; !c.triggered && c.instant && c.need.iter().any(|n| n.cards.contains(&card)) && c.need.iter().all(|n| n.cards.contains(&card) || self.piece(p, n).0 >= 1.0) }).peekable();
        l.peek().is_some() && {
            let mut g = self.probe();
            g.pl[p as usize].library.remove(k);
            g.place = Some(Place::Library);
            g.enter(card, p, p, 0, false, false, None);
            g.settle();
            l.any(|k| g.legal(p, Action::Combo(k)) && { let mut h = g.probe(); h.act(p, Action::Combo(k)); h.over && h.pl[p as usize].alive })
        }
    }
    /// The card that p finds: the person's own choice of all that fit (in no order that would tell anything), or none.
    pub(crate) fn search_pick(&mut self, p: u8, f: &Filter, kind: u8, about: Option<CardId>, title: &str, there: bool) -> Option<usize> {
        if self.over || !self.is_human(p) { return self.search_choice(p, f, kind, there) }
        let mut all: Vec<CardId> = self.pl[p as usize].library.iter().copied().skip(self.search_from(p))
            .filter(|&k| self.fits(f, &self.card_view(k, p), p, 0) && (kind == 0 || self.def(k).r.mana.iter().any(|m| mask_of(&m.c) & kind != 0))).collect();
        all.sort_by_key(|&k| (&self.def(k).name, k));
        all.dedup();
        let k = self.choose_card(p, title, about, true, &all, |g| g.search_choice(p, f, kind, there).and_then(|k| all.iter().position(|x| *x == g.pl[p as usize].library[k])))?;
        self.pl[p as usize].library.iter().rposition(|x| *x == all[k])
    }
    /// Runs the Saga's current chapter; sacrifices it after the last.
    fn chapter(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let def = self.def(self.bf[i].card);
        let (n, v, ctrl) = (self.reading.take().unwrap_or(self.bf[i].charge) as usize, self.view(i), self.bf[i].ctrl);
        // --- staples (what goes with the last chapter can be used in answer to it)
        if self.any.staples && self.depth == 0 && n >= def.r.chapters.len() { self.last_chapter(id, n); if self.over || self.idx(id).is_none() { return } }
        if let Some(fx) = def.r.chapters.get(n - 1) {
            say!(self, "    {} chapter {n}", def.name);
            let mut c = self.ctx(ctrl, v);
            self.run(fx, &mut c);
        }
        if n >= def.r.chapters.len() {
            // --- staples
            if self.any.leaders { self.emit(Ev::ChapterDone, v, ctrl) }
            if let Some(i) = self.idx(id) { self.leave(i, How::Destroy) }
        }
    }
    /// Kalitas: who gets a Zombie when this creature would die (a finality counter: nobody).
    fn exiled_instead(&self, v: &View) -> Option<u8> {
        if self.idx(v.id).is_some_and(|i| self.bf[i].noted.is_some()) { return Some(NOBODY) }
        // --- vren
        if let Some(p) = self.exiled_by_vren(v) { return Some(p) }
        if v.types & CREATURE == 0 || v.token { return None }
        if self.idx(v.id).is_some_and(|i| self.bf[i].finality || self.bf[i].singed) { return Some(NOBODY) }
        self.bf.iter().find(|m| m.ctrl != v.ctrl && !m.blank && self.def(m.card).r.exile_dying).map(|m| m.ctrl)
    }
    /// Takes a permanent off the battlefield; `Destroy` = to the graveyard (dies).
    pub fn leave(&mut self, i: usize, how: How) {
        if how == How::Sacrifice && !self.sacrificable(i) { self.bf[i].until = None; return }
        // --- names4
        if self.any.named && self.named.four.trig_of.is_some() && self.keeps_token(i, how) { self.bf[i].until = None; return }
        let v = self.view(i);
        // --- blocks
        if self.any.past && how == How::Sacrifice { self.emit(Ev::Sacrificed, v, v.ctrl) }
        if matches!(how, How::Destroy | How::Sacrifice) {
            if self.law & NO_GRAVEYARD != 0 { return self.leave(i, How::Exile) }
            if let Some(p) = self.fate(&v) {
                let (owner, cards) = (self.bf[i].owner, self.bf[i].cards());
                if self.any.vren && how == How::Sacrifice && v.token { self.emit(Ev::TokenSacrificed, v, v.ctrl) }
                self.leave(i, How::Exile);
                if p == VOID { for card in cards { self.into_void(owner, card) } }
                if p < VOID { self.enter(self.db.index["Zombie 2/2"], p, p, 0, false, false, None); }
                return;
            }
        }
        if matches!(how, How::Destroy | How::Sacrifice) && v.types & CREATURE != 0 {
            self.emit(Ev::DieSelf, v, v.ctrl);
            self.emit(Ev::Die, v, v.ctrl);
        }
        self.emit(Ev::Leave, v, v.ctrl);
        self.emit_left(&[v], how);
        if matches!(how, How::Destroy | How::Sacrifice) {
            self.emit(Ev::GraveSelf, v, v.ctrl);
            if !self.bf[i].unearthed { self.emit(Ev::Grave, v, v.ctrl) }
            if how == How::Sacrifice && v.token { self.emit(Ev::TokenSacrificed, v, v.ctrl) }
        }
        let m = self.bf.remove(i);
        self.put(&m, how);
    }
    /// A sweeper: everything goes at once, so each of them still sees the others go.
    pub(crate) fn leave_together(&mut self, ids: &[u32], how: How) { self.go_together(ids, how, false) }
    /// What happens to a permanent, for the log (`by`: the card that does it).
    fn goes(&self, card: CardId, owner: u8, how: How, by: Option<CardId>) -> String {
        let it = format!("{} ({})", self.def(card).name, self.name(owner));
        match how {
            How::Destroy => format!("Destroy {it}"),
            How::Exile => format!("Exile {it}"),
            How::Sacrifice => format!("Sacrifice {it}"),
            How::ExileUntil => format!("Exile {it} until {} leaves", by.map_or("this", |c| &self.def(c).name)),
            How::Bounce => format!("Return {it} to hand"),
            How::Warp => format!("Shuffle {it} into the library"),
            How::TopOrBottom => format!("Put {it} on the top or bottom of the library"),
            How::Bottom => format!("Put {it} on the bottom of the library"),
            How::Third => format!("Put {it} third from the top of the library"),
            How::Top => format!("Put {it} on top of the library"),
            How::Tuck => format!("Shuffle {it} into the library"),
        }
    }
    /// `said`: the log names them already.
    fn go_together(&mut self, ids: &[u32], how: How, said: bool) {
        let dies = matches!(how, How::Destroy | How::Sacrifice);
        let mut gone: Vec<(u32, Option<u8>)> = vec![];
        for &id in ids {
            let Some(i) = self.idx(id) else { continue };
            if how == How::Destroy && (self.bf[i].kw & INDESTRUCTIBLE != 0 || self.any.wear && self.umbra_saves(i) || self.any.alena && self.shield_saves(i)) { continue }
            let Some(i) = self.idx(id) else { continue };
            if how == How::Destroy && self.bf[i].kw & INDESTRUCTIBLE == 0 && self.regenerates(i) { continue }
            if how == How::Sacrifice && !self.sacrificable(i) { continue }
            let v = self.view(i);
            if !said { say!(self, "    {}", self.goes(self.bf[i].real(), self.bf[i].owner, how, None)) }
            gone.push((id, if dies && self.law & NO_GRAVEYARD == 0 { self.fate(&v) } else { None }));
        }
        // --- staples
        if self.any.zones { self.mark_ghosts(&gone.iter().map(|g| g.0).collect::<Vec<_>>()) }
        for &(id, instead) in &gone {
            let v = self.view(self.idx(id).unwrap());
            let grave = dies && instead.is_none() && self.law & NO_GRAVEYARD == 0;
            // --- blocks
            if self.any.past && how == How::Sacrifice { self.emit(Ev::Sacrificed, v, v.ctrl) }
            if grave && v.types & CREATURE != 0 {
                self.emit(Ev::DieSelf, v, v.ctrl);
                self.emit(Ev::Die, v, v.ctrl);
            }
            self.emit(Ev::Leave, v, v.ctrl);
            if self.any.vren && !grave && how == How::Sacrifice && v.token { self.emit(Ev::TokenSacrificed, v, v.ctrl) }
            if grave {
                self.emit(Ev::GraveSelf, v, v.ctrl);
                if !self.bf[self.idx(id).unwrap()].unearthed { self.emit(Ev::Grave, v, v.ctrl) }
                if how == How::Sacrifice && v.token { self.emit(Ev::TokenSacrificed, v, v.ctrl) }
            }
        }
        let left: Vec<View> = gone.iter().filter(|g| g.1.is_none()).map(|g| self.view(self.idx(g.0).unwrap())).collect();
        self.emit_left(&left, if dies && self.law & NO_GRAVEYARD != 0 { How::Exile } else { how });
        let left: Vec<View> = gone.iter().filter(|g| g.1.is_some()).map(|g| self.view(self.idx(g.0).unwrap())).collect();
        self.emit_left(&left, How::Exile);
        for &(id, instead) in &gone {
            let Some(i) = self.idx(id) else { continue };
            let m = self.bf.remove(i);
            self.put(&m, if instead.is_some() { How::Exile } else { how });
            if instead == Some(VOID) { for c in m.cards() { self.into_void(m.owner, c) } }
        }
        for p in gone.into_iter().filter_map(|g| g.1).filter(|&p| p < VOID) { self.enter(self.db.index["Zombie 2/2"], p, p, 0, false, false, None); }
    }
    /// A permanent is gone: the cards that were exiled until then return, and who was promised a token for one gets it.
    fn give_back(&mut self, m: &Perm) {
        // in a loop without end it leaves with its enter trigger still on the stack: what that takes then never comes back (rulings for Detention Sphere, Skyclave Apparition)
        let forever = self.no_end == Some(m.ctrl) && m.id >= self.endless_from;
        for &(c, q) in &m.exiled {
            if forever && self.exiles_for_good(m.card) { self.pl[q as usize].gone.push(c); continue }
            if self.pl[q as usize].alive {
                say!(self, "    {} returns", self.def(c).name);
                self.enter(c, q, q, 0, false, false, None);
            }
        }
        // --- satya
        for &(q, token, n) in &m.owed {
            if forever || !self.pl[q as usize].alive { continue }
            say!(self, "    {} gets a {n}/{n} {}", self.name(q), self.def(token).name);
            self.token_pt = Some([n, n]);
            self.enter(token, q, q, 0, false, false, None);
        }
        // --- irenicus
        self.hostage_back(m);
    }
    /// What permanent `id` is attached to, or was when it left ("sacrifice this Aura: exile enchanted creature").
    pub(super) fn bearer_of(&self, id: u32) -> Option<u32> {
        match self.idx(id) { Some(i) => Some(self.bf[i].attached), None => self.was_on.iter().rev().find(|x| id != 0 && x.0 == id).map(|x| x.1) }
    }
    fn put(&mut self, m: &Perm, how: How) {
        if m.attached != 0 {
            // (several can leave together, and their triggers ask later)
            if self.was_on.len() > 40 { self.was_on.drain(..20); }
            self.was_on.push((m.id, m.attached));
        }
        // --- moves
        if self.any.moves && !m.kept.is_empty() && self.def(m.card).looks_back {
            for &(k, q) in &m.kept { self.pl[q as usize].gone.push(k) }
            self.was_kept.push((m.id, m.kept.clone()));
        }
        // --- tally
        if self.any.tally || self.any.arms { self.marked_as_it_left(m) }
        // --- staples
        if !m.pile.is_empty() { return self.put_pile(m, how) }
        let card = m.real();
        let o = m.owner as usize;
        self.give_back(m);
        if let Some(x) = self.parted.as_mut().filter(|x| x.0 == m.id) { x.1 = Some(how) }
        let how = if m.unearthed { How::Exile } else { how };
        // --- wort
        // --- sidisi
        if m.rebound.is_some() && matches!(how, How::Destroy | How::Sacrifice) && self.rebounds(m, card) { return }
        // --- tally
        if m.rooted.is_some() && self.comes_back(m, card, how) { return }
        // --- brago
        if let (Some(k), true) = (m.hidden, self.def(card).r.hidden_to_hand) {
            say!(self, "    {} to hand", self.def(k).name);
            self.pl[m.hid_of as usize].hand.push(k);
        }
        if m.attached != 0 && self.def(m.card).r.equip.as_ref().is_some_and(|q| q.doom) && self.idx(m.attached).is_some() { self.doomed.push(m.attached) }
        // --- hapatra
        // --- alexios
        // --- lightpaws
        let how = if self.law & NO_GRAVEYARD != 0 && matches!(how, How::Destroy | How::Sacrifice) { How::Exile } else { how };
        // --- shigeki
        // --- irenicus
        // --- loki
        // --- magar
        let how = if m.noted.is_some() && how != How::ExileUntil { How::Exile } else { how };
        // --- xyris
        // --- alena
        // --- kastral
        for &(k, q) in &m.quelled { if m.blank { self.pl[q as usize].gone.push(k) } else { self.freed.push((k, q)) } }
        // --- sephiroth
        if self.any.cells { self.relic(m) }
        // --- end
        // --- vren
        let how = if self.any.vren && self.def(m.card).r.no_grave && matches!(how, How::Destroy | How::Sacrifice) { How::Exile } else { how };
        // --- events
        let how = if self.any.events { self.shunned(m, how) } else { how };
        if self.any.vren && matches!(how, How::Exile | How::ExileUntil) && m.types & CREATURE != 0 && !self.def(card).r.library_third { self.creature_exiled(m.ctrl) }
        let how = if self.def(card).r.library_third && matches!(how, How::Destroy | How::Sacrifice | How::Exile | How::ExileUntil | How::TopOrBottom) && !self.def(card).token && !m.copy && !self.is_commander(m) { How::Third } else { how };
        if let Some(x) = self.parted.as_mut().filter(|x| x.0 == m.id) { x.1 = Some(how) }
        if self.def(card).token || m.myriad || m.copy { return }
        // --- staples
        let haunted = if self.any.zones { self.ghost_takes(m, how) } else { false };
        if self.is_commander(m) {
            // --- sephiroth
            let rests = self.def(card).r.rests && matches!(how, How::Destroy | How::Sacrifice) && self.rests(o as u8, card);
            // --- axonil
            let rests = rests || (self.any.burn || self.any.watches) && matches!(how, How::Destroy | How::Sacrifice) && self.as_temple(m, o as u8, card);
            let rests = rests || haunted;
            if !rests && !matches!(how, How::Bounce | How::Bottom | How::TopOrBottom | How::Third | How::Warp | How::Top | How::Tuck) { return self.go_home(o as u8, card) }
            if !rests && self.homeward(o as u8, card, how == How::Bounce) { return }
        }
        if self.def(card).r.library_third && how != How::Bounce && how != How::Warp && how != How::Bottom {
            let k = self.pl[o].library.len().saturating_sub(2);
            self.pl[o].library.insert(k, card);
            return;
        }
        match how {
            How::Destroy | How::Sacrifice => {
                // --- staples
                self.falling = Some(m.types & CREATURE != 0);
                if self.any.vren || self.any.named || self.any.past || self.any.events { self.to_gy(m.owner, card) } else { self.pl[o].gy.push(card) }
                self.falling = None;
                if self.def(card).types & CREATURE != 0 { self.pl[o].fallen.push(card) }
            }
            How::Bounce => self.pl[o].hand.push(card),
            How::Bottom => self.to_bottom(m.owner, vec![card]),
            How::Top => { self.pl[o].library.push(card); self.pl[o].known_top = true }
            How::Tuck => { self.pl[o].library.push(card); self.shuffle_library(m.owner) }
            How::Exile if m.warped == 2 => self.pl[o].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: m.owner, any: false, by: 0 }),
            How::Third => {
                let k = self.pl[o].library.len().saturating_sub(2);
                self.pl[o].library.insert(k, card);
            }
            How::Exile | How::ExileUntil => if how == How::Exile { self.pl[o].gone.push(card) },
            How::TopOrBottom => if self.ask_by(m.owner, "Where in your library does it go?", Some(card), 2, |_, k| Pick::Text(["On top", "On the bottom"][k].into()), |g| !g.wants_on_top(m.owner, card) as usize) == 0 {
                self.pl[o].library.push(card);
                self.pl[o].known_top = true;
            } else { self.to_bottom(m.owner, vec![card]) },
            How::Warp => {
                let k = self.rng.below(self.pl[o].library.len() + 1);
                self.pl[o].library.insert(k, card);
                self.pl[o].known_top = false;
            }
        }
    }

    // ---- triggers
    pub fn emit(&mut self, ev: Ev, it: View, that: u8) {
        self.emit_n(ev, it, that, 0)
    }
    pub fn emit_n(&mut self, ev: Ev, it: View, that: u8, n: i32) {
        // --- named
        if self.any.named && matches!(ev, Ev::Enter | Ev::Die | Ev::Sunk) { self.named.log.push((ev, it, self.named.wave)); if ev == Ev::Die { self.blitz_dies(&it) } }
        if ev == Ev::Die { (self.died, self.deaths, self.last_dead) = (true, self.deaths + 1, it.id) }
        // --- blocks
        if self.any.past && matches!(ev, Ev::Cast | Ev::Enter | Ev::Die | Ev::Grave | Ev::Sacrificed | Ev::Buried | Ev::Leave | Ev::Discards) { self.past.push((ev, it)) }
        // --- lightpaws
        if self.law & QUIET != 0 && matches!(ev, Ev::Enter | Ev::EnterSelf) && it.types & (ARTIFACT | CREATURE) != 0 { return }
        let bit = 1u128 << ev as u32;
        let own = matches!(ev, Ev::EnterSelf | Ev::DieSelf | Ev::AttackSelf | Ev::HitSelf | Ev::GraveSelf | Ev::DealtSelf | Ev::Excess | Ev::WoundSelf | Ev::Untaps | Ev::Stung | Ev::Tapped | Ev::Mutates | Ev::TapMana);
        // Veyran: what triggers for its controller's instants and sorceries does so once more
        let twice = matches!(ev, Ev::Cast | Ev::Magecraft) && it.types & (INSTANT | SORCERY) != 0;
        let times = if twice { 1 + self.rare(ECHO).filter(|m| m.ctrl == that).count() } else { 1 };
        #[allow(unused_mut)]
        let (mut more, mute) = if matches!(ev, Ev::Enter | Ev::EnterSelf) { self.enter_rules(&it) } else { ([0; 4], 0) };
        // --- xyris
        if self.any.draw_twice && ev == Ev::Draw { for m in self.rare(DRAWS_TWICE) { more[m.ctrl as usize] += 1 } }
        let mut given = false;
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            let (card, id, ctrl) = (m.card, m.id, m.ctrl);
            given |= m.also.is_some() || m.given.is_some();
            if self.hot(card).trig_mask & bit == 0 { continue }
            let d = self.def(card);
            if mute >> ctrl & 1 == 1 { continue }
            if (own && id != it.id) || (matches!(ev, Ev::Upkeep | Ev::End | Ev::Main | Ev::Main2) && ctrl != that && !(d.r.each_end && ev == Ev::End))
                || self.bf[i].blank { continue }
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != ev || t.zone != Zone::Battlefield || !(own || self.fits(&t.f, &it, ctrl, id)) { continue }
                let src = self.view(i);
                // --- sephiroth
                // --- events ("one or more cards ... that many": what comes with the first of them isn't asked for its condition, "for the first time each turn" is over by then)
                if t.batch {
                    let mut there = false;
                    for q in self.queue.iter_mut().filter(|q| q.src.id == id && q.idx == k as u8) { there = true; if ev == Ev::Discards { q.n += n } }
                    if there { continue }
                }
                if t.once && self.bf[i].used >> sets::ability(&d.r.trig, k) & 1 == 1 { continue }
                // "attacks for the first time" is only true now
                if let Some(c) = &t.cond {
                    let mut x = self.ctx(ctrl, src);
                    (x.it, x.that, x.n, x.x) = (it, that, n, self.bf[i].x);
                    if !self.cond(c, &x) { continue }
                }
                if t.once { self.bf[i].used |= 1 << sets::ability(&d.r.trig, k) }
                let x = self.bf[i].x;
                for _ in 0..if ctrl == that { times } else { 1 } + more[ctrl as usize] as usize + if self.any.mock { self.mocked(i) } else { 0 } + self.again_by(ev, &it, &src, ctrl) + if self.any.named { self.stoked(ev, &it, &src, ctrl) } else { 0 } { self.queue.push(Pending { src, ctrl, idx: k as u8, it, that, n, x }) }
            }
        }
        // --- satya
        for i in 0..if given { self.bf.len() } else { 0 } {
            // --- lasting (and what was given to it)
            if self.bf[i].also.is_none() && self.bf[i].given.is_none() { continue }
            for card in self.bf[i].also.into_iter().chain(self.bf[i].gifts().iter().map(|g| g.0).collect::<Vec<_>>()) {
            let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
            if self.def(card).trig_mask & bit == 0 || (own && id != it.id) || self.bf[i].blank || matches!(ev, Ev::Upkeep | Ev::End | Ev::Main | Ev::Main2) && ctrl != that { continue }
            let src = View { card, ..self.view(i) };
            for (k, t) in self.def(card).r.trig.iter().enumerate() {
                if t.on != ev || !(own || self.fits(&t.f, &it, ctrl, id)) { continue }
                let c = Ctx { it, that, n, ..self.ctx(ctrl, src) };
                if t.cond.as_ref().map_or(false, |x| !self.cond(x, &c)) { continue }
                for _ in 0..1 + self.again_by(ev, &it, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it, that, n, x: 0 }) }
            }
            }
        }
        // --- wort
        // --- sidisi
        // --- brago
        // --- hapatra
        if ev == Ev::Die && (it.counters < 0 || it.pairs > 0) { self.emit_n(Ev::DieWaned, it, that, self.next_id as i32) }
        // --- alexios
        // --- lightpaws
        // --- shigeki
        // --- irenicus
        if self.any.gifts && ev == Ev::Cast { self.drawn_nearer(that) }
        // --- loki
        // --- magar
        // --- xyris
        // --- alena
        // --- kastral
        // --- end
        if self.any.eminent { self.emit_home(ev, it, that, n) }
        // --- staples
        if self.any.leaders || self.any.lasting { self.emit_emblems(ev, it, that, n) }
        if self.any.loans { self.emit_lent(ev, own, it, that, n) }
        for q in 0..self.pl.len() {
            if !self.pl[q].gy_cards || !self.pl[q].alive { continue }
            for j in 0..self.pl[q].gy.len() {
                let c = self.pl[q].gy[j];
                if !self.hot(c).gy_trig { continue }
                for (k, t) in self.def(c).r.trig.iter().enumerate() {
                    if t.zone == Zone::Graveyard && t.on == ev && self.fits(&t.f, &it, q as u8, 0) {
                        // --- late (what is only true now is asked now)
                        if self.any.buried && t.cond.as_ref().is_some_and(|k| !self.cond(k, &Ctx { it, that, n, ..self.ctx(q as u8, self.card_view(c, q as u8)) })) { continue }
                        self.queue.push(Pending { src: self.card_view(c, q as u8), ctrl: q as u8, idx: k as u8, it, that, n, x: 0 });
                    }
                }
            }
        }
    }
    /// State-based actions and triggers until nothing is left to do.
    pub fn settle(&mut self) {
        let mut n = 0;
        // --- named
        self.named.wave += 1;
        // --- names4
        #[cfg(test)]
        crate::tests::alone::note(self);
        if self.depth == 0 { self.mays = 0 }
        let (own, mut last, mut asked) = (self.between.take(), None, 0);
        // --- events
        let mut stated = vec![];
        loop {
            self.refresh();
            // --- events
            if !self.blows.is_empty() { self.count_blows() }
            if !self.meanwhile.is_empty() { self.meanwhile_now(); continue }
            if self.any.mills { self.court.popped.clear() }
            if !self.doomed.is_empty() && !self.doom_waits() { self.doom() }
            if self.any.birds || self.any.staples { self.steady() }
            self.state_based();
            if self.over { self.queue.clear(); return }
            // --- blocks
            if self.any.bloom && self.bloom_state() { continue }
            if self.any.taps { self.watch_taps() }
            // --- named
            if self.any.wakes { self.woken() }
            // --- names4
            if self.any.named && self.named.four.taken.is_some() && self.initiative_taken() { continue }
            // --- names2
            if self.any.named { self.torn_off() }
            if self.any.named { self.guards_gone() }
            if self.pl.iter().any(|q| q.reshuffle) { self.reshuffle() }
            if self.pl.iter().any(|q| q.watches_grave) { self.watch_graves() }
            // --- staples
            if self.any.exhumes { self.watch_piles() }
            if !self.ghosts.is_empty() { self.ghosts_return(); continue }
            if !self.minted.is_empty() { self.minted.clear() }
            // --- named5
            if self.named.fifth.twinning.is_some() { self.named.fifth.twinning = None }
            if !self.freed.is_empty() { self.release(); continue }
            if self.queue.is_empty() && self.any.gifts && self.wake() { continue }
            // --- events
            if self.any.states && self.queue.is_empty() && self.look_at_states(&mut stated) { continue }
            if self.queue.is_empty() { return }
            if let (Some(o), Some(l)) = (own, last.take()) { self.next_window(o, l); continue }
            // --- vren
            if own.is_none() && self.depth == 0 && self.human.is_some() && asked < 10 { asked += 1; if self.before_edict() { continue } }
            asked = 0;
            n += 1;
            if n > 2000 {
                say!(self, "!! trigger limit reached");
                self.queue.clear();
                return;
            }
            let first = &self.queue[0];
            let k = if self.def(first.src.card).r.foes_first && first.it.ctrl == first.ctrl {
                self.queue.iter().position(|q| q.src.id == first.src.id && q.it.ctrl != q.ctrl).unwrap_or(0)
            } else { 0 };
            let q = self.queue.remove(k);
            // --- named
            self.named.wave += 1;
            if !self.pl[q.ctrl as usize].alive { continue }
            let t = &self.def(q.src.card).r.trig[q.idx as usize];
            let mut c = Ctx { ctrl: q.ctrl, src: q.src, it: q.it, that: q.that, x: q.x, n: q.n, used: vec![], counting: false };
            if let Some(k) = &t.cond {
                if !self.still(k, &c) { continue }
            }
            self.aims_anew();
            if let Some(cost) = &t.pay {
                if !self.can_pay(q.ctrl, cost, None, 0) {
                    // what untaps lands is put on the stack above it
                    if self.any.alena && self.queue.iter().any(|r| r.ctrl == q.ctrl && self.def(r.src.card).r.trig[r.idx as usize].fx.iter().any(|f| matches!(f, Fx::UntapLands { .. }))) { self.queue.push(q) }
                    continue
                }
                if matches!(t.on, Ev::Untaps | Ev::Woke) && !self.is_human(q.ctrl) && !self.pays_at_upkeep(q.ctrl, cost) { continue }
                if self.is_human(q.ctrl) && !self.choose_may(q.ctrl, &format!("Pay {} for: {}?", cost_text(cost), self.words_on(&t.fx, &q.src, &q.it)), Some(q.src.card), |_| true) { continue }
                self.pay(q.ctrl, cost, None, 0);
            }
            say!(self, "    {} triggers", self.def(self.def(q.src.card).giver.unwrap_or(q.src.card)).name);
            // Dozens of the same "creatures get +2/+2 until end of turn" (a crowd of copies attacks): the board needn't be worked out again after each.
            if let [Fx::Pump { p: Num::Lit(a), t: Num::Lit(b), to: Sel::Each(f), .. }] = &t.fx[..] {
                let same = |r: &Pending| r.src.card == q.src.card && r.idx == q.idx && r.ctrl == q.ctrl;
                let k = self.queue.iter().take_while(|r| same(r)).count();
                if k >= 12 && *a >= 0 && *b >= 0 && t.cond.is_none() && t.pay.is_none() && f.0.iter().all(|f| f.sums()) {
                    say!(self, "    ... and {k} more of them");
                    self.apply(&t.fx[0], &mut c);
                    for r in self.queue.drain(..k).collect::<Vec<_>>() {
                        self.apply(&t.fx[0], &mut Ctx { ctrl: r.ctrl, src: r.src, it: r.it, that: r.that, x: r.x, n: r.n, used: vec![], counting: false });
                    }
                    continue;
                }
            }
            // Thousands of the same "you get that many energy" (60 copies with lifelink that each see every one of them): it doesn't change the board.
            if let [Fx::Energy { n }] = &t.fx[..] {
                let k = self.queue.iter().take_while(|r| r.src.card == q.src.card && r.idx == q.idx && r.ctrl == q.ctrl).count();
                if k >= 12 && t.pay.is_none() {
                    say!(self, "    ... and {k} more of them");
                    let mut all = vec![self.num(n, &c)];
                    for r in self.queue.drain(..k).collect::<Vec<_>>() {
                        let c = Ctx { ctrl: r.ctrl, src: r.src, it: r.it, that: r.that, x: r.x, n: r.n, used: vec![], counting: false };
                        if t.cond.as_ref().is_none_or(|k| self.still(k, &c)) { all.push(self.num(n, &c)) }
                    }
                    self.gain_energies(q.ctrl, &all);
                    continue;
                }
            }
            // --- xyris and ivy
            if self.any.ivy && (self.quashed(q.ctrl, &t.fx, &c) || self.any.named && self.warded(q.ctrl, &t.fx, &c)) { continue }
            self.copy_trigger_window(&q, &t.fx);
            // --- names4
            if self.any.named && matches!(t.on, Ev::EnterSelf | Ev::Enter) { self.spawn_window(&q, &t.fx) }
            let made = self.named.four.trig_of.replace(q.ctrl);
            if self.seated() && self.turns_down(&t.fx, &c) { continue }
            // --- axonil
            self.bendable = self.any.burn || self.any.staples;
            let kept = self.kept();
            // --- moves
            let before = self.before.take();
            if self.any.moves { self.before = Some(self.pl.iter().map(|q| q.gy.clone()).collect()) }
            self.run(&t.fx, &mut c);
            self.named.four.trig_of = made;
            self.before = before;
            self.keep_on(kept);
            // (the targets of a trigger that was copied without end: for that trigger only)
            self.flick_only = None;
            last = Some((q.src.card, q.idx));
        }
    }
    pub fn drop_triggers(&mut self) {
        self.queue.clear();
    }
    /// On a copy: with a crowd of triggers waiting, a choice is judged without the rest of them.
    pub(crate) fn no_crowd(&mut self) {
        if self.queue.len() > 25 { self.queue.clear() }
    }
    pub(crate) fn state_based(&mut self) {
        // --- named
        if self.any.worlds { self.one_world() }
        // legend rule: keep the newest
        if self.any.shigeki { self.commander_up() }
        if self.astray { self.strays_home() }
        if self.any.gifts && self.bf.iter().any(|m| m.skin.is_some()) { self.unskin() }
        // --- sephiroth
        if self.any.cells { self.stories() }
        // --- xyris and ivy
        if self.any.ivy { self.slip_leashes() }
        for i in (0..self.bf.len()).rev() {
            let m = &self.bf[i];
            if (self.hot(m.card).legendary || self.any.named && m.shapes.iter().any(|s| s.noble)) && !(self.any.events && self.no_legend_rule(i)) && !(self.any.ivy && self.pl[m.ctrl as usize].many_legends) && (!m.common || m.ring.is_some()) && m.skin.is_none() && !m.myriad && !m.robot && !self.renamed(m) {
                // first a token that goes away at the end of turn, then another copy, then the older one
                let rank = |m: &Perm| 2 * m.until.is_some() as u8 + (m.copy || m.stays) as u8;
                let twin = |j: usize| { let o = &self.bf[j]; (o.card == m.card || self.any.ivy && self.same_name(o.card, m.card)) && o.ctrl == m.ctrl && (!o.common || o.ring.is_some()) && o.skin.is_none() && !o.myriad && !o.robot && !self.renamed(o) };
                let later = if self.any.events { self.twin_of(i, &twin, &rank) } else { (i + 1..self.bf.len()).filter(|&j| twin(j)).max_by_key(|&j| rank(&self.bf[j])) };
                let Some(j) = later else { continue };
                let goes = if rank(&self.bf[j]) > rank(m) { j } else { i };
                let kept = self.choose_perm(m.ctrl, "Two legends of the same name: which one stays?", Some(m.card), false, |_| vec![i, j], |_| Some(i + j - goes)).unwrap();
                self.leave(i + j - kept, How::Destroy);
            }
        }
        if self.any.wear {
            // (what is only a Treasure now is no Equipment any more)
            let off: Vec<usize> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.gilded && m.attached != 0 && !self.hot(m.card).aura }).collect();
            if !off.is_empty() { for i in off { self.bf[i].attached = 0 } self.refresh(); }
            self.umbras()
        }
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.shield > 0 && m.types & CREATURE != 0 && m.t > 0 && m.kw & INDESTRUCTIBLE == 0 && (m.deathtouched || m.dmg >= m.t) { self.regenerates(i); }
        }
        let dying: Vec<u32> = self.bf.iter().filter(|m| m.types & CREATURE != 0
            && (m.t <= 0 || (m.kw & INDESTRUCTIBLE == 0 && (m.deathtouched || m.dmg >= m.t)))).map(|m| m.id).collect();
        if !dying.is_empty() {
            let (mut exiled, mut away): (Vec<(u32, u8)>, Vec<View>) = (vec![], vec![]);
            for &id in &dying {
                let i = self.idx(id).unwrap();
                let v = self.view(i);
                let rip = self.law & NO_GRAVEYARD != 0;
                let instead = if rip { None } else { self.fate(&v) };
                say!(self, "    {} ({}) {}", self.def(v.card).name, self.name(v.ctrl), if rip || instead.is_some() { "is exiled instead of dying" } else { "dies" });
                match instead {
                    Some(p) => exiled.push((id, p)),
                    None if rip => {}
                    None => {
                        self.emit(Ev::DieSelf, v, v.ctrl);
                        self.emit(Ev::Die, v, v.ctrl);
                    }
                }
                self.emit(Ev::Leave, v, v.ctrl);
                // --- vren
                if rip || exiled.iter().any(|x| x.0 == id) { away.push(v); continue }
                self.emit(Ev::GraveSelf, v, v.ctrl);
                self.emit(Ev::Grave, v, v.ctrl)
            }
            // (together: exiled instead of dying)
            self.emit_left(&away, How::Exile);
            for id in dying {
                let i = self.idx(id).unwrap();
                let m = self.bf.remove(i);
                // --- giada
                // --- sai
                // --- gisa
                if let Some(x) = exiled.iter().find(|x| x.0 == id) {
                    self.put(&m, How::Exile);
                    if x.1 == VOID { for c in m.cards() { self.into_void(m.owner, c) } }
                    if x.1 < VOID { self.enter(self.db.index["Zombie 2/2"], x.1, x.1, 0, false, false, None); }
                    continue;
                }
                // --- ghalta
                // --- zaffai
                // --- borg
                // --- satya
                // --- gornog
                // --- hermes
                // --- wort
                // --- sidisi
                // --- brago
                // --- hapatra
                // --- alexios
                // --- lightpaws
                // --- shigeki
                // --- irenicus
                // --- loki
                // --- magar
                // --- xyris
                // --- alena
                // --- kastral
                // --- end
                self.put(&m, How::Destroy);
            }
            self.refresh();
        }
        for m in &mut self.bf { m.pairs = 0 }
        // after the deaths: "when enchanted creature dies" finds its Aura in the graveyard
        // (from the end: one leaving can bring others back, never remove an earlier one)
        for i in (0..self.bf.len()).rev() {
            if self.bf[i].attached == 0 && self.hot(self.bf[i].card).aura && !(self.any.zones && self.still_haunts(i)) { self.leave(i, How::Destroy) }
        }
        while let Some(i) = self.bf.iter().position(|m| m.types & PLANESWALKER != 0 && m.charge <= 0 && !(self.any.named && !is_battle(m.types) && self.has(m.ctrl, |r| r.stays_loyal))) { if is_battle(self.bf[i].types) { self.defeated(i); if self.over { return } continue } self.leave(i, How::Destroy) }
        // --- names4
        if self.any.named && self.bf.iter().any(|m| is_battle(m.types)) { self.new_protectors() }
        // --- staples (a Curse goes with its player)
        if self.any.bloom { while let Some(i) = self.bf.iter().position(|m| m.mark.is_some_and(|q| !self.pl[q as usize].alive) && self.def(m.card).r.marks && self.def(m.card).kind_of("Aura")) { self.leave(i, How::Destroy) } }
        let mut freed = false;
        // the last one left has won at once, whatever says that nobody can win or lose (104.2a)
        if self.over { return }
        let mut gone = vec![];
        // (all at the same time: who was kept from losing isn't lost because the one who kept them is)
        let safe: Vec<bool> = (0..self.pl.len()).map(|p| self.pl[p].alive && self.cant_be_out(p as u8)).collect();
        for p in 0..self.pl.len() {
            if safe[p] { self.pl[p].beaten = false; continue }
            if self.pl[p].alive && (self.pl[p].life <= 0 || self.pl[p].beaten || self.pl[p].poison >= 10 || self.pl[p].cmd_dmg.iter().chain(&self.pl[p].partner_dmg).any(|&d| d >= 21)) {
                say!(self, "*** {} is out", self.name(p as u8));
                self.pl[p].alive = false;
                self.pl[p].out_turn = self.turn;
                let by = match self.stats.hit[p] { 255 if self.active as usize != p => self.active, h => h };
                self.stats.outs[p] = (by, self.stats.turns[if by == 255 { p } else { by as usize }].max(1));
                self.claims_end(|c| c.0 == p as u8);
                for i in (0..self.bf.len()).rev() {
                    if self.bf[i].owner == p as u8 || self.bf[i].ctrl == p as u8 { gone.push(self.bf.remove(i)) }
                }
                // --- names4 (or something was put on this player: Curses, Sieges)
                if self.any.gifts || self.bf.iter().any(|m| m.mark == Some(p as u8)) { freed = true }
                for q in &mut self.pl { q.exile.retain(|e| e.owner != p as u8) }
                if self.monarch == Some(p as u8) {
                    self.monarch = if self.active != p as u8 { Some(self.active) } else { self.opps(p as u8).first().copied() };
                }
                // --- names4
                if self.any.named { self.initiative_moves(p as u8) }
            }
        }
        if self.pl.iter().filter(|p| p.alive).count() <= 1 { self.over = true }
        if self.over { return }
        // what the permanents that went with them had exiled comes back; not if that takes a trigger ("when this leaves") of a player who has left
        for m in gone.iter_mut().filter(|m| !self.pl[m.ctrl as usize].alive) {
            m.owed.clear();
            if self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Champion { .. } | Fx::ExileNamesakes { .. }))) { m.exiled.clear() }
        }
        gone.retain(|m| m.hostage.is_some() || !m.exiled.is_empty() || !m.owed.is_empty());
        for m in &gone { self.give_back(m) }
        // what kept others from losing may have left with them
        if freed || !gone.is_empty() { self.refresh(); self.state_based() }
    }
    pub fn dmg_player(&mut self, q: u8, n: i32, src: &View, combat: bool) { self.hit_player(q, n, src, combat); }
    /// The same; how much was dealt, after everything that makes it more or less ("that much damage").
    pub(super) fn hit_player(&mut self, q: u8, n: i32, src: &View, combat: bool) -> i32 {
        // --- names2 (combat damage can't be prevented)
        let raw = combat && self.raw() || self.raw_from(src, combat);
        if n <= 0 || !self.pl[q as usize].alive || src.kw & MUTE != 0 || self.shielded(q) && !raw { if self.any.named && n > 0 && self.shielded(q) { self.averted(q, n) } return 0 }
        if self.any.wear { if let Some(i) = self.takes_for(q).and_then(|t| self.idx(t)) { self.dmg_perm(i, n, src); return 0 } }
        // --- sephiroth
        if self.any.cells && !combat && self.depth == 0 { self.palm_answer(q, n, src); if self.over { return 0 } }
        if !raw && !self.pl[q as usize].palms.is_empty() && self.palmed(q, n, src) { return 0 }
        // --- blocks
        // --- events
        if !raw && self.any.events && self.averts(n, src, None, q, combat) { return 0 }
        let n = self.dealt_with(n, src, q, combat);
        if n <= 0 { return 0 }
        if self.any.toxic && combat { self.pl[q as usize].poison += self.toxic(src) }
        if src.kw & INFECT != 0 { self.poison(q, n) } else if self.pl[q as usize].fixed.is_none() { self.lose_life(q, self.floored(q, n)) }
        // --- staples
        if self.any.watches && n == 1 { self.pinged(src, None, q) }
        // --- named3
        if self.any.named && combat { self.third_hit(src, q) }
        self.pl[q as usize].dmg_turn += n;
        self.stats.dmg_dealt[src.ctrl as usize] += n;
        self.stats.hit[q as usize] = if src.commander { self.idx(src.id).map_or(src.ctrl, |i| self.bf[i].owner) } else { src.ctrl };
        // by its owner: it may be stolen
        if combat && src.commander { let (o, k) = self.idx(src.id).map_or((src.ctrl, src.card), |i| (self.bf[i].owner, self.lead_of(&self.bf[i]))); *self.led_dmg(q, o, k) += n }
        if src.kw & LIFELINK != 0 { self.gain(src.ctrl, n) }
        if combat && self.monarch == Some(q) { self.set_monarch(src.ctrl) }
        // --- names4
        if combat && self.any.named { self.initiative_hit(src, q); self.named.four.struck |= 1 << q }
        if self.any.gifts {
            // ("noncombat damage" is asked as it triggers)
            let was = std::mem::replace(&mut self.hitting, combat);
            self.emit_n(Ev::Hurt, *src, q, n);
            self.hitting = was;
        }
        // --- axonil
        if self.any.burn && !combat { self.burnt(src, n, Some(q)) }
        // --- events
        if self.any.blows { self.dealt_to(src, None, q, n, combat) }
        n
    }
    /// So much damage from this source is n to player q, with everything that makes it more or less.
    pub(super) fn dealt_with(&self, n: i32, src: &View, q: u8, combat: bool) -> i32 {
        let (n, more) = if self.any.harms { self.harmed(n, src, None, q, combat) } else { (n, 0) };
        if n <= 0 { return 0 }
        let n = n * self.times(src, q) * self.opp_times(q) + more + if self.any.vex && !combat && q != src.ctrl { self.vexed(src.ctrl) } else { 0 };
        // --- axonil (the player who is dealt the damage would double it first, and so shall it be)
        if self.any.burn && !combat && q != src.ctrl { self.raise_for(src, n, q) } else { n }
    }
    pub fn dmg_perm(&mut self, i: usize, n: i32, src: &View) { self.hit_perm(i, n, src); }
    /// The same; how much was dealt.
    pub(super) fn hit_perm(&mut self, i: usize, n: i32, src: &View) -> i32 {
        if self.any.wear {
            if let Some(j) = self.pl[self.bf[i].ctrl as usize].grace.filter(|&g| g != self.bf[i].id).and_then(|g| self.idx(g)) { self.dmg_perm(j, n, src); return 0 }
        }
        // --- named3 (damage that can't be prevented)
        let raw = self.raw_from(src, self.hitting);
        let n = if self.any.named && !raw { self.sheltered_from(i, n) } else { n };
        if src.kw & MUTE != 0 || !raw && (self.guarded(i, src.colors, src.types) || self.pl[self.bf[i].ctrl as usize].no_dmg & src.colors != 0 && self.bf[i].types & CREATURE != 0) { return 0 }
        if n <= 0 || !raw && (self.bf[i].tprot & src.colors != 0 || (self.bf[i].kw & PROTECTION != 0 && src.colors != 0) || self.safe_from(i, src)) { return 0 }
        // --- events
        if !raw && self.any.events && self.averts(n, src, Some(i), self.bf[i].ctrl, self.hitting) { return 0 }
        let n = n * self.times(src, self.bf[i].ctrl) + if self.any.vex && !self.hitting && self.bf[i].ctrl != src.ctrl { self.vexed(src.ctrl) } else { 0 };
        // --- blocks
        let n = if self.any.harms { let (n, more) = self.harmed(n, src, Some(i), self.bf[i].ctrl, self.hitting); n + more } else { n };
        if n <= 0 { return 0 }
        if self.any.alena && !raw && self.prevented(i, n) { return 0 }
        // --- axonil
        if self.any.burn && !self.hitting { self.burnt(src, n, None) }
        // --- sets
        // --- names2 (`Num::OppExcess`: by whose creature it was)
        if self.any.sets { let m = &self.bf[i]; let was = self.excess; self.excess += (n - if m.types & PLANESWALKER != 0 { m.charge.max(0) } else if m.deathtouched { 0 } else { (m.t - m.dmg).clamp(0, if src.kw & DEATHTOUCH != 0 { 1 } else { i32::MAX }) }).max(0); let q = self.bf[i].ctrl as usize & 7; self.named.over[q] += self.excess - was }
        // --- named5
        let spill = if self.any.named && !self.hitting && !is_battle(self.bf[i].types) { let m = &self.bf[i]; n - if m.types & CREATURE == 0 { m.charge.max(0) } else if m.deathtouched { 0 } else { (m.t - m.dmg).clamp(0, if src.kw & DEATHTOUCH != 0 { 1 } else { i32::MAX }) } } else { 0 };
        // --- staples
        if self.any.watches && n == 1 { self.pinged(src, Some(i), self.bf[i].ctrl) }
        // --- events
        if self.any.blows { self.dealt_to(src, Some(i), self.bf[i].ctrl, n, self.hitting) }
        if self.bf[i].types & PLANESWALKER != 0 {
            self.bf[i].charge -= n;
            // --- names4
            if self.hitting && is_battle(self.bf[i].types) { let v = self.view(i); self.emit(Ev::Razes, *src, src.ctrl); let _ = v; }
            if self.bf[i].types & CREATURE == 0 {
                if src.kw & LIFELINK != 0 { self.gain(src.ctrl, n) }
                // --- named5
                if spill > 0 { let v = self.view(i); self.emit_n(Ev::Overspill, v, v.ctrl, spill) }
                return n;
            }
        }
        if src.kw & (WITHER | INFECT) != 0 { self.put_minus(i, n, src.ctrl) } else { self.bf[i].dmg += n }
        self.bf[i].deathtouched |= src.kw & DEATHTOUCH != 0;
        let v = self.view(i);
        // --- named5
        if spill > 0 { self.emit_n(Ev::Overspill, v, v.ctrl, spill) }
        // --- blocks
        if self.any.wounds { self.wounded(v.id, src.ctrl, n) }
        // --- late
        if self.any.jots { self.late.wounds.push((src.id, v.id)) }
        // --- named5
        if self.any.named { self.bitten_by(src, v.id) }
        self.emit_n(Ev::Damaged, v, v.ctrl, n);
        // --- names2
        if self.any.named { self.emit_n(Ev::Smitten, v, src.ctrl, n) }
        if self.any.gifts { self.emit_n(Ev::Stung, *src, src.ctrl, n) }
        if src.kw & LIFELINK != 0 { self.gain(src.ctrl, n) }
        n
    }
    pub fn set_monarch(&mut self, p: u8) {
        if self.monarch != Some(p) { say!(self, "    {} becomes the monarch", self.name(p)) }
        self.monarch = Some(p);
    }

    // ---- effects
    fn each(&self, f: &Filter, c: &Ctx) -> Vec<u32> {
        (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].id).collect()
    }
    /// These players from the active one on, in turn order (101.4).
    pub(super) fn by_turn(&self, mut v: Vec<u8>) -> Vec<u8> {
        let n = self.pl.len() as u8;
        v.sort_by_key(|&q| (q + n - self.active) % n);
        v
    }
    pub(crate) fn players(&self, s: &Sel, c: &Ctx) -> Vec<u8> {
        match s {
            Sel::Opps => self.opps(c.ctrl),
            Sel::Players => (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect(),
            Sel::ThatPlayer => vec![c.that],
            // --- late
            Sel::Marked => self.idx(c.src.id).and_then(|i| self.bf[i].mark).into_iter().filter(|&q| self.pl[q as usize].alive).collect(),
            Sel::Assailant => Some(self.active).into_iter().filter(|&q| q != c.ctrl).collect(),
            // (nothing was removed: nobody controlled it)
            Sel::ItsController if c.used.last() == Some(&MISSED) => vec![],
            Sel::ItsController => vec![c.it.ctrl],
            // (also when it has gone)
            Sel::ItsOwner if c.used.last() == Some(&MISSED) => vec![],
            Sel::ItsOwner => vec![self.idx(c.it.id).map_or(c.it.owner, |i| self.bf[i].owner)],
            Sel::LowOpp if self.hunted(c.ctrl).is_some() => self.hunted(c.ctrl).into_iter().collect(),
            Sel::LowOpp if self.any.short && self.opps(c.ctrl).iter().any(|&q| self.pl[q as usize].library.len() < 8) => self.opps(c.ctrl).into_iter().min_by_key(|&q| self.pl[q as usize].library.len()).into_iter().collect(),
            Sel::OtherOpps => self.opps(c.ctrl).into_iter().filter(|&q| q != c.that).collect(),
            // --- staples
            Sel::LowOpp if self.any.bleeds => self.bleeds_best(c.ctrl, c.n).into_iter().collect(),
            Sel::LowOpp => self.opps(c.ctrl).into_iter().min_by_key(|&q| self.pl[q as usize].life).into_iter().collect(),
            Sel::WeakOpp => self.opps(c.ctrl).into_iter().min_by(|&a, &b| self.own(a).total_cmp(&self.own(b))).into_iter().collect(),
            _ => vec![c.ctrl],
        }
    }
    /// `by` targets permanent i with something harmful: ward, a protective instant in response, "becomes the target"
    /// triggers. Where it is now, or None if the spell does nothing to it.
    fn targeted(&mut self, i: usize, by: u8) -> Option<usize> {
        let id = self.bf[i].id;
        let at = self.targeted_by(i, by);
        // (another target of the same spell doesn't make it forget what it has asked)
        if self.human.as_ref().is_some_and(|h| h.heard == [id]) { self.heed(&[]) }
        at
    }
    fn targeted_by(&mut self, i: usize, by: u8) -> Option<usize> {
        let (id, q) = (self.bf[i].id, self.bf[i].ctrl);
        // --- named
        if let Some(l) = &mut self.named.aims { l.push(id) }
        if self.any.named && self.shatters(i) { return None }
        // --- late
        if q == by { return if self.any.tells || self.any.late { self.touched(i, by, self.by_spell as i32) } else { Some(i) } }
        // --- staples
        if self.any.leaders && !self.unwarded(i) && !self.pays_ward_sac(i, by) { return None }
        let i = self.idx(id)?;
        // --- xyris
        if self.any.takes_aim { if let Some(k) = self.lightning_rod(i, by) { self.aim_sel = None; return self.targeted_by(k, by) } }
        // --- late
        let i = if self.any.tells || self.any.late { self.touched(i, by, self.by_spell as i32)? } else { i };
        let dark = self.by_spell && self.by_colors & 6 != 0;
        let v = self.view(i);
        let veil = |g: &Game| dark && g.pl[q as usize].veiled && v.types & CREATURE != 0;
        if veil(self) { return None }
        if self.copying { self.owing += self.bite(i, by) }
        self.emit_n(Ev::Targeted, v, by, self.by_spell as i32);
        self.crime(by);
        let d = self.def(v.card);
        if !self.bf[i].blank && !self.unwarded(i) {
            self.lose_life(by, d.r.ward_life);
            // --- staples
            if d.r.ward_blight > 0 {
                if self.creatures_of(by).is_empty() { return None }
                say!(self, "    {} pays for {} with counters", self.name(by), d.name);
                self.blight(by, d.r.ward_blight);
            }
            if self.by_spell && d.r.aim_life > 0 {
                if self.pl[by as usize].life < d.r.aim_life { return None }
                say!(self, "    {} pays {} life to aim at {}", self.name(by), d.r.aim_life, d.name);
                self.lose_life(by, d.r.aim_life);
            }
            if d.r.ward_poison > 0 { self.poison(by, d.r.ward_poison) }
        }
        let Some(i) = self.idx(id) else { return None };
        if !self.unwarded(i) { self.lose_life(by, self.lent_ward(i)) }
        if let Some(w) = &self.ward_of(i) {
            if !self.can_pay(by, w, None, 0) && !self.ward_bends(i, by, w) { return None }
            // --- names3
            let w = &self.bend(i, by, *w);
            self.pay(by, w, None, 0);
        }
        // (a Treasure spent on either is gone from the battlefield: the others have moved up)
        let i = self.idx(id)?;
        if self.any.birds && !self.pay_aim_tax(i, by) { return None }
        let i = self.idx(id)?;
        self.aiming = dark;
        if d.r.ward_discard > 0 && !self.bf[i].blank && !self.unwarded(i) { for _ in 0..d.r.ward_discard { self.discard_worst(by)?; } }
        self.respond_protect(id);
        self.aiming = false;
        if veil(self) { return None }
        let i = self.idx(id)?;
        // --- late
        if self.any.late && self.src_of.is_some_and(|(k, t)| self.hidden_from(i, k, t)) { return None }
        ((self.bf[i].kw & HEXPROOF == 0 || self.any.guile && self.pierces(by)) && !(self.bf[i].kw & HEXPROOF_ABILITIES != 0 && !self.by_spell) && self.src_of.map_or(true, |(k, t)| self.bf[i].tshun & k == 0 && !self.guarded(i, k, t))).then_some(i)
    }
    /// Its controller saves it with an instant, if there is one and it is worth it. Only in real games and playouts:
    /// a pilot trying a play doesn't know the others' hands.
    fn respond_protect(&mut self, id: u32) {
        if self.split_second() { return }
        let Some(i) = self.idx(id) else { return };
        let q = self.bf[i].ctrl;
        if self.snatch && !self.is_human(q) { if self.depth == 0 { let _ = self.escape(i) || self.flicker_away(id); } return }
        if self.is_human(q) {
            // (somebody's Loki takes it for the turn: used or sacrificed first?)
            if let Some(p) = self.stack.last().map(|s| s.ctrl).filter(|_| self.snatch) {
                let thief = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Seize)))).map(|m| (m.card, p));
                if let Some(h) = &mut self.human { h.by = thief.or(h.by) }
                self.human_rescue(q, &[id], Some(&|g: &mut Game| if let Some(i) = g.idx(id) { g.claim(i, p, true) }));
                if let Some(s) = self.stack.last_mut() { s.warned = true }
                return
            }
            return if !self.sweep { self.human_rescue(q, &[id], None) }
        }
        if self.depth == 0 && (self.escape(i) || self.flicker_away(id)) { return }
        if self.depth > 0 || self.perm_value(i) < 5.0 { return }
        // --- hermes
        if let (true, false, Some(how)) = (self.any.mirror, self.sweep, self.doom) { if self.mirror_respond(q, &|g| if let Some(i) = g.idx(id) { g.go(i, how) }) { return } }
        if self.any.wear && self.shelter(id, false) { return }
        if self.any.voltron && self.find_answer(q, id) { return }
        // (an answer that didn't do it can have changed the battlefield)
        let Some(i) = self.idx(id) else { return };
        if self.any.wear && self.shelter(id, true) { return }
        let mut hold = self.protectors(q);
        if self.any.wear { hold.retain(|&h| self.saves(self.pl[q as usize].hand[h], i)) }
        hold.retain(|&h| self.def(self.pl[q as usize].hand[h]).r.veil.is_empty() || self.aiming);
        hold.retain(|&h| self.def(self.pl[q as usize].hand[h]).r.protect_f.as_ref().map_or(true, |f| self.fits(f, &self.view(i), q, 0)));
        if self.sweep { hold.retain(|&h| self.outlasts(self.pl[q as usize].hand[h])) }
        if let Some(&h) = hold.first() { return self.protect(q, h, id) }
        if self.whisked(q, id) { return }
        // --- staples
        if self.any.staples && self.guard_one(q, id) { return }
        // or back to hand with an ability (Aether Spellbomb)
        if self.def(self.bf[i].card).token { return }
        let save = self.bf.iter().filter(|m| m.ctrl == q && m.id != id).find_map(|m| self.def(m.card).r.act.iter().enumerate()
            .find(|(k, a)| a.sac && matches!(a.fx.first(), Some(Fx::Remove { how: How::Bounce, to: Sel::Target(_) })) && self.legal(q, Action::Ability(m.id, *k as u8, 0)))
            .map(|(_, a)| (m.id, a)));
        if let Some((s, a)) = save {
            self.bounce_with(q, s, a, id);
        }
    }
    /// Ability `a` of q's permanent s returns this one to hand.
    fn bounce_with(&mut self, q: u8, s: u32, a: &'static Act, id: u32) {
        let (v, sv) = (self.view(self.idx(id).unwrap()), self.view(self.idx(s).unwrap()));
        say!(self, "  {} saves {} with {}", self.name(q), self.def(v.card).name, self.def(sv.card).name);
        let cost = self.act_cost(q, a, sv, 0);
        // (with its own mana if there is no other way, and the ability leaves it that)
        let own = !a.uses_source() && !self.can_pay(q, &cost, Some(&sv), s);
        self.pay(q, &cost, Some(&sv), if own { 0 } else { s });
        if self.dead_of_barbs(q) { return }
        if let Some(j) = self.idx(s) { self.bf[j].tapped |= a.tap; if a.sac { self.leave(j, How::Sacrifice) } }
        if let Some(i) = self.idx(id) { self.leave(i, How::Bounce) }
        self.refresh();
    }
    /// It gets out of the way itself (Aethergeode Miner, Aethertide Whale), or something returns it to hand (Decoction Module).
    fn escape(&mut self, i: usize) -> bool {
        let (id, q) = (self.bf[i].id, self.bf[i].ctrl);
        if self.def(self.bf[i].card).token || self.bf[i].copy { return false }
        let own = self.def(self.bf[i].card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::Blink | Fx::Remove { how: How::Bounce, to: Sel::Src })) || Game::steps_out(a));
        // (back to hand is no way out of being returned to hand)
        let own = own.filter(|&k| self.doom != Some(How::Bounce) || matches!(self.def(self.bf[i].card).r.act[k].fx.first(), Some(Fx::Blink | Fx::Remove { how: How::Exile, .. })));
        if let Some(k) = own.map(|k| Action::Ability(id, k as u8, 0)).filter(|&a| self.legal(q, a)) {
            say!(self, "  {} responds:", self.name(q));
            self.act(q, k);
            return true;
        }
        if self.perm_value(i) < 6.0 { return false }
        let v = self.view(i);
        let by = self.bf.iter().filter(|m| m.ctrl == q && m.id != id).find_map(|m| self.def(m.card).r.act.iter().enumerate()
            .find(|(k, a)| matches!(a.fx.first(), Some(Fx::BounceOwn { f }) if self.fits(f, &v, q, m.id)) && self.legal(q, Action::Ability(m.id, *k as u8, 0)))
            .map(|(_, a)| (m.id, a)));
        let Some((s, a)) = by else { return false };
        self.bounce_with(q, s, a, id);
        true
    }
    /// q's permanents `doomed` are about to go (`kill`): sacrifice them to something first, or use what they can still
    /// do, if that leaves q better off. Real games and playouts only, like `respond_protect`.
    pub(crate) fn respond_sac(&mut self, q: u8, doomed: &[u32], kill: &dyn Fn(&mut Game)) {
        if self.depth > 0 || !self.pl[q as usize].alive || self.split_second() { return }
        if self.is_human(q) { return self.human_rescue(q, doomed, Some(kill)) }
        for _ in 0..if self.playout { 8 } else { doomed.len().clamp(8, 60) } {
            if self.over { return }
            let acts = self.last_uses(q, doomed);
            if acts.is_empty() { return }
            let Some(a) = self.last_use(q, doomed, kill, acts) else { return };
            say!(self, "  {} responds:", self.name(q));
            self.dying = doomed.to_vec();
            // (what is resolving is still a spell, or an ability, afterwards)
            let was = (self.by_spell, self.by_colors);
            self.act(q, a);
            (self.by_spell, self.by_colors) = was;
            self.dying.clear();
        }
    }
    /// What can be sacrificed of the doomed, and what they can still do.
    fn last_uses(&self, q: u8, doomed: &[u32]) -> Vec<Action> {
        let mut acts: Vec<Action> = vec![];
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank) {
            for (k, a) in self.acts(m).iter().enumerate() {
                let own = doomed.contains(&m.id);
                // --- sephiroth (Zack Fair: for another one of the doomed too, which is indestructible then)
                let hands_on = matches!(a.fx.first(), Some(Fx::HandOn)) && !own && doomed.iter().any(|&x| self.idx(x).is_some_and(|i| self.bf[i].types & CREATURE != 0 && self.bf[i].kw & INDESTRUCTIBLE == 0));
                if a.sorcery || a.fights() && !(self.any.cells && (own || hands_on) && a.sac) || a.cost.x > 0 { continue }
                let mut xs = vec![];
                // (Master Transmuter returns itself)
                if own && a.sac_bounce { xs.push(m.id as i32) }
                // regeneration: at any other one's cost
                if let (Some(Fx::Regenerate { .. }), false) = (a.fx.first(), own) {
                    match &a.sac_f { Some(f) => xs.extend(self.fodder_of(q, a, f, m.id).iter().find(|x| !doomed.contains(x)).map(|&x| x as i32)), None if a.tap || a.sac => xs.push(0), None => {} }
                }
                if let Some(f) = &a.sac_f {
                    let v = self.fodder_of(q, a, f, m.id);
                    if matches!(f.n, Num::Lit(1)) {
                        xs.extend(v.iter().filter(|x| own || doomed.contains(x)).take(4).map(|&x| x as i32));
                        // the best of the doomed too
                        if let Some(&x) = v.iter().rev().find(|x| doomed.contains(x)) { if !xs.contains(&(x as i32)) { xs.push(x as i32) } }
                    } else if own { xs.push(0) }
                } else if hands_on || own && (a.tap || a.sac || matches!(a.fx.first(), Some(Fx::NoteDown))) { xs.push(0) }
                for x in xs {
                    let act = Action::Ability(m.id, k as u8, x);
                    if self.legal(q, act) { acts.push(act) }
                }
            }
        }
        // --- sephiroth
        if self.pl[q as usize].rests { acts.extend(self.last_rise(q, doomed)) }
        // --- axonil
        for a in self.last_burns(q, doomed) { if !acts.contains(&a) { acts.push(a) } }
        // a piece of a combo that is there and can start at once: now or never
        if !self.breaking && !self.deck(q).combos.is_empty() {
            let gone = |n: &combos::Need| doomed.iter().any(|&x| self.idx(x).is_some_and(|i| n.cards.contains(&self.bf[i].card)));
            acts.extend(self.deck(q).combos.iter().copied().filter(|&k| { let c = &self.db.combos[k]; c.instant && !c.triggered && c.need.iter().any(gone) && self.combo_ready(q, k) }).map(Action::Combo));
        }
        acts
    }
    /// The best of them, if it leaves q better off.
    fn last_use(&self, q: u8, doomed: &[u32], kill: &dyn Fn(&mut Game), acts: Vec<Action>) -> Option<Action> {
        let w = self.weights(q);
        let after = |a: Action| {
            let mut g = self.probe();
            g.dying = doomed.to_vec();
            g.act(q, a);
            kill(&mut g);
            g.settle();
            g.score(q, &w)
        };
        let base = after(Action::Pass);
        let best = acts.into_iter().map(|a| (after(a), a)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        // what dies in any case costs nothing
        let free = matches!(best.1, Action::Ability(id, k, x) if doomed.contains(&(x as u32)) && self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.cost.mv() == 0 && !a.sac && !a.tap));
        (best.0 > base + if free { 0.05 } else { 0.3 }).then_some(best.1)
    }
    /// Creatures are about to die to damage, to a smaller toughness or as sacrifices, many at once: what can their controllers still do with them?
    fn sweep_answers(&mut self, fx: &'static Fx, c: &Ctx) {
        let small = match fx { Fx::Pump { t, .. } => self.num(t, c), Fx::Counters { n, .. } => self.num(n, c), _ => -1 };
        if small >= 0 { return }
        let outlets = (self.any.birds || self.any.staples) && (0..self.pl.len() as u8).any(|q| !self.perches(q).is_empty()) || self.bf.iter().any(|m| !m.blank && self.acts(m).iter().any(|a| a.sac_f.is_some() || a.sac));
        let (later, edict) = (matches!(fx, Fx::Damage { .. } | Fx::Pump { .. }), matches!(fx, Fx::Sacrifice { .. }));
        // --- axonil (what burns with Ojer Axonil, while he is there)
        let fires = self.any.burn && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.amplify);
        if !outlets && !fires && (later || !self.seated()) { return }
        let (ctrl, src, it, that, x, n) = (c.ctrl, c.src, c.it, c.that, c.x, c.n);
        let used = c.used.clone();
        let kill = |g: &mut Game| {
            g.apply(fx, &mut Ctx { ctrl, src, it, that, x, n, used: used.clone(), counting: false });
            g.refresh();
        };
        let mut g = self.probe();
        kill(&mut g);
        g.settle();
        for q in 0..self.pl.len() as u8 {
            let mine: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0 && g.idx(m.id).is_none()).map(|m| m.id).collect();
            // (a person is asked: about damage and toughness where they are dealt, `apply`; what they do in answer to their own they do before)
            if self.is_human(q) {
                if !later && q != c.ctrl && !mine.is_empty() {
                    if let Some(h) = &mut self.human { h.by = Some((c.src.card, c.ctrl)) }
                    self.human_wipe(c.ctrl, &mine, if edict { Some(How::Sacrifice) } else { None }, &kill)
                }
                continue
            }
            if mine.is_empty() || !outlets && !(fires && mine.iter().any(|&x| self.idx(x).is_some_and(|i| self.fuels(q, i)))) { continue }
            if (self.any.birds || self.any.staples) && !self.pl[q as usize].aegis.is_some() && q != c.ctrl {
                self.perch_answer(q, &kill);
                if self.pl[q as usize].aegis.is_some() { continue }
            }
            // it kills q too (Repercussion): one creature less changes nothing, none at all may
            if !g.pl[q as usize].alive {
                let mut h = self.probe();
                while h.throw(q, &mine) {}
                kill(&mut h);
                h.settle();
                if h.pl[q as usize].alive {
                    say!(self, "  {} responds:", self.name(q));
                    while self.throw(q, &mine) {}
                    continue;
                }
            }
            self.respond_sac(q, &mine, &kill)
        }
    }
    /// Sacrifices one of `doomed` to something that asks for nothing else, what other creatures are sacrificed to last.
    fn throw(&mut self, q: u8, doomed: &[u32]) -> bool {
        if self.over || !self.pl[q as usize].alive { return false }
        let mut all: Vec<(bool, Action)> = vec![];
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank) {
            for (k, a) in self.acts(m).iter().enumerate() {
                if a.sorcery || a.fights() || a.tap || a.cost.mv() > 0 || a.cost.x > 0 { continue }
                let outlet = |x: u32| self.idx(x).is_some_and(|i| self.acts(&self.bf[i]).iter().any(|a| a.sac_f.is_some()));
                match &a.sac_f {
                    Some(f) => all.extend(self.fodder_of(q, a, f, m.id).into_iter().filter(|x| doomed.contains(x)).map(|x| (outlet(x), Action::Ability(m.id, k as u8, x as i32)))),
                    None if a.sac && doomed.contains(&m.id) => all.push((true, Action::Ability(m.id, k as u8, 0))),
                    None => {}
                }
            }
        }
        all.sort_by_key(|x| x.0);
        let Some(a) = all.into_iter().map(|x| x.1).find(|&a| self.legal(q, a)) else { return false };
        self.act(q, a);
        self.settle();
        true
    }
    /// Protective instants in q's hand it can cast, the cheapest first.
    pub fn protectors(&self, q: u8) -> Vec<usize> {
        let h = &self.pl[q as usize].hand;
        let mut v: Vec<usize> = (0..h.len()).filter(|&k| self.def(h[k]).r.protect.0 != 0 && self.legal(q, Action::Cast(From::Hand(k), !self.def(h[k]).r.pick_one.is_empty() as i32))).collect();
        v.sort_by_key(|&k| self.def(h[k]).mv);
        v
    }
    pub(super) fn protect(&mut self, q: u8, h: usize, id: u32) {
        let card = self.pl[q as usize].hand[h];
        let r = &self.def(card).r;
        say!(self, "  {} responds with {}", self.name(q), self.def(card).name);
        let v = self.card_view(card, q);
        // Collective Resistance: another mode as well, if there is something to destroy
        let more = r.kicker.is_some() && self.legal(q, Action::Cast(From::Hand(h), 1))
            && self.bf.iter().any(|m| m.ctrl != q && m.types & (ARTIFACT | ENCHANTMENT) != 0);
        let cost = self.spell_cost(q, card, From::Hand(h), more as i32);
        self.unpaid = true;
        self.pay(q, &cost, Some(&v), 0);
        self.pl[q as usize].hand.remove(h);
        if self.dead_of_barbs(q) { return }
        let unpaid = self.unpaid;
        if self.countered(q, card, 0) {
            if !self.caught(card, q) { if self.countered_by.take().is_some_and(|b| b.1) { self.pl[q as usize].gone.push(card) } else { self.to_gy(q, card) } }
            // --- xyris and ivy (an Ivy, whoever has her, copies it all the same)
            if self.any.ivy && self.mirrored() { self.protect_both(q, card, id, false); }
            return;
        }
        self.on_cast(v, q, 0, unpaid);
        // --- xyris and ivy (cast for somebody else, so that Ivy gets a copy)
        if self.any.ivy && (self.deck(q).any.ivy || self.mirrored()) && self.protect_both(q, card, id, true) { return }
        if self.def(card).types & PERMANENT != 0 { return self.protect_aura(q, card, id) }
        self.to_gy(q, card);
        if !r.veil.is_empty() { self.pl[q as usize].veiled = true; return }
        // --- late
        if (self.any.tells || self.any.late) && !r.protect_all && !r.protect_perms { if let Some(i) = self.idx(id) { if self.touched(i, q, 1).is_none() { return } } }
        if let Some(i) = self.idx(id) {
            self.bf[i].lend(r.protect.0, false);
            if r.protect_counters > 0 { self.add_counters(i, r.protect_counters) }
            // --- xyris
            if !r.protect_do.is_empty() { self.protect_extra(q, card, id) }
        }
        if r.protect_perms { for m in self.bf.iter_mut().filter(|m| m.ctrl == q) { m.lend(r.protect.0, false) } }
        if self.any.solo { self.solo_protect(q, card, id) }
        if r.protect_all {
            let kw = r.protect.0 | if self.cond(&Cond::Commander, &self.ctx(q, v)) { r.protect_more.0 } else { 0 };
            for m in self.bf.iter_mut().filter(|m| m.ctrl == q && m.types & CREATURE != 0) { m.lend(kw, false) }
        }
        if !r.tiers.is_empty() || !r.prevents.is_empty() { self.protect_more(q, card) }
        self.refresh();
        let mut c = self.ctx(q, v);
        if let (Some(i), true) = (self.idx(id), r.protect_f.is_some()) { c.it = self.view(i) }
        // (--- xyris: `protect` and `protect_do` say it all)
        let told = r.spell.iter().any(|f| matches!(f, Fx::AimTrick { .. }));
        if (more || r.protect_f.is_some()) && !told { self.run(&r.spell, &mut c) } else {
            // Tamiyo's Safekeeping: the rest of the spell
            for fx in &r.spell { if let Fx::Life { .. } = fx { self.apply(fx, &mut c) } }
        }
    }
    pub fn run(&mut self, fxs: &'static [Fx], c: &mut Ctx) {
        // --- axonil
        let open = std::mem::take(&mut self.bendable) && axonil::one_target(fxs);
        for fx in fxs {
            if self.over { return }
            // --- blocks
            let before = if self.any.varies { self.now.replace((c.x, c.n, c.it, c.that, c.src)) } else { None };
            // --- axonil
            if open && axonil::aims(fx) {
                let end = self.run_bent(fx, c);
                if self.any.varies { self.now = before }
                if end { return }
                continue
            }
            let was = self.src_of.replace((c.src.colors, c.src.types));
            let mills = if self.any.mills { Some(self.begin_mill(fx, c.src.card)) } else { None };
            self.apply(fx, c);
            // --- events (what one effect deals comes at once)
            if !self.blows.is_empty() { self.count_blows() }
            if let Some(m) = mills { self.end_mill(m, c.ctrl) }
            // --- staples (what one effect puts into a graveyard the next one may take out)
            if self.any.exhumes { self.watch_piles() }
            if self.any.varies { self.now = before }
            self.src_of = was;
            self.refresh();
            if std::mem::take(&mut self.pl[c.ctrl as usize].no_target) { return }
        }
    }
    fn apply(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        // --- staples
        if !self.minted.is_empty() { self.minted.clear() }
        // --- named5
        if self.named.fifth.twinning.is_some() && !self.named.fifth.twinning_now { self.named.fifth.twinning = None }
        if self.any.seeks && self.searches_now(fx, c) { return }
        if self.any.aims || self.any.ivy {
            self.crimes(fx, me);
            // --- named5
            if self.any.named && c.src.id != 0 && matches!(fx, Fx::HitPlayer { .. } | Fx::DrainOne { .. }) && !self.opps(me).is_empty() { self.mischief(me) }
            if self.at_lone(fx, c) { return }
            if self.each_of_pile(fx, c) { return }
        }
        if self.depth == 0 && matches!(fx, Fx::Damage { to: Sel::Each(_), .. } | Fx::Remove { how: How::Destroy | How::Exile, to: Sel::Each(_) }) { self.exchanged(fx, c) }
        if self.depth == 0 && Self::raises(fx) { self.grave_window(fx, c) }
        if self.depth == 0 && matches!(fx, Fx::Damage { to: Sel::Each(_), .. } | Fx::Pump { to: Sel::Each(_), .. } | Fx::Counters { to: Sel::Each(_), .. } | Fx::Sacrifice { who: Sel::Players | Sel::Opps, .. }) { self.sweep_answers(fx, c) }
        self.by_spell = c.src.id == 0;
        self.by_colors = c.src.colors;
        if let Some(h) = &mut self.human { h.by = Some((c.src.card, me)) }
        match fx {
            Fx::Damage { n, to, by_it } => {
                let n = self.num(n, c);
                let from = if *by_it { self.idx(c.it.id).map_or(c.it, |i| self.view(i)) } else { c.src };
                match to {
                    Sel::Opps | Sel::Players | Sel::You | Sel::ThatPlayer | Sel::OtherOpps | Sel::ItsController | Sel::Marked | Sel::Assailant => {
                        for q in self.players(to, c) { self.dmg_player(q, n, &from, false) }
                    }
                    Sel::Each(f) => {
                        let ids = self.each(f, c);
                        if self.seated() {
                            let dies: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].types & CREATURE != 0 && (self.bf[i].dmg + n >= self.bf[i].t || from.kw & DEATHTOUCH != 0))).collect();
                            self.hurt = if from.kw & DEATHTOUCH != 0 { 999 } else { n };
                            self.human_wipe(me, &dies, Some(How::Destroy), &|g| for &x in &ids { if let Some(i) = g.idx(x) { g.dmg_perm(i, n, &from) } });
                            self.hurt = 0;
                        }
                        if self.any.voltron { self.brace(&ids, n, Some(How::Destroy)) }
                        if self.depth == 0 && n > 0 { self.sweep_rescue(&ids, How::Destroy, n, &from) }
                        for id in ids { if let Some(i) = self.idx(id) { self.dmg_perm(i, n, &from) } }
                    }
                    Sel::RandomOpp => {
                        let o = self.opps(me);
                        if o.is_empty() { return }
                        let q = o[self.rng.below(o.len())];
                        say!(self, "    {n} damage to {}", self.name(q));
                        self.dmg_player(q, n, &from, false)
                    }
                    // (known already: nothing is aimed at)
                    Sel::It | Sel::Src | Sel::Bearer | Sel::Blocker => for id in self.sel_perms(None, to, c) { if let Some(i) = self.idx(id) { self.dmg_perm(i, n, &from) } },
                    _ => match self.aim_damage(to, n, from.kw & DEATHTOUCH != 0, c) {
                        Some(crate::pilot::Target::Player(q)) => {
                            say!(self, "    {n} damage to {}", self.name(q));
                            c.used.push(PLAYER | q as u32);
                            if q != me { self.crime(me) }
                            // --- named5
                            if self.any.named && c.src.id != 0 { self.mischief(me) }
                            self.dmg_player(q, n, &from, false)
                        }
                        Some(crate::pilot::Target::Perm(i)) => {
                            say!(self, "    {n} damage to {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                            c.used.push(self.bf[i].id);
                            c.it = self.view(i);
                            let (id, q) = (self.bf[i].id, self.bf[i].ctrl);
                            if self.seated() {
                                self.force = None;
                                let lethal = self.bf[i].types & CREATURE == 0 || self.bf[i].dmg + n >= self.bf[i].t || from.kw & DEATHTOUCH != 0;
                                if q != me && self.is_human(q) {
                                    (self.doom, self.hurt) = (Some(How::Destroy), if from.kw & DEATHTOUCH != 0 { 999 } else { n });
                                    if lethal { self.human_rescue(q, &[id], Some(&|g: &mut Game| if let Some(i) = g.idx(id) { g.dmg_perm(i, n, &from) })) } else { self.heed(&[id]) }
                                    (self.doom, self.hurt) = (None, 0);
                                }
                            }
                            let Some(i) = self.idx(id) else { return };
                            if q != me && !self.is_human(q) && self.bf[i].types & CREATURE != 0 && self.bf[i].dmg + n >= self.bf[i].t { self.respond_sac(q, &[id], &|g| if let Some(i) = g.idx(id) { g.go(i, How::Destroy) }); self.save(q, id) }
                            if let Some(i) = self.idx(id).and_then(|i| { (self.doom, self.hurt) = (Some(How::Destroy), if from.kw & DEATHTOUCH != 0 { 999 } else { n }); self.aim_sel = Some(to); let k = self.targeted(i, me); self.aim_sel = None; (self.doom, self.hurt) = (None, 0); k }) { self.dmg_perm(i, n, &from) }
                        }
                        None => if n > 0 && self.spares_own(to, c) { self.pl[me as usize].no_target = true },
                    },
                }
            }
            Fx::Remove { how, to } => {
                // --- xyris and ivy (a trigger that has to have a target takes an indestructible one, and the rest of it happens)
                if self.any.ivy && *how == How::Destroy && c.src.id != 0 && matches!(to, Sel::Target(_)) && !self.is_human(me) && self.force.is_none() {
                    if let Some(i) = self.only_solid(to, c) {
                        say!(self, "    {} ({}) is indestructible", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                        c.it = self.view(i);
                        c.used.push(c.it.id);
                        return;
                    }
                }
                let ids: Vec<u32> = match to {
                    Sel::Src => vec![c.src.id],
                    Sel::It => vec![c.it.id],
                    Sel::Each(f) => self.each(f, c),
                    Sel::Blocker => self.sel_perms(None, to, c),
                    _ => self.aim_removal(to, *how, c).map(|i| self.bf[i].id).into_iter().collect(),
                };
                if ids.is_empty() && matches!(to, Sel::Target(_) | Sel::Defending(_)) {
                    c.used.push(MISSED);
                    // (its own are left, and it won't aim at those: nothing else of this happens either)
                    if self.spares_own(to, c) { self.pl[me as usize].no_target = true; return }
                }
                if self.depth == 0 && *how == How::Exile && matches!(to, Sel::Each(_)) { self.sweep_rescue(&ids, *how, 0, &c.src) }
                // a sweeper: everyone may save their best creature
                if (self.any.birds || self.any.staples) && self.depth == 0 && matches!(to, Sel::Each(_)) {
                    for q in self.opps(me) {
                        if !ids.iter().any(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q)) { continue }
                        self.perch_answer(q, &|g| for &x in &ids { if let Some(i) = g.idx(x) { if !(*how == How::Destroy && g.bf[i].kw & INDESTRUCTIBLE != 0) { g.go(i, *how) } } });
                    }
                }
                if matches!(to, Sel::Each(_)) && *how == How::Destroy && self.depth == 0 {
                    self.sweeping = true;
                    for q in 0..self.pl.len() as u8 {
                        // (a person's window is the one below)
                        if self.is_human(q) { continue }
                        self.step_aside(q, &ids);
                        let best = ids.iter().filter_map(|&x| self.idx(x)).filter(|&i| self.bf[i].ctrl == q).max_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b)));
                        if let Some(i) = best { let id = self.bf[i].id; (self.doom, self.sweep) = (Some(*how), true); self.respond_protect(id); (self.doom, self.sweep) = (None, false); self.save(q, id) }
                    }
                    self.sweeping = false;
                }
                if let (Sel::Each(f), 0) = (to, self.depth) {
                    for q in 0..self.pl.len() as u8 {
                        let mine: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).map_or(false, |i| self.bf[i].ctrl == q)).collect();
                        if mine.is_empty() || q == me && self.is_human(q) { continue }
                        let (ctrl, src, that) = (c.ctrl, c.src, c.that);
                        let person = self.is_human(q);
                        if person { (self.doom, self.sweep) = (Some(*how), true) }
                        self.respond_sac(q, &mine, &|g| {
                            let c = Ctx { ctrl, src, it: src, that, x: 0, n: 0, used: vec![], counting: false };
                            for id in g.each(f, &c) {
                                if let Some(i) = g.idx(id) { if !(*how == How::Destroy && g.bf[i].kw & INDESTRUCTIBLE != 0) { g.go(i, *how) } }
                            }
                        });
                        if person { (self.doom, self.sweep) = (None, false) }
                    }
                }
                if matches!(to, Sel::Each(_)) && matches!(how, How::Destroy | How::Exile | How::Sacrifice | How::Bounce) {
                    c.used.extend(&ids);
                    if let Some(i) = ids.last().and_then(|&x| self.idx(x)) { c.it = self.view(i) }
                    self.leave_together(&ids, *how);
                    return;
                }
                for id in ids {
                    let Some(mut i) = self.idx(id) else { continue };
                    c.it = self.view(i);
                    c.used.push(id);
                    if matches!(to, Sel::Target(_) | Sel::Defending(_)) {
                        let q = self.bf[i].ctrl;
                        if self.seated() { (self.force, self.doom) = (None, Some(*how)) }
                        if q != me { self.respond_sac(q, &[id], &|g| if let Some(i) = g.idx(id) { g.go(i, *how) }) }
                        self.doom = None;
                        if q != me && *how == How::Destroy { self.save(q, id) }
                        let Some(j) = self.idx(id) else { self.pl[me as usize].no_target = true; continue };
                        i = j;
                        self.doom = Some(*how);
                        self.aim_sel = Some(to);
                        let still = self.targeted(i, me);
                        self.aim_sel = None;
                        self.doom = None;
                        match still { Some(k) => { i = k; if self.any.takes_aim { c.it = self.view(i) } } None => { self.pl[me as usize].no_target = true; continue } }
                    }
                    if *how == How::Destroy && (self.bf[i].kw & INDESTRUCTIBLE != 0 || self.any.wear && self.umbra_saves(i) || self.any.alena && self.shield_saves(i) || self.regenerates(i)) { continue }
                    let (card, owner) = (self.bf[i].real(), self.bf[i].owner);
                    say!(self, "    {}", self.goes(card, owner, *how, Some(c.src.card)));
                    if *how == How::ExileUntil {
                        let com = self.is_commander(&self.bf[i]);
                        if let Some(k) = self.idx(c.src.id) {
                            if !self.bf[i].pile.is_empty() { let v: Vec<CardId> = self.bf[i].cards().into_iter().filter(|&c| !self.deck(owner).leads(c)).collect(); for c in v { self.bf[k].exiled.push((c, owner)) } } else
                            if self.view(i).real != NO_CARD && !com && !self.uproots(&self.bf[i], card) { self.bf[k].exiled.push((card, owner)) }
                        }
                    }
                    if let (Some((_, v)), Sel::Defending(_)) = (self.held.as_mut().filter(|h| h.0 == c.src.id), to) { v.push(id); continue }
                    self.leave(i, *how);
                    if *how == How::Warp {
                        if let Some(top) = self.pop_top(owner) {
                            if self.def(top).types & PERMANENT != 0 {
                                say!(self, "    {} gets {}", self.name(owner), self.def(top).name);
                                self.place = Some(Place::Library);
                                self.enter(top, owner, owner, 0, false, false, None);
                            } else {
                                self.pl[owner as usize].library.push(top);
                            }
                        }
                    }
                }
            }
            Fx::Draw { n, who } => {
                let n = self.num(n, c);
                for q in self.aim_players("Which opponent draws?", who, c) { self.draw(q, n) }
            }
            Fx::Rummage { discard, draw } => {
                let title = self.titled(me, || if *discard == 1 { format!("Discard a card to draw {draw}?") } else { format!("Discard up to {discard} cards to draw {draw}?") });
                let k = self.may_discard(me, &title, Some(c.src.card), *discard as usize, *draw);
                if k > 0 { self.draw(me, *draw) }
            }
            Fx::Wheel => {
                let n = self.pl[me as usize].hand.len();
                let k = self.may_discard(me, "Discard any number of cards, then draw as many", Some(c.src.card), n, 1);
                self.draw(me, k);
            }
            Fx::Token { name, n, tapped, who, mark } => {
                let n = self.num(n, c);
                let card = self.db.index[name];
                let title = self.titled(me, || format!("Which opponent gets the {}?", name.split(' ').next().unwrap()));
                for q in self.aim_players(&title, who, c) {
                    if n > 0 { say!(self, "    {} makes {n} {name}", self.name(q)) }
                    // 150 permanents are as good as more, and doubling every turn (Utvara Hellkite against a player who can't
                    // lose) would never end
                    let room = 150 - self.bf.iter().filter(|m| m.ctrl == q).count() as i32;
                    self.as_one(|g| for _ in 0..n.min(room) { let id = g.enter(card, q, q, 0, *tapped, false, None); if *mark { if let Some(i) = g.idx(id) { c.it = g.view(i) } } })
                }
            }
            Fx::Counters { n, to } => {
                let n = self.num(n, c);
                for id in self.aim_perms((n < 0).then_some(-n), if n < 0 { "Put -1/-1 counters on which #?" } else { "Put +1/+1 counters on which #?" }, to, c) {
                    if let Some(i) = self.idx(id) { if n < 0 { self.put_minus(i, -n, me) } else { self.add_counters(i, n) } }
                }
            }
            Fx::Charge { n } => {
                let n = self.num(n, c);
                if let Some(i) = self.idx(c.src.id) { self.add_charge(i, n) }
            }
            Fx::Pump { p, t, kw, to, brief } => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                let title = self.titled(me, || if p == 0 && t == 0 { "Which # gets the ability until end of turn?".into() } else { format!("Which # gets {p:+}/{t:+}?") });
                let ids = self.aim_perms((t < 0 || p < 0).then_some(-t), &title, to, c);
                if t < 0 && matches!(to, Sel::Each(_)) && self.seated() {
                    let dies: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].types & CREATURE != 0 && self.bf[i].t + t <= self.bf[i].dmg)).collect();
                    self.hurt = -t;
                    self.human_wipe(me, &dies, None, &|g| for &x in &ids { if let Some(i) = g.idx(x) { g.bf[i].tp += p; g.bf[i].tt += t } });
                    self.hurt = 0;
                }
                if self.any.voltron && matches!(to, Sel::Each(_)) { self.brace(&ids, -t, None) }
                // (one target that dies of it: used first, like what is destroyed)
                if let (true, 0, Sel::Target(_) | Sel::Defending(_), [id]) = (t < 0, self.depth, to, &ids[..]) {
                    let id = *id;
                    if let Some(q) = self.idx(id).filter(|&i| self.bf[i].types & CREATURE != 0 && self.bf[i].t + t <= self.bf[i].dmg).map(|i| self.bf[i].ctrl).filter(|&q| q != me) {
                        self.respond_sac(q, &[id], &|g| if let Some(i) = g.idx(id) { g.bf[i].tp += p; g.bf[i].tt += t; g.refresh() });
                    }
                }
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        self.bf[i].tp += p;
                        self.bf[i].tt += t;
                        self.bf[i].lend(kw.0, *brief);
                    }
                }
            }
            Fx::Become { pt, sub, kw } => if let Some(i) = self.idx(c.src.id) {
                self.bf[i].tbase = pt.or(self.bf[i].tbase);
                self.bf[i].tsub |= self.db.sub_bit(sub);
                self.bf[i].tkw |= kw.0;
            },
            Fx::Life { n, who } => {
                let n = self.num(n, c);
                for q in self.players(who, c) { self.gain(q, n) }
            }
            Fx::Impulse { n, until, burn, free, spells } => {
                let n = self.num(n, c);
                // "until your next turn's end" = this player's next turn in the rotation
                let until = self.turn + match until {
                    Until::Eot => 0,
                    Until::MyEnd if self.active == me => 0,
                    // turns until mine: the living players from here to me
                    Until::MyEnd => {
                        let n = self.pl.len() as u8;
                        (1..n).map(|k| (self.active + k) % n).take_while(|&q| q != me).filter(|&q| self.pl[q as usize].alive).count() as u32 + 1
                    }
                    Until::NextTurn => self.pl.iter().filter(|p| p.alive).count() as u32,
                };
                for _ in 0..n {
                    let Some(card) = self.pop_top(me) else { break };
                    if *spells && self.def(card).types & LAND != 0 {
                        self.pl[me as usize].gone.push(card);
                        continue;
                    }
                    say!(self, "    exiles {} (playable)", self.def(card).name);
                    self.pl[me as usize].exile.push(Playable { card, until, burn: *burn, free: *free, owner: me, any: false, by: 0 });
                }
                // --- sephiroth
                if n > 0 { self.hoarded(me) }
            }
            Fx::ExtraCombat => {
                say!(self, "    an additional combat phase");
                for m in &mut self.bf { if m.attacking.is_some() { m.wake() } }
                self.extra_combat += 1;
            }
            Fx::Dig { n, f, to } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let best = |g: &Game| (0..seen.len()).filter(|&k| g.fits(f, &g.card_view(seen[k], me), me, 0))
                    .max_by_key(|&k| g.def(seen[k]).mv);
                let title = if *to == To::Battlefield { "Put which of these cards onto the battlefield?" } else { "Take which of these cards?" };
                // --- sets ("put a land card from among them into your hand": not "you may")
                let may = self.is_human(me) && (self.optional(c, "put") || self.optional(c, "reveal"));
                if let Some(k) = self.choose_seen(me, title, Some(c.src.card), may, &seen, |g, k| g.fits(f, &g.card_view(k, me), me, 0), best) {
                    let card = seen.remove(k);
                    say!(self, "    finds {}", self.def(card).name);
                    if *to == To::Battlefield { self.place = Some(Place::Library); self.enter(card, me, me, 0, false, false, None); } else { self.pl[me as usize].hand.push(card) }
                }
                self.to_bottom(me, seen);
            }
            Fx::Regrow { f, to, n, counters } => {
                let may = self.is_human(me) && self.optional(c, "return");
                for _ in 0..self.num(n, c) {
                    let gy = self.pl[me as usize].gy.clone();
                    // "other": not the source's own card, which may be there already
                    let other = f.0.iter().any(|f| f.other);
                    let own = other && self.lies_alone(&c.src, me);
                    let ok = |g: &Game, k: CardId| !(own && k == c.src.real) && g.fits(f, &g.card_view(k, me), me, u32::MAX);
                    let title = if *to == To::Battlefield { "Return which card to the battlefield?" } else { "Return which card to your hand?" };
                    let best = self.choose_seen(me, title, Some(c.src.card), may, &gy, ok, |g| (0..gy.len()).filter(|&k| ok(g, gy[k])).max_by_key(|&k| g.def(gy[k]).mv));
                    let Some(k) = best else { break };
                    let card = self.pl[me as usize].gy.remove(k);
                    c.it = self.card_view(card, me);
                    if *to == To::Battlefield {
                        say!(self, "    returns {} to the battlefield", self.def(card).name);
                        self.place = Some(Place::Graveyard);
                        let id = self.enter(card, me, me, 0, false, false, None);
                        if let Some(i) = self.idx(id) {
                            c.it = self.view(i);
                            if *counters > 0 { self.add_counters(i, *counters) }
                        }
                    } else {
                        say!(self, "    returns {} to hand", self.def(card).name);
                        self.pl[me as usize].hand.push(card);
                    }
                }
            }
            // (from its owner's graveyard to its owner, if somebody else had it as it died)
            Fx::RegrowSelf { to, counters } => if let Some((o, k)) = self.pl[c.src.owner as usize].gy.iter().position(|&x| x == c.src.real).map(|k| (c.src.owner, k)) {
                self.pl[o as usize].gy.remove(k);
                if *to == To::Battlefield {
                    self.place = Some(Place::Graveyard);
                    let q = if o != me && self.def(c.src.card).text.contains("under your control") { me } else { o };
                    let id = self.enter(c.src.real, o, q, 0, false, false, None);
                    if let (true, Some(i)) = (*counters != 0, self.idx(id)) { self.add_counters(i, *counters) }
                    // --- moves (what follows is about the new object)
                    if let Some(i) = self.idx(id) { c.src = self.view(i) }
                } else {
                    self.pl[o as usize].hand.push(c.src.real);
                }
            },
            Fx::Monarch => self.set_monarch(me),
            Fx::FreeCast { max, discover } => {
                let mut rest = vec![];
                while let Some(card) = self.pop_top(me) {
                    let d = self.def(card);
                    if d.types & LAND != 0 || (*discover && d.mv > *max) {
                        rest.push(card);
                        continue;
                    }
                    if d.mv <= *max && !self.ways(me, card).is_empty() && self.may_free(me, card) {
                        self.resolve_spell(me, card, 0, false);
                    } else {
                        say!(self, "    {} to hand", d.name);
                        self.pl[me as usize].hand.push(card);
                    }
                    if *discover {
                        for _ in 0..(*max - d.mv).max(0) { self.enter(self.db.treasure, me, me, 0, true, false, None); }
                    }
                    break;
                }
                // Breaching Dragonstorm leaves the skipped cards in exile, discover puts them on the bottom
                if *discover { self.to_bottom(me, rest) }
            }
            Fx::AddMana { n, c: col, spells, stays } => {
                let n = self.num(n, c);
                self.add_mana(me, n, *col, *spells, *stays);
            }
            Fx::CheatAttacking { f } => {
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let best = |g: &Game| {
                    let h = &g.pl[me as usize].hand;
                    (0..h.len()).filter(|&k| ok(g, h[k]) && g.def(h[k]).cost.x == 0).max_by_key(|&k| g.def(h[k]).mv)
                };
                if let Some(k) = self.choose_hand(me, "Put which card onto the battlefield attacking?", Some(c.src.card), true, ok, best) {
                    let card = self.pl[me as usize].hand.remove(k);
                    say!(self, "    puts {} onto the battlefield attacking", self.def(card).name);
                    self.enter(card, me, me, 0, true, false, Some(c.that));
                }
            }
            Fx::Hideaway { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let best = |g: &Game| (0..seen.len()).max_by_key(|&k| if g.def(seen[k]).cost.x > 0 { 0 } else { g.def(seen[k]).mv });
                if let Some(k) = self.choose_seen(me, "Hide which of these cards?", Some(c.src.card), false, &seen, |_, _| true, best) {
                    let card = seen.remove(k);
                    if let Some(i) = self.idx(c.src.id) { (self.bf[i].hidden, self.bf[i].hid_of) = (Some(card), me) }
                    // --- sephiroth
                    self.hoarded(me);
                }
                self.to_bottom(me, seen);
            }
            Fx::PlayHidden if self.idx(c.src.id).and_then(|i| self.bf[i].hidden).map_or(false, |k| self.def(k).types & LAND != 0)
                && (self.active != me || self.pl[me as usize].land_drops < 1) => {}
            Fx::PlayHidden => if let Some(card) = self.idx(c.src.id).and_then(|i| self.bf[i].hidden.take()) {
                if self.def(card).types & LAND != 0 {
                    self.pl[me as usize].land_drops -= 1;
                    self.enter(card, me, me, 0, false, false, None);
                } else { self.resolve_spell(me, card, 0, false) }
            },
            Fx::Ignite => {
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                if let Some(i) = self.choose_perm(me, "Which creature deals damage equal to its power to all others?", Some(c.src.card), false, mine, |g| mine(g).into_iter().max_by_key(|&i| g.bf[i].p)) {
                    let v = self.view(i);
                    for j in 0..self.bf.len() {
                        if j != i && self.bf[j].types & CREATURE != 0 { self.dmg_perm(j, v.p, &v) }
                    }
                    for q in self.opps(me) { self.dmg_player(q, v.p, &v, false) }
                }
            }
            Fx::PayRedDamage => {
                let mut n = 0;
                while self.can_pay(me, &Cost { c: [0, 0, 0, n + 1, 0], g: 0, ..Cost::default() }, None, 0) && n < 60 { n += 1 }
                let of: Vec<i32> = (0..=n as i32).collect();
                let n = self.choose_number(me, "Pay how much red mana for that much damage?", Some(c.src.card), &of, |_| n as usize) as u8;
                if n > 0 && self.pick_damage_target(&Sel::AnyTarget, n as i32, false, c).is_some() {
                    self.pay(me, &Cost { c: [0, 0, 0, n, 0], g: 0, ..Cost::default() }, None, 0);
                    match self.aim_damage(&Sel::AnyTarget, n as i32, false, c).unwrap() {
                        crate::pilot::Target::Player(q) => self.dmg_player(q, n as i32, &c.src, false),
                        crate::pilot::Target::Perm(i) => self.dmg_perm(i, n as i32, &c.src),
                    }
                }
            }
            Fx::Choose { of, fresh } => {
                let used = if *fresh { self.idx(c.src.id).map_or(0, |i| self.bf[i].used >> 16) } else { 0 };
                let used = used | self.dead_modes(me, of, c);
                let Some(k) = (if self.in_loop { of.iter().position(|m| matches!(m.first(), Some(Fx::Recover { .. } | Fx::UntapAll { .. }))) } else { None }).or_else(|| self.sweeps(of, c)).or_else(|| self.choose_mode(me, c.src.card, of, used, |g| g.pick_mode(of, used, c))) else { return };
                if let (true, Some(i)) = (*fresh, self.idx(c.src.id)) { self.bf[i].used |= 1 << (16 + k) }
                self.run(&of[k], c);
            }
            // only in the counter window (cast); "that player" for the rest of it is whose spell it was
            Fx::Counter { .. } => { self.struck = true; if let Some(s) = self.stack.last() { c.that = s.ctrl } }
            Fx::LoseLife { n, who } => {
                let n = self.num(n, c);
                for q in self.aim_players("Which opponent loses life?", who, c) { self.lose_life(q, n) }
            }
            Fx::Discard { n, who } => {
                let n = self.num(n, c);
                let all = self.players(who, c);
                self.discard_all(&all, n.max(0) as usize);
            }
            Fx::Sacrifice { n, f, who } => {
                let n = self.num(n, c);
                c.n = 0;
                // everybody chooses in turn order, then all of it goes at once (101.4)
                let mut gone: Vec<u32> = vec![];
                for q in self.by_turn(self.players(who, c)) {
                    if self.is_human(q) {
                        let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.sacrificable(i) && g.fits_at(f, i, me, c.src.id)).map(|i| g.bf[i].id).collect::<Vec<_>>();
                        let n = (n.max(0) as usize).min(ok(self).len());
                        let v = self.choose_perms(q, "Sacrifice which #?", Some(c.src.card), ok, n, n, |g| { let mut v = ok(g); v.sort_by(|&a, &b| { let v = |x: u32| { let i = g.idx(x).unwrap(); g.perm_value(i) + g.kin_loss(i) }; v(a).total_cmp(&v(b)) }); v.truncate(n); v });
                        for id in v {
                            let Some(i) = self.idx(id) else { continue };
                            say!(self, "    {} sacrifices {}", self.name(q), self.def(self.bf[i].card).name);
                            gone.push(id);
                        }
                        continue;
                    }
                    let mut own: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.sacrificable(i) && self.fits_at(f, i, c.ctrl, c.src.id))
                        .map(|i| (self.perm_value(i) + self.kin_loss(i), self.bf[i].id)).collect();
                    self.loans_first(q, &mut own);
                    own.sort_by(|a, b| a.0.total_cmp(&b.0));
                    for (_, id) in own.into_iter().take(n.max(0) as usize) {
                        let Some(i) = self.idx(id) else { continue };
                        say!(self, "    {} sacrifices {}", self.name(q), self.def(self.bf[i].card).name);
                        gone.push(id);
                    }
                }
                c.n = gone.len() as i32; // Num "amount" afterwards
                self.go_together(&gone, How::Sacrifice, true);
            }
            Fx::Mill { n, who } => {
                let n = self.num(n, c);
                c.n = 0;
                for q in self.players(who, c) {
                    // --- named
                    let n = if n > 0 && self.any.named { n * self.mills_times(q) + self.mills_more(q) } else { n };
                    for _ in 0..n {
                        if let Some(k) = self.pop_top(q) {
                            c.n += self.def(k).mv; // Num "amount" afterwards: their total mana value
                            self.to_gy(q, k)
                        }
                    }
                }
            }
            Fx::ExileGraveyard => {
                let of = self.open_players(me, true);
                if let Some(q) = self.choose_player(me, "Exile whose graveyard?", Some(c.src.card), &of, |g| g.prey.or_else(|| g.grave_prey(me).map(|x| x.1)).filter(|q| of.contains(q))) { self.exile_graveyard(q) }
            }
            Fx::Tap { to } => for id in self.aim_perms(Some(0), "Tap which #?", to, c) {
                // --- late
                if self.any.tells && self.idx(id).is_some_and(|i| !self.bf[i].tapped) { self.late.tapped.push((id, me)) }
                if let Some(i) = self.idx(id) { self.bf[i].tapped = true }
            },
            Fx::PeekTop { f } => if let Some(card) = self.pop_top(me) {
                if self.fits(f, &self.card_view(card, me), me, 0) {
                    say!(self, "    {} to hand", self.def(card).name);
                    self.pl[me as usize].hand.push(card);
                } else {
                    self.pl[me as usize].library.push(card);
                    self.pl[me as usize].known_top = true;
                }
            },
            Fx::If { c: k, then, other } => {
                let yes = self.cond(k, c);
                self.run(if yes { then } else { other }, c);
            }
            // --- giada
            Fx::Combo { name } => if let Some(k) = self.db.combos.iter().position(|x| x.name == *name) { if self.combo_ready(me, k) { let was = self.runs_itself(me, true); self.start_combo(me, k); self.runs_itself(me, was); } },
            Fx::WinGame if self.cant_win(me) => say!(self, "    {} can't win the game", self.name(me)),
            Fx::WinGame => for q in self.opps(me) { self.pl[q as usize].life = self.pl[q as usize].life.min(0) },
            Fx::EachOpp { fx } => {
                // the targets are chosen first, then all of it goes at once
                let hold = match fx.first() { Some(Fx::Remove { how, to: Sel::Defending(_) }) => Some(*how), _ => None };
                let before = std::mem::replace(&mut self.held, hold.map(|_| (c.src.id, vec![])));
                for q in self.opps(me) {
                    c.that = q;
                    self.run(fx, c);
                }
                let ids = std::mem::replace(&mut self.held, before);
                if let (Some(how), Some((_, ids))) = (hold, ids) { self.go_together(&ids, how, true) }
            },
            Fx::Redirect => {
                if !self.declaring { return }
                let mut opt = vec![(0, 0)];
                for m in &self.bf {
                    if let Some(q) = m.attacking { opt.extend(self.opps(m.ctrl).into_iter().filter(|&o| o != q).map(|o| (m.id, o))) }
                }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(opt[k].0) { g.bf[i].attacking = Some(opt[k].1) };
                let show = |g: &Game, k: usize| if k == 0 { Pick::Text("No change".into()) } else { Pick::Perm(opt[k].0).with(format!("attacks {} instead", g.name(opt[k].1))) };
                let k = self.ask_each(me, "Which attacker attacks another player instead?", Some(c.src.card), opt.len(), show, |g, k| { go(g, k); g.fight_on(None) });
                if let Some(i) = self.idx(opt[k].0) { say!(self, "    {} attacks {} instead", self.def(self.bf[i].card).name, self.name(opt[k].1)) }
                go(self, k);
            }
            // --- named
            Fx::Proliferate if self.any.named && !self.named.again && self.has(me, |r| r.bloom_twice) => {
                let k = self.bf.iter().filter(|m| m.ctrl == me && !m.blank && self.def(m.card).r.bloom_twice).count().min(5);
                self.named.again = true;
                for _ in 0..1 << k { self.apply(fx, c) }
                self.named.again = false;
            }
            Fx::Proliferate => { self.proliferate_minus(me); if self.any.leaders { self.more_rads(me) } for i in 0..self.bf.len() {
                if i == 0 && self.pl[me as usize].energy > 0 { self.gain_energy(me, 1) }
                // --- blocks
                if i == 0 && self.pl[me as usize].experience > 0 { self.pl[me as usize].experience += self.swells(me, me, 1) }
                if self.bf[i].stun > 0 && self.bf[i].ctrl != me { self.bf[i].stun += 1 }
                if self.bf[i].ctrl != me { continue }
                if self.bf[i].counters > 0 && !self.undying(i) { self.add_counters(i, 1) }
                if self.bf[i].charge > 0 && self.def(self.bf[i].card).r.chapters.is_empty() { self.add_charge(i, 1) }
            } self.proliferate_marks(me); /* late */ self.tell_of(Ev::Spread, me, 0) },
            Fx::Surveil { n } if self.is_human(me) => {
                // --- named5
                let n = &(*n + self.surveils_more(me));
                let seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let (go, stay) = self.sift(me, "Put which of the top cards into your graveyard?", Some(c.src.card), seen.clone(), |g| (0..seen.len()).take_while(|&k| !g.wants_on_top(me, seen[k])).collect());
                self.pl[me as usize].library.extend(stay.into_iter().rev());
                for k in go {
                    say!(self, "    puts {} into the graveyard", self.def(k).name);
                    self.to_gy(me, k);
                }
                // --- late
                self.tell_of(Ev::Surveiled, me, *n)
            }
            Fx::Surveil { n } => { let n = &(*n + self.surveils_more(me)); for _ in 0..*n {
                let Some(k) = self.pop_top(me) else { break };
                if self.wants_on_top(me, k) { self.pl[me as usize].library.push(k); break }
                say!(self, "    puts {} into the graveyard", self.def(k).name);
                self.to_gy(me, k);
            } /* late */ self.tell_of(Ev::Surveiled, me, *n) },
            // --- colours
            Fx::Scry { n } => self.scry(me, *n, c.src.card),
            Fx::Search { f, n, to, tapped, alike } => {
                let n = self.num(n, c);
                let f = &*f.at(c.x);
                self.before_search(me);
                let mut kind = 0;
                for k in 0..n {
                    let title = if *to == To::Hand { "Put which card from your library into your hand?" } else { "Put which card from your library onto the battlefield?" };
                    let Some(i) = self.search_pick(me, f, kind, Some(c.src.card), title, matches!(to, To::Battlefield)) else { break };
                    let card = self.pl[me as usize].library.remove(i);
                    if *alike { kind = self.def(card).r.mana.iter().fold(0, |a, m| a | mask_of(&m.c)) }
                    say!(self, "    finds {}", self.def(card).name);
                    match to {
                        To::Hand => self.pl[me as usize].hand.push(card),
                        To::Battlefield => { self.place = Some(Place::Library); let id = self.enter(card, me, me, 0, *tapped, false, None); if let Some(i) = self.idx(id) { c.it = self.view(i) } }
                    }
                    let _ = k;
                }
                let mut l = std::mem::take(&mut self.pl[me as usize].library);
                self.rng.shuffle(&mut l);
                self.pl[me as usize].library = l;
                self.pl[me as usize].plan = None;
                self.pl[me as usize].known_top = false;
                self.pl[me as usize].stacked.clear();
            }
            Fx::ReturnLand => {
                // a tapped one that costs nothing to play again
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & LAND != 0).collect::<Vec<_>>();
                // (Bojuka Bog once more, if that takes a graveyard)
                let bog = !self.is_human(me) && mine(self).into_iter().any(|i| self.is_bog(self.bf[i].card)) && self.bog_worth(me).is_some_and(|v| v > 1.0);
                let land = self.choose_perm(me, "Return which land to your hand?", Some(c.src.card), false, mine, |g| mine(g).into_iter().min_by_key(|&i| {
                    let (m, d) = (&g.bf[i], g.def(g.bf[i].card));
                    (m.id == c.src.id, !m.tapped, !(bog && g.is_bog(m.card)), d.r.tapped, d.r.trig.is_empty(), d.r.mana.iter().map(|a| mask_of(&a.c).count_ones()).max())
                }));
                if let Some(i) = land {
                    // --- sephiroth ("if another Desert was returned this way")
                    c.it = self.view(i);
                    say!(self, "    returns {}", self.def(self.bf[i].card).name);
                    self.leave(i, How::Bounce);
                }
            }
            Fx::CopyToken { of, n, haste, attacking, until, ransom, common } => {
                let n = self.num(n, c);
                let ids: Vec<u32> = match of {
                    Sel::Src => vec![c.src.id],
                    Sel::It => vec![c.it.id],
                    Sel::Each(f) => self.each(f, c),
                    Sel::Target(f) => {
                        let mut all: Vec<(CardId, u32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id) && (self.bf[i].ctrl == me || self.targetable(i, me)))
                            .map(|i| (self.bf[i].card, self.bf[i].id)).collect();
                        let person = self.is_human(me);
                        if !person { all.dedup_by_key(|x| x.0) }
                        all.sort_by(|a, b| { let v = |x: u32| self.idx(x).map_or(0.0, |i| self.perm_value(i)); v(b.1).total_cmp(&v(a.1)) });
                        let most = all.len().min(6);
                        if !person { all.truncate(6) }
                        let to = self.idx(c.src.id).and_then(|i| self.bf[i].attacking);
                        let show = |_: &Game, k: usize| or_none(all.get(k).map(|x| Pick::Perm(x.1)));
                        let best = self.ask_by(me, "Copy which #?", Some(c.src.card), all.len() + *ransom as usize, show, |g| g.try_fight(me, most + (*ransom && most == all.len()) as usize, |g, k| if let Some(x) = all.get(k) {
                            let new = g.next_id;
                            g.copy_token(x.1, me, n, *haste, if *attacking { to } else { None }, *until);
                            if *ransom { for m in g.bf.iter_mut().filter(|m| m.id >= new && m.until.is_some()) { m.ransom = true } }
                        }));
                        all.get(best).map(|x| x.1).into_iter().collect()
                    }
                    _ => vec![],
                };
                let to = self.idx(c.src.id).and_then(|i| self.bf[i].attacking);
                let new = self.next_id;
                // --- xyris and ivy (a kicked Rite of Replication for a dozen Golems; gone by now: as it last was)
                let n = if self.any.ivy { n.min(150 - self.bf.iter().filter(|m| m.ctrl == me).count() as i32).max(0) } else { n };
                // --- sets (what has died is copied as it last was, too)
                let gone = match of { Sel::It => Some(c.it), Sel::Src => Some(c.src), _ => None }.filter(|v| v.id != 0 && self.idx(v.id).is_none());
                if let Some(v) = gone {
                    self.copy_gone(&v, me, n, *until);
                    if *haste { for m in self.bf.iter_mut().filter(|m| m.id >= new && m.copy && m.ctrl == me) { m.sick = false } }
                }
                self.as_one(|g| for id in ids { g.copy_token(id, me, n, *haste, if *attacking { to } else { None }, *until) });
                if *common { for m in self.bf.iter_mut().filter(|m| m.id >= new && m.copy && m.ctrl == me) { m.common = true } }
                if *ransom { for m in self.bf.iter_mut().filter(|m| m.id >= new && m.until.is_some()) { m.ransom = true } }
            }
            // --- sai
            Fx::PutFromHand { f, tapped } => {
                let h = &self.pl[me as usize].hand;
                let mut all: Vec<usize> = (0..h.len()).filter(|&k| self.fits(f, &self.card_view(h[k], me), me, 0)).collect();
                all.sort_by_key(|&k| (-self.def(h[k]).mv, h[k]));
                all.dedup_by_key(|k| h[*k]);
                let may = self.is_human(me) as usize;
                if may == 0 { all.truncate(5) }
                let best = self.ask_each(me, "Put which card from your hand onto the battlefield?", Some(c.src.card), all.len() + may * !all.is_empty() as usize, |g, k| or_none(all.get(k).map(|&k| Pick::Hand(g.pl[me as usize].hand[k]))), |g, k| if let Some(&k) = all.get(k) {
                    let card = g.pl[me as usize].hand.remove(k);
                    g.enter(card, me, me, 0, *tapped, false, None);
                });
                if let Some(&k) = all.get(best) {
                    let card = self.pl[me as usize].hand.remove(k);
                    say!(self, "    puts {} onto the battlefield", self.def(card).name);
                    let id = self.enter(card, me, me, 0, *tapped, false, None);
                    // --- staples (Spelunking: was it a Cave?)
                    if let (true, Some(i)) = (self.any.watches, self.idx(id)) { c.it = self.view(i) }
                }
            }
            Fx::Imprint => if c.it.id != c.src.id && !c.it.commander {
                let d = self.def(c.it.card);
                let pt = if d.r.pt.is_some() { [c.it.p, c.it.t] } else { [d.p, d.t] };
                if let Some(i) = self.idx(c.src.id) { self.bf[i].imprint = Some((pt, d.subs)) }
            },
            Fx::TapAll { f } => {
                // as many as is worth it, the weakest first: they can't block until they untap
                let mut ids: Vec<(i32, u32)> = self.bf.iter().enumerate().filter(|(i, m)| !m.tapped && self.fits(f, &self.view(*i), me, c.src.id)).map(|(_, m)| (m.p, m.id)).collect();
                ids.sort();
                let n = ids.len();
                let tap = |g: &mut Game, k: usize| for x in &ids[..k] {
                    let i = g.idx(x.1).unwrap();
                    g.bf[i].tapped = true;
                };
                let k = self.ask_each(me, "Tap how many of your untapped creatures? (the weakest first)", Some(c.src.card), n + 1, |_, k| Pick::Text((n - k).to_string()), |g, k| {
                    tap(g, n - k);
                    if let Some(i) = g.idx(c.src.id) { g.bf[i].tp += (n - k) as i32 }
                    g.dmg_player(c.that, (n - k) as i32, &c.src, false);
                    g.refresh();
                    g.fight_on(None)
                });
                tap(self, n - k);
                c.x = (n - k) as i32;
            }
            Fx::LivingWeapon { token } => {
                let t = self.enter(self.db.index[token], me, me, 0, false, false, None);
                if let Some(i) = self.idx(c.src.id) { self.bf[i].attached = t }
            }
            Fx::HellkiteBlast => {
                let hit = self.idx(c.src.id).map_or(0, |i| self.bf[i].hit);
                let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| {
                    let v = self.view(i);
                    v.types & LAND == 0 && v.mv == c.x && hit >> v.ctrl & 1 == 1 && v.kw & INDESTRUCTIBLE == 0
                }).map(|i| self.bf[i].id).collect();
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    say!(self, "    destroys {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                    if !(self.any.wear && self.umbra_saves(i) || self.any.alena && self.shield_saves(i)) { self.leave(i, How::Destroy) }
                }
            }
            Fx::DiscardUnless { n, f } => {
                let h = &self.pl[me as usize].hand;
                let mut all: Vec<usize> = (0..h.len()).filter(|&k| self.fits(f, &self.card_view(h[k], me), me, 0)).collect();
                all.sort_by_key(|&k| self.def(h[k]).mv);
                let go = |g: &mut Game, k: usize| if let Some(&k) = all.get(k) {
                    let card = g.pl[me as usize].hand.remove(k);
                    say!(g, "    discards {}", g.def(card).name);
                    g.to_gy(me, card);
                    g.discarded(me, card);
                } else {
                    g.discard(me, *n as usize)
                };
                let show = |g: &Game, k: usize| all.get(k).map_or_else(|| Pick::Text(format!("Discard {n} cards instead")), |&k| Pick::Hand(g.pl[me as usize].hand[k]));
                let k = self.ask_each(me, "Discard which card?", Some(c.src.card), all.len() + 1, show, go);
                go(self, k);
            }
            Fx::ExileGraveyardCard => {
                let best = |g: &Game| g.opps(me).into_iter().flat_map(|q| (0..g.pl[q as usize].gy.len()).map(move |k| (q, k)))
                    .max_by_key(|&(q, k)| { let d = g.def(g.pl[q as usize].gy[k]); (d.gy, d.types & CREATURE != 0 && g.deck(q).recursion > 0.0, d.types & CREATURE != 0, d.mv) });
                if let Some((q, k)) = self.choose_grave(me, "Exile which card from a graveyard?", Some(c.src.card), false, |_, _, _| true, best) { let x = self.pl[q as usize].gy.remove(k); self.pl[q as usize].gone.push(x); self.hoarded(q) }
            }
            Fx::ExileGraveyards => for q in self.open_players(me, false) { self.exile_graveyard(q) },
            // --- gisa
            Fx::ExileFromGraveyard { f } => {
                // the best of an opponent's, else our worst
                let ok = |g: &Game, q: u8, k: CardId| g.fits(f, &g.card_view(k, q), me, 0);
                let best = |g: &Game| {
                    let mut all: Vec<(bool, i32, u8, usize)> = vec![];
                    for q in 0..g.pl.len() as u8 {
                        for (k, &card) in g.pl[q as usize].gy.iter().enumerate() {
                            let mv = g.def(card).mv;
                            if ok(g, q, card) { all.push((q != me, if q != me { mv } else { -mv }, q, k)) }
                        }
                    }
                    all.into_iter().max().map(|x| (x.2, x.3))
                };
                if let Some((q, k)) = self.choose_grave(me, "Exile which card from a graveyard?", Some(c.src.card), false, ok, best) {
                    let card = self.pl[q as usize].gy.remove(k);
                    self.pl[q as usize].gone.push(card);
                    say!(self, "    exiles {} from {}'s graveyard", self.def(card).name, self.name(q));
                    self.hoarded(q);
                } else { self.pl[me as usize].no_target = true }
            }
            Fx::SacrificeAnyDraw { f } => {
                // cheapest first; lands beyond the eighth mana are cheap
                let lands = self.bf.iter().filter(|m| m.ctrl == me && m.types & LAND != 0).count();
                let mut own: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].id != c.src.id && self.sacrificable(i) && f.as_ref().is_none_or(|f| self.fits_at(f, i, me, c.src.id)))
                    .map(|i| (if self.bf[i].types & LAND != 0 && lands > 8 { 0.7 } else { self.perm_value(i) }, self.bf[i].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0));
                let ids: Vec<u32> = own.iter().take(6).map(|x| x.1).collect();
                let go = |g: &mut Game, ids: &[u32]| {
                    let n = ids.len();
                    for &id in ids {
                        let Some(i) = g.idx(id) else { continue };
                        say!(g, "    sacrifices {}", g.def(g.bf[i].card).name);
                        g.leave(i, How::Sacrifice);
                    }
                    g.draw(me, n as i32);
                };
                let best = |g: &Game| {
                    let mut best = 0;
                    if g.depth < 2 {
                        let w = g.weights(me);
                        let mut top = f32::MIN;
                        for n in 0..=ids.len() {
                            let mut g = g.probe();
                            go(&mut g, &ids[..n]);
                            g.settle();
                            let v = g.score(me, &w);
                            if v > top + 0.05 { (top, best) = (v, n) }
                        }
                    }
                    ids[..best].to_vec()
                };
                let v = self.choose_perms(me, "Sacrifice any number of these, and draw as many cards", Some(c.src.card), |_| own.iter().map(|x| x.1).collect(), 0, own.len(), best);
                go(self, &v);
            }
            Fx::SacrificeGreatest => {
                // its controller chooses among ties; what can't be sacrificed stays, and nothing smaller goes for it
                let ties = |g: &Game, q: u8| {
                    let own = || (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0);
                    let most = own().map(|i| g.bf[i].p).max();
                    own().filter(|&i| Some(g.bf[i].p) == most && g.sacrificable(i)).collect::<Vec<_>>()
                };
                let of = |g: &Game, q: u8| ties(g, q).into_iter().max_by(|&a, &b| g.creature_value(b).total_cmp(&g.creature_value(a)));
                let best = |g: &Game| {
                    let w = g.weights(me);
                    g.opps(me).into_iter().filter_map(|q| of(g, q).map(|i| ((w[q as usize] + 0.15) * g.creature_value(i), q))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
                };
                let whom = self.open_players(me, false);
                let q = self.choose_player(me, "Which opponent sacrifices its strongest creature?", Some(c.src.card), &whom, best);
                if let Some(i) = q.and_then(|q| self.choose_perm(q, "Sacrifice which creature?", Some(c.src.card), false, |g| ties(g, q), |g| of(g, q))) {
                    say!(self, "    {} sacrifices {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name);
                    self.leave(i, How::Sacrifice);
                }
            }
            Fx::Drain { n } => {
                let n = self.num(n, c);
                let o = self.opps(me);
                say!(self, "    each opponent loses {n}");
                // --- staples (what they lose, which may be more than n)
                let was: i32 = o.iter().map(|&q| self.pl[q as usize].life).sum();
                for &q in &o { self.lose_life(q, n) }
                let lost = if self.any.bleeds { was - o.iter().map(|&q| self.pl[q as usize].life).sum::<i32>() } else { n * o.len() as i32 };
                self.gain(me, lost);
            }
            Fx::CastFromGraveyard { f } => {
                self.pl[me as usize].gy_open = true;
                let mut all: Vec<(i32, CardId, Action)> = vec![];
                for (k, &card) in self.pl[me as usize].gy.iter().enumerate() {
                    if !self.fits(f, &self.card_view(card, me), me, 0) { continue }
                    for x in [0, 1] {
                        let d = self.def(card);
                        let a = Action::Cast(From::Gy(k), x);
                        if x == 1 && d.r.kicker.is_none() { continue }
                        if self.legal(me, a) { all.push((-d.mv - 6 * x, card, a)) }
                    }
                }
                all.sort_by_key(|a| (a.0, a.1));
                all.dedup_by_key(|a| (a.0, a.1));
                let person = self.is_human(me);
                if !person { all.truncate(5) }
                let show = |_: &Game, k: usize| or_none(all.get(k).map(|a| if matches!(a.2, Action::Cast(_, 1)) { Pick::Card(a.1).with("kicked") } else { Pick::Card(a.1) }));
                let k = self.ask_each(me, "Cast which card from your graveyard?", Some(c.src.card), all.len() + (person && !all.is_empty()) as usize, show, |g, k| if let Some(a) = all.get(k) { g.act(me, a.2) });
                if let Some(a) = all.get(k) { self.act(me, a.2) }
                self.pl[me as usize].gy_open = false;
            }
            Fx::ExileSelfRegrow { f } => {
                let gy = self.pl[me as usize].gy.clone();
                let Some(k) = gy.iter().rposition(|&x| x == c.src.real) else { return };
                let mut rest = gy.clone();
                rest.remove(k);
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let best = |g: &Game| (0..rest.len()).filter(|&j| ok(g, rest[j])).max_by_key(|&j| g.def(rest[j]).mv);
                if let Some(j) = self.choose_seen(me, "Return which card to your hand?", Some(c.src.card), true, &rest, ok, best).map(|j| j + (j >= k) as usize) {
                    let card = gy[j];
                    say!(self, "    exiles itself to return {}", self.def(card).name);
                    let gy = &mut self.pl[me as usize].gy;
                    gy.remove(j.max(k));
                    gy.remove(j.min(k));
                    self.pl[me as usize].hand.push(card);
                }
            }
            Fx::GraveyardToTop { f } => {
                let gy = self.pl[me as usize].gy.clone();
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                // it replaces the next draw: only something castable next turn, and not when lands are needed
                let mana = self.bf.iter().filter(|m| m.ctrl == me && !self.def(m.card).r.mana.is_empty()).count() as i32;
                let held = self.pl[me as usize].hand.iter().any(|&c| self.def(c).types & LAND != 0);
                let best = |g: &Game| (0..gy.len()).filter(|&j| ok(g, gy[j]) && g.def(gy[j]).mv <= mana + held as i32 && (held || mana >= 4))
                    .max_by_key(|&j| g.def(gy[j]).mv);
                if let Some(j) = self.choose_seen(me, "Put which card on top of your library?", Some(c.src.card), true, &gy, ok, best) {
                    let card = self.pl[me as usize].gy.remove(j);
                    say!(self, "    puts {} on top of the library", self.def(card).name);
                    self.pl[me as usize].library.push(card);
                }
            }
            // --- ghalta
            Fx::Bite { excess } => {
                // the best pair, or the best for our creature i
                let best = |g: &Game, with: Option<usize>| {
                    let w = g.weights(me);
                    let mut best: Option<(f32, usize, usize)> = None;
                    for i in 0..g.bf.len() {
                        let a = &g.bf[i];
                        if a.ctrl != me || a.types & CREATURE == 0 || a.p <= 0 || with.is_some_and(|k| k != i) { continue }
                        for j in 0..g.bf.len() {
                            let b = &g.bf[j];
                            if b.ctrl == me || b.types & CREATURE == 0 || !g.targetable(j, me) { continue }
                            let need = if a.kw & DEATHTOUCH != 0 { 1 } else { b.t - b.dmg };
                            let dies = b.kw & INDESTRUCTIBLE == 0 && a.p >= need;
                            let mut v = if dies { (w[b.ctrl as usize] + 0.15) * g.perm_value(j) } else { 0.0 };
                            if *excess && a.kw & TRAMPLE != 0 {
                                let (l, over) = (g.pl[b.ctrl as usize].life, a.p - need);
                                v += if over >= l { 50.0 } else { 0.05 * over.max(0) as f32 };
                            }
                            if best.map_or(true, |x| v > x.0) { best = Some((v, i, j)) }
                        }
                    }
                    best.map(|x| (x.1, x.2))
                };
                let pair = if self.is_human(me) {
                    let own = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    let theirs = |g: &Game| (0..g.bf.len()).filter(|&j| g.bf[j].ctrl != me && g.bf[j].types & CREATURE != 0 && g.targetable(j, me)).collect::<Vec<_>>();
                    if theirs(self).is_empty() { return }
                    self.choose_perm(me, "Which of your creatures deals the damage?", Some(c.src.card), false, own, |g| best(g, None).map(|x| x.0))
                        .and_then(|i| self.choose_perm(me, "Damage which creature?", Some(c.src.card), false, theirs, |g| best(g, Some(i)).map(|x| x.1)).map(|j| (i, j)))
                } else { best(self, None) };
                if let Some((i, j)) = pair {
                    // --- late
                    let j = self.bf[j].id;
                    let i = if self.any.tells || self.any.late { let Some(i) = self.touched(i, me, self.by_spell as i32) else { return }; i } else { i };
                    let Some(j) = self.idx(j) else { return };
                    let a = self.view(i);
                    c.it = self.view(j);
                    say!(self, "    {} deals {} to {} ({})", self.def(a.card).name, a.p, self.def(c.it.card).name, self.name(c.it.ctrl));
                    if let Some(j) = self.targeted(j, me) {
                        let need = if a.kw & DEATHTOUCH != 0 { 1 } else { (self.bf[j].t - self.bf[j].dmg).max(0) };
                        let over = if *excess && a.kw & TRAMPLE != 0 { (a.p - need).max(0) } else { 0 };
                        let q = self.bf[j].ctrl;
                        self.dmg_perm(j, a.p - over, &a);
                        self.dmg_player(q, over, &a, false);
                    }
                }
            }
            Fx::Divide { n, any } => {
                let mut left = self.num(n, c);
                if self.is_human(me) {
                    let plan: Vec<(Option<u32>, u8, i32)> = self.divide(me, left, *any, c).into_iter().map(|(t, n)| match t { crate::pilot::Target::Player(q) => (None, q, n), crate::pilot::Target::Perm(i) => (Some(self.bf[i].id), 0, n) }).collect();
                    for (id, q, n) in plan {
                        let Some(id) = id else { say!(self, "    {n} damage to {}", self.name(q)); self.dmg_player(q, n, &c.src, false); continue };
                        c.used.push(id);
                        if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) {
                            say!(self, "    {n} damage to {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                            self.dmg_perm(i, n, &c.src);
                        }
                    }
                    return;
                }
                let w = self.weights(me);
                // a player who dies from it first
                let open = |g: &Game| g.opps(me).into_iter().filter(|&q| *any && !g.veiled(q)).collect::<Vec<u8>>();
                if let Some(q) = open(self).into_iter().filter(|&q| self.pl[q as usize].life <= left).max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])) {
                    let l = self.pl[q as usize].life;
                    say!(self, "    {l} damage to {}", self.name(q));
                    self.dmg_player(q, l, &c.src, false);
                    left -= l;
                }
                loop {
                    // the most value per point of damage
                    let best = (0..self.bf.len()).filter(|&i| {
                        let m = &self.bf[i];
                        self.unwanted(i, me) && m.types & CREATURE != 0 && self.targetable(i, me) && m.kw & INDESTRUCTIBLE == 0
                            && !c.used.contains(&m.id) && m.t - m.dmg <= left && m.t > m.dmg
                    }).map(|i| (i, self.riddance(i, me, &w) / (self.bf[i].t - self.bf[i].dmg) as f32))
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    let Some((i, _)) = best else { break };
                    c.used.push(self.bf[i].id);
                    let need = self.bf[i].t - self.bf[i].dmg;
                    left -= need;
                    if let Some(i) = self.targeted(i, me) {
                        say!(self, "    {need} damage to {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                        self.dmg_perm(i, need, &c.src);
                    }
                }
                if let Some(q) = open(self).into_iter().filter(|_| left > 0).max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])) {
                    say!(self, "    {left} damage to {}", self.name(q));
                    self.dmg_player(q, left, &c.src, false);
                }
            }
            Fx::Predation { name } => {
                let theirs: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != me && self.bf[i].types & CREATURE != 0).map(|i| self.bf[i].id).collect();
                say!(self, "    {} {name} tokens, each fighting a creature", theirs.len());
                let mine: Vec<u32> = theirs.iter().map(|_| self.enter(self.db.index[name], me, me, 0, false, false, None)).collect();
                self.refresh();
                for (a, b) in mine.into_iter().zip(theirs) {
                    let (Some(i), Some(j)) = (self.idx(a), self.idx(b)) else { continue };
                    let (x, y) = (self.view(i), self.view(j));
                    self.dmg_perm(j, x.p, &x);
                    self.dmg_perm(i, y.p, &y);
                }
            }
            Fx::Double { to } => for id in self.aim_perms(None, "Double the power and toughness of which #?", to, c) {
                if let Some(i) = self.idx(id) {
                    let m = &mut self.bf[i];
                    // (Unnatural Growth and combats without end: doubling stops long before the numbers run out)
                    if m.p < HUGE { m.tp += m.p }
                    if m.t < HUGE { m.tt += m.t }
                }
            },
            Fx::PumpAttacker { f, p, t, kw } => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| {
                    let m = &g.bf[i];
                    (m.ctrl == me || g.is_human(me) && g.targetable(i, me)) && m.types & CREATURE != 0 && m.kw & SHROUD == 0 && g.fits_at(f, i, me, c.src.id)
                }).collect::<Vec<_>>();
                let title = self.titled(me, || if p == 0 && t == 0 { "Which creature gets the ability until end of turn?".into() } else { format!("Which creature gets {p:+}/{t:+}?") });
                let best = self.choose_perm(me, &title, Some(c.src.card), false, mine, |g| mine(g).into_iter().max_by_key(|&i| {
                    let m = &g.bf[i];
                    let can = if kw.0 & HASTE != 0 { m.sick && !m.tapped && m.kw & (HASTE | CANT_ATTACK) == 0 }
                        else { m.attacking.is_some() || g.can_attack(m) };
                    (m.ctrl == me, can, kw.0 == 0 || m.kw & kw.0 != kw.0, m.p)
                }));
                if let Some(i) = best {
                    say!(self, "    on {}", self.def(self.bf[i].card).name);
                    self.bf[i].tp += p;
                    self.bf[i].tt += t;
                    self.bf[i].tkw |= kw.0;
                }
            }
            Fx::GrowByPower => {
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| (g.bf[i].ctrl == me || g.is_human(me) && g.targetable(i, me)) && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                if let Some(i) = self.choose_perm(me, "Put counters equal to its power on which creature?", Some(c.src.card), false, mine, |g| mine(g).into_iter().max_by_key(|&i| (g.bf[i].ctrl == me, g.bf[i].p))) {
                    let n = self.bf[i].p.max(0);
                    say!(self, "    {n} counters on {}", self.def(self.bf[i].card).name);
                    self.add_counters(i, n);
                }
            }
            Fx::Spread { n } => {
                let mut v: Vec<(bool, bool, i32, u32)> = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0).map(|m| {
                    let new = m.counters == 0 && self.def(m.card).r.mana.is_empty();
                    (!(new && !m.tapped && (!m.sick || m.kw & HASTE != 0)), !new, -m.p, m.id)
                }).collect();
                v.sort();
                let v: Vec<u32> = v.into_iter().map(|x| x.3).collect();
                let title = self.titled(me, || format!("Put a +1/+1 counter on each of up to {n} creatures"));
                let all = self.or_all(me, v.clone(), |i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me));
                for x in self.choose_perms(me, &title, Some(c.src.card), |_| all.clone(), 0, *n as usize, |_| v.iter().copied().take(*n as usize).collect()) {
                    let i = self.idx(x).unwrap();
                    say!(self, "    a counter on {}", self.def(self.bf[i].card).name);
                    self.add_counters(i, 1);
                }
            }
            Fx::FreeFromHand { max } => {
                let mut h: Vec<usize> = (0..self.pl[me as usize].hand.len()).filter(|&k| {
                    let d = self.def(self.pl[me as usize].hand[k]);
                    let aura = d.r.equip.as_ref().filter(|q| q.aura.is_some());
                    d.types & LAND == 0 && d.mv <= *max && !d.hold && d.cost.x == 0 && aura.map_or(true, |q| self.pick_aura_target(me, q, 0).is_some())
                }).collect();
                h.sort_by_key(|&k| -self.def(self.pl[me as usize].hand[k]).mv);
                let own = h.iter().map(|&k| self.pl[me as usize].hand[k]).collect::<Vec<_>>();
                let ok = |g: &Game, k: CardId| own.contains(&k) || g.def(k).mv <= *max && g.free_ok(me, k);
                if let Some(k) = self.choose_hand(me, "Cast which card without paying its mana cost?", Some(c.src.card), true, ok, |g| h.into_iter().find(|&k| g.wants_free(me, g.pl[me as usize].hand[k]))) {
                    let card = self.pl[me as usize].hand.remove(k);
                    self.resolve_spell(me, card, 0, false);
                }
            }
            Fx::DigUpTo { n, f, mv } => {
                let mv = self.num(mv, c);
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let ok = |g: &Game, k: CardId| g.def(k).mv <= mv && g.fits(f, &g.card_view(k, me), me, 0);
                if let Some(k) = self.choose_seen(me, "Put which of these cards onto the battlefield?", Some(c.src.card), true, &seen, ok, |g| (0..seen.len()).filter(|&k| ok(g, seen[k])).max_by_key(|&k| g.def(seen[k]).mv)) {
                    let card = seen.remove(k);
                    say!(self, "    puts {} onto the battlefield", self.def(card).name);
                    self.place = Some(Place::Library);
                    self.enter(card, me, me, 0, false, false, None);
                }
                self.to_bottom(me, seen);
            }
            Fx::FetchLand => {
                let mut seen = vec![];
                while let Some(card) = self.pop_top(me) {
                    if self.def(card).types & LAND != 0 {
                        say!(self, "    {} enters tapped", self.def(card).name);
                        self.place = Some(Place::Library);
                        self.enter(card, me, me, 0, true, false, None);
                        break;
                    }
                    seen.push(card);
                }
                self.to_bottom(me, seen);
            }
            Fx::EatCreature => {
                let is = |g: &Game, q: u8| g.pl[q as usize].gy.iter().rposition(|&k| g.def(k).types & CREATURE != 0);
                let best = |g: &Game| g.opps(me).into_iter().filter(|&q| is(g, q).is_some()).max_by_key(|&q| ((100.0 * g.deck(q).recursion) as i32, g.pl[q as usize].gy.len())).or((is(g, me).is_some()).then_some(me)).map(|q| (q, is(g, q).unwrap()));
                if let Some((q, k)) = self.choose_grave(me, "Exile which creature card from a graveyard?", Some(c.src.card), false, |g, _, k| g.def(k).types & CREATURE != 0, best) {
                    let x = self.pl[q as usize].gy.remove(k);
                    self.pl[q as usize].gone.push(x);
                    if let Some(i) = self.idx(c.src.id) { self.add_counters(i, 1) }
                    self.gain(me, 1);
                }
            }
            Fx::ExileAllGraveyards => for q in 0..self.pl.len() as u8 { self.exile_graveyard(q) },
            Fx::Stun => if let Some(i) = self.idx(c.src.id) { self.bf[i].stun += 1 },
            // --- zaffai
            Fx::CopySpell { .. } | Fx::CopyForOthers | Fx::CastTop { .. } | Fx::CastUntil { .. } | Fx::CastEachTop | Fx::CastFromGraves { .. } | Fx::CastCopyRandom { .. }
            | Fx::Surge { .. } | Fx::SacCastHidden | Fx::CastFromHand { .. } | Fx::Suspend { .. } | Fx::Goad | Fx::BasePt { .. } | Fx::GiveAway | Fx::RegrowRandom { .. }
            | Fx::PutBack { .. } | Fx::Arrange { .. } | Fx::Take { .. } | Fx::SplitTop | Fx::DiscardBolt { .. } | Fx::RemoveMany { .. } | Fx::TokenX { .. } | Fx::Loot { .. }
            | Fx::EmblemGraveyard => self.apply_spells(fx, c),
            // --- borg
            Fx::Assimilate { from, f } => match from {
                Origin::Library => {
                    // the deck whose creatures are the biggest
                    let size = |g: &Game, q: u8| {
                        let v: Vec<i32> = g.deck(q).cards.iter().map(|&k| g.def(k)).filter(|d| d.types & CREATURE != 0).map(|d| d.mv).collect();
                        v.iter().sum::<i32>() * 100 / v.len().max(1) as i32
                    };
                    let of = self.open_players(me, false);
                    let q = self.choose_player(me, "Look for a creature in whose library?", Some(c.src.card), &of, |g| of.iter().copied().max_by_key(|&q| (!g.pl[q as usize].library.is_empty(), size(g, q))));
                    if let Some(q) = q {
                        let (card, rest) = self.until_creature(q);
                        self.to_bottom(q, rest);
                        if let Some(k) = card { self.assimilate(k, q, me); }
                    }
                }
                Origin::EachLibrary => {
                    let mut found: Vec<(CardId, u8)> = vec![];
                    let mut rest = vec![];
                    for q in self.opps(me) {
                        let (card, r) = self.until_creature(q);
                        if let Some(k) = card {
                            say!(self, "    {} reveals {}", self.name(q), self.def(k).name);
                            found.push((k, q));
                        }
                        rest.push((q, r));
                    }
                    let k = self.ask_each(me, "Take which of these creatures?", Some(c.src.card), found.len(), |g, k| Pick::Card(found[k].0).with(format!("from {}", g.name(found[k].1))), |g, k| { g.assimilate(found[k].0, found[k].1, me); });
                    for (j, &(card, q)) in found.iter().enumerate() { if j != k { rest.iter_mut().find(|r| r.0 == q).unwrap().1.push(card) } }
                    for (q, r) in rest { self.to_bottom(q, r) }
                    if let Some(&(card, q)) = found.get(k) { self.assimilate(card, q, me); }
                }
                Origin::Fallen => for q in self.opps(me) {
                    let mut all = self.pl[q as usize].fallen.clone();
                    all.retain(|k| self.pl[q as usize].gy.contains(k));
                    all.sort_by_key(|&k| (-self.def(k).mv, k));
                    all.dedup();
                    if !self.is_human(me) { all.truncate(4) }
                    let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                        let q_ = &mut g.pl[q as usize];
                        if let Some(j) = q_.gy.iter().rposition(|&x| x == card) { q_.gy.remove(j); }
                        if let Some(j) = q_.fallen.iter().position(|&x| x == card) { q_.fallen.remove(j); }
                        g.assimilate(card, q, me);
                    };
                    // "up to one": the last option is none
                    let k = if all.is_empty() { 0 } else { self.ask_each(me, "Take which of the creatures that died this turn?", Some(c.src.card), all.len() + 1, |g, k| or_none(all.get(k).map(|&k| Pick::Card(k).with(format!("from {}", g.name(q))))), go) };
                    go(self, k);
                },
                Origin::Exiled => {
                    let Some(i) = self.idx(c.src.id) else { return };
                    let mut all: Vec<(CardId, u8)> = self.bf[i].kept.iter().copied().filter(|k| self.def(k.0).types & CREATURE != 0).collect();
                    all.sort_by_key(|k| (-self.def(k.0).mv, k.0));
                    all.dedup();
                    if !self.is_human(me) { all.truncate(5) }
                    let go = |g: &mut Game, k: usize| {
                        let i = g.idx(c.src.id).unwrap();
                        let j = g.bf[i].kept.iter().position(|x| *x == all[k]).unwrap();
                        g.bf[i].kept.remove(j);
                        g.assimilate(all[k].0, all[k].1, me);
                    };
                    if !all.is_empty() { let k = self.ask_each(me, "Take which of the exiled creatures?", Some(c.src.card), all.len(), |g, k| Pick::Card(all[k].0).with(format!("from {}", g.name(all[k].1))), go); go(self, k) }
                }
                Origin::Battlefield => {
                    let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), me, c.src.id) && self.targetable(i, me) && self.bf[i].tprot & c.src.colors == 0)
                        .map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
                    all.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if !self.is_human(me) { all.truncate(5) }
                    let go = |g: &mut Game, id: u32| if let Some(i) = g.idx(id) {
                        let m = &mut g.bf[i];
                        (m.ctrl, m.sick, m.borg, m.stolen, m.attacking, m.blocking) = (me, true, true, true, None, false);
                        if !m.claims.is_empty() { m.claims.push((me, false)) }
                        say!(g, "    {} assimilates {}", g.name(me), g.def(g.bf[i].card).name);
                        g.refresh();
                        g.add_counters(i, 1);
                        if let Some(s) = g.idx(c.src.id) { g.bf[s].linked = id }
                    };
                    if !all.is_empty() {
                        let id = all[self.ask_each(me, "Take control of which #?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k].1), |g, k| go(g, all[k].1))].1;
                        if self.idx(id).and_then(|i| self.targeted(i, me)).is_some() { go(self, id) }
                    }
                }
            },
            Fx::ReturnAssimilated => if let Some(i) = self.idx(c.src.id).and_then(|i| self.idx(self.bf[i].linked)) {
                let (card, owner, com) = (self.bf[i].card, self.bf[i].owner, self.is_commander(&self.bf[i]));
                let token = self.view(i).token;
                say!(self, "    {} returns to {}", self.def(card).name, self.name(owner));
                self.leave(i, How::Exile);
                if token || !self.pl[owner as usize].alive { return }
                if com { self.call_out(owner, card); }
                self.enter(card, owner, owner, 0, false, false, None);
            },
            Fx::ExileGraveyardWith => {
                let worth = |g: &Game, q: u8| {
                    let mut v: Vec<i32> = g.pl[q as usize].gy.iter().map(|&k| g.def(k)).filter(|d| d.types & CREATURE != 0).map(|d| 2 + d.mv).collect();
                    v.sort_by_key(|x| -x);
                    (v.iter().take(3).sum::<i32>(), g.pl[q as usize].gy.len())
                };
                let of = self.open_players(me, true);
                let q = self.choose_player(me, "Exile whose graveyard?", Some(c.src.card), &of, |g| g.open_players(me, false).into_iter().max_by_key(|&q| worth(g, q)));
                if let (Some(q), Some(i)) = (q, self.idx(c.src.id)) {
                    say!(self, "    exiles {}'s graveyard", self.name(q));
                    let gy = std::mem::take(&mut self.pl[q as usize].gy);
                    self.bf[i].kept.extend(gy.into_iter().map(|k| (k, q)));
                }
            }
            Fx::MillTake { n, f, take, mark } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                // ("put a creature card from among them into your hand" is no offer)
                let may = self.is_human(me) && (self.optional(c, "put") || *take > 1);
                for _ in 0..*take {
                    let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                    let Some(k) = self.choose_seen(me, "Put which of these cards into your hand? (the rest go to the graveyard)", Some(c.src.card), may, &seen, ok, |g| (0..seen.len()).filter(|&k| ok(g, seen[k])).max_by_key(|&k| g.def(seen[k]).mv)) else { break };
                    let card = seen.remove(k);
                    say!(self, "    {} to hand", self.def(card).name);
                    self.pl[me as usize].hand.push(card);
                    if *mark { c.it = self.card_view(card, me) }
                }
                for k in seen { self.to_gy(me, k) }
            }
            Fx::DiscardThen { f, then } => {
                let mut all = self.discard_options(me, f);
                if all.is_empty() { return }
                if self.is_human(me) { all.extend((0..self.pl[me as usize].hand.len()).filter(|k| !all.contains(k)).collect::<Vec<_>>()) }
                let that = c.that;
                let src = c.src;
                let go = |g: &mut Game, k: usize| {
                    let card = g.pl[me as usize].hand.remove(all[k]);
                    say!(g, "    {} discards {}", g.name(me), g.def(card).name);
                    g.to_gy(me, card);
                    g.discarded(me, card);
                    if g.fits(f, &g.card_view(card, me), me, 0) { g.run(then, &mut Ctx { that, ..g.ctx(me, src) }) }
                };
                let k = self.ask_each(me, "Discard which card?", Some(c.src.card), all.len(), |g, k| Pick::Hand(g.pl[me as usize].hand[all[k]]), go);
                go(self, k);
            }
            Fx::ChargeTarget { n } => {
                let n = self.num(n, c);
                let all = self.charge_targets(me);
                let k = self.ask_each(me, "Put charge counters on which #?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k]), |g, k| if let Some(i) = g.idx(all[k]) { g.add_charge(i, n) });
                if let Some(i) = all.get(k).and_then(|&id| self.idx(id)) {
                    self.add_charge(i, n);
                    say!(self, "    charges {} ({} counters)", self.def(self.bf[i].card).name, self.bf[i].charge);
                }
            }
            Fx::Replicate { cost } => {
                let most = (0..20).take_while(|k| { let mut all = *cost; for c in &mut all.c { *c *= *k as u8 } all.g *= *k as u8; self.is_human(me) && self.can_pay(me, &all, None, 0) }).collect::<Vec<i32>>();
                let k = self.choose_number(me, "Replicate how many times?", Some(c.it.card), &most, |g| g.pick_replicas(me, cost, c.it.card, c.n) as usize) as i32;
                self.replicate(me, cost, k, c.it.card, c.n);
            }
            Fx::NextLess { f, n } => self.pl[me as usize].next_less.push((f, n)),
            Fx::BecomeCopy => {
                let mut all: Vec<(f32, CardId, u32)> = vec![];
                for i in 0..self.bf.len() {
                    let m = &self.bf[i];
                    if m.ctrl == me && m.id != c.src.id && m.types & CREATURE != 0 && !all.iter().any(|x| x.1 == m.card) { all.push((-self.creature_value(i), m.card, m.id)) }
                }
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !self.is_human(me) { all.truncate(4) }
                let id = c.src.id;
                let k = self.ask_each(me, "Become a copy of which creature?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k].2), |g, k| {
                    g.become_copy(id, all[k].1);
                    if g.active == me && g.phase == Phase::Main1 { g.attack_now() }
                    g.end_copies();
                });
                if let Some(&(_, card, _)) = all.get(k) {
                    say!(self, "    {} becomes a copy of {}", self.def(c.src.card).name, self.def(card).name);
                    self.become_copy(id, card);
                }
            }
            Fx::Protection { to } => {
                let ids = self.aim_perms(None, "Which # gets protection from a colour?", to, c);
                let go = |g: &mut Game, k: usize| for &id in &ids { if let Some(i) = g.idx(id) { g.bf[i].tprot |= 1 << k } };
                let k = self.ask_by(me, "Protection from which colour?", Some(c.src.card), 5, |_, k| Pick::Text(COLOUR_NAMES[k].into()), |g| if g.declaring { g.try_each(me, 5, |g, k| { go(g, k); g.refresh(); g.fight_on(None) }) } else {
                    // the colour with the most power against us, attackers first
                    let against = |k: usize| g.bf.iter().filter(|m| m.ctrl != me && m.types & CREATURE != 0 && g.def(m.card).colors >> k & 1 == 1)
                        .map(|m| m.p.max(0) * if m.attacking.is_some() { 100 } else { 1 }).sum::<i32>();
                    (0..5).max_by_key(|&k| (against(k), 5 - k)).unwrap()
                });
                say!(self, "    protection from {}", ["white", "blue", "black", "red", "green"][k]);
                go(self, k);
            }
            Fx::Tally { fx, count } => {
                let all = self.each(count, c);
                self.run(fx, c);
                c.n = all.into_iter().filter(|&id| self.idx(id).is_none()).count() as i32;
            }
            Fx::Recall { f } => {
                let gy = &self.pl[me as usize].gy;
                let mut all: Vec<CardId> = gy.iter().copied().filter(|&k| self.fits(f, &self.card_view(k, me), me, 0)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                if !self.is_human(me) { all.truncate(6) }
                let go = |g: &mut Game, k: usize| {
                    let q = &mut g.pl[me as usize];
                    let j = q.gy.iter().rposition(|&x| x == all[k]).unwrap();
                    let card = q.gy.remove(j);
                    q.library.push(card);
                    (q.known_top, q.topped) = (true, true);
                };
                if !all.is_empty() {
                    let k = self.ask_each(me, "Put which card on top of your library?", Some(c.src.card), all.len(), |_, k| Pick::Card(all[k]), go);
                    say!(self, "    puts {} on top of the library", self.def(all[k]).name);
                    go(self, k);
                }
            }
            // --- satya
            Fx::Energy { n } => {
                let n = self.num(n, c);
                self.gain_energy(me, n)
            }
            Fx::PayEnergy { n, then } => {
                let have = self.pl[me as usize].energy;
                let opts: Vec<i32> = match n {
                    Some(n) => {
                        let k = self.num(n, c);
                        if k > have || k <= 0 { return }
                        vec![k, 0]
                    }
                    None => (0..=have.min(30)).rev().filter(|k| *k < 12 || k % 3 == 0 || *k == have).collect(),
                };
                let cx = &*c;
                let more = then.iter().any(|f| matches!(f, Fx::ExtraCombat));
                let k = if more && self.depth == 0 && !self.playout && !self.is_human(me) && self.runs_on(me, opts[0], then, cx) { 0 } else if more && self.chain { 0 } else { self.ask_by(me, "Pay how much energy?", Some(c.src.card), opts.len(), |_, k| Pick::Text(opts[k].to_string()), |g| g.try_fight(me, opts.len(), |g, k| if opts[k] > 0 {
                    let mut c = Game::again(cx);
                    g.spend_energy(me, opts[k]);
                    c.x = opts[k];
                    g.run(then, &mut c);
                })) };
                if let Some(&k) = opts.get(k).filter(|k| **k > 0) {
                    self.spend_energy(me, k);
                    c.x = k;
                    self.run(then, c);
                }
            }
            Fx::Blink => if let Some(i) = self.idx(c.src.id) {
                let (card, owner) = (self.bf[i].real(), self.bf[i].owner);
                let gone = self.def(card).token || self.bf[i].copy || self.bf[i].myriad || self.bf[i].unearthed;
                let boss = self.is_commander(&self.bf[i]);
                say!(self, "    {} is exiled{}", self.def(card).name, if gone { "" } else { " and returns" });
                self.leave(i, How::Exile);
                if boss { self.call_out(owner, card); }
                if !gone { self.enter(card, owner, owner, 0, false, false, None); }
            },
            Fx::CrewSelf => if let Some(i) = self.idx(c.src.id) { self.bf[i].crewed = true },
            Fx::Untap { to } => for id in self.aim_perms(None, "Untap which #?", to, c) {
                if let Some(i) = self.idx(id) { self.bf[i].wake() }
            },
            Fx::SizedToken { name, n, t, count, tapped, attacking } => {
                let n = self.num(n, c);
                // --- sets (several of them, tapped and attacking ones, with another toughness)
                let (t, k) = (t.as_ref().map_or(n, |t| self.num(t, c)), self.num(count, c).min(60));
                let to = if *attacking { self.idx(c.src.id).and_then(|i| self.bf[i].attacking).or(Some(c.that)).filter(|&q| q != me).or_else(|| self.idx(c.it.id).and_then(|i| self.bf[i].attacking)) } else { None };
                for _ in 0..k {
                    say!(self, "    {} makes a {n}/{t} {name}", self.name(me));
                    self.token_pt = Some([n, t]);
                    let id = self.enter(self.db.index[name], me, me, 0, *tapped, false, to);
                    if let Some(i) = self.idx(id) { c.it = self.view(i) }
                }
            }
            Fx::Fabricate { n, to } => {
                let n = self.num(n, c);
                let id = if matches!(to, Sel::It) { c.it.id } else { c.src.id };
                let servo = self.db.index["Servo"];
                let here = self.idx(id).is_some() as usize;
                let go = |g: &mut Game, k: usize| match g.idx(id) {
                    Some(i) if k == 0 && here == 1 => {
                        say!(g, "    {n} +1/+1 on {}", g.def(g.bf[i].card).name);
                        g.add_counters(i, n)
                    }
                    _ => {
                        say!(g, "    {} makes {n} Servo", g.name(me));
                        for _ in 0..n { g.enter(servo, me, me, 0, false, false, None); }
                    }
                };
                let k = self.ask_each(me, "Counters or Servos?", Some(c.src.card), 1 + here, |_, k| Pick::Text(if k == 0 { format!("{n} +1/+1 counters") } else { format!("{n} Servos") }), &go);
                go(self, k);
            }
            Fx::BounceOwn { f } => {
                let mut all: Vec<(CardId, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.fits(f, &self.view(i), me, c.src.id)).map(|i| (self.bf[i].card, self.bf[i].id)).collect();
                all.sort();
                if !self.is_human(me) { all.dedup_by_key(|x| x.0) }
                let go = |g: &mut Game, k: usize| if let Some(i) = all.get(k).and_then(|x| g.idx(x.1)) {
                    say!(g, "    returns {} to hand", g.def(g.bf[i].card).name);
                    g.leave(i, How::Bounce)
                };
                // ("you may return another creature": Temur Sabertooth; the pilot takes the ability only for that)
                let none = self.is_human(me) && self.optional(c, "return");
                let k = self.ask_each(me, "Return which # to your hand?", Some(c.src.card), all.len() + none as usize, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), &go);
                go(self, k);
            }
            Fx::CastFromTop { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let mut all: Vec<CardId> = seen.iter().copied().filter(|&k| self.free_ok(me, k)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                let k = self.ask_each(me, "Cast which of these cards without paying its mana cost?", Some(c.src.card), all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Card(k))), |g, k| if let Some(&card) = all.get(k) { g.resolve_spell(me, card, 0, false) });
                if let Some(&card) = all.get(k) {
                    seen.remove(seen.iter().position(|&x| x == card).unwrap());
                    self.to_bottom(me, seen);
                    self.resolve_spell(me, card, 0, false);
                } else { self.to_bottom(me, seen) }
            }
            Fx::CastForEnergy => {
                let mut card = None;
                while let Some(k) = self.pop_top(me) {
                    say!(self, "    exiles {}", self.def(k).name);
                    if self.def(k).types & LAND == 0 { card = Some(k); break }
                }
                let Some(card) = card.filter(|&k| self.free_ok(me, k) && self.def(k).mv <= self.pl[me as usize].energy) else { return };
                let go = |g: &mut Game, k: usize| if k == 0 {
                    g.spend_energy(me, g.def(card).mv);
                    g.resolve_spell(me, card, 0, false)
                };
                let k = self.ask_each(me, "Pay energy to cast it?", Some(card), 2, |g, k| Pick::Text(if k == 0 { format!("Pay {} energy", g.def(card).mv) } else { "Don't cast it".into() }), &go);
                go(self, k);
            }
            Fx::BecomeCopyOf { f, energy } => {
                if self.pl[me as usize].energy < *energy || self.idx(c.src.id).is_none() { return }
                let mut all: Vec<(CardId, u32)> = (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), me, c.src.id) && self.targetable(i, me)).map(|i| (self.bf[i].card, self.bf[i].id)).collect();
                all.sort();
                if !self.is_human(me) { all.dedup_by_key(|x| x.0) }
                let src = c.src;
                let go = |g: &mut Game, k: usize| if let (true, Some(i), Some(j)) = (k > 0, g.idx(src.id), k.checked_sub(1).and_then(|k| g.idx(all[k].1))) {
                    g.spend_energy(me, *energy);
                    let (card, pt) = (g.bf[j].card, g.bf[j].imprint.filter(|_| g.def(g.bf[j].card).token));
                    say!(g, "    {} becomes a copy of {}", g.def(g.bf[i].card).name, g.def(card).name);
                    let m = &mut g.bf[i];
                    (m.orig, m.also, m.stays) = (Some(m.real()), Some(src.card), true);
                    (m.card, m.imprint) = (card, pt);
                };
                let k = self.ask_each(me, "Become a copy of which #?", Some(c.src.card), all.len() + 1, |_, k| k.checked_sub(1).map_or(Pick::Text("None".into()), |k| Pick::Perm(all[k].1)), &go);
                go(self, k);
            }
            Fx::TokensBecome => {
                let mut all: Vec<(CardId, Option<[i32; 2]>, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.view(i).token).map(|i| (self.bf[i].card, self.bf[i].imprint.map(|x| x.0), self.bf[i].id)).collect();
                all.sort();
                all.dedup_by_key(|x| (x.0, x.1));
                let go = |g: &mut Game, k: usize| if let Some(j) = k.checked_sub(1).and_then(|k| g.idx(all[k].2)) {
                    let (id, card, pt, also) = (g.bf[j].id, g.bf[j].card, g.bf[j].imprint, g.bf[j].also);
                    say!(g, "    {}'s other tokens become copies of {}", g.name(me), g.def(card).name);
                    for i in 0..g.bf.len() {
                        if g.bf[i].ctrl != me || g.bf[i].id == id || !g.view(i).token { continue }
                        let m = &mut g.bf[i];
                        (m.card, m.imprint, m.also, m.copy, m.orig, m.stays) = (card, pt, also, true, None, false);
                    }
                };
                let k = self.ask_each(me, "Your other tokens become copies of which token?", Some(c.src.card), all.len() + 1, |_, k| k.checked_sub(1).map_or(Pick::Text("None".into()), |k| Pick::Perm(all[k].2)), &go);
                go(self, k);
            }
            Fx::AddAny { n } => {
                let n = self.num(n, c);
                // --- xyris and ivy
                if n == 1 { return self.one_mana(me, c.src.card) }
                let mask = self.deck(me).colors;
                if n > 0 { say!(self, "    adds {n} mana of any colour") }
                let own: Vec<usize> = (0..5).filter(|k| mask >> k & 1 == 1).collect();
                let best = |g: &Game| {
                    let q = &g.pl[me as usize];
                    let need = |k: usize| -> i32 {
                        q.hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).map(|h| (g.def(h).cost.c[k] as i32 - q.pool[k]).max(0)).sum::<i32>() * 10 - q.pool[k]
                    };
                    (0..5).filter(|k| mask >> k & 1 == 1).max_by_key(|&k| need(k)).unwrap_or(5)
                };
                let mix = own.len();
                let show = |_: &Game, k: usize| Pick::Text(own.get(k).map_or("A mix, as the pilot sees fit", |&k| COLOUR_NAMES[k]).into());
                let k = self.ask_by(me, "Add mana of which colour?", Some(c.src.card), if n > 0 { mix + (n > 1) as usize } else { 0 }, show, |g| if n > 1 { mix } else { own.iter().position(|&k| k == best(g)).unwrap_or(0) });
                if let (true, Some(&k)) = (self.is_human(me), own.get(k)) { self.pl[me as usize].pool[k] += n; return }
                for _ in 0..n {
                    let k = best(self);
                    self.pl[me as usize].pool[k] += 1;
                }
            }
            Fx::OppChooses { of } => {
                let opps = self.opps(me);
                let cx = &*c;
                let with = |g: &mut Game, q: u8, k: usize| {
                    let mut c = Game::again(cx);
                    c.that = q;
                    g.run(&of[k], &mut c);
                };
                let names = if (self.human.is_some() || self.second.is_some()) && self.depth == 0 { self.mode_names(c.src.card, of) } else { vec![] };
                let show = |_: &Game, k: usize| Pick::Text(names[k].clone());
                let picks: Vec<(u8, usize)> = opps.iter().map(|&q| (q, self.ask_each(q, "You choose one", Some(c.src.card), of.len(), show, |g, k| with(g, q, k)))).collect();
                let b = self.ask_each(me, "Which opponent's choice?", Some(c.src.card), picks.len(), |_, k| Pick::Player(picks[k].0).with(names[picks[k].1].clone()), |g, k| with(g, picks[k].0, picks[k].1));
                let Some(&(q, k)) = picks.get(b) else { return };
                say!(self, "    {} chooses", self.name(q));
                with(self, q, k);
            }
            Fx::Steal { f } => {
                let w = self.weights(me);
                let have = self.pl[me as usize].energy;
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), me, c.src.id) && (self.bf[i].ctrl != me || self.is_human(me)) && self.targetable(i, me) && self.def(self.bf[i].card).mv <= have)
                    .map(|i| ((1.0 + w[self.bf[i].ctrl as usize]) * self.perm_value(i) + self.mana_of(self.def(self.bf[i].card)) as f32, self.bf[i].id)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !self.is_human(me) { all.truncate(6) }
                let go = |g: &mut Game, k: usize| if let Some(i) = all.get(k).and_then(|x| g.idx(x.1)) {
                    let Some(i) = g.targeted(i, me) else { return };
                    g.spend_energy(me, g.def(g.bf[i].card).mv);
                    g.take_control(i, me)
                };
                let k = self.ask_each(me, "Pay energy to take control of which #?", Some(c.src.card), all.len() + 1, |g, k| or_none(all.get(k).map(|x| Pick::Perm(x.1).with(format!("{} energy", g.idx(x.1).map_or(0, |i| g.def(g.bf[i].card).mv))))), &go);
                if all.get(k).is_some_and(|x| !self.before_theft(x.1, me, false)) { return }
                go(self, k);
            }
            Fx::GiveSelf => if let Some(i) = self.idx(c.src.id) {
                self.take_control(i, c.it.ctrl);
                self.bf[i].wake();
            },
            Fx::ChooseAny { of } => {
                let cx = &*c;
                let go = |g: &mut Game, k: usize| for (b, fx) in of.iter().enumerate() {
                    if (k + 1) >> b & 1 == 1 { g.run(fx, &mut Game::again(cx)) }
                };
                if self.is_human(me) {
                    let dead = self.dead_modes(me, of, c);
                    let on: Vec<usize> = (0..of.len()).filter(|k| dead >> k & 1 == 0).collect();
                    let names = self.mode_names(c.src.card, of);
                    let o: Vec<Pick> = on.iter().map(|&k| Pick::Text(names[k].clone())).collect();
                    let v = self.choose_some(me, "Choose one or more", Some(c.src.card), &o, 1, on.len(), |g| {
                        let k = g.try_each(me, (1 << of.len()) - 1, &go);
                        let v: Vec<usize> = (0..on.len()).filter(|&b| (k + 1) >> on[b] & 1 == 1).collect();
                        if v.is_empty() { vec![0] } else { v }
                    });
                    return go(self, v.iter().fold(0, |a, &b| a | 1 << on[b]) - 1);
                }
                let k = self.try_each(me, (1 << of.len()) - 1, &go);
                go(self, k);
            }
            Fx::JumpStart { energy } => {
                // one worth casting after combat, with a card to discard and the mana for it
                let q = &self.pl[me as usize];
                if q.energy < *energy || q.hand.is_empty() || self.depth > 0 { return }
                let mut all: Vec<CardId> = q.gy.iter().copied().filter(|&k| self.def(k).types & (INSTANT | SORCERY) != 0 && self.free_ok(me, k)
                    && !q.jump.contains(&k) && self.can_pay(me, &Cost { e: *energy as u8, ..self.def(k).cost }, Some(&self.card_view(k, me)), 0)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                let best = |g: &Game| (0..all.len()).find(|&k| g.wants_free(me, all[k]));
                if let Some(card) = self.choose_card(me, "Pay energy to give which card jump-start?", Some(c.src.card), true, &all, best).map(|k| all[k]) {
                    self.spend_energy(me, *energy);
                    say!(self, "    {} gains jump-start", self.def(card).name);
                    self.pl[me as usize].jump.push(card);
                }
            }
            Fx::ExtraTurn => {
                say!(self, "    {} takes an extra turn after this one", self.name(me));
                self.extra_turns.push(me);
            }
            Fx::GoadTheirs => {
                let of = |g: &Game, all: bool| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == c.that && g.bf[i].types & CREATURE != 0 && g.targetable(i, me) && (all || g.bf[i].goaded == 0)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Goad which creature?", Some(c.src.card), false, |g| of(g, true), |g| of(g, false).into_iter().max_by_key(|&i| (g.bf[i].kw & CANT_ATTACK == 0, g.bf[i].p, g.bf[i].id)));
                if let Some(i) = best.and_then(|i| self.targeted(i, me)) {
                    say!(self, "    goads {} ({})", self.def(self.bf[i].card).name, self.name(c.that));
                    self.bf[i].goaded |= 1 << me;
                }
            }
            Fx::StealTop => if let Some(card) = self.pop_top(c.that) {
                say!(self, "    exiles {} from {}'s library", self.def(card).name, self.name(c.that));
                if self.def(card).types & LAND == 0 { self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: c.that, any: true, by: 0 }) }
            },
            Fx::ReturnForEnergy { f } => {
                let q = &self.pl[me as usize];
                let mut all: Vec<CardId> = q.gy.iter().copied().filter(|&k| self.def(k).mv <= q.energy && self.fits(f, &self.card_view(k, me), me, 0)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                if !self.is_human(me) { all.truncate(8) }
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let at = g.pl[me as usize].gy.iter().position(|&x| x == card).unwrap();
                    g.pl[me as usize].gy.remove(at);
                    g.spend_energy(me, g.def(card).mv);
                    say!(g, "    returns {} to the battlefield", g.def(card).name);
                    g.place = Some(Place::Graveyard);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let k = self.ask_each(me, "Pay energy to return which card to the battlefield?", Some(c.src.card), all.len() + 1, |g, k| or_none(all.get(k).map(|&k| Pick::Card(k).with(format!("{} energy", g.def(k).mv)))), &go);
                go(self, k);
            }
            Fx::Spare { then } => {
                let have = self.pl[me as usize].energy;
                let mut all: Vec<i32> = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0 && (1..=have).contains(&m.p)).map(|m| m.p).collect();
                all.sort();
                all.dedup();
                all.insert(0, 0);
                let cx = &*c;
                let go = |g: &mut Game, k: usize| {
                    g.spend_energy(me, all[k]);
                    for m in g.bf.iter_mut().filter(|m| all[k] > 0 && m.ctrl == me && m.types & CREATURE != 0 && m.p == all[k]) { m.tkw |= INDESTRUCTIBLE }
                    g.refresh();
                    g.run(then, &mut Game::again(cx));
                };
                let k = self.ask_each(me, "Pay energy: creatures of yours with that power are indestructible", Some(c.src.card), all.len(), |_, k| Pick::Text(all[k].to_string()), &go);
                go(self, k);
            }
            Fx::ShuffleDraw { n } => {
                let mut hand = std::mem::take(&mut self.pl[me as usize].hand);
                self.call_home(me, &mut hand);
                let q = &mut self.pl[me as usize];
                q.library.append(&mut hand);
                q.library.append(&mut q.gy);
                q.known_top = false;
                q.stacked.clear();
                let mut l = std::mem::take(&mut q.library);
                self.rng.shuffle(&mut l);
                self.pl[me as usize].library = l;
                self.draw(me, *n);
            }
            Fx::Unearth => if let Some(k) = self.pl[me as usize].gy.iter().position(|&x| x == c.src.real) {
                self.pl[me as usize].gy.remove(k);
                self.place = Some(Place::Graveyard);
                let id = self.enter(c.src.real, me, me, 0, false, true, None);
                if let Some(i) = self.idx(id) { (self.bf[i].until, self.bf[i].unearthed) = (Some(How::Exile), true) }
            },
            Fx::Demonstrate => {
                let opps = self.opps(me);
                let card = c.it.card;
                let go = |g: &mut Game, k: usize| if let Some(&q) = k.checked_sub(1).and_then(|k| opps.get(k)) {
                    for p in [me, q] {
                        say!(g, "    {} gets a copy of {}", g.name(p), g.def(card).name);
                        g.token_copy = Some(None);
                        g.enter(card, p, p, 0, false, false, None);
                    }
                };
                let k = self.ask_each(me, "Copy it, and an opponent copies it too?", Some(card), opps.len() + 1, |_, k| k.checked_sub(1).map_or(Pick::Text("No copy".into()), |k| Pick::Player(opps[k])), &go);
                go(self, k);
            }
            Fx::OweToken { name } => if c.it.id != c.src.id && !c.it.commander && self.idx(c.it.id).is_none() {
                let (q, card, mv) = (c.it.ctrl, self.db.index[name], c.it.mv);
                if let Some(i) = self.idx(c.src.id) { self.bf[i].owed.push((q, card, mv)) }
            },
            Fx::ImpulseKeep => {
                self.pl[me as usize].exile.retain(|e| e.by != c.src.id);
                if let Some(card) = self.pop_top(me) {
                    say!(self, "    exiles {} (playable)", self.def(card).name);
                    self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: me, any: false, by: c.src.id });
                }
            }
            Fx::RegrowAll { f } => {
                let gy = std::mem::take(&mut self.pl[me as usize].gy);
                let (back, rest): (Vec<CardId>, Vec<CardId>) = gy.into_iter().partition(|&k| self.def(k).mv == c.x && self.fits(f, &self.card_view(k, me), me, 0));
                self.pl[me as usize].gy = rest;
                for card in back {
                    say!(self, "    returns {} to the battlefield", self.def(card).name);
                    self.place = Some(Place::Graveyard);
                    self.enter(card, me, me, 0, false, false, None);
                }
            }
            // --- gornog
            Fx::Exert | Fx::MoreCombats { .. } | Fx::UntapEachCombat | Fx::BecomeType { .. } | Fx::NoBlock { .. } | Fx::CantBlock { .. }
            | Fx::AttackingToken { .. } | Fx::CopyAttacker | Fx::Mime | Fx::Enlist | Fx::May { .. } | Fx::As { .. } | Fx::UnlessPays { .. } | Fx::GoadAll { .. }
            | Fx::KeywordCounter { .. } | Fx::DoublePower | Fx::DamageTimes { .. } | Fx::TreasureOnHit | Fx::DiscardForMana | Fx::Rally { .. } | Fx::AttachToIt
            | Fx::Retarget | Fx::Animate { .. } => self.apply_warriors(fx, c),
            // --- hermes
            Fx::Aim { .. } | Fx::RevealUntil { .. } | Fx::MassPolymorph { .. } | Fx::Manifest { .. } | Fx::TurnInto { .. } | Fx::TurnUp | Fx::PhaseOut { .. } | Fx::Uncommand
            | Fx::Tutor { .. } | Fx::UntapLands { .. } | Fx::SacrificeUnless { .. } | Fx::BaseAll { .. } | Fx::RemoveSmall { .. } | Fx::DrawLater | Fx::PutSelf | Fx::AllBecome => self.apply_morph(fx, c),
            // --- wort
            Fx::Blight { .. } | Fx::BlightCopy | Fx::StackLibrary { .. } | Fx::Seek { .. } | Fx::RevealTake { .. } | Fx::BottomDig | Fx::Regenerate { .. } | Fx::Champion { .. }
            | Fx::Mirror | Fx::SwarmCopy | Fx::Fetch { .. } | Fx::HitPlayer { .. } | Fx::Endless { .. } | Fx::DamageBlocked { .. } | Fx::ProtectionFrom { .. } | Fx::MayPay { .. }
            | Fx::Entomb | Fx::ReturnTotal { .. } | Fx::Kinship { .. } => self.apply_wort(fx, c),
            // --- sidisi
            Fx::Exploit { .. } | Fx::TargetPlayer { .. } | Fx::KeepBottom { .. } | Fx::StealCards { .. } | Fx::Rebound { .. } | Fx::Tithe { .. } | Fx::SacrificeCostliest { .. }
            | Fx::LookAndSteal { .. } | Fx::Plot | Fx::TakeLand | Fx::Raise { .. } | Fx::Spoil | Fx::MillToLand | Fx::Rift { .. } | Fx::PaySpare { .. } | Fx::CopyLand => self.apply_sidisi(fx, c),
            // --- brago
            Fx::Flicker { .. } | Fx::CopyTrigger | Fx::ExileNamesakes { .. } | Fx::Detain { .. } | Fx::Levy { .. } | Fx::FlashTurn | Fx::CumulativeUpkeep
            | Fx::Deploy { .. } | Fx::HideBest { .. } | Fx::ManifestDread { .. } | Fx::StunTarget { .. } | Fx::Encore => self.apply_brago(fx, c),
            // --- hapatra
            Fx::Wane { .. } | Fx::BlightN { .. } | Fx::ReturnDead { .. } | Fx::Unwane | Fx::RemoveCounters { .. } | Fx::CountersToCards | Fx::MoveCounter | Fx::Poison { .. }
            | Fx::DrainOne { .. } | Fx::Fight { .. } | Fx::DestroyMv { .. } | Fx::ReclaimLand | Fx::Reanimate | Fx::GrowOne { .. } | Fx::Infest { .. } | Fx::Squirrel | Fx::Swarm { .. }
            | Fx::Bleed | Fx::InfestTools { .. } | Fx::OakGrows { .. } | Fx::YawgmothChain | Fx::OakChain => self.apply_hapatra(fx, c),
            // --- alexios
            Fx::PassAround | Fx::Borrow { .. } | Fx::AttachNew { .. } | Fx::CommanderToHand | Fx::DiscardRandom { .. } | Fx::BounceAfterCombat | Fx::TripleHits | Fx::MoveEquipment
            | Fx::StripKeywords { .. } | Fx::ChooseFight { .. } | Fx::AimFighter { .. } | Fx::Shrink { .. } | Fx::CastChain { .. } => self.apply_loans(fx, c),
            // --- lightpaws
            Fx::FetchAura | Fx::Extort { .. } | Fx::Shelter { .. } | Fx::TakesDamage | Fx::Withdraw | Fx::Replenish | Fx::CurioReturn
            | Fx::SacSelfThen { .. } | Fx::PayFor { .. } | Fx::AttachIt | Fx::GyToBottom => self.apply_auras(fx, c),
            // --- shigeki
            Fx::Recover { .. } | Fx::UntapAll { .. } | Fx::AnimateLands | Fx::CollectEvidence { .. } | Fx::Spin { .. } | Fx::MillPick { .. } | Fx::WindingWay { .. } | Fx::Reunion
            | Fx::Uncage | Fx::FetchBest { .. } | Fx::ShuffleAway { .. } | Fx::Owe { .. } | Fx::Fog | Fx::VeilTurn | Fx::Lizard => self.apply_shigeki(fx, c),
            // --- irenicus
            Fx::LoseGame | Fx::HalveLife { .. } | Fx::Donate { .. } | Fx::Trade { .. } | Fx::KeepForEnergy | Fx::SwapText { .. } | Fx::GoHome | Fx::TakeBack | Fx::GiveMany | Fx::Unmask | Fx::LendBearer
            | Fx::MovesOn | Fx::CumulativeSacrifice | Fx::Discord | Fx::Rearrange { .. } | Fx::RaiseTapped { .. } | Fx::SuspendTarget { .. } | Fx::SlipOut | Fx::TaintedStrike | Fx::Hostage { .. }
            | Fx::Duplicate { .. } | Fx::Sculpt | Fx::Fasten { .. } => self.apply_gifts(fx, c),
            // --- loki
            Fx::Seize | Fx::HandOver { .. } | Fx::PayX | Fx::OfferWheel { .. } | Fx::Pierce | Fx::Bare | Fx::MillPlay | Fx::FlashAll | Fx::Firebend { .. } | Fx::Singe
            | Fx::Deify | Fx::Immortal | Fx::Expend { .. } => self.apply_loki(fx, c),
            // --- magar
            Fx::NoteDown | Fx::CastNoted | Fx::Onslaught | Fx::HarvestGraves { .. } | Fx::RaiseEverything { .. } | Fx::FaceVillainy { .. } | Fx::CastTheirTops | Fx::MayGive { .. } | Fx::LookKeep { .. }
            | Fx::Bury { .. } | Fx::PartCards | Fx::SacrificeStrongest | Fx::DiscardOrBleed { .. } | Fx::SyphonHands | Fx::Rouse | Fx::SwipeFrom { .. } | Fx::ChooseTwo { .. } => self.apply_magar(fx, c),
            // --- xyris
            Fx::WheelAll { .. } | Fx::HandUnder { .. } | Fx::Miracle | Fx::AimTrick { .. } | Fx::Freeze { .. } | Fx::BreakStandstill { .. } | Fx::TwoSlip | Fx::ReturnHusk | Fx::Fuel { .. } => self.apply_xyris(fx, c),
            // --- late
            Fx::Flank | Fx::Renown { .. } | Fx::Encode { .. } | Fx::CastCipher { .. } | Fx::Solve | Fx::Sky { .. } | Fx::Mounted { .. } | Fx::BackAs { .. } | Fx::LetPlay { .. } => self.apply_late(fx, c),
            // --- xyris and ivy
            Fx::Churn { .. } | Fx::TheyDrawLater => self.apply_xyris(fx, c),
            Fx::Twist | Fx::Insight | Fx::Fist | Fx::PayDraw | Fx::EchoHall | Fx::CopyUncast => self.apply_ivy(fx, c),
            // --- alena
            Fx::Cascade | Fx::Discover { .. } | Fx::CubeCast { .. } | Fx::FetchPair { .. } | Fx::AttackingTop { .. } | Fx::RevealAttacking | Fx::FightIt { .. } | Fx::SpillLand { .. }
            | Fx::HordeBonus | Fx::Follow | Fx::WakeCombat | Fx::SowLands { .. } | Fx::SurgeOn | Fx::PairUp | Fx::MoveShield | Fx::Tribute { .. } | Fx::FoeKnown | Fx::ShuffleSelf => self.apply_alena(fx, c),
            // --- kastral
            Fx::Roost { .. } | Fx::Snatch { .. } | Fx::HomeThen { .. } | Fx::RaiseLess { .. } | Fx::AsPlayer { .. } | Fx::Connive | Fx::Duel | Fx::Calm | Fx::Hush | Fx::TwoDraw | Fx::Winnow | Fx::GiftTurn | Fx::Perch => self.apply_birds(fx, c),
            // --- vren
            Fx::VialCharge | Fx::Vial { .. } | Fx::Strip { .. } | Fx::Tribulation { .. } | Fx::RaiseX { .. } | Fx::Herd { .. } | Fx::FromVoid | Fx::BloodPrice | Fx::Retreat | Fx::Gnaw | Fx::Plunder | Fx::Betray { .. } | Fx::WakeArtifact | Fx::Moonlight
            | Fx::Plague | Fx::Hunger | Fx::Silence | Fx::Tempt { .. } | Fx::RingBlock => self.apply_vren(fx, c),
            // --- sephiroth
            Fx::Mark { .. } | Fx::Cells { .. } | Fx::Rise | Fx::MayPitch { .. } | Fx::Palm | Fx::Arrogance | Fx::HandOn | Fx::Offspring { .. } | Fx::TopLand | Fx::EatCard | Fx::Knowledge { .. }
            | Fx::Reclaim { .. } | Fx::FetchOrHand { .. } | Fx::Chain | Fx::NextHaste | Fx::EmptyGraves => self.apply_sephiroth(fx, c),
            // --- blocks
            Fx::Later { .. } | Fx::AtEnd { .. } | Fx::Explore { .. } | Fx::Amass { .. } | Fx::ShiftCounters { .. } | Fx::DoubleCounters { .. } | Fx::MoreLands { .. } | Fx::Shape { .. } | Fx::TakeOver { .. }
            | Fx::Flip { .. } | Fx::Roll { .. } | Fx::Experience { .. } | Fx::Sight { .. } | Fx::Revive { .. } | Fx::KeepFor { .. } | Fx::Times { .. } | Fx::Graft | Fx::Watch { .. } | Fx::FlipOver { .. } | Fx::Foretell | Fx::CastFreely { .. } => self.apply_blocks(fx, c),
            Fx::LevelUp | Fx::Emblem { .. } | Fx::Offer { .. } | Fx::Hold { .. } | Fx::HideMore { .. } | Fx::PlayKept | Fx::FightGiver | Fx::WoundDraw | Fx::CopyOf { .. } | Fx::Halves | Fx::VowAll | Fx::Namesakes | Fx::Refeed { .. }
            | Fx::PayBolt | Fx::Prize | Fx::Gambit | Fx::Parley | Fx::Loyal { .. } | Fx::KeepCard | Fx::TokenMana { .. } | Fx::ExileSelfGy | Fx::TopIs { .. } | Fx::SureBeasts | Fx::Give { .. } | Fx::Tick | Fx::Anew => self.apply_bloom(fx, c),
            // --- staples
            Fx::Tax { .. } | Fx::Haven | Fx::Fade | Fx::Steady | Fx::HexYou | Fx::Forbid { .. } | Fx::NextSure { .. } | Fx::Etch { .. } | Fx::Siphon | Fx::OnTop | Fx::Peek | Fx::ToWeak { .. } => self.apply_staples(fx, c),
            Fx::RaiseSome { .. } | Fx::LivingDeath | Fx::Haunt { .. } | Fx::Summon { .. } | Fx::CopySelf | Fx::BuryMany { .. } | Fx::TopOff | Fx::TwoMore | Fx::ExileTop | Fx::Devout | Fx::Lay | Fx::ExileTossed | Fx::Refresh | Fx::Ripple { .. } | Fx::Seal
            | Fx::LookOver { .. } | Fx::OpenGrave { .. } | Fx::Boundless | Fx::Piles { .. } | Fx::Harness | Fx::Engrave { .. } | Fx::CastEngraved | Fx::CastAllTops | Fx::CastCopies { .. } | Fx::SeekCast { .. } | Fx::TaintedPact | Fx::Consult | Fx::Approach
            | Fx::Unload { .. } | Fx::ExperiencedReturn | Fx::Venom | Fx::OnceMay { .. } | Fx::RevealFor { .. } | Fx::Unify | Fx::Ransack { .. } | Fx::Flock { .. } | Fx::MaySac { .. } => self.apply_zones(fx, c),
            Fx::StealCast | Fx::Gather | Fx::Decant | Fx::Backbite | Fx::EchoGrave | Fx::EchoMine { .. } | Fx::Maze | Fx::Inkshield { .. } | Fx::Ripples | Fx::Torment { .. } | Fx::Cull { .. } | Fx::TakeAll { .. } | Fx::Trickery | Fx::Revert | Fx::Repel
            | Fx::HearthHome | Fx::CopyCast | Fx::NextImprovise | Fx::Shuffle | Fx::Ricochet { .. } | Fx::Reaim | Fx::Sprout { .. } | Fx::Haunted { .. } => self.apply_arms(fx, c),
            Fx::Guise { .. } | Fx::KeepKinds | Fx::Forfeit { .. } | Fx::Ping { .. } | Fx::Harvest { .. } | Fx::Tide | Fx::AddMix { .. } => self.apply_watches(fx, c),
            Fx::Rad { .. } | Fx::GrowSome { .. } | Fx::DiscardTypes | Fx::CopyCard { .. } | Fx::Exhume { .. } | Fx::TakeUp | Fx::Salvage { .. } | Fx::SecondLife { .. } | Fx::Glean { .. } | Fx::Tuck { .. } | Fx::Shun { .. } | Fx::Dice | Fx::MoveOne | Fx::TopToHand
            | Fx::Fire { .. } | Fx::FrontAgain => self.apply_court(fx, c),
            // --- axonil
            Fx::Reborn { .. } | Fx::TurnBack | Fx::Kindle | Fx::Stoke | Fx::Erupt | Fx::Sift { .. } | Fx::Bane | Fx::Brawl | Fx::Parch | Fx::Imprison => self.apply_axonil(fx, c),
            // --- sets
            Fx::Track { .. } | Fx::ForEach { .. } | Fx::ForAll { .. } | Fx::TargetPlayers { .. } => self.apply_sets(fx, c),
            // --- moves
            Fx::Move { .. } | Fx::Elect { .. } | Fx::Control { .. } | Fx::Fix { .. } | Fx::Until { .. } | Fx::Portion { .. } | Fx::Modes { .. } | Fx::Parcel { .. } | Fx::Goads { .. } | Fx::Dress { .. } => self.apply_moves(fx, c),
            // --- tally
            Fx::Put { .. } | Fx::Heir { .. } | Fx::Uncount { .. } | Fx::Carry { .. } | Fx::Earthbend { .. } | Fx::Monstrous { .. } | Fx::Bolster { .. } | Fx::Mummy { .. } | Fx::TurnToken { .. } | Fx::Incubate { .. } | Fx::Pays { .. } | Fx::Unless { .. } | Fx::AddOf { .. } => self.apply_tally(fx, c),
            // --- events
            // --- lasting
            Fx::Rule { .. } | Fx::Grant { .. } | Fx::Prepare { .. } | Fx::CastCopy { .. } | Fx::LifeIs { .. } | Fx::CopyAs { .. } | Fx::FlashOne { .. } => self.apply_lasting(fx, c),
            // --- permits
            // --- named
            Fx::Rampage | Fx::TapOr { .. } | Fx::PayUpTo { .. } | Fx::Nauseam | Fx::Mirage { .. } | Fx::ForCame { .. } | Fx::RaiseSunk { .. } | Fx::Quiet { .. } | Fx::ScryBy { .. } | Fx::Rack | Fx::TryTop { .. } | Fx::Sap { .. } | Fx::LastTurn
            | Fx::Repeat { .. } | Fx::CopyTimes { .. } | Fx::Vast { .. } => self.apply_named(fx, c),
            Fx::Connives { .. } | Fx::Convoked { .. } | Fx::Gate | Fx::Brisk { .. } | Fx::Nab | Fx::Weld | Fx::Genesis { .. } | Fx::Part | Fx::Bidding | Fx::Misfortune | Fx::Spotlight | Fx::Wild | Fx::Stash { .. } | Fx::Airbend
            | Fx::Mantle | Fx::FitOut | Fx::Gild | Fx::PoisonTo { .. } | Fx::Pawprints { .. } | Fx::OneEach | Fx::Chant | Fx::Guarded { .. } | Fx::Replay { .. } | Fx::Unbound | Fx::Stiffen | Fx::Bond { .. } | Fx::Blitzed { .. } | Fx::Split { .. } | Fx::Comet | Fx::Acres => self.apply_names(fx, c),
            // --- names4
            Fx::Starforge | Fx::CourtCopy { .. } | Fx::Second | Fx::Amulet | Fx::Cube | Fx::ExileToll | Fx::SiegeCopies | Fx::SiegeTake | Fx::Slice { .. } | Fx::AfterCombat | Fx::Initiative | Fx::Venture { .. } | Fx::Runestone | Fx::HandAway | Fx::Impound | Fx::TwoOf { .. } | Fx::TapTuck | Fx::Lair | Fx::Throne => self.apply_dungeons(fx, c),
            Fx::Truce { .. } | Fx::KindShield { .. } | Fx::Shades { .. } | Fx::HueShield { .. } | Fx::Stutter { .. } | Fx::Obliterate | Fx::ExileByVote | Fx::Dilemma | Fx::JoinForces | Fx::OneOfEach { .. } | Fx::Transmute | Fx::Deluge { .. } | Fx::TwoDice { .. }
            | Fx::Grind { .. } | Fx::Unspell | Fx::ReturnAuras | Fx::Voyage { .. } | Fx::Root { .. } | Fx::Scion { .. } | Fx::PassRight | Fx::HandOverSelf | Fx::Nemesis | Fx::Raid
            | Fx::Arise { .. } | Fx::CopyCommon | Fx::FreeIt | Fx::LandCombat | Fx::Vanguard | Fx::Stray | Fx::StealSpells { .. } | Fx::OpenTop { .. } | Fx::Poach { .. } | Fx::CourtTop | Fx::Hex | Fx::LoseCounters | Fx::Blooded | Fx::BloodPrep | Fx::CastCopyX { .. } | Fx::Mimic { .. } | Fx::Handy => self.apply_names4(fx, c),
            // --- names2
            Fx::NextGrown { .. } | Fx::VeilMore | Fx::DoubleOwn | Fx::Reap { .. } | Fx::Unhook | Fx::Elk { .. } | Fx::StripAll { .. } | Fx::Glimpse { .. } | Fx::Brand { .. } | Fx::TopsBut { .. } | Fx::EndAgain | Fx::KeepUnder { .. } | Fx::Vouch | Fx::Vault | Fx::OneMore | Fx::Bombard
            | Fx::Liken { .. } | Fx::Augury { .. } | Fx::ManifestHands { .. } | Fx::Vat | Fx::WithKept { .. } | Fx::AddFor { .. } | Fx::Council | Fx::Charms { .. } | Fx::Marshal | Fx::Wonder { .. } | Fx::Boneyard | Fx::PickGrave { .. } | Fx::Meld { .. } | Fx::LikeCard { .. } | Fx::LikeIt
            | Fx::GraveTurn | Fx::Again | Fx::Resemble | Fx::Compel | Fx::WalkOut | Fx::RegenAll { .. } => self.apply_names3(fx, c),
            // --- named3
            Fx::Riposte { .. } | Fx::TargetOther { .. } | Fx::Pry | Fx::Betrayal | Fx::Will | Fx::HitMark | Fx::Collect { .. } | Fx::AirbendMany { .. } | Fx::Levitate { .. } | Fx::CopyBrief | Fx::Shatter { .. } | Fx::PickHand | Fx::Sunder | Fx::Bestow | Fx::EachPicks { .. }
            | Fx::Compare | Fx::Destiny | Fx::ExchangeLife | Fx::PreventNext { .. } | Fx::Smog { .. } | Fx::Comeuppance | Fx::CastOld | Fx::FireBy { .. } | Fx::Reflect { .. } | Fx::BlockingToken { .. } | Fx::LateCombat | Fx::Shelve { .. } | Fx::TopFree | Fx::LetX { .. } | Fx::Muzzle { .. }
            | Fx::EndTurn | Fx::Scar { .. } => self.apply_named3(fx, c),
            // --- named5
            Fx::Mirrored { .. } | Fx::Relegate { .. } | Fx::Clockspin | Fx::Distinct { .. } | Fx::Supernova | Fx::DoomPile { .. } | Fx::Martyr | Fx::Deadly | Fx::Versed { .. } | Fx::Heading | Fx::Warcraft | Fx::Resound | Fx::Plume | Fx::Interred
            | Fx::Pilfer | Fx::LichCall | Fx::Encores { .. } | Fx::OnceAgain { .. } | Fx::Empower { .. } | Fx::Dominion | Fx::Expunge { .. } | Fx::Recite | Fx::Theorize | Fx::Fling { .. } | Fx::NotIt | Fx::NoWalkers | Fx::NoCreatures | Fx::Cocoon { .. } | Fx::Yield | Fx::ShuffleTheirs | Fx::HasteSpell | Fx::HandFree { .. } => self.apply_names5(fx, c),
            Fx::WalkIt | Fx::NextGuise | Fx::OwnerDoes { .. } | Fx::BurstFrom { .. } | Fx::DoublePowerIt | Fx::AnyFree { .. } | Fx::RollSome { .. } | Fx::RollOff | Fx::Reins | Fx::Attire { .. } | Fx::Rehang { .. } | Fx::Streak { .. } | Fx::Portent { .. } | Fx::Unlore | Fx::Suspect { .. }
            | Fx::ManifestTop | Fx::AtRandom { .. } | Fx::Unspoken | Fx::HoldDown | Fx::NextFlash { .. } | Fx::NextConvoke | Fx::NextFree { .. } | Fx::TurnLess { .. } | Fx::RuleEnds | Fx::Untouched | Fx::Rehost { .. } | Fx::Scorch | Fx::FreeGrave { .. } | Fx::EachLand
            | Fx::Plunderers | Fx::FiveDragons | Fx::SwapLives { .. } | Fx::LetOne { .. } | Fx::Embers | Fx::Shakedown | Fx::AllLeaders | Fx::Silver | Fx::SilverBack
            | Fx::PayLifeDraw | Fx::Dust | Fx::Unfight | Fx::GrowsByDamage | Fx::NabSelf | Fx::ChaosRide | Fx::ShowHand { .. } | Fx::Wraith | Fx::HitExiled | Fx::RaisePower { .. } => self.apply_named5(fx, c),
            Fx::Lasts { .. } | Fx::Cellar | Fx::Muck | Fx::Perdition | Fx::Active { .. } | Fx::NextCopies { .. } | Fx::EachColor { .. } | Fx::CallOver | Fx::SearchCast { .. } | Fx::AirbendOne { .. } | Fx::Cling | Fx::AllLive | Fx::Unlock { .. } => self.apply_names2(fx, c),
            // --- end
        }
    }
    fn exile_graveyard(&mut self, p: u8) {
        let q = &mut self.pl[p as usize];
        let some = !q.gy.is_empty();
        q.gone.append(&mut q.gy);
        // --- sephiroth
        if some { self.hoarded(p) }
    }
    /// `harm`: it is bad for the target, and this much toughness goes; None: it is good for it. The pilot then chooses among the others' or its own, whatever
    /// else the card allows; one that only fights for it this turn is worth it if it dies.
    pub(crate) fn sel_perms(&self, harm: Option<i32>, s: &Sel, c: &Ctx) -> Vec<u32> {
        match s {
            Sel::Src => vec![c.src.id],
            Sel::It => vec![c.it.id],
            Sel::Bearer => self.bearer_of(c.src.id).into_iter().collect(),
            Sel::Each(f) => self.each(f, c),
            Sel::Blocker => vec![c.n as u32],
            Sel::Defending(f) => (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == c.that && !self.bf[i].tapped && self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id))
                .max_by(|&a, &b| self.creature_value(a).total_cmp(&self.creature_value(b))).map(|i| self.bf[i].id).into_iter().collect(),
            Sel::Target(f) => (0..self.bf.len()).filter(|&i| self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id) && (!f.wide() || { let m = &self.bf[i]; match harm {
                    None => m.ctrl == c.ctrl,
                    Some(n) => self.side(i) != c.ctrl && (m.ctrl != c.ctrl || n > 0 && m.types & CREATURE != 0 && m.t - m.dmg <= n),
                } }))
                .max_by(|&a, &b| self.creature_value(a).total_cmp(&self.creature_value(b))).map(|i| self.bf[i].id).into_iter().collect(),
            _ => vec![],
        }
    }

    // ---- playing cards
    fn take(&mut self, p: u8, f: From) -> CardId {
        let q = &mut self.pl[p as usize];
        match f {
            From::Hand(i) => q.hand.remove(i),
            From::Exile(i) => { let e = q.exile.remove(i); let (c, by) = (e.card, e.by); if !q.moon.is_empty() { self.one_of_moon(p, c) } /* --- named5 */ self.pack_closed(p, by); c }
            From::Top => {
                let c = q.library.pop().unwrap();
                self.unstack(p, Some(c));
                self.top_gone(p);
                c
            }
            From::Gy(i) => q.gy.remove(i),
            From::Cmd => {
                q.cmd_zone = false;
                q.tax += 2;
                let t = self.turn;
                if self.stats.cmd_cast[p as usize] == 0 { self.stats.cmd_cast[p as usize] = t }
                self.deck(p).commander
            }
            From::Partner => {
                q.partner_zone = false;
                q.partner_tax += 2;
                let t = self.turn;
                if self.stats.partner_cast[p as usize] == 0 { self.stats.partner_cast[p as usize] = t }
                self.deck(p).partner.unwrap()
            }
        }
    }
    pub fn legal(&self, p: u8, a: Action) -> bool {
        match a {
            Action::At(f, MUTATE, t) => self.can_mutate(p, f, t),
            Action::At(f, x, t) => self.can_aim(p, f, x, t),
            Action::Hasten(k, id) => self.can_hasten(p, k, id),
            // --- named3
            Action::Cast(f, named3::SUMMON) => self.can_summon(p, f),
            Action::Cast(f, x) if x >= OMEN => self.omen_legal(p, f, x - OMEN),
            // --- blocks
            Action::Cast(f, x) if x <= bloom::KID => self.kid_legal(p, f, bloom::KID - x),
            // --- staples
            Action::Cast(f, OFFERED) => self.offer_legal(p, f),
            Action::Pass => true,
            Action::Combo(k) => self.combo_ready(p, k),
            Action::Loop => self.loop_ready(p),
            Action::Crew(id) => self.can_crew(p, id),
            Action::Swift => self.swift_steps(p).is_some(),
            Action::HandAbilityX(h, k, x) => self.can_channel(p, h, k, x),
            Action::Protect(h, id) => self.idx(id).is_some() && self.protectors(p).contains(&h),
            Action::Land(f) => self.pl[p as usize].land_drops > 0 && self.from_card(p, f).map_or(false, |c| (self.def(c).types & LAND != 0 || self.def(c).back.is_some()) && !(self.any.zones && matches!(f, From::Gy(_) | From::Top) && self.land_way(p, c, f).is_none())),
            Action::Cast(f, x) => {
                let Some(card) = self.from_card(p, f) else { return false };
                // --- vren (disturb, aftermath: it is cast as its other half, with that one's colours, timing and needs)
                let card = if self.any.vren { self.night_of(p, f).unwrap_or(card) } else { card };
                let d = self.def(card);
                // --- names3 (an instant that copies abilities waits for one: `half_copier`)
                if x == HALF && self.any.named && self.def(card).half.is_some_and(|h| matches!(self.def(h).r.spell.first(), Some(Fx::CopyTrigger))) { return false }
                if x == HALF { return self.can_cast_half(p, f, card) }
                // --- vren
                if x == SNEAK && (d.r.ninjutsu || self.any.named && d.r.sneak.is_none() && self.ninja_cost(p, f, card).is_some()) { return self.ninja_legal(p, f, card) }
                if self.any.vren && d.cost.x > 0 && matches!(d.r.spell.first(), Some(Fx::Herd { .. })) && x > self.herd_max(p) { return false }
                if d.types & CREATURE != 0 && self.golem(p) { return false }
                let x = if d.cost.x > 0 || d.r.kicker.is_some() || d.r.alt.is_some() || d.r.life_x || d.r.has_choice() || x == SNEAK { x } else { 0 };
                if (self.law != 0 || self.any.vren || self.any.staples) && !self.may_cast_for(p, card, match f { From::Top => Some(Place::Library), From::Gy(_) => Some(Place::Graveyard), From::Exile(_) => Some(Place::Exile), From::Cmd | From::Partner => Some(Place::Command), From::Hand(_) => None }, if (0..=1000).contains(&x) { x } else { 0 }) { return false }
                if d.r.life_x && self.pl[p as usize].life <= x { return false }
                // --- named5
                if d.r.no_zero && x <= 0 { return false }
                // --- named (a mode that counters needs a spell)
                if d.r.counter_modes > 0 && x >= d.r.counter_modes && self.stack.is_empty() { return false }
                // --- staples
                if self.any.zones && matches!(f, From::Gy(_) | From::Top) && self.way(p, card, f, x).is_none() { return false }
                if x == SNEAK && (d.r.sneak.is_none() || self.returnable(p).is_none()) { return false }
                if d.r.has_choice() && !self.choice_ok(p, card, f, x) { return false }
                if let (1, Some(k)) = (x, &d.r.kick_if) { if !self.cond(k, &self.ctx(p, self.card_view(card, p))) { return false } }
                if let (1, Some(k)) = (x, &d.r.alt) {
                    // the mana from something that isn't tapped for the other half
                    let v = self.card_view(card, p);
                    let n = self.num(&k.tap.n, &self.ctx(p, v)) as usize;
                    if k.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(p, v))) { return false }
                    if self.tappers(p, &k.tap, 0).len() < n || !self.sources(p, Some(&v), 0).iter().any(|s| !s.creature) { return false }
                }
                if d.r.from_round > 0 && (self.turn - 1) / self.pl.len() as u32 + 1 < d.r.from_round { return false }
                if let Some(q) = d.r.equip.as_ref().filter(|q| q.aura.is_some()) {
                    if !q.grave && self.pick_aura_target(p, q, 0).is_none() && !((self.any.aims || self.any.ivy) && self.lone_targets(p, card, x).is_some_and(|v| !v.is_empty())) { return false }
                }
                // --- blocks
                if let (From::Gy(_), Some(k)) = (f, &d.r.flash_price) { if !self.price_ok(p, k, card) && !(self.any.zones && self.way(p, card, f, x).is_some_and(|w| w.rule.is_some())) { return false } }
                if let (From::Gy(_), Some(k)) = (f, d.r.flashback_tap.as_ref().filter(|_| !(self.any.zones && self.way(p, card, f, x).is_some_and(|w| w.rule.is_some())))) { if self.tappers(p, k, 0).len() < self.num(&k.n, &self.ctx(p, self.card_view(card, p))) as usize { return false } }
                if x == 1 && !matches!(f, From::Hand(_)) && d.r.other.as_ref().is_some_and(|k| k.warp) { return false }
                if !(self.active == p && self.phase != Phase::Combat && self.stack.is_empty()) && self.only_sorcery_timing(p) { return false }
                // --- names3
                if let (From::Gy(_), Some(k)) = (f, &d.r.gy_price) { if !self.way(p, card, f, x).is_some_and(|w| w.rule.is_some()) && !self.can_meet(p, k, &View { id: 0, ..self.view_from(card, p, f) }) { return false } }
                // --- late (a mode of a spree has to have its target; the pilot sees that it does nothing)
                if !d.r.spree.is_empty() && self.is_human(p) && x > 0 && x < 1 << d.r.spree.len() { let c = self.ctx(p, self.card_view(card, p)); if d.r.spree.iter().enumerate().any(|(k, m)| x >> k & 1 == 1 && self.dead_mode(p, &m.fx, &c)) { return false } }
                if d.r.needs.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(p, self.card_view(card, p)))) { return false }
                let jump = matches!(f, From::Gy(_)) && self.pl[p as usize].jump.contains(&card);
                let hand = self.pl[p as usize].hand.len() as i32 - matches!(f, From::Hand(_)) as i32 - jump as i32;
                if let From::Exile(i) = f { let e = &self.pl[p as usize].exile[i]; if (e.by == FOR_LIFE || named::hoarded_by(e.by).is_some()) && self.pl[p as usize].life <= d.mv { return false } }
                if self.any.shigeki && p != self.active && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.own_turn_spells) { return false }
                d.types & LAND == 0 && (hand >= d.r.discard_cost || d.r.sac_instead && x == 1 || d.r.or_life > 0 && self.pl[p as usize].life > d.r.or_life)
                    && d.r.price.as_ref().is_none_or(|a| d.r.or_kick && x == 1 || self.can_meet(p, a, &View { id: 0, ..self.view_from(card, p, f) }) && self.hand_meets(p, a, f, hand - if d.r.sac_instead && x == 1 { 0 } else { d.r.discard_cost }))
                    && self.keeping(if d.r.sac_cost.is_some() { x } else { 0 }, || self.saving_for(self.priced(p, card, f, x), || self.can_pay(p, &self.spell_cost(p, card, f, x), Some(&self.view_from(card, p, f)), self.spared_for(p, card, f, x))))
            }
            Action::Ability(id, k, x) => {
                let Some(i) = self.idx(id) else { return false };
                let m = &self.bf[i];
                let Some(a) = self.act_at(i, k) else { return false };
                // --- staples
                if self.any.staples && self.acts_banned(p) & m.types != 0 { return false }
                if m.types & CREATURE != 0 && self.totem() || self.law & STONY != 0 && m.types & ARTIFACT != 0 || m.types & ARTIFACT != 0 && self.rodded(p) || a.minus > 0 && -m.counters < a.minus { return false }
                let ready = !m.tapped && !(m.types & CREATURE != 0 && m.sick && m.kw & HASTE == 0 && !m.swift);
                (m.ctrl == p || a.anyone) && !m.blank && m.detained.is_none() && !m.stilled && !(a.sac && !self.sacrificable(i)) && a.zone == Zone::Battlefield && (!a.tap || ready) && m.charge >= a.charge + if a.charge_x { x } else { 0 }
                    && !(a.once && m.used >> (16 + k - a.same as u8) & 1 == 1)
                    && !(a.ever && m.worn_out >> k.min(63) & 1 == 1)
                    && a.loyalty.map_or(true, |n| m.charge + n + self.loyal_plus(p) - if a.loyalty_x { x } else { 0 } >= 0 && self.may_loyal(m))
                    && self.can_use(p, a, self.view(i), x)
                    && self.keeping(if a.sac_f.is_some() && !a.cost.ex { x } else { 0 }, || self.saving_for(self.set_apart(p, a, &self.view(i), x), || self.can_pay(p, &self.act_cost(p, a, self.view(i), x), Some(&self.view(i)), if a.uses_source() { id } else if a.sac_f.is_some() && !a.cost.ex { alexios::spare(x as u32) } else { 0 })))
                    && (!a.untapped || !m.tapped)
                    // --- names3
                    && (!a.untap || m.tapped && !(m.types & CREATURE != 0 && m.sick && m.kw & HASTE == 0 && !m.swift))
            }
            Action::GyAbility(g, k) => self.pl[p as usize].gy.get(g).map_or(false, |&c| self.def(c).r.act.get(k as usize).map_or(false, |a| {
                let v = self.card_view(c, p);
                a.zone == Zone::Graveyard && self.can_use(p, a, v, 0) && self.saving_for(self.set_apart(p, a, &v, 0), || self.can_pay(p, &self.act_cost(p, a, v, 0), None, 0))
            })),
            Action::HandAbility(h, k) => self.pl[p as usize].hand.get(h).map_or(false, |&c| self.def(c).r.act.get(k as usize).map_or(false, |a| {
                let v = self.card_view(c, p);
                a.zone == Zone::Hand && self.can_use(p, a, v, 0) && self.saving_for(self.set_apart(p, a, &v, 0), || self.can_pay(p, &self.act_cost(p, a, v, 0), None, 0))
            })),
            // --- staples
            Action::Equip(e, _) if self.any.staples && self.idx(e).is_some_and(|i| self.acts_banned(p) & self.bf[i].types != 0) => false,
            Action::Equip(e, _) if self.law & STONY != 0 && self.idx(e).is_some_and(|i| self.bf[i].types & ARTIFACT != 0) => false,
            Action::Equip(e, _) if self.rodded(p) && self.idx(e).is_some_and(|i| self.bf[i].types & ARTIFACT != 0) => false,
            Action::Equip(e, _) if self.idx(e).is_some_and(|i| self.bf[i].blank || self.bf[i].detained.is_some()) => false,
            Action::Equip(e, 0) => self.idx(e).map_or(false, |i| self.bf[i].ctrl == p && self.bf[i].attached != 0
                && self.def(self.bf[i].card).r.equip.as_ref().map_or(false, |q| q.reconfigure.is_some() && self.can_pay(p, &self.equip_cost(p, self.bf[i].id, q, 0), Some(&self.view(i)), 0))),
            Action::Equip(e, t) => {
                let (Some(i), Some(j)) = (self.idx(e), self.idx(t)) else { return false };
                self.bf[i].ctrl == p && self.bf[i].detained.is_none() && self.bf[j].ctrl == p && !(self.bf[i].used >> 31 == 1 && self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|q| q.once)) && self.bf[i].attached != t && i != j && self.bf[j].kw & SHROUD == 0 && !self.guarded(j, self.def(self.bf[i].card).colors, ARTIFACT)
                    && (self.equip_life(self.bf[i].card) == 0 || self.pl[p as usize].life > self.equip_life(self.bf[i].card) && self.pl[p as usize].fixed.is_none())
                    && self.def(self.bf[i].card).r.equip.as_ref().map_or(false, |q| q.aura.is_none() && !q.bestow && (q.cost.g < NO_EQUIP || q.kind.as_ref().is_some_and(|k| self.fits_at(&k.0, j, p, e))) && (!q.nobles || self.is_legend(&self.bf[j]) || self.any.arms && self.equips_free(p)) && self.can_pay(p, &self.equip_cost(p, e, q, t), Some(&self.view(i)), alexios::spare(t)))
            }
            Action::Cycle(h) => self.pl[p as usize].hand.get(h).map_or(false, |&c| {
                self.def(c).r.cycle.as_ref().map_or(false, |k| self.can_pay(p, &self.cycle_cost(p, c, *k), None, 0))
            }),
        }
    }
    /// Equipping this creature is legal and costs no mana.
    pub(crate) fn free_equip(&self, p: u8, e: u32, t: u32) -> bool {
        self.idx(e).and_then(|i| self.def(self.bf[i].card).r.equip.as_ref()).is_some_and(|q| self.equip_cost(p, e, q, t).mv() == 0) && self.legal(p, Action::Equip(e, t))
    }
    /// Reconfigure: with mana, or with energy if the mana isn't there.
    fn equip_cost(&self, p: u8, e: u32, q: &Equip, t: u32) -> Cost {
        // --- names4 (what makes it cheaper comes after what it costs otherwise)
        // --- named5
        if self.any.named && self.equips_for_story(p) { return Cost::default() }
        let mut k = self.equip_price(p, q, t);
        // --- late (its own ability says by how much, with regard to the creature)
        if let (Some(n), Some(i), Some(j)) = (&q.less, self.idx(e), self.idx(t)) {
            let n = self.num(n, &Ctx { it: self.view(j), ..self.ctx(p, self.view(i)) });
            k.g = (k.g as i32 - n.max(0)).max(0) as u8;
        }
        if self.any.named && self.handy(p, e) { k.g = k.g.saturating_sub(2) }
        // --- tally (an ability of the Equipment)
        if let (true, Some(i)) = (self.any.tally, self.idx(e)) {
            let v = self.view(i);
            if q.reconfigure.is_none() { k = self.thrift_of(&v, k, false, true) } else if k == q.cost || self.thrifty(p) {
                let less = self.thrift_of(&v, q.cost, false, true);
                k = if self.can_pay(p, &less, None, 0) { less } else { k };
            }
        }
        k
    }
    fn equip_price(&self, p: u8, q: &Equip, t: u32) -> Cost {
        // --- names3
        if self.any.named && t != 0 && !(self.any.arms && self.equips_free(p)) { if let Some(k) = self.equip_named(p, q, t) { return k } }
        // --- staples
        if self.any.arms && t != 0 {
            if self.equips_free(p) { return Cost::default() }
            if let Some(k) = q.leader { if self.idx(t).is_some_and(|j| self.is_commander(&self.bf[j])) { return k } }
        }
        if let Some(k) = q.legend { if self.idx(t).is_some_and(|j| self.is_legend(&self.bf[j])) { return k } }
        // --- xyris and ivy
        let less = if self.any.ivy { self.strong_backs(p, t) } else { 0 };
        if less > 0 { return Cost { g: (q.cost.g as i32 - less).max(0) as u8, ..q.cost } }
        // --- named5
        let less = if self.any.named && t != 0 { self.idx(t).map_or(0, |j| if self.bf[j].blank { 0 } else { self.def(self.bf[j].card).r.equips_less }) } else { 0 };
        if less > 0 { return Cost { g: (q.cost.g as i32 - less).max(0) as u8, ..q.cost } }
        q.reconfigure.filter(|_| !self.can_pay(p, &q.cost, None, 0)).unwrap_or(q.cost)
    }
    pub fn act_cost(&self, p: u8, a: &Act, v: View, x: i32) -> Cost {
        // --- permits
        let mut k = a.cost;
        let less = a.less.as_ref().map_or(0, |n| self.num(n, &self.ctx(p, v)));
        if let Some(Fx::TurnUp) = a.fx.first() { k = Cost { x: 0, ..self.idx(v.id).and_then(|i| self.bf[i].orig).map_or(k, |c| self.def(c).cost) } }
        if let Some(Fx::Unmask) = a.fx.first() { if let Some((_, c)) = self.idx(v.id).and_then(|i| self.bf[i].orig).and_then(|c| self.def(c).r.morph.as_ref()) { k = *c } }
        // --- staples
        // --- named5
        if let Some(i) = a.x_of.and_then(|c| COLORS.iter().position(|&x| x == c)) { k.c[i] = (k.c[i] as i32 + k.x as i32 * x).clamp(0, 60) as u8; k.x = 0 }
        k.g = (k.g as i32 + k.x as i32 * x - less).max(0) as u8;
        k.x = 0;
        // --- staples
        if a.hued { if let Some(i) = self.idx(v.id) { let c = self.bf[i].chosen.trailing_zeros() as usize; if c < 5 { k.c[c] += k.g; k.g = 0 } } }
        if k.ex { (k.e, k.ex) = (k.e + x as u8, false) }
        // --- tally
        if a.newly { k = self.newly(&v, k) }
        // --- names4
        if a.bends { k = self.bend_cost(p, k) }
        // --- names2
        if self.any.named && matches!(a.fx.first(), Some(Fx::Plot)) { let n: i32 = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.less_plot).sum(); k.g = (k.g as i32 - n).max(0) as u8 }
        // --- named3
        if self.any.named && matches!(a.fx.first(), Some(Fx::Unlock { .. })) { let n: i32 = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.less_unlock).sum(); k.g = (k.g as i32 - n).max(0) as u8 }
        if self.any.tally { k = self.thrift(&v, k, matches!(a.fx.first(), Some(Fx::Cube | Fx::AddMana { .. } | Fx::AddAny { .. } | Fx::AddFor { .. }))) }
        k
    }
    fn life_cost(&self, p: u8, a: &Act) -> i32 {
        a.life + if a.life_colors { self.deck(p).colors.count_ones() as i32 } else { 0 }
    }
    /// Everything but tapping itself and mana.
    fn can_use(&self, p: u8, a: &Act, v: View, x: i32) -> bool {
        // --- vren (X is energy or cards here, not what is sacrificed)
        if a.unattach && self.idx(v.id).is_none_or(|i| self.bf[i].attached == 0) { return false }
        if a.discard_x && self.pl[p as usize].hand.len() < x.max(1) as usize { return false }
        if a.cost.ex { if let Some(Fx::RaiseX { f }) = a.fx.first() { if !self.pl[p as usize].gy.iter().any(|&k| self.def(k).mv == x && self.fits(f, &self.card_view(k, p), p, 0)) { return false } } }
        if let Some(Fx::EchoMine { f }) = a.fx.first() { if !(0..self.bf.len()).any(|i| self.fits_at(f, i, p, v.id) && self.view(i).mv == x && self.targetable(i, p)) { return false } }
        if let Some(Fx::Silence) = a.fx.first() { if self.silenced_by(p, v.id).is_empty() { return false } }
        if let Some(Fx::FromVoid) = a.fx.first() { if self.void_cards(p).is_empty() { return false } }
        let x0 = x;
        let x = if a.cost.ex { 0 } else { x };
        let x_id = if a.sac_many.is_some() { 0 } else { x };
        let n = |f: &FNum| self.num(&f.n, &self.ctx(p, v)) as usize;
        // --- staples
        if (self.any.staples || self.any.named) && self.life_cost(p, a) > 0 && (self.named.no_loss || self.pays_no_life() || self.pl[p as usize].fixed.or(self.pl[p as usize].aegis).is_some()) { return false }
        self.pl[p as usize].life > self.life_cost(p, a) && self.pl[p as usize].hand.len() as i32 >= a.discard
            && a.cond.as_ref().map_or(true, |k| self.cond(k, &self.ctx(p, v)) || /* --- named5 (for the X that is chosen) */ a.asks_x)
            && (!a.asks_x || { let mut g = self.probe(); g.now = Some((x0, 0, v, p, v)); a.cond.as_ref().is_none_or(|k| g.cond(k, &Ctx { x: x0, ..g.ctx(p, v) })) })
            && a.sac_f.as_ref().map_or(true, |f| { let c = self.fodder_of(p, a, f, v.id); c.len() >= n(f) && (x_id == 0 || c.contains(&(x_id as u32))) } || a.sac_bounce && x as u32 == v.id && self.idx(v.id).is_some_and(|i| self.fits_at(&f.f, i, p, 0)))
            && a.tap_f.as_ref().map_or(true, |f| self.tappers(p, f, v.id).len() >= n(f))
            // --- names3
            && a.untap_f.as_ref().is_none_or(|f| self.sleepers(p, f, v.id).len() >= n(f))
            // --- kastral
            && a.gy_exile.as_ref().map_or(true, |f| self.pl[p as usize].gy.iter().filter(|&&k| self.burns_for(p, f, k, v.card)).count() >= n(f))
            // --- borg
            && (!a.station || self.idx(x as u32).map_or(false, |j| self.bf[j].ctrl == p && self.bf[j].id != v.id && !self.bf[j].tapped && self.bf[j].types & CREATURE != 0))
            && a.pitch.as_ref().map_or(true, |f| self.pl[p as usize].hand.iter().any(|&k| self.fits(f, &self.card_view(k, p), p, 0)))
            && (!a.any_counter || v.laden)
            // --- sephiroth
            // --- blocks
            && a.sac_many.as_ref().is_none_or(|f| self.many(p, f, v.id).len() as i32 >= x)
            && a.plus_f.as_ref().is_none_or(|f| !self.with_counter(p, f, v.id).is_empty())
            // --- names4
            && (!self.any.named || self.use_ok4(p, a, &v))
            && (a.plus == 0 || v.counters >= a.plus) && (!a.uncount || self.countable(p))
            // --- tally
            && (a.unmark.is_none() && !a.some_x && a.mill == 0 && a.blight == 0 && a.also.is_none() || self.can_tally(p, a, &v, x0))
            // --- hermes (a copy of a face-down creature lies face up)
            && (!matches!(a.fx.first(), Some(Fx::TurnUp | Fx::Unmask)) || self.idx(v.id).is_some_and(|i| self.bf[i].turned))
            && (!matches!(a.fx.first(), Some(Fx::TurnUp)) || self.idx(v.id).and_then(|i| self.bf[i].orig).is_some_and(|c| self.def(c).types & CREATURE != 0))
    }
    /// What may be sacrificed for a cost, least valuable first (never the source itself: that is `sac`).
    pub fn fodder(&self, p: u8, f: &FNum, id: u32) -> Vec<u32> { self.fodder_for(p, f, id, true) }
    /// The same for this ability, whose cost may exile or return them instead: that can happen to what can't be sacrificed, too.
    pub(crate) fn fodder_of(&self, p: u8, a: &Act, f: &FNum, id: u32) -> Vec<u32> { self.fodder_for(p, f, id, !a.sac_exile && !a.sac_bounce) }
    fn fodder_for(&self, p: u8, f: &FNum, id: u32, dies: bool) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].id != id && !self.bf[i].gilded && (!dies || self.sacrificable(i)) && self.fits_at(&f.f, i, p, id))
            .map(|i| (self.perm_value(i) + self.kin_loss(i), self.bf[i].id)).collect();
        self.loans_first(p, &mut v);
        // --- sephiroth
        if self.any.cells && !(self.fights.is_empty() && self.dying.is_empty()) { for x in &mut v { if self.dying.contains(&x.1) || self.falls(x.1) { x.0 -= 50.0 } } }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }
    /// What may be tapped for a cost, least useful first: summoning sick, then without mana, then weak.
    fn tappers(&self, p: u8, f: &FNum, id: u32) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && !self.bf[i].tapped && self.fits_at(&f.f, i, p, id))
            .map(|i| {
                let m = &self.bf[i];
                let busy = !self.def(m.card).r.mana.is_empty() as u8 as f32 * 20.0 + if m.sick || m.types & CREATURE == 0 { 0.0 } else { 5.0 };
                // (what is only borrowed: last while it can still attack for p, first after that)
                let lent = if self.side(i) == p { 0.0 } else if self.active == p && self.attack_ahead() && self.can_attack(m) { 10.0 } else { -10.0 };
                (busy + lent + m.p as f32, m.id)
            }).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }
    /// The costs besides mana, tapping and sacrificing the source. What was sacrificed becomes `it`. False: what was to be sacrificed
    /// is already gone, for its mana (the pilot sees that this came to nothing).
    fn pay_extra(&mut self, p: u8, a: &Act, v: View, x: i32, c: &mut Ctx) -> bool {
        // --- moves (targets that are chosen before the cost)
        // --- tally
        if a.unmark.is_some() || a.wither > 0 || a.mill > 0 || a.blight > 0 || a.also.is_some() { self.pay_tally(p, a, v, x, c) }
        self.lose_life(p, self.life_cost(p, a));
        // --- staples
        // --- names2
        if a.unattach { if let Some(i) = self.idx(v.id) { self.bf[i].attached = 0 } }
        if a.discard_hand { let n = self.pl[p as usize].hand.len(); self.discard(p, n) }
        for _ in 0..a.discard { self.discard_worst(p); }
        if a.discard_x { self.discard(p, c.x as usize) }
        if let Some(f) = &a.pitch { self.pitch(p, f, v.card) }
        if let Some(f) = &a.tap_f {
            let n = self.num(&f.n, c) as usize;
            for id in self.tappers(p, f, v.id).into_iter().take(n) {
                let i = self.idx(id).unwrap();
                self.bf[i].tapped = true;
            }
        }
        // --- names3
        // --- names4
        if a.unlike > 0 || a.behold.is_some() { self.pay4(p, a, &v) }
        if let Some(f) = &a.untap_f { let n = self.num(&f.n, c) as usize; for id in self.sleepers(p, f, v.id).into_iter().take(n) { let i = self.idx(id).unwrap(); self.bf[i].wake() } }
        // --- kastral
        if let Some(f) = &a.gy_exile { self.exile_from_gy(p, f, self.num(&f.n, c) as usize, v.card) }
        // --- borg
        if a.station {
            let i = self.idx(x as u32).unwrap();
            self.bf[i].tapped = true;
            c.it = self.view(i);
            say!(self, "    taps {} (power {})", self.def(self.bf[i].card).name, self.bf[i].p);
        }
        // --- sephiroth
        if a.uncount { self.pay_counter(p, v.card) }
        // --- blocks
        if let Some(f) = &a.plus_f { self.take_counter(p, f, v) }
        if let (true, Some(i)) = (a.any_counter, self.idx(v.id)) {
            if self.bf[i].charge > 0 && self.bf[i].marks.is_empty() { self.bf[i].charge -= 1 } else if self.bf[i].counters > 0 { self.bf[i].counters -= 1 } else { self.uncount(p, i) }
        }
        if let Some(f) = &a.sac_f {
            let n = self.num(&f.n, c) as usize;
            let mut ids = self.fodder_of(p, a, f, v.id);
            if x > 0 { ids = vec![x as u32] } else if n > 0 && ids.len() > n && self.is_human(p) {
                ids = self.choose_perms(p, if a.sac_bounce { "Return which # to hand?" } else if a.sac_exile { "Exile which #?" } else { "Sacrifice which #?" }, Some(v.card), |_| ids.clone(), n, n, |_| ids[..n].to_vec());
            }
            if ids.iter().take(n).any(|&k| self.idx(k).is_none()) { return false }
            for id in ids.into_iter().take(n) {
                let Some(i) = self.idx(id) else { continue };
                c.it = self.view(i);
                say!(self, "    {} {}", if a.sac_bounce { "returns" } else if a.sac_exile { "exiles" } else { "sacrifices" }, self.def(self.bf[i].card).name);
                if a.cost.ex { self.sacked = Some(self.bf[i].real()).filter(|_| !c.it.token) }
                self.leave(i, if a.sac_bounce { How::Bounce } else if a.sac_exile { How::Exile } else { How::Sacrifice });
            }
        }
        true
    }
    pub fn act(&mut self, p: u8, a: Action) {
        let kept = self.kept();
        // --- moves
        let before = self.before.take();
        if self.any.moves { self.before = Some(self.pl.iter().map(|q| q.gy.clone()).collect()) }
        self.act_now(p, a);
        self.before = before;
        self.keep_on(kept);
    }
    fn act_now(&mut self, p: u8, a: Action) {
        self.aims_anew();
        self.bleeding = 0;
        // --- named3
        self.named.third.from = None;
        match a {
            // --- xyris and ivy
            Action::At(f, MUTATE, t) => return self.cast_mutate(p, f, t),
            Action::At(f, x, t) => { (self.aim, self.aimed) = (Some(t), true); return self.act(p, Action::Cast(f, x)) }
            Action::Hasten(k, id) => self.hasten(p, k, id),
            // --- named3
            Action::Cast(f, named3::SUMMON) => return self.summon(p, f),
            Action::Cast(f, x) if x >= OMEN => return self.cast_omen(p, f, x - OMEN),
            // --- blocks
            Action::Cast(f, x) if x <= bloom::KID => { self.kid = self.kid_of(p).map(|k| k.0); return self.act(p, Action::Cast(f, bloom::KID - x)) }
            // --- staples
            Action::Cast(f, OFFERED) => { self.court.offered = self.from_card(p, f).and_then(|c| self.offer_for(p, c, f)); return self.act(p, Action::Cast(f, 0)) }
            Action::Pass => {}
            // (a person starts it, then it runs by itself)
            Action::Combo(k) => { let was = self.runs_itself(p, true); self.start_combo(p, k); self.runs_itself(p, was); }
            Action::Loop => { let was = self.runs_itself(p, true); self.start_loop(p); self.runs_itself(p, was); }
            Action::Swift => { let was = self.runs_itself(p, true); self.swift_spin(p); self.runs_itself(p, was); }
            Action::HandAbilityX(h, k, x) => self.channel(p, h, k, x),
            Action::Crew(id) => self.human_crew(p, id),
            Action::Protect(h, id) => self.protect(p, h, id),
            Action::Land(f) => {
                self.pl[p as usize].land_drops -= 1;
                // --- named3
                self.named.third.landed |= 1 << (p & 7);
                let owner = if let From::Exile(i) = f { self.pl[p as usize].exile[i].owner } else { p };
                // --- staples
                // --- named3
                let leave = if self.any.named && matches!(f, From::Gy(_)) { self.from_card(p, f).and_then(|c| self.land_way(p, c, f)).map(|w| w.by) } else { None };
                if self.any.zones && matches!(f, From::Gy(_) | From::Top) { self.land_used(p, f) }
                let card = self.take(p, f);
                let back = self.def(card).back.filter(|&b| self.def(card).types & LAND == 0 || self.is_human(p) || self.better_side(p, card, b)).filter(|&b| !self.is_human(p) || self.def(card).types & LAND == 0 || self.back_up(p, card, b));
                say!(self, "  land: {}", self.def(back.unwrap_or(card)).name);
                self.twin = back.is_some();
                // --- names3
                self.named.more.playing = true;
                if self.any.named && matches!(f, From::Gy(_)) { self.place = Some(Place::Graveyard) }
                // --- named5
                if self.any.named && matches!(f, From::Exile(_)) { self.place = Some(Place::Exile) }
                let id = self.enter(back.unwrap_or(card), owner, p, 0, false, false, None);
                self.twin = false;
                self.named.more.playing = false;
                if let Some(by) = leave { self.let_with(by, id) }
                if let (true, Some(i)) = (back.is_some(), self.idx(id)) { self.bf[i].orig = Some(card) }
                if let Some(i) = self.idx(id) { let v = View { whence: Game::whence(f), ..self.view(i) }; self.emit(Ev::PlayLand, v, p) }
            }
            Action::Cast(f, HALF) => self.cast_half(p, f),
            // --- vren
            Action::Cast(f, SNEAK) if self.any.vren && self.from_card(p, f).is_some_and(|c| self.def(c).r.ninjutsu || self.def(c).r.sneak.is_none() && self.ninja_cost(p, f, c).is_some()) => return self.ninja(p, f),
            Action::Cast(f, x) if self.any.vren && self.night_of(p, f).is_some() => { let n = self.night_of(p, f).unwrap(); return self.cast_night(p, f, x, n) }
            Action::Cast(f, x) => {
                let card = self.from_card(p, f).unwrap();
                let d = self.def(card);
                let v = self.view_from(card, p, f);
                let sneak = x == SNEAK;
                let aimed = std::mem::take(&mut self.aimed) || self.any.aims && self.aim_late(p, card, x);
                let x = if !sneak && (d.cost.x > 0 || d.r.kicker.is_some() || !d.r.chapters.is_empty() || d.r.modes > 0 || d.r.alt.is_some() || d.r.life_x || d.r.has_choice()) { x } else { 0 };
                let late = self.any.zones && d.r.equip.as_ref().is_some_and(|q| q.grave) && !(self.active == p && self.phase != Phase::Combat && self.stack.is_empty() && !self.aside);
                // --- staples
                let way = if self.any.zones && matches!(f, From::Gy(_) | From::Top) { self.pick_road(p, card, f, x) } else { None };
                let ruled = way.and_then(|w| w.rule);
                self.via.set(way);
                let mut cost = self.spell_cost(p, card, f, if sneak { SNEAK } else if d.r.chapters.is_empty() { x } else { 0 });
                // --- blocks
                let kid = self.kid.take();
                if let (Some(_), Some((_, k))) = (kid, self.kid_of(p)) { cost = bloom::both(cost, k) }
                // --- staples
                let offered = self.court.offered.take();
                // --- names2
                if let Some(o) = &offered { self.offer_used(o.0, p) }
                // --- names4
                if offered.is_some_and(|o| self.def(o.0).r.offer.as_ref().is_some_and(|x| x.life)) { say!(self, "    {} pays {} life", self.name(p), d.mv); self.lose_life(p, d.mv) }
                if let Some(o) = &offered { cost = o.1; say!(self, "  {}:", self.def(o.0).r.offer.as_ref().map_or("", |x| &x.name)) }
                (self.fizzled, self.sacked) = (false, None);
                self.copies_paid = 0;
                let (before, delved) = (self.casts, self.delve_cards(p, card, f, x));
                let had = self.pl[p as usize].energy;
                self.keep.set(if d.r.sac_cost.is_some() { x.max(0) as u32 } else { 0 });
                let spared = self.spared(p, card, x);
                // --- named5
                if d.r.offering && x == 1 { self.named.fifth.offered = Some(spared) }
                // --- axonil
                let palace = if self.any.burn && matches!(f, From::Cmd | From::Partner) { self.palace_for(p, &cost, &v) } else { None };
                self.unpaid = true;
                // --- named (mana for the Phyrexian symbol, if there is any)
                if self.any.named && d.r.compleated { let k = Cost { h: (cost.h.0 & !64, cost.h.1), ..cost }; self.named.bled = cost.h.0 & 64 != 0 && !self.can_pay(p, &k, Some(&v), 0); if !self.named.bled { cost = k } }
                *self.apart.borrow_mut() = self.priced(p, card, f, x).unwrap_or_default();
                // --- staples (the creature that is tapped for harmonize makes no mana as well)
                let singer = if let (From::Gy(_), true, None) = (f, d.r.harmonize.is_some(), ruled) { self.harmony(p, card, x, &mut cost) } else { None };
                let mut haste = self.pay(p, &cost, Some(&v), singer.or(palace).unwrap_or(spared));
                self.apart.borrow_mut().clear();
                self.via.set(None);
                if let Some(i) = singer.and_then(|h| self.idx(h)) { self.bf[i].tapped = true; say!(self, "    taps {}", self.def(self.bf[i].card).name) }
                self.keep.set(0);
                if let Some(id) = palace { self.tap_palace(p, id) }
                let spent = cost.mv() - self.helped;
                if self.dead_of_barbs(p) { return }
                let unpaid = self.unpaid;
                // --- sephiroth
                if d.types & CREATURE != 0 && self.pl[p as usize].haste_next { self.pl[p as usize].haste_next = false; haste = true }
                haste |= offered.is_some_and(|o| self.def(o.0).r.offer.as_ref().is_some_and(|x| x.blitz));
                haste |= f == From::Top && self.has(p, |r| r.cast_top.is_some() && !r.top_acts);
                if let (1, Some(k)) = (x, &d.r.alt) {
                    let n = self.num(&k.tap.n, &self.ctx(p, v)) as usize;
                    for id in self.tappers(p, &k.tap, 0).into_iter().take(n) {
                        let i = self.idx(id).unwrap();
                        self.bf[i].tapped = true;
                    }
                }
                if let (From::Gy(_), Some(k), None) = (f, &d.r.flashback_tap, ruled) { self.tap_for(p, k, self.num(&k.n, &self.ctx(p, v)) as usize, card) }
                let paid = std::mem::take(&mut self.copies_paid);
                let owner = if let From::Exile(i) = f { self.pl[p as usize].exile[i].owner } else { p };
                let jump = matches!(f, From::Gy(_)) && self.pl[p as usize].jump.contains(&card);
                // --- names3
                let lent = self.any.named && if let From::Exile(i) = f { self.out_of_grave(p, i) } else { false };
                if let From::Exile(i) = f {
                    if self.pl[p as usize].exile[i].by == FOR_LIFE || named::hoarded_by(self.pl[p as usize].exile[i].by).is_some() {
                        say!(self, "    {} pays {} life", self.name(p), d.mv);
                        self.lose_life(p, d.mv);
                    }
                }
                if self.any.leaders { self.gleaned_now(p, f) }
                // --- names4
                let foretold = if let From::Exile(i) = f { self.pl[p as usize].exile[i].by & !FORETOLD_TURN == FORETOLD } else { false };
                self.take(p, f);
                // --- named (mayhem: once it has been cast it isn't the card that was discarded any more)
                if let From::Gy(_) = f { if let Some(k) = self.pl[p as usize].pitched.iter().position(|&k| k == card) { self.pl[p as usize].pitched.remove(k); } }
                // --- named
                if let Some((k, n)) = &d.r.marches { let full = d.cost.g as i32 + d.cost.x as i32 * x; self.march_away(p, card, k, (full - cost.g as i32 + *n - 1) / n) }
                // --- staples
                if let Some(w) = way { self.way_used(p, card, w) }
                self.use_discounts(p, &v);
                say!(self, "  cast {}{} for {}{}", d.name, if d.cost.x > 0 || d.r.life_x { format!(" (X={x})") } else { String::new() }, cost.mv(),
                     match f { From::Hand(_) => "", From::Cmd | From::Partner => " from the command zone", From::Exile(_) => " from exile", From::Top => " from the top of the library", From::Gy(_) => " from the graveyard" });
                self.say_energy(p, had);
                if sneak {
                    let i = self.choose_perm(p, "Return which unblocked attacker to hand?", Some(card), false, |g| g.unblocked_of(p), |g| g.returnable(p)).unwrap();
                    say!(self, "    sneak: {} returns to hand", self.def(self.bf[i].card).name);
                    // --- late
                    if d.types & PERMANENT != 0 { self.late.sneaks = self.bf[i].attacking.map(|q| (q, self.bf[i].at)) }
                    self.leave(i, How::Bounce);
                }
                let emblem = self.pl[p as usize].emblem && d.types & (INSTANT | SORCERY) != 0;
                let flash = matches!(f, From::Gy(_)) && ruled.is_none() && (d.r.flashback.is_some() || d.r.harmonize.is_some() || d.r.flashback_tap.is_some() || emblem || self.pl[p as usize].flashy.contains(&card) || self.flashes(p, card)) || jump || lent || ruled.is_some_and(|r| r.gone);
                // --- lasting (one of its copies had it)
                if let (true, None, Some(k)) = (flash, &d.r.flashback, self.pl[p as usize].flashy.iter().position(|&k| k == card)) { self.pl[p as usize].flashy.remove(k); }
                if jump {
                    self.discard_worst(p);
                    self.pl[p as usize].jump.retain(|&k| k != card);
                }
                // --- borg
                if d.r.life_x { self.lose_life(p, x) }
                // --- tally
                if let Some(a) = d.r.price.as_ref().filter(|_| !(d.r.or_kick && x == 1)) { let mut k = self.ctx(p, v); self.meet(p, a, View { id: 0, ..v }, &mut k); if k.it.id != v.id { self.sacked = Some(k.it.real).filter(|&x| x != NO_CARD) } }
                // --- staples (before another discard could take the only land)
                let land_too = matches!(f, From::Gy(_)) && ((d.r.retrace || self.retraced(p, card)) && ruled.is_none() && !emblem && !jump || ruled.is_some_and(|r| r.land));
                if land_too && d.r.discard_cost > 0 { self.discard_land(p, card) }
                if d.r.or_life > 0 && (self.pl[p as usize].hand.len() < d.r.discard_cost as usize || self.pl[p as usize].life > d.r.or_life && self.ask_by(p, "Pay life or discard?", Some(card), 2, |g, k| Pick::Text(if k == 0 { format!("Pay {} life", g.def(card).r.or_life) } else { "Discard a card".into() }), |g| !g.rather_life(p, d.r.or_life) as usize) == 0) { self.lose_life(p, d.r.or_life) } else if !(d.r.sac_instead && x == 1) {
                    for _ in 0..d.r.discard_cost { self.discard_worst(p); }
                }
                let x = if d.r.has_choice() { self.pay_choice(p, card, x) } else { x };
                self.delve_away(p, delved);
                if land_too && d.r.discard_cost == 0 { self.discard_land(p, card) }
                // --- blocks
                self.whence = Game::whence(f);
                if let (From::Gy(_), Some(k), None) = (f, &d.r.flash_price, ruled) { self.pay_price(p, k, card) }
                // --- names3
                if let (From::Gy(_), Some(a), None) = (f, &d.r.gy_price, ruled) { let mut k = self.ctx(p, v); self.meet(p, a, View { id: 0, ..v }, &mut k); }
                if let Some(r) = ruled { self.pay_road(p, card, r) }
                if let (From::Gy(_), Some((_, n)), None) = (f, &d.r.escape, ruled) { self.exile_from_gy(p, &FNum { f: Filter::default(), n: Num::Lit(*n) }, *n as usize, card) }
                let v = self.spell_view(card, p, if d.cost.x > 0 { x } else { 0 }, matches!(f, From::Hand(_)));
                // --- names3 (whose card it is)
                let v = if self.any.named { View { owner, ..v } } else { v };
                // --- named
                self.named.spent = spent;
                // --- named3
                self.named.third.from = self.whence;
                self.whence = None;
                // --- names4 (foretold: Haunting Voyage)
                if self.any.named { if foretold { self.named.four.foretold = Some(card) } else if self.named.four.foretold == Some(card) { self.named.four.foretold = None } }
                self.stack.push(OnStack { card, ctrl: p, x, mv: v.mv, target: self.aim.take(), warned: false });
                // --- xyris
                if self.any.solo && self.stack.last().is_some_and(|s| s.target.is_none()) { let t = self.solo_aim(p, card, x); if let Some(s) = self.stack.last_mut() { s.target = t } }
                if self.any.gifts { self.spent.push((card, p, spent)) }
                self.declare();
                let lost = aimed && !self.aim_paid(p);
                if lost || self.countered(p, card, x) {
                    let (by, exile) = self.countered_by.take().unwrap_or((p, false));
                    // --- named
                    if self.any.named && !self.named.seized { self.foiled(by, p) }
                    // --- named
                    let seized = std::mem::take(&mut self.named.seized);
                    let caught = self.caught(card, owner);
                    let steals = seized || self.has(by, |r| r.steal_countered);
                    let home = std::mem::take(&mut self.rebuffed);
                    let late = std::mem::take(&mut self.delayed);
                    // --- named3
                    let lapsed = std::mem::take(&mut self.named.third.lapsed);
                    if late > 0 && !steals && !caught && !flash && !matches!(f, From::Cmd | From::Partner) { say!(self, "    {} is exiled with {late} time counters", self.def(card).name); self.pl[owner as usize].suspended.push((card, late)) } else
                    if steals || caught {} else if matches!(f, From::Cmd | From::Partner) { self.go_home(p, card) } else if home && !flash { self.sent_back(owner, card) } else if lapsed && !flash { self.lapse(owner, card) } else if exile { self.pl[owner as usize].gone.push(card) } else if !flash { self.to_gy(owner, card) } else { self.pl[owner as usize].gone.push(card) }
                    self.on_cast(v, p, x, unpaid);
                    let echo = if self.any.ivy { self.on_aim(p) } else { None };
                    self.own_window(p, true, false, aimed);
                    self.settle();
                    self.on_cast_copies(p, card, x, before, paid);
                    if self.any.solo { self.solo_copies(p, card, x) }
                    if let Some(e) = echo { self.echo(p, card, x, e) }
                    self.stack.pop();
                    // --- names4
                    self.ungrown(p, card);
                    // --- staples
                    if self.arms.reverted.is_some() { self.copy_reverted() }
                    if seized { self.fizzled = false; self.aims_anew(); self.resolve_to(by, card, x, false, owner, After::Graveyard); self.settle() } else
                    if steals { self.steal_spell(by, card, p) }
                    self.fizzled = true;
                    return;
                } else {
                    self.spent_now = spent;
                    self.on_cast(v, p, x, unpaid);
                    let echo = if self.any.ivy { self.on_aim(p) } else { None };
                    self.own_window(p, true, true, aimed);
                    self.settle();
                    if self.over || !self.pl[p as usize].alive { self.stack.pop(); return }
                    // --- names4 (it goes back to hand before it resolves; with flashback into exile)
                    if self.any.named && std::mem::take(&mut self.named.four.returned) {
                        self.stack.pop();
                        say!(self, "    {} returns to {}", self.def(card).name, if flash { "exile instead of its owner's hand" } else { "its owner's hand" });
                        if flash { self.pl[owner as usize].gone.push(card) } else { self.pl[owner as usize].hand.push(card) }
                        self.fizzled = true;
                        return self.settle();
                    }
                    self.on_cast_copies(p, card, x, before, paid);
                    if self.any.solo { self.solo_copies(p, card, x) }
                    if let Some(e) = echo { self.echo(p, card, x, e) }
                    self.own_window(p, false, true, aimed);
                    if d.types & (INSTANT | SORCERY) != 0 || self.any.named && self.seers() || self.any.named && self.bf.iter().any(|m| self.def(m.card).r.copies_acts) || self.any.named && d.types & CREATURE != 0 && self.pl[p as usize].hand.iter().chain(&self.pl[p as usize].gy).any(|&k| self.def(k).copier && self.def(k).types & (INSTANT | SORCERY) != 0) { self.copy_window() }
                    if self.depth == 0 && !self.deck(p).combos.is_empty() { self.break_chain(p, card, x) }
                    // --- staples
                    if self.any.watches && self.depth == 0 { self.spring(p, Game::on_arrival(d)) }
                    let top = self.stack.pop();
                    if self.over || !self.pl[p as usize].alive { return }
                    self.from_hand = v.from_hand;
                    self.force = top.and_then(|s| s.target);
                    if aimed { if !self.still_aimed(p, card) { self.force = None; if flash { self.pl[owner as usize].gone.push(card) } else { self.to_gy(owner, card) } return self.settle() } self.lone = self.force.map(|t| (card, t)) }
                    self.aims_anew();
                    let aura = self.force.is_some() && (aimed || self.any.vren || self.any.ivy || self.seated()) && d.r.equip.as_ref().is_some_and(|q| q.aura.is_some());
                    if aura { self.aura_to = self.force.take() }
                    (self.came, self.spent_now) = (v.whence, spent);
                    let id = self.next_id;
                    // --- axonil
                    if palace.is_some() { self.crowned(p, card) }
                    // --- late
                    let to = self.late.sneaks;
                    self.resolve_to(p, card, x, haste, owner, After::Graveyard);
                    if let Some(to) = to { self.late.sneaks = None; self.sneaked(id, to) }
                    // --- named3
                    if let (true, Some(w)) = (self.any.named, way) { self.let_with(w.by, id) }
                    if let Some(k) = kid { self.kid_comes(k, id, p) }
                    if let Some(o) = offered { self.offer_comes(o.0, id, p) }
                    // --- staples (Necromancy as an instant)
                    if late { if let Some(i) = self.idx(id) { self.bf[i].zoned.brief = true } }
                    (self.came, self.spent_now) = (None, 0);
                    self.crown = 0;
                    (self.force, self.sacked, self.lone) = (None, None, None);
                    if aura { self.aura_to = None }
                    if flash { if let Some(k) = self.pl[owner as usize].gy.iter().rposition(|&c| c == card) { self.pl[owner as usize].gy.remove(k); self.pl[owner as usize].gone.push(card) } }
                    self.settle();
                    self.fizzled = false;
                    return;
                }
            }
            Action::Ability(id, k, x) => {
                let i = self.idx(id).unwrap();
                let v = self.view(i);
                let ab = self.act_at(i, k).unwrap();
                let cost = self.act_cost(p, ab, v, x);
                // --- names4
                if ab.bends { self.bend_act(p, ab, v, x, &cost) }
                let had = self.pl[p as usize].energy;
                self.keep.set(if ab.sac_f.is_some() && !ab.cost.ex { x.max(0) as u32 } else { 0 });
                // --- xyris and ivy (Hall of Echoes attacks this turn: it pays for itself only if it must)
                let rests = matches!(ab.fx.first(), Some(Fx::EchoHall)) && self.can_pay(p, &cost, Some(&v), id);
                // --- staples
                let dice = if matches!(ab.fx.first(), Some(Fx::Dice)) { Some(self.crack(p, &cost, v.card)) } else { None };
                if self.over { return }
                *self.apart.borrow_mut() = self.set_apart(p, ab, &v, x).unwrap_or_default();
                self.pay(p, &cost, Some(&v), if ab.uses_source() || rests { id } else if ab.sac_f.is_some() && !ab.cost.ex { alexios::spare(x as u32) } else { 0 });
                self.keep.set(0);
                self.apart.borrow_mut().clear();
                if self.dead_of_barbs(p) { return }
                say!(self, "  activate {}", self.def(v.card).name);
                self.say_energy(p, had);
                if let Some(i) = self.idx(id) {
                    self.bf[i].tapped |= ab.tap;
                    // --- names3
                    if ab.untap { self.bf[i].wake() }
                    self.bf[i].charge -= ab.charge;
                    self.bf[i].counters += ab.minus;
                    // --- staples
                    // --- sephiroth
                    self.bf[i].counters -= ab.plus;
                    if ab.once { self.bf[i].used |= 1 << (16 + k - ab.same as u8) }
                    if ab.ever { self.bf[i].worn_out |= 1 << k.min(63) }
                    if let Some(n) = ab.loyalty {
                        let n = n + self.loyal_plus(p) - if ab.loyalty_x { x } else { 0 };
                        let n = self.swelled(i, n, true);
                        self.bf[i].charge += n;
                        // --- named
                        if self.any.puts { self.puts(i, n, Some(p)) }
                        self.bf[i].used |= 1 << (16 + k.min(14));
                        // --- names3
                        self.was_loyal(p, id);
                    }
                    if ab.bounce { self.leave(i, How::Bounce) }
                // --- blocks (paid for with the permanent itself, a Treasure with an ability from elsewhere: only what doesn't need it any more)
                } else if ab.charge > 0 || ab.minus != 0 || ab.plus != 0 || ab.loyalty.is_some() || ab.bounce || ab.charge_x { return self.settle() }
                let mut c = self.ctx(p, v);
                c.x = if ab.cost.x > 0 || ab.cost.ex || ab.charge_x || ab.loyalty_x || ab.discard_x || ab.some_x || ab.sac_many.is_some() { x } else { 0 };
                if let Some(n) = dice { c.x = 1 + n + self.court.golds }
                if let (true, Some(i)) = (ab.charge_x, self.idx(id)) { self.bf[i].charge -= x }
                if !self.pay_extra(p, ab, v, if (ab.sac_f.is_some() || ab.station) && !ab.cost.ex { x } else { 0 }, &mut c) { return self.settle() }
                // --- blocks
                if let Some(f) = &ab.sac_many {
                    // --- staples (one of them may have paid for the mana: only so many are left)
                    if self.any.watches { c.x = c.x.min(self.many(p, f, v.id).len() as i32) }
                    self.sac_many(p, f, v, x)
                }
                // --- vren (whom it hit, before it is gone)
                if let (Some(Fx::Silence), Some(i)) = (ab.fx.first(), self.idx(id)) { c.n = self.bf[i].hit as i32 }
                if ab.sac { if let Some(i) = self.idx(id) { self.leave(i, How::Sacrifice) } }
                // --- blocks
                if ab.exile_self { if let Some(i) = self.idx(id) { self.leave(i, How::Exile) } }
                // --- named5
                if ab.sinks_self { if let Some(i) = self.idx(id) { self.leave(i, How::Bottom) } }
                // --- staples
                if self.any.watches && self.depth == 0 { self.spring(p, ab.fx.iter().collect()) }
                // --- xyris and ivy
                if self.any.ivy && (self.quashed(p, &ab.fx, &c) || self.any.named && self.warded(p, &ab.fx, &c)) { return self.settle() }
                // --- events (what triggers on that resolves first)
                if self.any.events {
                    let n = self.queue.len();
                    self.activated(p, v, ab);
                    if self.queue.len() > n { let aim = self.force.take(); self.settle(); self.force = aim; if self.over || !self.pl[p as usize].alive { return } }
                }
                // --- named
                if self.any.named { let aim = self.force.take(); self.act_copies(p, v, ab, &c); self.force = aim; if self.over || !self.pl[p as usize].alive { return } }
                // --- axonil
                self.bendable = self.any.burn || self.any.staples;
                self.run(&ab.fx, &mut c);
            }
            Action::GyAbility(g, k) => {
                let card = self.pl[p as usize].gy[g];
                let v = self.card_view(card, p);
                let ab = &self.def(card).r.act[k as usize];
                let cost = self.act_cost(p, ab, v, 0);
                let had = self.pl[p as usize].energy;
                *self.apart.borrow_mut() = self.set_apart(p, ab, &v, 0).unwrap_or_default();
                self.pay(p, &cost, None, 0);
                self.apart.borrow_mut().clear();
                if self.dead_of_barbs(p) { return }
                say!(self, "  activate {} in the graveyard", self.def(card).name);
                self.say_energy(p, had);
                if ab.exile_self { self.pl[p as usize].gy.remove(g); self.pl[p as usize].gone.push(card); self.hoarded(p) }
                let mut c = self.ctx(p, v);
                self.pay_extra(p, ab, v, 0, &mut c);
                // --- axonil
                // --- named
                if self.any.named { self.act_copies(p, v, ab, &c); if self.over || !self.pl[p as usize].alive { return } }
                self.bendable = self.any.burn || self.any.staples;
                self.run(&ab.fx, &mut c);
            }
            Action::HandAbility(h, k) => {
                let card = self.pl[p as usize].hand[h];
                let v = self.card_view(card, p);
                let ab = &self.def(card).r.act[k as usize];
                let cost = self.act_cost(p, ab, v, 0);
                self.pay(p, &cost, None, 0);
                if self.dead_of_barbs(p) { return }
                self.pl[p as usize].hand.remove(h);
                if let Some(Fx::Suspend { n }) = ab.fx.first() {
                    say!(self, "  suspend {}", self.def(card).name);
                    self.pl[p as usize].suspended.push((card, *n));
                // --- blocks
                } else if let Some(Fx::Foretell) = ab.fx.first() {
                    say!(self, "  foretell a card");
                    self.pl[p as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: p, any: false, by: FORETOLD | self.turn });
                } else if let Some(Fx::Plot) = ab.fx.first() {
                    say!(self, "  plot {}", self.def(card).name);
                    self.pl[p as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: true, owner: p, any: false, by: PLOTTED | self.turn });
                } else if let Some(Fx::PutSelf) = ab.fx.first() {
                    say!(self, "  put {} onto the battlefield", self.def(card).name);
                } else if ab.exile_self {
                    say!(self, "  exile {} from hand", self.def(card).name);
                    self.pl[p as usize].gone.push(card);
                } else {
                    say!(self, "  discard {} for its ability", self.def(card).name);
                    self.to_gy(p, card);
                    self.discarded(p, card);
                }
                let mut c = self.ctx(p, v);
                // --- axonil
                // --- named
                if self.any.named && !matches!(ab.fx.first(), Some(Fx::Suspend { .. } | Fx::Foretell | Fx::Plot | Fx::PutSelf)) { self.act_copies(p, v, ab, &c); if self.over || !self.pl[p as usize].alive { return } }
                self.bendable = self.any.burn || self.any.staples;
                self.run(&ab.fx, &mut c);
            }
            Action::Equip(e, t) => {
                let i = self.idx(e).unwrap();
                let q = self.def(self.bf[i].card).r.equip.as_ref().unwrap();
                let v = self.view(i);
                let cost = self.equip_cost(p, e, q, t);
                // --- events
                if self.any.events { self.emit(Ev::Activates, v, p) }
                let had = self.pl[p as usize].energy;
                self.pay(p, &cost, Some(&v), alexios::spare(t));
                if let (true, Some(i)) = (q.once, self.idx(e)) { self.bf[i].used |= 1 << 31 }
                // --- names4
                if t != 0 && q.life > 0 { self.lose_life(p, q.life) }
                // --- named
                if t != 0 { self.named.equips[p as usize & 7] += 1 }
                if t == 0 {
                    // (paid for with the permanent itself)
                    let Some(i) = self.idx(e) else { return self.settle() };
                    say!(self, "  unattach {}", self.def(self.bf[i].card).name);
                    self.say_energy(p, had);
                    self.bf[i].attached = 0;
                    return self.settle();
                }
                // (its cost may have been paid with the creature itself: a sacrifice for mana)
                let (Some(i), Some(j)) = (self.idx(e), self.idx(t)) else { return self.settle() };
                say!(self, "  equip {} to {}", self.def(self.bf[i].card).name, self.def(self.bf[j].card).name);
                self.say_energy(p, had);
                // --- named (it has become a target: an illusion is gone before that)
                if self.any.named && self.shatters(j) { return self.settle() }
                // --- late
                if self.any.tells || self.any.late { if self.touched(j, p, 0).is_none() { return self.settle() } }
                let Some(i) = self.idx(e) else { return self.settle() };
                self.bf[i].attached = t;
            }
            Action::Cycle(h) => {
                let card = self.pl[p as usize].hand.remove(h);
                let k = self.cycle_cost(p, card, *self.def(card).r.cycle.as_ref().unwrap());
                self.pay(p, &k, None, 0);
                say!(self, "  cycle {}", self.def(card).name);
                self.to_gy(p, card);
                self.discarded(p, card);
                // --- late
                if self.any.tells { self.cycled(p, card) }
                let own = &self.def(card).r.cycle_do;
                match &self.def(card).r.cycle_to {
                    _ if !own.is_empty() => {
                        let v = self.card_view(card, p);
                        let mut c = self.ctx(p, v);
                        self.run(own, &mut c);
                    }
                    None => self.draw(p, 1),
                    Some(f) => {
                        self.before_search(p);
                        // --- staples
                        if self.any.seeks && self.searched(p, f, 1, Some(card)) { return self.settle() }
                        if let Some(k) = self.search_pick(p, f, 0, Some(card), "Search your library for which card?", false) {
                            let c = self.pl[p as usize].library.remove(k);
                            self.pl[p as usize].hand.push(c);
                        }
                        let mut l = std::mem::take(&mut self.pl[p as usize].library);
                        self.rng.shuffle(&mut l);
                        self.pl[p as usize].plan = None;
                        self.pl[p as usize].library = l;
                        self.pl[p as usize].stacked.clear();
                    }
                }
            }
        }
        self.settle();
    }
    /// A free spell (discover, hideaway): still a cast, so cast triggers happen.
    fn resolve_spell(&mut self, p: u8, card: CardId, x: i32, haste: bool) {
        let _ = x;
        self.cast_free(p, card, p, After::Graveyard, false, haste);
    }
    pub fn resolve_spell_inner(&mut self, p: u8, card: CardId, x: i32, haste: bool) {
        self.aims_anew();
        self.resolve_to(p, card, x, haste, p, After::Graveyard);
    }
    /// Each opponent in turn may counter the spell (and that counterspell may be countered). Not while a pilot tries a
    /// play: it doesn't know the others' hands.
    fn countered(&mut self, p: u8, card: CardId, x: i32) -> bool {
        let was = std::mem::take(&mut self.only_snatch);
        self.snatched = None;
        self.named.seized = false;
        let out = self.countered_now(p, card, x);
        self.only_snatch = was;
        // --- staples
        let out = if self.any.arms { self.after_answers(out) } else { out };
        // --- vren
        if self.any.vren && !out { self.dress_for_spell(p, card, x) }
        out
    }
    fn countered_now(&mut self, p: u8, card: CardId, x: i32) -> bool {
        let sure = std::mem::take(&mut self.sure) || self.all_sure();
        // --- staples
        if self.any.staples {
            let sure = sure || self.pl[p as usize].sure_next || self.named.third.sure >> (p & 7) & 1 == 1 && self.def(card).types & (INSTANT | SORCERY) != 0;
            let safe = self.def(card).kw & UNCOUNTERABLE != 0 || sure || self.pl[p as usize].veil || self.has(p, |r| r.sure_spells) || self.kept_safe(p, card) || self.any.bloom && self.beast_safe(p, card);
            if !safe && self.unpaid && self.freeloads(p, card) { return true }
            // --- named
            if self.any.named && self.foiled_first(p, card, x) && !safe { return true }
            if safe && self.depth == 0 { return self.only_snatched(p, card, x) }
        }
        if self.any.birds && self.depth == 0 && (self.def(card).kw & UNCOUNTERABLE != 0 || sure || self.pl[p as usize].veil || self.has(p, |r| r.sure_spells) || self.kept_safe(p, card) || self.any.bloom && self.beast_safe(p, card)) { return self.only_snatched(p, card, x) }
        if self.def(card).kw & UNCOUNTERABLE != 0 || self.depth > 0 || sure || self.pl[p as usize].veil || self.has(p, |r| r.sure_spells) || self.kept_safe(p, card) || self.any.bloom && self.beast_safe(p, card) { return false }
        // --- names4
        if self.any.named && self.balanced(p, card, x) { return true }
        let v = self.spell_view(card, p, x, false);
        // --- named3
        let v = if self.any.named { View { whence: self.named.third.from, ..v } } else { v };
        for q in self.opps(p) {
            if self.is_human(q) { if let Some(x) = self.human_counter(q, p, card, x, &v) { return x } continue }
            // --- staples
            if self.any.arms && self.repels(q, p, card, x, &v) { return true }
            while let Some(h) = self.counterspell(q, p, &v) {
                let k = self.pl[q as usize].hand[h];
                let back = v.types & INSTANT != 0 && self.def(card).r.spell.iter().any(|f| matches!(f, Fx::Counter { .. })) && self.def(k).r.spell.iter().any(|f| matches!(f, Fx::Counter { answer: true, .. }));
                if self.pl[p as usize].veiled && self.def(k).colors & 6 != 0 { break }
                if !(if back { self.wants_back(q) } else { self.wants_counter(q, p, card, x) }) { break }
                say!(self, "  {} responds:", self.name(q));
                let x = self.counter_way(q, p, &v, h);
                self.act(q, Action::Cast(From::Hand(h), x));
                // (who has died of casting it takes it along)
                if self.over { return false }
                if !self.pl[q as usize].alive { break }
                if !self.fizzled && self.veil_answers(p, k) { continue }
                if !self.fizzled && self.summer_answers(p) { return false }
                if !self.fizzled && !self.pays_off(q, k, p, x) { return true }
            }
            if self.counter_by_ability(q, p, card, x, &v) { return true }
        }
        false
    }
    /// Crews Vehicles that hit harder than what has to be tapped for them.
    fn crew_vehicles(&mut self) {
        let p = self.active;
        // (a person does it in the first main phase)
        if self.is_human(p) { return }
        let stony = self.law & STONY != 0;
        for id in self.bf.iter().filter(|m| m.ctrl == p && (!stony || self.def(m.card).r.saddle)).map(|m| m.id).collect::<Vec<_>>() {
            let Some(use_) = self.crew_plan(id).filter(|c| c.1).map(|c| c.0) else { continue };
            let i = self.idx(id).unwrap();
            say!(self, "  {} {}", if self.def(self.bf[i].card).r.saddle { "saddle" } else { "crew" }, self.def(self.bf[i].card).name);
            let crew = use_.clone();
            for c in use_ {
                let k = self.idx(c).unwrap();
                self.bf[k].tapped = true;
            }
            self.bf[i].crewed = true;
            // --- late
            if self.any.jots { self.late.crews.extend(crew.iter().map(|&x| (id, x))) }
        }
        self.refresh();
    }
    /// The creatures that would crew it at the least cost to the attack, and whether it hits harder than they would.
    pub(crate) fn crew_plan(&self, id: u32) -> Option<(Vec<u32>, bool)> {
        let m = &self.bf[self.idx(id)?];
        let (p, n) = (m.ctrl, self.crew_of_mech(m)?);
        if m.crewed || m.tapped || self.rodded(p) { return None }
        let mut crew: Vec<(i32, i32, u32)> = self.bf.iter().filter(|c| c.ctrl == p && c.id != id && !c.tapped && c.types & CREATURE != 0 && self.crew_power(c) > 0)
            .map(|c| (if self.can_attack(c) { c.p } else { 0 }, self.crew_power(c), c.id)).collect();
        crew.sort();
        let (mut got, mut lost, mut use_) = (0, 0, vec![]);
        for (l, pw, c) in crew {
            if got >= n { break }
            got += pw;
            lost += l;
            use_.push(c);
        }
        // --- late (what a Mount gains by it)
        let worth = if self.def(m.card).r.saddle { 3 } else { m.p + if m.kw & FLYING != 0 { 2 } else { 0 } };
        (got >= n).then_some((use_, lost < worth && !(m.sick && m.kw & HASTE == 0)))
    }

    // ---- turns
    pub fn begin_turn(&mut self) {
        self.turn += 1;
        self.phase = Phase::Main1;
        self.aside = true;
        let p = self.active;
        // --- lasting
        self.pl[p as usize].rules.retain(|r| r.until != Till::Next || r.whose.is_some());
        // --- names3
        for q in &mut self.pl { q.rules.retain(|r| r.whose != Some(p)) }
        self.stats.turns[p as usize] += 1;
        self.stats.hit = [255; 4];
        self.no_longer_passes(p);
        self.casts = 0;
        self.phase_in(p);
        // --- kastral
        if self.any.birds { for q in &mut self.pl { q.calm = false } self.pl[p as usize].aegis = None }
        // --- staples
        if self.any.staples { self.staples_turn(p) }
        (self.arms.combats, self.arms.flicked) = (0, vec![]);
        if self.any.zones { self.zones_turn() }
        if self.any.leaders || self.any.mills { self.court_turn() }
        // --- named
        if self.any.named { self.named_turn(p) }
        // --- late
        if self.any.tells || self.any.late { self.late_turn() }
        for m in &mut self.bf { if m.goad.is_some_and(|q| q == p || !self.pl[q as usize].alive) { m.goad = None } }
        for q in 0..self.pl.len() as u8 { if !self.pl[q as usize].alive { for m in &mut self.bf { m.goaded &= !(1 << q) } } }
        self.infested = 0;
        // --- vren
        (self.vanish, self.leaving, self.leaves_late, self.rung, self.in_end) = ([0; 4], [0; 4], false, false, false);
        if self.any.vren {
            for i in 0..self.bf.len() {
                let over = |q: Option<u8>| q.is_some_and(|q| q == p || !self.pl[q as usize].alive);
                let (a, b) = (over(self.bf[i].numb), over(self.bf[i].woken));
                if a { self.bf[i].numb = None }
                if b { self.bf[i].woken = None }
            }
            for q in &mut self.pl { q.moon.clear(); q.hushed &= !(1 << p) }
        }
        for q in &mut self.pl {
            q.veiled = false;
            q.spells = 0;
            (q.cast_all, q.cast_non, q.cast_mv) = (0, 0, 0);
            q.dmg_turn = 0;
            q.entered = 0;
            q.drawn = 0;
            q.landed = 0;
            // --- sephiroth
            (q.raiders, q.haste_next) = (0, false);
            (q.golds, q.sure_beasts) = (0, false);
        }
        // --- blocks
        if self.any.bloom || self.any.wounds { self.bloom_turn(p) }
        for q in &mut self.pl {
            q.palms.clear();
            q.fallen.clear();
            (q.cast_peak, q.newcomers) = (0, 0);
            q.next_less.clear();
            q.attacked = 0;
            q.energy_paid = 0;
            q.times = 1;
            q.loot.clear();
            q.hits.clear();
            (q.veil, q.cast_colors, q.loops, q.endless) = (false, 0, 0, false);
            // --- irenicus
            q.healed = false;
            // --- blocks
            q.expended = 0;
            // --- axonil
            (q.woke_at, q.gained, q.scorched, q.seared, q.parched) = (q.life, 0, 0, 0, false);
        }
        self.spent.clear();
        self.past.clear();
        self.fog = false;
        self.followed.clear();
        self.wake = 0;
        self.more.clear();
        self.no_block.clear();
        (self.back, self.throttle, self.died, self.deaths) = (None, false, false, 0);
        self.bleeding = 0;
        self.pl[p as usize].land_drops = 1;
        self.pl[p as usize].levy = 0;
        for q in &mut self.pl { q.flash = false }
        for i in 0..self.bf.len() { if self.bf[i].detained.is_some_and(|q| q == p || !self.pl[q as usize].alive) { self.bf[i].detained = None } }
        let frozen: Vec<u32> = if self.monarch == Some(p) { vec![] } else {
            self.bf.iter().filter(|a| a.attached != 0 && self.def(a.card).r.frozen).map(|a| a.attached)
                .filter(|&t| self.bf.iter().any(|m| m.id == t && m.ctrl == p && m.tapped)).collect()
        };
        let mut held = if self.any.stay { self.kept_tapped(p) } else { vec![] };
        // --- names4, named3 (one land; one nonbasic land: of those that may untap at all)
        if self.any.stay { held.extend(self.lands_held(p)) }
        held.extend(self.wintry(p, &held));
        // --- named5
        if self.any.named { held.extend(self.tied_up()) }
        let mut woke: Vec<u32> = vec![];
        for m in &mut self.bf {
            m.triple.retain(|&q| q != p);
            if m.ctrl == p {
                let was = m.tapped && !held.contains(&m.id);
                m.woke = m.woke.saturating_add(m.tapped as u8);
                m.tapped = false;
                m.sick = false;
                // --- giada
                // --- sai
                // (Fall from Favor is handled after this loop)
                // --- gisa
                // --- ghalta
                if m.stun > 0 && was {
                    m.stun -= 1;
                    m.tapped = true;
                }
                if !m.blank { self.pl[p as usize].land_drops += ivy::card_in(self.db, &self.piles, m.card).r.extra_lands }
                // --- named
                m.tilled = false;
                // --- zaffai
                // --- borg
                // --- satya
                // --- gornog
                if std::mem::take(&mut m.exerted) && was { m.tapped = true }
                // --- hermes
                // --- wort
                // --- sidisi
                // --- brago
                // --- hapatra
                // --- alexios
                if held.contains(&m.id) { m.tapped = true }
                // --- blocks
                if was && m.kw & CANT_UNTAP != 0 { m.tapped = true }
                // --- lightpaws
                // --- shigeki
                // --- irenicus
                // --- loki
                // --- magar
                if was && !m.tapped { woke.push(m.id) }
                // --- xyris
                // --- alena
                // --- kastral
                // --- end
            }
            m.attacked = false;
            m.strikes = 0;
            if m.guise.0 != 0 && m.guise.1 == p { m.guise = (0, 0) }
            // --- blocks
            if !m.blank { self.pl[p as usize].land_drops += ivy::card_in(self.db, &self.piles, m.card).r.all_lands }
            m.used = 0;
            m.hit = 0;
            m.goaded &= !(1 << p);
            if frozen.contains(&m.id) { m.tapped = true }
        }
        // --- borg
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl == p || !m.tapped { continue }
            let q = m.ctrl;
            let free = self.bf.iter().any(|k| k.ctrl == q && !k.blank && self.def(k.card).r.untap_others.as_ref().map_or(false, |f| self.fits(f, &self.view(i), q, k.id)))
                // --- named5 (an emblem: Teferi, Who Slows the Sunset)
                || self.any.named && self.rulings_for(q).iter().any(|&k| self.def(k).r.untap_others.as_ref().is_some_and(|f| self.fits(f, &self.view(i), q, 0)));
            if free { self.bf[i].wake() }
        }
        let v = self.card_view(self.deck(p).commander, p);
        if self.log.is_some() {
            let lives: Vec<String> = self.pl.iter().map(|q| if q.alive { q.life.to_string() } else { "-".into() }).collect();
            let s = format!("== turn {} (round {}) {} | life {}", self.turn, (self.turn - 1) / self.pl.len() as u32 + 1, self.name(p), lives.join("/"));
            self.put_line(s);
        }
        // --- magar
        // --- named5
        if self.any.named { self.woke_up(woke.len()) }
        for id in woke {
            let Some(i) = self.idx(id) else { continue };
            if self.def(self.bf[i].card).trig_mask & 1 << Ev::Untaps as u32 != 0 && !self.bf[i].tapped { self.emit(Ev::Untaps, self.view(i), p) }
        }
        // --- sidisi
        self.before_draws(p, Ev::Upkeep);
        if self.any.gifts { self.come_over(p) }
        self.emit(Ev::Upkeep, v, p);
        self.emit(Ev::AnyUpkeep, v, p);
        // --- names4
        if self.any.named && self.named.four.initiative == Some(p) { self.settle(); self.initiative_upkeep(p) }
        // --- staples (its player puts the Pact's trigger first, before a Mystic Remora or a Mana Vault asks for mana)
        if self.any.staples && !self.pl[p as usize].owes.is_empty() && self.can_pay(p, &self.debts(p, Cost::default()), None, 0) { self.upkeep_debts(p) }
        self.settle();
        if self.any.shigeki || self.any.staples { self.upkeep_costs(p) }
        // --- staples
        if self.any.staples { self.hush_upkeep(p) }
        // --- named
        if self.any.named { self.chant_upkeep(p) }
        self.tick_suspended();
        self.draw_later();
        // --- blocks
        self.ripen(&[Soon::Upkeep, Soon::MyUpkeep]);
        // --- named3 (Paradox Haze)
        if self.any.late { self.more_upkeeps(p) }
        if self.over || !self.pl[p as usize].alive { return }
        // --- staples
        if !(self.any.zones && self.no_draw_step(p)) {
        self.step_draw = Some(p);
        self.draw(p, 1);
        self.step_draw = None;
        self.emit(Ev::DrawStep, v, p);
        }
        if self.log.is_some() {
            let hand: Vec<&str> = self.pl[p as usize].hand.iter().map(|&c| self.def(c).name.as_str()).collect();
            let s = format!("  hand: {}", hand.join(", "));
            self.put_line(s);
        }
        self.settle();
        // the main phase begins
        self.aside = false;
        // Sagas after the draw step
        let sagas: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !self.def(m.card).r.chapters.is_empty()).map(|m| m.id).collect();
        for id in sagas {
            if let Some(i) = self.idx(id) {
                let was = self.bf[i].charge;
                let n = self.swelled(i, 1, true);
                self.bf[i].charge += n;
                // --- named
                if self.any.puts { self.puts(i, n, Some(p)) }
                self.chapters(id, was + 1);
                self.settle();
            }
        }
        if self.over || !self.pl[p as usize].alive { return }
        self.paradigms(p);
        self.sculpted(p);
        // --- staples
        if self.pl[p as usize].rad > 0 { self.rads(p); if self.over || !self.pl[p as usize].alive { return } }
        self.emit(Ev::Main, v, p);
        // --- named5
        if self.any.named { self.emit(Ev::AnyMain, v, p) }
        self.settle();
    }
    pub fn end_turn(&mut self) {
        let p = self.active;
        self.aside = true;
        // --- staples
        if self.any.zones { self.lay_cards(p) }
        self.before_end_step();
        // --- vren
        if self.any.vren { self.flash_leader() }
        (self.leaves_late, self.in_end) = (true, true);
        self.before_draws(p, Ev::End);
        if self.pl[p as usize].alive && !self.over {
            let burn: i32 = self.pl[p as usize].exile.iter().map(|e| e.burn).sum();
            if burn > 0 {
                let v = self.card_view(self.deck(p).commander, p);
                let v = View { commander: false, ..v };
                say!(self, "  {burn} damage to each opponent for unplayed exiled cards");
                for q in self.opps(p) { self.dmg_player(q, burn, &v, false) }
                for e in &mut self.pl[p as usize].exile { e.burn = 0 }
            }
            let v = self.card_view(self.deck(p).commander, p);
            // --- names4
            if self.any.named { for i in 0..self.bf.len() { if self.bf[i].until.is_some_and(|h| h != How::Bounce) && self.view(i).token && self.bf[i].types & CREATURE != 0 && self.has(self.bf[i].ctrl, |r| r.keeps_tokens) { self.bf[i].until = None } } }
            while let Some((i, how)) = self.bf.iter().enumerate().find_map(|(i, m)| Some((i, m.until.filter(|_| m.court.fee.is_none() || m.ctrl == p)?))) {
                // --- staples
                if self.bf[i].court.fee.is_some() && self.pays_fee(i) { continue }
                if self.bf[i].ransom && self.pay_ransom(i) { continue }
                if self.bf[i].warped == 1 { self.bf[i].warped = 2 }
                self.leave(i, how);
            }
            // --- names2
            if self.any.named { self.sent_home() }
            self.creatures_return();
            self.cards_come_back();
            self.leaves_late = false;
            self.emit(Ev::End, v, p);
            self.emit(Ev::AnyEnd, v, p);
            // --- named
            if self.any.named { self.last_ends(p) }
            // --- blocks
            self.ripen(&[Soon::End, Soon::MyEnd]);
            // --- staples
            if self.any.zones { self.laid_to_hand(p) }
            if self.any.vren { self.before_rats() }
            self.settle();
            self.rung = true;
            if self.monarch == Some(p) && self.pl[p as usize].alive { self.draw(p, 1) }
            self.settle();
        }
        // --- names3 (another end step)
        if self.named.more.ends == 1 && self.pl[p as usize].alive && !self.over { self.named.more.ends = 2; return self.end_turn() }
        // still the end step: damage and boosts from this turn count
        (self.leaves_late, self.rung) = (false, true);
        self.end_step = true;
        self.end_step_instants();
        self.rest_of_turn()
    }
    /// The end of the turn once nobody does anything more in the end step.
    pub(crate) fn rest_of_turn(&mut self) {
        let p = self.active;
        self.end_step = false;
        if self.pl[p as usize].alive && !self.over {
            let free = self.pl[p as usize].boundless || /* --- late */ self.any.late && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.no_max_all) || self.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.no_max_hand) || self.any.lasting && self.has(p, |r| r.no_max_hand);
            let most = if self.any.bloom { self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.max_hand).max().unwrap_or(0).max(7) as usize } else { 7 };
            // --- named
            let most = most.saturating_sub(self.hand_less(p));
            if !free { self.discard(p, self.pl[p as usize].hand.len().saturating_sub(most)) }
        }
        // --- staples
        if self.any.zones { self.cleanup_goes() }
        // Leyline Tyrant: red mana stays, so everything left is tapped for it
        for i in 0..self.pl.len() {
            let keep = self.bf.iter().any(|m| m.ctrl == i as u8 && self.def(m.card).r.keep_red);
            let red = if keep { self.pl[i].pool[3] } else { 0 };
            let was = self.pl[i].pool;
            self.pl[i].pool = [0, 0, 0, red, 0, 0];
            // --- names4
            self.pl[i].pool = self.pool_after(i, was, self.pl[i].pool);
            if i as u8 == p { self.bank(p) }
            // --- tally
            self.pl[i].tied.clear();
            if keep && i as u8 == p {
                let s: Vec<(usize, i32)> = self.sources(p, None, 0).iter().filter(|s| s.mask & 8 != 0 && !s.sac).map(|s| (s.i, s.n)).collect();
                for (k, n) in s {
                    self.bf[k].tapped = true;
                    self.pl[i].pool[3] += n;
                    self.prick(p, k);
                }
            }
            let turn = self.turn;
            let q = &mut self.pl[i];
            (q.pool_spells, q.pool_stays, q.pool_keeps) = (0, 0, [0; 6]);
            (q.grace, q.hexed, q.no_dmg) = (None, false, 0);
            // --- lasting
            q.rules.retain(|r| match r.until { Till::Eot => false, Till::MyEnd => i as u8 != p || r.made == turn, _ => true });
            q.surge.clear();
            q.jump.clear();
            q.flashy.clear();
            q.pierce = false;
            // --- names3
            q.exile.retain(|e| e.by != names3::BURIED && !named5::muggable(e.by));
            let gone: Vec<(CardId, u8, bool)> = q.exile.iter().filter(|e| e.until <= turn && e.by != VOIDED).map(|e| (e.card, e.owner, e.by == loki::MILLED)).collect();
            // --- sephiroth
            let again: Vec<CardId> = q.exile.iter().filter(|e| e.until <= turn && e.by == sephiroth::CHAINED).map(|e| e.card).collect();
            q.chained.extend(again);
            for e in self.pl[i].exile.iter().filter(|e| e.until <= turn && e.by == VOIDED).map(|e| (e.card, e.owner)).collect::<Vec<_>>() { self.pl[e.1 as usize].void.push(e.0) }
            for (c, o, milled) in gone { if milled { self.to_gy(o, c) } else { self.pl[o as usize].gone.push(c) } }
            self.pl[i].exile.retain(|e| e.until > turn);
        }
        for m in &mut self.bf {
            m.dmg = 0;
            m.deathtouched = false;
            (m.tp, m.tt, m.tkw, m.tbase, m.tsub, m.crewed) = (0, 0, 0, None, 0, false);
            (m.tset, m.sized) = ([0, 0], None);
            (m.rebound, m.spoiled) = (None, false);
            m.shield = 0;
            // --- lasting
            if let Some(v) = &mut m.given { v.retain(|g| g.1); if v.is_empty() { m.given = None } }
            // (a merged permanent has no `orig` of its own: what its number stands for may be more than the database has)
            if !m.stays && !m.turned { if let Some(o) = m.orig.filter(|&o| self.db.cards.get(o as usize).is_none_or(|c| c.back != Some(m.card))) { (m.card, m.orig) = (o, None) } }
            // --- xyris and ivy
            (m.fist, m.twist, m.insight) = (false, false, 0);
            if std::mem::take(&mut m.echoing) { (m.common, m.imprint) = (false, None) }
            (m.tprot, m.tsafe, m.brief, m.robot, m.tshun, m.ttoxic) = (0, 0, 0, false, 0, 0);
            m.lost = 0;
            (m.fire, m.singed) = (0, false);
            m.csub = m.csub_after;
            Game::own_type(m);
            // --- blocks
            m.shapes.retain(|s| s.lasting);
            (m.ticks, m.shy) = (0, 0);
            // (a double-faced card stays the land it was played as)
        }
        // --- xyris and ivy
        for q in &mut self.pl { q.many_legends = false }
        // --- staples
        for q in &mut self.pl { q.fixed = None }
        self.tides = 0;
        self.claims_end(|c| c.1);
        // --- named
        if self.any.named { self.named_ends(p) }
        self.settle();
        self.pass_turn()
    }
    fn pass_turn(&mut self) {
        let n = self.pl.len() as u8;
        if !self.over {
            // extra turns, then on from whoever's turn it was
            while let Some(p) = self.extra_turns.pop() {
                if !self.pl[p as usize].alive { continue }
                // --- staples
                if self.any.watches && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.no_extra) { say!(self, "{} skips an extra turn", self.name(p)); self.named.last_skipped(p); continue }
                // --- named
                self.named.last_begins(p);
                if self.resume.is_none() { self.resume = Some(self.active) }
                self.active = p;
                return;
            }
            if let Some(p) = self.resume.take() { self.active = p }
            loop {
                self.active = (self.active + 1) % n;
                if self.pl[self.active as usize].alive { break }
                // --- vren (that turn would have begun now)
                for q in &mut self.pl { q.hushed &= !(1 << self.active) }
            }
        }
    }
    /// The end step: keep the token by paying energy equal to its mana value?
    fn pay_ransom(&mut self, i: usize) -> bool {
        let (id, p, mv) = (self.bf[i].id, self.bf[i].ctrl, self.def(self.bf[i].card).mv);
        if self.pl[p as usize].energy < mv { return false }
        let go = |g: &mut Game, k: usize| if let (0, Some(i)) = (k, g.idx(id)) {
            say!(g, "  {} keeps the copy of {}", g.name(p), g.def(g.bf[i].card).name);
            g.spend_energy(p, mv);
            (g.bf[i].until, g.bf[i].ransom) = (None, false);
        } else if let Some(i) = g.idx(id) {
            (g.bf[i].until, g.bf[i].ransom) = (None, false);
            say!(g, "    Sacrifice {}", g.def(g.bf[i].card).name);
            g.leave(i, How::Sacrifice)
        };
        let (card, title) = (self.bf[i].card, format!("Pay {mv} energy to keep it?"));
        let k = self.ask_each(p, &title, Some(card), 2, |_, k| Pick::Text(["Pay", "Sacrifice it"][k].into()), &go);
        go(self, k);
        true
    }
    /// From wherever this turn is to its end.
    pub fn finish_turn(&mut self) {
        let p = self.active;
        let ok = |g: &Game| !g.over && g.pl[p as usize].alive && !g.named.third.ended;
        while ok(self) {
            if !self.passed { if self.phase == Phase::Combat { self.combats(None) } else { self.main_phase() } }
            self.passed = false;
            if !self.next_phase() { break }
        }
        // (a person has had their second main phase)
        let person = self.is_human(p);
        if self.phase == Phase::Combat && ok(self) && !person {
            self.combats(None);
            self.phase = Phase::Main2;
        }
        let again = if ok(self) { self.bf.iter().filter(|m| (m.ctrl == p || m.mark == Some(p)) && !m.blank && { let r = &self.def(m.card).r; r.second_beginning && (if r.cursed.is_empty() { m.ctrl == p } else { m.mark == Some(p) }) }).count() } else { 0 };
        if ok(self) && !self.passed && !person { self.main_phase() }
        for _ in 0..again { if ok(self) { self.beginning_again(p) } }
        self.passed = false;
        self.phase = Phase::Main2;
        // --- named3
        if self.named.third.ended { self.end_combat(); return self.rest_of_turn() }
        self.end_turn();
    }
    pub fn play(&mut self) { self.play_from(|_| {}) }
    /// `each`: sees the game before every turn (a clone of it goes on in the same way).
    pub fn play_from(&mut self, mut each: impl FnMut(&mut Game)) {
        // (a loop that makes a crowd every turn against a lock that nobody breaks: a draw at any table. Most such boards do end: somebody runs out
        // of life or of cards, but it takes rounds)
        while !self.over && self.turn < self.set.max_turns {
            each(self);
            // --- vren
            if self.any.vren && self.turn == 0 { self.openings() }
            // --- staples
            if self.any.staples && self.turn == 0 { self.lucky() }
            self.crowd = if self.bf.len() > 150 { self.crowd + 1 } else { 0 };
            if self.crowd > CROWD { say!(self, "!! no end in sight"); break }
            self.begin_turn();
            self.finish_turn();
        }
    }

    // ---- combat
    /// One combat after another while effects add them; `first`: attacks already chosen (Monte Carlo).
    pub fn combats(&mut self, first: Option<Vec<(u32, u8)>>) {
        self.empty_pools();
        if first.is_none() { self.crew_vehicles() }
        let mut next = first;
        let mut n = 0;
        if self.wake > 0 { self.wake_up() }
        loop {
            self.arms.combats += 1;
            // --- names4
            if self.any.named { self.land_combat(n > 0) }
            let att = match next.take() {
                Some(a) => a,
                None => {
                    self.untap_attackers();
                    // --- vren
                    if self.any.vren { self.dress_before_combat() }
                    let v = self.card_view(self.deck(self.active).commander, self.active);
                    self.emit(Ev::Combat, v, self.active);
                    self.settle();
                    if self.over || !self.pl[self.active as usize].alive { break }
                    // --- named
                    if self.any.named { self.rampage() }
                    self.choose_attacks()
                }
            };
            if !att.is_empty() { self.combat(&att) }
            if self.extra_combat == 0 || self.over || !self.pl[self.active as usize].alive || n > self.most_combats() { break }
            self.extra_combat -= 1;
            n += 1;
            if n == 5 { self.mark(self.active, "five or more combats in a row") }
        }
        self.extra_combat = 0;
        // --- names4
        self.named.four.only_lands = false;
        self.empty_pools();
    }
    /// Unspent mana goes away between phases (but red with Leyline Tyrant).
    fn empty_pools(&mut self) {
        for i in 0..self.pl.len() {
            let keep = self.rare(KEEP_RED).any(|m| m.ctrl == i as u8);
            let red = if keep { self.pl[i].pool[3] } else { self.pl[i].pool_stays };
            let was = self.pl[i].pool;
            self.pl[i].pool = [0, 0, 0, red, 0, 0];
            // --- names4
            self.pl[i].pool = self.pool_after(i, was, self.pl[i].pool);
            // --- tally
            self.pl[i].tied.retain(|t| t.2.lasts);
            if self.pl[i].pool_keeps != [0; 6] { for k in 0..6 { self.pl[i].pool[k] = self.pl[i].pool[k].max(self.pl[i].pool_keeps[k]) } }
            self.pl[i].pool_spells = 0;
        }
    }
    pub fn can_attack(&self, m: &Perm) -> bool {
        m.types & CREATURE != 0 && m.ctrl == self.active && !m.tapped && (!m.sick || m.kw & HASTE != 0 || self.rushes(m, None))
            && !(self.named.four.only_lands && m.types & LAND == 0) && (m.kw & CANT_ATTACK == 0 || self.any.named && m.kw & DEFENDER != 0 && self.grudges(m, None)) && (m.kw & NOT_ITS_OWNER == 0 || self.opps(m.ctrl).iter().any(|&q| self.may_attack(m, q)))
    }
    pub fn combat(&mut self, att: &[(u32, u8)]) {
        let p = self.active;
        // --- named3
        self.named.third.tight = 0;
        let mut list = vec![];
        let allowed;
        // --- named5
        let led = if self.any.named { self.led_attack(att) } else { None };
        let att = led.as_deref().unwrap_or(att);
        let att = if self.any.limits { allowed = self.within_limits(att); &allowed[..] } else { att };
        for &(id, q) in att {
            let Some(i) = self.idx(id) else { continue };
            if self.bf[i].sick && self.bf[i].kw & HASTE == 0 && !self.rushes(&self.bf[i], Some(q)) { continue }
            if (self.any.shigeki || self.any.arms) && self.kept_off(i, q) { continue }
            // the attack tax is paid creature by creature; those that can't pay stay home
            let tax = self.attack_tax(q) + self.counter_toll(i, q);
            if tax > 0 {
                let k = Cost { c: [0; 5], g: tax as u8, ..Cost::default() };
                let own = self.bf[i].id;
                if !self.can_pay(p, &k, None, own) {
                    if self.is_human(p) { say!(self, "  {} stays home: no {tax} mana to pay for the attack", self.def(self.bf[i].card).name) }
                    continue;
                }
                self.pay(p, &k, None, own);
            }
            // --- names2 (Norn's Annex: {W/P} for each)
            let toll = self.attack_toll(q);
            if toll > 0 {
                let k = Cost { h: (64 | 1, toll as u8), ..Cost::default() };
                let own = self.bf[i].id;
                if !self.can_pay(p, &k, None, own) || self.pl[p as usize].life <= 2 * toll && !self.is_human(p) { say!(self, "  {} stays home: {{W}} or 2 life would have to be paid", self.def(self.bf[i].card).name); continue }
                self.pay(p, &k, None, own);
            }
            if self.any.named && self.idx(id).is_some_and(|i| !self.bf[i].blank && self.def(self.bf[i].card).r.once_each) { self.named.fought.push((id, q)) }
            list.push((id, q));
        }
        let att = &list[..];
        for &(id, q) in att {
            let Some(i) = self.idx(id) else { continue };
            self.bf[i].attacking = Some(q);
            self.pl[p as usize].attacked |= 1 << q;
            if self.bf[i].kw & VIGILANCE == 0 { self.bf[i].tapped = true }
            say!(self, "  attack {} with {} {}/{}", self.name(q), self.def(self.bf[i].card).name, self.bf[i].p, self.bf[i].t);
        }
        self.aim_at_walkers();
        if self.any.limits { self.walkers_only() }
        for &(id, q) in att {
            let Some(i) = self.idx(id) else { continue };
            let v = self.view(i);
            let more = self.again_by(Ev::AttackSelf, &v, &v, p) as i32;
            if v.kw & DETHRONE != 0 && self.most_life(q) { self.bf[i].counters += 1 + more }
            // --- named3
            if self.any.named && self.bf[i].at == 0 { self.third_attack(id, q) }
            self.emit(Ev::AttackSelf, v, q);
            self.emit(Ev::Attack, v, q);
            // --- vren
            if self.any.ring { self.ring_event(&v, Ev::AttackSelf, q, 0) }
            // --- sephiroth
            self.pl[p as usize].raiders += !self.bf[i].attacked as i32;
            self.bf[i].attacked = true;
            self.bf[i].strikes += 1;
            // --- staples
            if v.kw & DECAYED != 0 { self.bf[i].fated = true }
            if self.bf[i].fire > 0 { if self.any.leaders { self.bent_by(p, staples::FIRE_BENT) } let n = self.bf[i].fire; say!(self, "    {} adds {n} red mana", self.def(v.card).name); self.pl[p as usize].pool[3] += n }
            if v.kw & MYRIAD != 0 {
                // --- blocks ("myriad, myriad")
                for _ in 0..self.def(v.card).r.myriads.max(1) * (1 + more) { for o in self.opps(p) {
                    if o == q { continue }
                    self.token_pt = self.idx(id).and_then(|i| self.bf[i].imprint).filter(|_| self.def(v.card).token).map(|x| x.0);
                    self.enter_as(v.card, p, p, 0, true, false, Some(o), true);
                } }
            }
        }
        if let Some(i) = att.first().and_then(|a| self.idx(a.0)) {
            let v = self.view(i);
            self.emit_n(Ev::AttackGroup, v, p, att.len() as i32);
            let all: Vec<(View, u8)> = att.iter().filter_map(|a| Some((self.view(self.idx(a.0)?), a.1))).filter(|a| self.bf[self.idx(a.0.id).unwrap()].at == 0).collect();
            for q in self.opps(p) { self.emit_batch(&all, q, Ev::AttackPlayer) }
            self.emit_attack_with(att);
        }
        // energy is made before any of it is paid
        // --- sephiroth
        if self.any.cells { self.stack_attack(p) } else
        if self.queue.iter().any(|q| self.pays_energy(q)) { let mut l = std::mem::take(&mut self.queue); l.sort_by_key(|q| self.pays_energy(q)); self.queue = l }
        self.before_blocks = true;
        self.settle();
        // --- vren
        if let Some(q) = self.dresser.take() { if let Some(a) = self.dress(q) { self.act(q, a) } }
        self.declaring = true;
        for q in self.opps(p) { self.combat_window(q, None) }
        self.declaring = false;
        self.before_blocks = false;
        if !self.over && self.pl[p as usize].alive {
            let mut blocks: Vec<(u32, u8, Vec<u32>)> =
                self.bf.iter().filter_map(|m| m.attacking.filter(|&q| self.pl[q as usize].alive).map(|q| (m.id, q, vec![]))).collect();
            // --- names3
            let marshal = self.named.more.marshal.take().is_some() || /* --- named5 */ self.named.fifth.warcraft.is_some();
            for q in self.opps(p) { if marshal { continue } if self.is_human(q) { self.human_blocks(q, &mut blocks) } else { self.choose_blocks(q, &mut blocks); self.second_blocks(q, &mut blocks) } }
            // --- named
            if self.any.named { for q in self.opps(p) { self.blocks_again(q, &mut blocks); self.one_block_each(q, &mut blocks); /* --- named5 */ self.no_lone_block(q, &mut blocks) } }
            if self.over { return }
            let tax: i32 = self.bf.iter().filter(|m| m.attacking.is_some() && !m.blank).map(|m| self.def(m.card).r.block_tax).sum();
            if tax > 0 {
                let k = Cost { c: [0; 5], g: tax as u8, ..Cost::default() };
                for (_, q, b) in &mut blocks {
                    b.retain(|&id| self.can_pay(*q, &k, None, id) && { self.pay(*q, &k, None, id); true });
                }
                // (one that was sacrificed for the mana doesn't block)
                for x in &mut blocks { x.2.retain(|&id| self.idx(id).is_some()) }
            }
            for (a, _, b) in &blocks {
                for &k in b {
                    say!(self, "  {} blocks {}", self.def(self.bf[self.idx(k).unwrap()].card).name, self.def(self.bf[self.idx(*a).unwrap()].card).name);
                }
            }
            for q in self.opps(p) {
                // (once for them all; --- names4: by the one that asks for itself)
                let asks = |a: u32| self.idx(a).is_some_and(|i| self.def(self.bf[i].card).r.trig.iter().any(|t| t.on == Ev::Unblocked));
                let alone = |x: &&(u32, u8, Vec<u32>)| x.1 == q && x.2.is_empty();
                let direct = |x: &&(u32, u8, Vec<u32>)| self.idx(x.0).is_some_and(|i| self.bf[i].at == 0);
                let open = blocks.iter().filter(alone).find(|x| asks(x.0)).or_else(|| blocks.iter().filter(alone).find(direct)).or_else(|| blocks.iter().find(alone)).and_then(|x| self.idx(x.0));
                if let Some(i) = open {
                    let v = self.view(i);
                    self.emit(Ev::Unblocked, v, q);
                }
            }
            for (a, _, b) in blocks.clone() {
                for k in b {
                    let v = self.view(self.idx(k).unwrap());
                    self.emit(Ev::Block, v, v.ctrl);
                    if let Some(i) = self.idx(a) { let w = self.view(i); self.emit_n(Ev::Blocked, w, v.ctrl, k as i32); if self.any.ring { self.ring_event(&w, Ev::Blocked, v.ctrl, k as i32) } }
                }
            }
            for (a, _, b) in &blocks { if let (false, Some(i)) = (b.is_empty(), self.idx(*a)) { self.bf[i].blocked = true } }
            // --- events
            if self.any.events { for (a, q, b) in &blocks { if let (false, Some(i)) = (b.is_empty(), self.idx(*a)) { let v = self.view(i); self.emit_n(Ev::Stopped, v, *q, b.len() as i32) } } }
            // --- late
            if self.any.jots { (self.late.fights, self.late.declared) = (blocks.iter().filter(|b| !b.2.is_empty()).map(|b| (b.0, b.2.clone())).collect(), true) }
            if self.any.tells { for (a, q, b) in &blocks { if let (true, Some(i)) = (b.is_empty(), self.idx(*a)) { self.tell_it(Ev::Slips, i, *q, 0) } } }
            if self.any.vren { self.fights = blocks.iter().filter(|b| !b.2.is_empty()).map(|b| (b.0, b.2.clone())).collect() }
            for (_, _, b) in &blocks { for &k in b { if let Some(i) = self.idx(k) { self.bf[i].blocking = true } } }
            self.settle();
            // --- named3
            if self.any.named { self.new_blockers(&mut blocks) }
            if self.any.birds { self.outriders(p, &mut blocks) }
            self.fights = blocks.iter().filter(|b| !b.2.is_empty()).map(|b| (b.0, b.2.clone())).collect();
            self.unblocked = blocks.iter().filter(|b| b.2.is_empty()).map(|b| b.0).collect();
            self.combat_window(p, Some(&blocks));
            self.unblocked.clear();
            for q in self.opps(p) { self.combat_window(q, Some(&blocks)) }
            self.fights.clear();
            if self.over { return }
            self.combat_damage(&blocks);
            if self.has(p, |r| r.withdraws) { for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.attacking.is_some()) { m.wake() } }
        }
        self.end_combat();
    }
    fn pays_energy(&self, q: &Pending) -> bool { self.def(q.src.card).r.trig.get(q.idx as usize).is_some_and(|t| t.fx.iter().any(|f| matches!(f, Fx::PayEnergy { .. }))) }
    pub fn end_combat(&mut self) {
        // --- names4 (The Master, Multiplied: they stay)
        if self.any.named { for i in 0..self.bf.len() { if self.bf[i].myriad && self.has(self.bf[i].ctrl, |r| r.keeps_tokens) { (self.bf[i].myriad, self.bf[i].copy) = (false, true) } } if !self.named.four.turning.is_empty() { self.after_combat4() } }
        // --- late
        if self.any.tells { self.tell_of(Ev::CombatEnd, self.active, 0); self.settle() }
        if self.any.jots { self.late.fights.clear(); self.late.declared = false }
        while let Some(i) = self.bf.iter().position(|m| m.myriad) { self.leave(i, How::Exile) }
        while let Some(i) = self.bf.iter().position(|m| m.bounced) {
            self.bf[i].bounced = false;
            say!(self, "    {} returns to hand", self.def(self.bf[i].card).name);
            self.leave(i, How::Bounce)
        }
        // --- vren
        if self.any.ring || self.any.leaders { self.ring_blockers() }
        for m in &mut self.bf { (m.attacking, m.at, m.blocked, m.blocking) = (None, 0, false, false) }
        self.settle();
        // (nor is there mana from this combat in the next)
        self.empty_pools();
    }
    pub fn combat_damage(&mut self, blocks: &[(u32, u8, Vec<u32>)]) {
        // --- vren
        let more;
        let blocks = if self.any.vren { more = self.with_ninjas(blocks); &more[..] } else { blocks };
        // --- named (Sting; and who blocks more than one attacker divides its damage)
        if self.any.named { self.stings(blocks) }
        let twice: Vec<u32> = if self.any.named { let mut v: Vec<u32> = blocks.iter().flat_map(|b| b.2.iter().copied()).collect(); v.sort(); let all = v.clone(); v.dedup(); v.retain(|x| all.iter().filter(|y| *y == x).count() > 1); v } else { vec![] };
        let was_first = |k: u64| k & (FIRST | DOUBLE) != 0;
        let any_first = blocks.iter().any(|(a, _, b)| b.iter().chain([a]).any(|&id| self.idx(id).map_or(false, |i| was_first(self.bf[i].kw))));
        let mut struck: Vec<u32> = vec![];
        for step in if any_first { 0..2 } else { 1..2 } {
            let deals = |m: &Perm, struck: &[u32]| if step == 0 { was_first(m.kw) } else { !struck.contains(&m.id) || m.kw & DOUBLE != 0 };
            let mut now = vec![];
            let mut hits: Vec<(View, u8)> = vec![];
            // everything is read before any damage is dealt
            let mut to_perm: Vec<(u32, i32, View)> = vec![];
            let mut to_player: Vec<(u8, i32, View)> = vec![];
            for (a, q, b) in blocks {
                let Some(i) = self.idx(*a) else {
                    continue;
                };
                let v = self.view(i);
                // (a blocker that somebody else controls now has left combat; the attacker stays blocked)
                let alive: Vec<usize> = b.iter().filter_map(|&k| self.idx(k)).filter(|&j| self.bf[j].ctrl == *q).collect();
                let past = !b.is_empty() && (self.any.alena || self.any.ivy || self.any.named) && v.attacking && deals(&self.bf[i], &struck) && self.goes_past(i, *q, &alive);
                // Goblin Snowman: no combat damage to it or by it
                let calm = |m: &Perm| self.def(m.card).r.safe_block && !m.blank && !self.raw();
                if v.attacking && deals(&self.bf[i], &struck) {
                    now.push(v.id);
                    let mut left = if v.kw & (DEALS_NONE | MUTE) != 0 { 0 } else { hits_for(&self.bf[i]).max(0) };
                    for (k, &j) in alive.iter().enumerate().filter(|_| !past) {
                        let need = if v.kw & DEATHTOUCH != 0 { 1 } else { (self.bf[j].t - self.bf[j].dmg).max(0) };
                        let last = k + 1 == alive.len() && v.kw & TRAMPLE == 0;
                        let n = if last { left } else { left.min(need) };
                        to_perm.push((self.bf[j].id, if calm(&self.bf[j]) { 0 } else { n }, v));
                        left -= n;
                    }
                    if b.is_empty() || v.kw & TRAMPLE != 0 || past {
                        if left > 0 && self.bf[i].at != 0 {
                            to_perm.push((self.bf[i].at, left, v));
                        } else if left > 0 {
                            if let Some(t) = if self.any.wear { self.takes_for(*q) } else { None } { to_perm.push((t, left, v)); } else {
                            to_player.push((*q, left, v));
                            hits.push((v, *q));
                            }
                        }
                    }
                }
                for &j in &alive {
                    if self.bf[i].attacking.is_none() { break }
                    if deals(&self.bf[j], &struck) {
                        now.push(self.bf[j].id);
                        let n = if self.bf[j].kw & (DEALS_NONE | MUTE) != 0 || calm(&self.bf[j]) { 0 } else { hits_for(&self.bf[j]) };
                        // --- named
                        let n = if twice.contains(&self.bf[j].id) { self.shared_blow(blocks, *a, j, n, &to_perm) } else { n };
                        to_perm.push((v.id, n, self.view(j)));
                    }
                }
            }
            struck.extend(now);
            if self.any.combat_times {
                for (id, n, v) in &mut to_perm { let _ = id; *n *= self.combat_times(v.id, None) }
                for (q, n, v) in &mut to_player { *n *= self.combat_times(v.id, Some(*q)) }
            }
            if self.fog && !self.raw() { (to_perm, to_player, hits) = (vec![], vec![], vec![]) }
            // --- names3
            if self.any.named && (self.any.shigeki || self.any.birds) && !self.raw() { let mut lost = [0; 8]; for x in &to_player { if self.shielded(x.0) && !self.raw_from(&x.2, true) { lost[x.0 as usize & 7] += x.1 } } for q in 0..self.pl.len() { self.averted(q as u8, lost[q]) } }
            if (self.any.shigeki || self.any.birds) && !self.raw() { to_player.retain(|x| !self.shielded(x.0) || self.raw_from(&x.2, true)); hits.retain(|x| !self.shielded(x.1) || self.raw_from(&x.0, true)) }
            // (the first strike was the end of that player: nobody is there any more to be dealt damage)
            to_player.retain(|x| self.pl[x.0 as usize].alive);
            hits.retain(|x| self.pl[x.1 as usize].alive);
            // --- staples
            if self.any.arms { self.inked(&mut to_player, &mut hits); if self.over { return } }
            // --- sephiroth
            let sent_back = if self.any.cells { self.palm_hits(&mut to_player, &mut hits) } else { vec![] };
            // --- events
            if self.any.harms { self.sift_hits(&mut to_perm, &mut to_player, &mut hits) }
            let mut dealt: Vec<View> = to_perm.iter().filter(|x| x.1 > 0 && self.idx(x.0).is_some_and(|i| self.bf[i].kw & NO_COMBAT_DAMAGE == 0)).map(|x| x.2).chain(to_player.iter().map(|x| x.2)).collect();
            for (id, n, v) in to_perm {
                if let Some(i) = self.idx(id) {
                    if self.bf[i].kw & NO_COMBAT_DAMAGE != 0 { continue }
                    let need = if v.kw & DEATHTOUCH != 0 { 1 } else { (self.bf[i].t - self.bf[i].dmg).max(0) };
                    self.hitting = true;
                    let n = self.hit_perm(i, n, &v);
                    self.hitting = false;
                    if n > 0 && (self.any.loans || self.def(v.card).trig_mask & 1 << Ev::WoundSelf as u32 != 0) && self.bf[i].types & CREATURE != 0 { self.emit_n(Ev::WoundSelf, v, v.ctrl, id as i32) }
                    if n > need { self.emit_n(Ev::Excess, v, v.ctrl, n - need) }
                }
            }
            // (what was dealt, after all that doubles, adds, halves: that is the number that triggers ask for)
            for (q, n, v) in &mut to_player {
                *n = self.hit_player(*q, *n, v, true);
                say!(self, "    {} deals {n} to {} (life {})", self.def(v.card).name, self.name(*q), self.pl[*q as usize].life);
            }
            // (no damage, no trigger for it)
            let mut some = to_player.iter().map(|x| x.1 > 0);
            hits.retain(|_| some.next().unwrap());
            to_player.retain(|x| x.1 > 0);
            // --- sephiroth
            for (q, n, v) in &sent_back { self.dmg_player(*q, *n, v, true) }
            if !hits.is_empty() { self.count_hits(&hits) }
            for ((v, q), (_, n, _)) in hits.iter().zip(&to_player) {
                if let Some(i) = self.idx(v.id) { self.bf[i].hit |= 1 << *q }
                let n = *n;
                self.emit_n(Ev::HitSelf, *v, *q, n);
                self.emit_n(Ev::Hit, *v, *q, n);
                // --- vren
                if self.any.ring { self.ring_event(v, Ev::HitSelf, *q, n) }
                // --- xyris and ivy
                if self.any.ivy { self.insight(v, n) }
            }
            // --- names2
            if self.any.named { self.named.volley = hits.iter().zip(&to_player).map(|((v, q), x)| (*v, *q, x.1)).collect() }
            for q in 0..self.pl.len() as u8 { self.emit_batch(&hits, q, Ev::HitAny) }
            dealt.sort_by_key(|v| v.id);
            dealt.dedup_by_key(|v| v.id);
            if self.any.bloom { self.prizes(&dealt) }
            for v in dealt { self.emit(Ev::DealtSelf, v, v.ctrl); self.emit(Ev::DealtCombat, v, v.ctrl) }
            // --- sephiroth (Vincent: his counter first, then what looks at his power)
            if self.any.cells { let mut l = std::mem::take(&mut self.queue); l.sort_by_key(|q| self.sized(q)); self.queue = l }
            self.settle();
            self.surge_hits(&hits);
            if self.over { return }
        }
    }
    /// "Whenever one or more ... deal combat damage to a player" (or attack one): once per player.
    fn emit_batch(&mut self, hits: &[(View, u8)], q: u8, ev: Ev) {
        // --- blocks
        if self.any.eminent || self.any.loans || self.any.lasting { let of: Vec<View> = hits.iter().filter(|h| h.1 == q).map(|h| h.0).collect(); self.emit_once(ev, &of, q) }
        for i in 0..self.bf.len() {
            let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
            if self.hot(self.bf[i].card).trig_mask & 1 << ev as u32 == 0 || self.bf[i].blank { continue }
            let d = self.def(self.bf[i].card);
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != ev { continue }
                if let Some((v, _)) = hits.iter().find(|(v, o)| *o == q && self.fits(&t.f, v, ctrl, id)) {
                    let (src, n) = (self.view(i), hits.iter().filter(|h| h.1 == q).count() as i32);
                    // --- events (what it asks has to be true now as well)
                    // --- names2
                    let x = if t.sum { self.named.volley.iter().filter(|h| h.1 == q && self.fits(&t.f, &h.0, ctrl, id)).map(|h| h.2).sum() } else { self.bf[i].x };
                    if t.cond.as_ref().is_some_and(|c| !self.cond(c, &Ctx { it: *v, that: q, n, x, ..self.ctx(ctrl, src) })) { continue }
                    for _ in 0..1 + if self.any.mock { self.mocked(i) } else { 0 } + self.again_by(ev, v, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it: *v, that: q, n, x }) }
                }
            }
        }
    }
}
