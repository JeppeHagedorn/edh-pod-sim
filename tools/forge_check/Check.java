import com.google.common.collect.*;
import forge.GuiDesktop;
import forge.LobbyPlayer;
import forge.StaticData;
import forge.ai.*;
import forge.card.*;
import forge.card.mana.*;
import forge.deck.Deck;
import forge.game.*;
import forge.game.ability.AbilityKey;
import forge.game.card.*;
import forge.game.combat.*;
import forge.game.cost.*;
import forge.game.keyword.*;
import forge.game.mana.*;
import forge.game.phase.PhaseType;
import forge.game.player.*;
import forge.game.replacement.ReplacementEffect;
import forge.game.spellability.*;
import forge.game.trigger.WrappedAbility;
import forge.game.zone.ZoneType;
import forge.gui.GuiBase;
import forge.item.IPaperCard;
import forge.localinstance.properties.ForgePreferences.FPref;
import forge.model.FModel;
import forge.util.MyRandom;
import forge.util.collect.FCollectionView;
import org.apache.commons.lang3.tuple.ImmutablePair;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.function.Predicate;

/** Plays one card in Forge (GPL-3.0, https://github.com/Card-Forge/forge) from a fixed position, many times, with every choice made at random.
 *  usage: Check POSITION < jobs     a job a line: card TAB scene TAB attached (0/1) TAB most samples (more than 200: thoroughly) TAB position ("" or "bare", then ";" and further lines); the answer is a line of JSON.
 *  tools/forge_check/run.py builds and starts it, and compares with src/trial.rs, which plays the same scenes. */
public class Check {
    /** Goes up when the same job can have other results than before: run.py then asks again. */
    static final int VERSION = 3;
    /** The same for the scenes in which one of several things is used or cast with nothing to aim at (use, twice, late, bare). */
    static final int USES = 1;
    /** And for cards that ask for life gained or lost. */
    static final int LIFE = 1;
    static Random R = new Random(1);
    /** somebody said no to something, or did less than possible / an opponent had something to choose */
    static boolean declined, foe;
    /** the most that anybody could choose from: so many samples are needed */
    static int most;
    static List<GameEntity> raid = new ArrayList<>();
    static List<Card> raiders = new ArrayList<>();

    /** A player who chooses at random. What isn't here is left to Forge's own pilot. */
    static class Rnd extends PlayerControllerAi {
        Rnd(Game g, Player p, LobbyPlayer l) { super(g, p, l); }
        void open(int options) { most = Math.max(most, options); if (options > 1 && player.getId() != 0) foe = true; }
        <T> T one(Collection<? extends T> l) { open(l.size()); return Iterables.get(l, R.nextInt(l.size())); }
        <T> List<T> some(Iterable<? extends T> of, int min, int max) {
            List<T> l = new ArrayList<>(); of.forEach(l::add); Collections.shuffle(l, R);
            max = Math.min(max, l.size()); min = Math.max(0, Math.min(min, max));
            open(max > min ? 4 : 1); int n = min + (max > min ? (R.nextInt(3) > 0 ? max - min : R.nextInt(max - min + 1)) : 0);
            if (n < max) { declined = true; if (LOUD) new Throwable("fewer").printStackTrace(); }
            open(l.size() > n || n < max ? 2 : 1);
            return new ArrayList<>(l.subList(0, n));
        }
        boolean yes() { open(2); if (R.nextInt(4) > 0) return true; declined = true; if (LOUD) new Throwable("no").printStackTrace(); return false; }
        @Override public SpellAbility getAbilityToPlay(Card h, List<SpellAbility> l, forge.util.ITriggerEvent e) { return l.isEmpty() ? null : one(l); }
        @Override public Integer announceRequirements(SpellAbility sa, int min, int max, String what) {
            if ("X".equals(what) && sa.getPayCosts() != null) { Integer m = sa.getPayCosts().getMaxForNonManaX(sa, player, false); if (m != null) max = Math.min(max, m); }
            if ("X".equals(what)) min = Math.min(Math.max(min, 1), max); max = Math.min(max, Math.max(min, 3)); return min > max ? null : min + R.nextInt(max - min + 1); }
        @Override public CardCollectionView choosePermanentsToSacrifice(SpellAbility sa, int min, int max, CardCollectionView v, String m) { return new CardCollection(this.<Card>some(v, min, max)); }
        @Override public CardCollectionView choosePermanentsToDestroy(SpellAbility sa, int min, int max, CardCollectionView v, String m) { return new CardCollection(this.<Card>some(v, min, max)); }
        @Override public CardCollectionView chooseCardsForEffect(CardCollectionView l, SpellAbility sa, String t, int min, int max, boolean opt, Map<String, Object> p) { return new CardCollection(this.<Card>some(l, opt ? 0 : min, max)); }
        @Override public CardCollection chooseCardsForEffectMultiple(Map<String, CardCollection> m, SpellAbility sa, String t, boolean opt) { CardCollection r = new CardCollection(); for (CardCollection c : m.values()) r.addAll(this.<Card>some(c, opt ? 0 : 1, 1)); return r; }
        @Override public <T extends GameEntity> T chooseSingleEntityForEffect(FCollectionView<T> l, DelayedReveal d, SpellAbility sa, String t, boolean opt, Player q, Map<String, Object> p) {
            if (l.isEmpty() || opt && !yes()) return null; return this.<T>one(l); }
        @Override public <T extends GameEntity> List<T> chooseEntitiesForEffect(FCollectionView<T> l, int min, int max, DelayedReveal d, SpellAbility sa, String t, Player q, Map<String, Object> p) { return this.<T>some(l, min, max); }
        @Override public List<SpellAbility> chooseSpellAbilitiesForEffect(List<SpellAbility> l, SpellAbility sa, String t, int n, Map<String, Object> p) { return some(l, n, n); }
        @Override public SpellAbility chooseSingleSpellForEffect(List<SpellAbility> l, SpellAbility sa, String t, Map<String, Object> p) { return one(l); }
        @Override public boolean confirmAction(SpellAbility sa, PlayerActionConfirmMode m, String s, List<String> o, Card c, Map<String, Object> p) { return yes(); }
        @Override public boolean confirmStaticApplication(Card c, PlayerActionConfirmMode m, String s, String l) { return yes(); }
        @Override public boolean confirmReplacementEffect(ReplacementEffect r, SpellAbility sa, GameEntity a, String q) { return yes(); }
        @Override public boolean confirmTrigger(WrappedAbility w) { return yes(); }
        @Override public boolean confirmPayment(CostPart c, String s, SpellAbility sa) { return yes(); }
        @Override public List<Card> exertAttackers(List<Card> l) { return some(l, 0, l.size()); }
        @Override public List<Card> enlistAttackers(List<Card> l) { return Collections.emptyList(); }
        @Override public ImmutablePair<CardCollection, CardCollection> arrangeForScry(CardCollection top) { return split(top); }
        @Override public ImmutablePair<CardCollection, CardCollection> arrangeForSurveil(CardCollection top) { return split(top); }
        ImmutablePair<CardCollection, CardCollection> split(CardCollection top) { open(2); CardCollection a = new CardCollection(), b = new CardCollection(); for (Card c : top) (R.nextBoolean() ? a : b).add(c); return ImmutablePair.of(a, b); }
        @Override public boolean willPutCardOnTop(Card c) { open(2); return R.nextBoolean(); }
        @Override public CardCollection chooseCardsToDiscardFrom(Player p, SpellAbility sa, CardCollection v, int min, int max, DelayedReveal d) { return new CardCollection(this.<Card>some(v, min, max)); }
        @Override public CardCollectionView chooseCardsToDiscardToMaximumHandSize(int n) { return new CardCollection(this.<Card>some(player.getCardsIn(ZoneType.Hand), n, n)); }
        @Override public CardCollectionView chooseCardsToRevealFromHand(int min, int max, CardCollectionView v) { return new CardCollection(this.<Card>some(v, min, max)); }
        @Override public CardCollectionView chooseCardsToDelve(int n, CardCollection g) { return new CardCollection(this.<Card>some(g, 0, Math.min(n, g.size()))); }
        @Override public CardCollectionView chooseCardsToDiscardUnlessType(int n, CardCollectionView hand, String[] types, SpellAbility sa) {
            CardCollection of = CardLists.getValidCards(hand, types, player, sa.getHostCard(), sa);
            return !of.isEmpty() && R.nextBoolean() ? new CardCollection(this.<Card>one(of)) : new CardCollection(this.<Card>some(hand, n, n)); }
        /** (podsim's decks name their creature type: here Soldier) */
        @Override public String chooseSomeType(String kind, SpellAbility sa, Collection<String> v, boolean opt) { return v.contains("Soldier") ? "Soldier" : one(v); }
        @Override public Object vote(SpellAbility sa, String p, List<Object> o, ListMultimap<Object, Player> v, Player q, boolean opt) { return one(o); }
        @Override public List<AbilitySub> chooseModeForAbility(SpellAbility sa, List<AbilitySub> of, int min, int num, boolean again) {
            if (!again) { List<AbilitySub> l = this.<AbilitySub>some(of, min, num); if (min != num && l.size() >= min) declined = false; l.sort(Comparator.comparingInt(of::indexOf)); return l; }
            List<AbilitySub> l = new ArrayList<>(); for (int k = 0; k < num; k++) l.add(one(of)); return l; }
        @Override public int chooseNumber(SpellAbility sa, String t, int min, int max) { open(max - min + 1); return min + R.nextInt(max - min + 1); }
        @Override public int chooseNumber(SpellAbility sa, String t, int min, int max, Map<String, Object> p) { return chooseNumber(sa, t, min, max); }
        @Override public int chooseNumber(SpellAbility sa, String t, List<Integer> o, Player q) { return one(o); }
        @Override public boolean chooseBinary(SpellAbility sa, String q, BinaryChoiceType k, Boolean d) { open(2); return R.nextBoolean(); }
        @Override public boolean chooseBinary(SpellAbility sa, String q, BinaryChoiceType k, Map<String, Object> p) { open(2); return R.nextBoolean(); }
        @Override public byte chooseColor(String m, SpellAbility sa, ColorSet c) { return color(c); }
        @Override public byte chooseColorAllowColorless(String m, Card h, ColorSet c) { return color(c); }
        byte color(ColorSet c) { List<Byte> l = new ArrayList<>(); for (byte b : MagicColor.WUBRG) if (c.hasAnyColor(b)) l.add(b); return l.isEmpty() ? 0 : one(l); }
        @Override public ColorSet chooseColors(String m, SpellAbility sa, int min, int max, ColorSet o) { List<Byte> l = new ArrayList<>(); for (byte b : MagicColor.WUBRG) if (o.hasAnyColor(b)) l.add(b); int k = 0; for (byte b : this.<Byte>some(l, min, max)) k |= b; return ColorSet.fromMask(k); }
        @Override public CounterType chooseCounterType(List<CounterType> o, SpellAbility sa, String p, Map<String, Object> m) { return one(o); }
        @Override public String chooseKeywordForPump(List<String> o, SpellAbility sa, String p, Card c) { return one(o); }
        @Override public String chooseProtectionType(SpellAbility sa, List<String> o) { return one(o); }
        @Override public boolean chooseCardsPile(SpellAbility sa, CardCollectionView a, CardCollectionView b, String f) { open(2); return R.nextBoolean(); }
        @Override public List<OptionalCostValue> chooseOptionalCosts(SpellAbility sa, List<OptionalCostValue> l) { return some(l, 0, l.size()); }
        /** mana for all of it, or as much as there is to tap */
        @Override public Map<Card, ManaCostShard> chooseCardsForConvokeOrImprovise(SpellAbility sa, ManaCost m, CardCollectionView l, boolean a, boolean b, Integer max) { return yes() ? super.chooseCardsForConvokeOrImprovise(sa, m, l, a, b, max) : new HashMap<>(); }
        @Override public int chooseNumberForKeywordCost(SpellAbility sa, Cost c, KeywordInterface k, String p, int max) { return max <= 0 ? 0 : R.nextInt(Math.min(max, 3) + 1); }
        @Override public List<SpellAbility> orderSimultaneousSa(List<SpellAbility> l) { List<SpellAbility> x = new ArrayList<>(l); Collections.shuffle(x, R); return x; }
        @Override public Card chooseSingleCardForZoneChange(ZoneType d, List<ZoneType> o, SpellAbility sa, CardCollection l, DelayedReveal r, String s, boolean opt, Player q) {
            if (l.isEmpty() || opt && !yes()) return null; return this.<Card>one(l); }
        @Override public List<Card> chooseCardsForZoneChange(ZoneType d, List<ZoneType> o, SpellAbility sa, CardCollection l, int min, int max, DelayedReveal r, String s, Player q) { return some(l, min, max); }
        @Override public boolean playSaFromPlayEffect(SpellAbility sa) { return PlaySpellAbility.playSpellAbility(this, player, sa); }
        @Override public boolean playTrigger(Card h, WrappedAbility w, boolean m) { return PlaySpellAbility.playSpellAbilityNoStack(this, player, w, false); }
        @Override public void playSpellAbilityNoStack(SpellAbility sa, boolean targets) { PlaySpellAbility.playSpellAbilityNoStack(this, player, sa, !targets); }
        @Override public boolean payManaCost(ManaCost c, CostPartMana m, SpellAbility sa, String p, ManaConversionMatrix x, boolean e) { return PlaySpellAbility.payManaCost(this, c, m, sa, player, p, x, e); }
        @Override public boolean payCostToPreventEffect(Cost c, SpellAbility sa, boolean paid, FCollectionView<Player> all) { return yes() && PlaySpellAbility.payCostDuringAbilityResolve(this, player, c, sa, null); }
        @Override public boolean payCombatCost(Card c, Cost k, SpellAbility sa, String p) { return PlaySpellAbility.payCostDuringAbilityResolve(this, player, k, sa, p); }
        @Override public CardCollectionView chooseCardsForCost(CardCollectionView l, SpellAbility sa, CostPartWithList c, int n, boolean opt, String p) { return l.size() < n ? null : new CardCollection(this.<Card>some(l, n, n)); }
        @Override public CostDecisionMakerBase getCostDecisionMaker(Player p, SpellAbility sa, boolean e, String s) { return new Pays(this, p, sa, e); }
        @Override public void orderAndPlaySimultaneousSa(List<SpellAbility> all) {
            for (SpellAbility sa : orderSimultaneousSa(all)) {
                if (sa.isTrigger() && !sa.isCopied()) { PlaySpellAbility.playSpellAbility(this, player, sa); continue; }
                if (sa.isCopied()) {
                    if (sa.isSpell()) { if (!sa.getHostCard().isInZone(ZoneType.Stack)) sa.setHostCard(getGame().getAction().moveToStack(sa.getHostCard(), sa)); else getGame().getStackZone().add(sa.getHostCard()); }
                    if (sa.isMayChooseNewTargets() && R.nextBoolean()) sa.setupTargets();
                }
                getGame().getStack().add(sa);
            } }
        @Override public boolean chooseTargetsFor(SpellAbility sa) {
            TargetRestrictions t = sa.getTargetRestrictions(); int min = sa.getMinTargets(), max = sa.getMaxTargets();
            if (max == 0) return min == 0;
            List<GameEntity> first = candidates(sa); int most = Math.min(max, first.size());
            if (most < min) return false;
            int n = most == 0 ? 0 : min == most ? min : R.nextInt(3) > 0 ? most : min + R.nextInt(most - min + 1);
            if (n < most) declined = true;
            if (min < most) open(2);
            if (sa.isDividedAsYouChoose()) n = Math.min(n, Math.max(1, sa.getStillToDivide()));
            open(first.size());
            for (int k = 0; k < n; k++) {
                List<GameEntity> l = candidates(sa); if (l.isEmpty()) break;
                GameEntity x = l.get(R.nextInt(l.size()));
                if (sa.isDividedAsYouChoose()) { int left = sa.getStillToDivide(), rest = n - 1 - k; sa.addDividedAllocation(x, rest == 0 ? left : 1 + R.nextInt(Math.max(1, left - rest))); }
                sa.getTargets().add(x);
            }
            return sa.getTargets().size() >= min; }
        List<GameEntity> candidates(SpellAbility sa) {
            List<GameEntity> l = new ArrayList<>();
            if (sa.getTargetRestrictions().getZone().contains(ZoneType.Stack)) return l;
            for (GameEntity e : sa.getTargetRestrictions().getAllCandidates(sa)) if (!sa.getTargets().contains(e) && sa.canTarget(e) && !l.contains(e)) l.add(e);
            return l; }
        @Override public void declareAttackers(Player a, Combat c) {
            if (a.getId() != 0) return;
            for (GameEntity e : raid) if (CombatUtil.canAttack((Card) e, getGame().getPlayers().get(1))) c.addAttacker((Card) e, getGame().getPlayers().get(1));
            if (!CombatUtil.validateAttackers(c)) { c.clearAttackers(); odd = "attack"; } }
        @Override public void declareBlockers(Player d, Combat c) { }
        @Override public CardCollection orderBlockers(Card a, CardCollection b) { return b; }
        @Override public List<SpellAbility> chooseSpellAbilityToPlay() { return null; }
    }
    static String odd = null;
    static final boolean LOUD = System.getenv("CHECK_LOUD") != null;

    /** Costs paid with whatever they allow. */
    static class Pays extends AiCostDecision {
        final Rnd c;
        Pays(Rnd c, Player p, SpellAbility sa, boolean e) { super(p, sa, e); this.c = c; }
        PaymentDecision of(CostPart k, CardCollectionView l) {
            if (k.payCostFromSource()) return PaymentDecision.card(source);
            if (k.getAmount().equals("All")) return PaymentDecision.card(l);
            String t = k.getType().replace("+WithDifferentNames", "");
            l = CardLists.getValidCards(l, t.split(";"), player, source, ability);
            int n = k.getAbilityAmount(ability); if (l.size() < n) return null;
            return PaymentDecision.card(new CardCollection(c.<Card>some(l, n, n))); }
        @Override public PaymentDecision visit(CostSacrifice k) { return k.getType().equals("OriginalHost") ? super.visit(k) : of(k, CardLists.filter(player.getCardsIn(ZoneType.Battlefield), CardPredicates.canBeSacrificedBy(ability, isEffect()))); }
        @Override public PaymentDecision visit(CostDiscard k) { String t = k.getType(); return t.equals("LastDrawn") || t.equals("Hand") || t.equals("Random") || t.contains("WithSameName") ? super.visit(k) : of(k, except(player.getCardsIn(ZoneType.Hand))); }
        @Override public PaymentDecision visit(CostTapType k) {
            if (k.getType().contains("+withTotalPowerGE")) {
                // crew: some of them, enough power
                String[] t = k.getType().split("\\+withTotalPowerGE"); int need = Integer.parseInt(t[1]), have = 0; CardCollection out = new CardCollection();
                List<Card> l = new ArrayList<>(CardLists.getValidCards(CardLists.filter(player.getCardsIn(ZoneType.Battlefield), CardPredicates.CAN_TAP), t[0].split(";"), player, source, ability)); Collections.shuffle(l, R); c.open(l.size());
                for (Card x : l) if (have < need || R.nextInt(3) == 0) { out.add(x); have += x.getNetPower(); }
                return have < need ? null : PaymentDecision.card(out);
            }
            return k.getType().contains("sharesCreatureTypeWith") ? super.visit(k) : of(k, CardLists.filter(player.getCardsIn(ZoneType.Battlefield), CardPredicates.CAN_TAP)); }
        @Override public PaymentDecision visit(CostReturn k) { return of(k, player.getCardsIn(ZoneType.Battlefield)); }
        @Override public PaymentDecision visit(CostExile k) { return k.getType().contains("+") || k.getFrom().size() != 1 || k.getFrom().get(0) == ZoneType.Library ? super.visit(k) : of(k, except(player.getCardsIn(k.getFrom().get(0)))); }
        CardCollectionView except(CardCollectionView l) { return ability.isSpell() ? CardLists.filter(l, x -> x != source) : l; }
    }
    static class Lobby extends LobbyPlayerAi {
        Lobby(String n) { super(n, null); }
        @Override public Player createIngamePlayer(Game g, int id) { Player p = new Player(getName(), g, id); p.setFirstController(new Rnd(g, p, this)); return p; }
    }

    // ---- the position
    static List<String[]> place = new ArrayList<>();
    static final Map<String, List<String[]>> PLACES = new HashMap<>();
    static final Map<String, IPaperCard> PAPER = new HashMap<>();
    static IPaperCard paper(String n) { return PAPER.computeIfAbsent(n, Check::look); }
    static IPaperCard look(String n) {
        if (n.startsWith("token:")) return StaticData.instance().getAllTokens().getToken(n.split(":")[1]);
        IPaperCard c = FModel.getMagicDb().getCommonCards().getCard(n);
        if (c == null) { StaticData.instance().attemptToLoadCard(n); c = FModel.getMagicDb().getCommonCards().getCard(n); }
        if (c == null) throw new RuntimeException("no card " + n);
        return c; }
    static Card add(String n, Player p, ZoneType z) { Card c = Card.fromPaperCard(paper(n), p); c.setGameTimestamp(p.getGame().getNextTimestamp()); p.getZone(z).add(c); c.setSickness(false); c.setTurnInZone(1); return c; }
    static Game table() {
        raiders.clear(); List<RegisteredPlayer> ps = new ArrayList<>(); for (int i = 0; i < 3; i++) ps.add(new RegisteredPlayer(new Deck()).setPlayer(new Lobby("p" + i)));
        GameRules r = new GameRules(GameType.Constructed); Game g = new Game(ps, r, new Match(r, ps, "check")); g.setAge(GameStage.Play);
        g.getPhaseHandler().devModeSet(PhaseType.MAIN1, g.getPlayers().get(0), 5); g.getPhaseHandler().onStackResolved();
        for (String[] l : place) {
            Player p = g.getPlayers().get(Integer.parseInt(l[0]));
            if (l[1].equals("life")) { p.setLife(Integer.parseInt(l[2]), null); p.setLifeGainedThisTurn(0); p.setLifeLostThisTurn(0); continue; }
            String flag = l.length > 3 ? l[3] : "";
            Card c = add(l[2], p, ZoneType.smartValueOf(l[1].substring(0, 1).toUpperCase() + l[1].substring(1)));
            if (flag.equals("top")) { p.getZone(ZoneType.Library).remove(c); p.getZone(ZoneType.Library).add(c, 0); }
            if (flag.equals("tapped")) c.setTapped(true);
            if (flag.equals("+1")) c.setCounters(CounterEnumType.P1P1, 1);
            if (flag.equals("on")) c.attachToEntity(find(p, "Grizzly Bears"), null);
            if (flag.equals("raid")) raiders.add(c);
        }
        g.getAction().checkStateEffects(true); g.getTriggerHandler().resetActiveTriggers(); g.getTriggerHandler().clearWaitingTriggers();
        g.copyLastState();
        return g; }
    static void mana(Player p) { p.getManaPool().resetPool(); Card src = p.getCardsIn(ZoneType.Battlefield).get(0); for (byte b : new byte[]{1, 2, 4, 8, 16, 0}) for (int k = 0; k < 10; k++) p.getManaPool().addManaNoEvent(new Mana(b == 0 ? (byte) ManaAtom.COLORLESS : b, src, null, p)); }
    static void settle(Game g) {
        for (int k = 0; k < 80 && !g.isGameOver(); k++) {
            g.getAction().checkStateEffects(true); g.getTriggerHandler().runWaitingTriggers(); g.getStack().addAllTriggeredAbilitiesToStack();
            if (g.getStack().isEmpty()) return;
            g.getStack().resolveStack();
        }
        if (!g.isGameOver()) odd = "endless"; }
    static Card find(Player p, String n) { for (Card c : p.getCardsIn(ZoneType.Battlefield)) if (c.getName().equals(n)) return c; return null; }
    static boolean play(Player p, List<SpellAbility> l) { if (l.isEmpty()) return false; most = Math.max(most, 2 * l.size()); SpellAbility sa = l.get(R.nextInt(l.size())); return PlaySpellAbility.playSpellAbility(p.getController(), p, sa); }
    static List<SpellAbility> uses(Card c, Player p, Predicate<SpellAbility> ok) { List<SpellAbility> l = new ArrayList<>(); for (SpellAbility sa : c.getAllPossibleAbilities(p, true)) if (ok.test(sa)) l.add(sa); return l; }
    static void gone(Game g, Card c, boolean sacrificed) {
        CardZoneTable t = new CardZoneTable(g.getLastStateBattlefield(), g.getLastStateGraveyard()); Map<AbilityKey, Object> m = AbilityKey.newMap(); AbilityKey.addCardZoneTableParams(m, t);
        if (sacrificed) g.getAction().sacrifice(new CardCollection(c), null, false, m); else g.getAction().destroy(c, null, true, m);
        t.triggerChangesZoneAll(g, null); }
    static boolean cast(Player p, String n) { Card c = add(n, p, ZoneType.Hand); return play(p, uses(c, p, s -> s.isSpell() || s.isLandAbility())); }

    /** What happened, or null if there was nothing to do. */
    static String scene(String name, String scene, boolean worn) {
        Game g = table(); Player me = g.getPlayers().get(0), a = g.getPlayers().get(1); String what = null;
        // ("ally:Llanowar Elves": which card is cast)
        if (scene.indexOf(':') > 0) { what = scene.substring(scene.indexOf(':') + 1); scene = scene.substring(0, scene.indexOf(':')); }
        if (scene.equals("leaves")) {
            mana(me); if (!cast(me, name)) return null; settle(g); String b = dump(g); Card c = find(me, name.split(" // ")[0]); g.copyLastState();
            if (!g.isGameOver() && c != null) { gone(g, c, true); settle(g); b += "\n" + dump(g); }
            return b;
        }
        if (scene.equals("after")) {
            // a turn in which something has happened: a creature died, a land, a card and life came, two spells were cast
            gone(g, find(me, "Bronze Sable"), false); settle(g); for (String n : new String[]{"Forest", "Divination", "Angel's Mercy"}) { mana(me); cast(me, n); settle(g); }
            scene = "cast";
        }
        if (scene.equals("cast") || scene.equals("hand")) {
            Card c = add(name, me, ZoneType.Hand); mana(me); g.copyLastState(); boolean casts = scene.equals("cast");
            if (!play(me, uses(c, me, s -> casts == (s.isSpell() || s.isLandAbility() && c.isLand())))) return null;
            settle(g);
            return dump(g) + "\n" + over(g);
        }
        if (scene.equals("grave")) {
            // it is in the graveyard: cast from there, or one of its abilities there
            Card c = add(name, me, ZoneType.Graveyard); mana(me); g.getTriggerHandler().resetActiveTriggers(); g.copyLastState(); if (!play(me, uses(c, me, s -> !s.isManaAbility()))) return null; settle(g);
            return dump(g) + "\n" + over(g);
        }
        if (scene.equals("saga")) {
            mana(me); if (!cast(me, name)) return null; settle(g); StringBuilder b = new StringBuilder(dump(g));
            for (int k = 0; k < 2 && !g.isGameOver(); k++) { g.getPhaseHandler().devModeSet(PhaseType.CLEANUP, g.getPlayers().get(2), 6 + 3 * k); g.getPhaseHandler().devAdvanceThroughTurnEnd(PhaseType.MAIN1, () -> settle(g)); settle(g); b.append("\n").append(dump(g)); }
            return b.toString();
        }
        Card c = null;
        if (!name.isEmpty()) {
            c = add(name, me, ZoneType.Hand);
            // (an Aura that isn't cast would ask what to enchant)
            if (worn && c.isAura()) { me.getZone(ZoneType.Hand).remove(c); me.getZone(ZoneType.Battlefield).add(c); g.getTriggerHandler().registerActiveTrigger(c, false); }
            else c = g.getAction().moveToPlay(c, null, AbilityKey.newMap());
            if (worn) { Card b = find(me, "Grizzly Bears"); if (c.getEntityAttachedTo() != b) { if (c.isAttachedToEntity()) c.unattachFromEntity(c.getEntityAttachedTo()); if (!b.canBeAttached(c, null)) return null; c.attachToEntity(b, null); } }
            g.getAction().checkStateEffects(true); g.getTriggerHandler().runWaitingTriggers(); g.getStack().clear(); g.getStack().clearSimultaneousStack(); g.getTriggerHandler().clearWaitingTriggers();
            g.getAction().checkStateEffects(true); g.getStack().clear(); g.getStack().clearSimultaneousStack(); g.getTriggerHandler().clearWaitingTriggers();
            if (!c.isInPlay()) return null;
            c.setTapped(false); c.setSickness(false);
        }
        g.copyLastState();
        switch (scene) {
            case "sit": break;
            case "use": { mana(me); if (!play(me, uses(c, me, s -> !s.isSpell() && !s.isLandAbility() && !s.isManaAbility()))) return null; break; }
            // the same turn once more, and in somebody else's turn
            case "twice": { mana(me); if (!play(me, uses(c, me, s -> !s.isSpell() && !s.isLandAbility() && !s.isManaAbility()))) return null; settle(g); if (g.isGameOver()) break; if (!c.isInPlay()) return null; c.setTapped(false); mana(me); g.copyLastState(); play(me, uses(c, me, s -> !s.isSpell() && !s.isLandAbility() && !s.isManaAbility())); break; }
            case "late": { g.getPhaseHandler().devModeSet(PhaseType.MAIN1, a, 6); mana(me); if (!play(me, uses(c, me, s -> !s.isSpell() && !s.isLandAbility() && !s.isManaAbility()))) return null; break; }
            case "wait": g.getPhaseHandler().devModeSet(PhaseType.MAIN1, a, 6); break;
            case "die": gone(g, c, true); break;
            case "ally": mana(me); if (!cast(me, what == null ? "Hill Giant" : what)) return null; break;
            case "sorcery": mana(me); if (!cast(me, "Divination")) return null; break;
            case "gain": mana(me); if (!cast(me, "Angel's Mercy")) return null; break;
            case "land": if (!cast(me, what == null ? "Forest" : what)) return null; break;
            case "allydies": gone(g, find(me, what == null ? "Bronze Sable" : what), false); break;
            case "allysac": gone(g, find(me, what == null ? "Bronze Sable" : what), true); break;
            case "foedies": gone(g, find(a, "Hill Giant"), false); break;
            case "attack": {
                for (Player q : g.getPlayers()) if (q != me) for (Card x : q.getCreaturesInPlay()) x.setTapped(true);
                raid.clear(); for (String n : new String[]{"Grizzly Bears", "Wind Drake"}) raid.add(find(me, n)); if (c != null && c.isCreature()) raid.add(c); raid.addAll(raiders);
                g.getPhaseHandler().devAdvanceToPhase(PhaseType.MAIN2, () -> settle(g)); raid.clear(); break; }
            case "foe": g.getPhaseHandler().devModeSet(PhaseType.MAIN1, a, 6); mana(a); if (!cast(a, what == null ? "Craw Wurm" : what)) return null; break;
            case "upkeep": case "theirs": {
                Player last = scene.equals("upkeep") ? g.getPlayers().get(2) : me; g.getPhaseHandler().devModeSet(PhaseType.CLEANUP, last, 6);
                g.getPhaseHandler().devAdvanceThroughTurnEnd(PhaseType.MAIN1, () -> settle(g)); settle(g); return dump(g); }
            default: throw new RuntimeException("scene " + scene);
        }
        settle(g);
        return dump(g) + "\n" + over(g); }
    /** The end of the turn: end step and cleanup. */
    static String over(Game g) { if (g.isGameOver()) return "over"; g.getPhaseHandler().devModeSet(PhaseType.MAIN2, g.getPhaseHandler().getPlayerTurn(), g.getPhaseHandler().getTurn()); g.getPhaseHandler().devAdvanceToPhase(PhaseType.CLEANUP, () -> settle(g)); settle(g); return dump(g); }

    // ---- what it looks like
    static final Keyword[] KW = {Keyword.FLYING, Keyword.REACH, Keyword.HASTE, Keyword.VIGILANCE, Keyword.TRAMPLE, Keyword.DEATHTOUCH, Keyword.LIFELINK, Keyword.FIRST_STRIKE, Keyword.DOUBLE_STRIKE, Keyword.MENACE, Keyword.HEXPROOF, Keyword.INDESTRUCTIBLE, Keyword.SHROUD};
    static final String[] KS = {"fly", "reach", "haste", "vig", "tramp", "death", "life", "first", "double", "menace", "hex", "ind", "shroud"};
    static String name(Card c) { String n = c.getName().replaceAll(" Token$", ""); return c.isFaceDown() ? "face-down" : c.isToken() ? n + "~" : n; }
    static String cards(Iterable<Card> l) { List<String> s = new ArrayList<>(); for (Card c : l) s.add(c.isFaceDown() ? c.getPaperCard().getName() : c.getState(CardStateName.Original) == null ? c.getName() : c.getState(CardStateName.Original).getName()); Collections.sort(s); return String.join(",", s); }
    static String dump(Game g) {
        StringBuilder b = new StringBuilder();
        for (Player p : g.getRegisteredPlayers()) {
            if (b.length() > 0) b.append(" || ");
            if (p.hasLost()) { b.append("lost"); continue; }
            b.append("life ").append(p.getLife()).append(" | poison ").append(p.getPoisonCounters()).append(" | energy ").append(p.getCounters(CounterEnumType.ENERGY)).append(" | mana ").append(p.getManaPool().totalMana())
             .append(" | hand ").append(cards(p.getCardsIn(ZoneType.Hand))).append(" | grave ").append(cards(p.getCardsIn(ZoneType.Graveyard))).append(" | exile ").append(cards(Iterables.filter(p.getCardsIn(ZoneType.Exile), c -> !c.isToken()))).append(" | library ").append(p.getCardsIn(ZoneType.Library).size());
            List<String> l = new ArrayList<>(); for (Card c : p.getCardsIn(ZoneType.Battlefield)) if (!c.isPhasedOut()) l.add(perm(c, p));
            Collections.sort(l); b.append(" | table ").append(String.join("; ", l));
        }
        return b.toString(); }
    static String perm(Card c, Player p) {
        StringBuilder s = new StringBuilder(name(c));
        if (c.isCreature()) { s.append(' ').append(c.getNetPower()).append('/').append(c.getNetToughness()); for (int k = 0; k < KW.length; k++) if (c.hasKeyword(KW[k])) s.append(' ').append(KS[k]); if (c.getDamage() > 0) s.append(" dmg").append(c.getDamage()); }
        if (c.isTapped()) s.append(" T");
        int pl = c.getCounters(CounterEnumType.P1P1) - c.getCounters(CounterEnumType.M1M1), o = 0;
        for (Multiset.Entry<CounterType> e : c.getCounters().entrySet()) if (!e.getElement().is(CounterEnumType.P1P1) && !e.getElement().is(CounterEnumType.M1M1) && !e.getElement().isKeywordCounter()) o += e.getCount();
        if (pl != 0) s.append(" +").append(pl); if (o != 0) s.append(" #").append(o);
        if (c.isAttachedToEntity()) s.append(" on ").append(c.getEntityAttachedTo() instanceof Card x ? name(x) + "/" + x.getController().getId() : "player");
        if (c.getOwner() != p) s.append(" of ").append(c.getOwner().getId());
        return s.toString(); }
    static String quote(String s) { return '"' + s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n") + '"'; }

    public static void main(String[] args) throws Exception {
        PrintStream out = System.out; if (!LOUD) System.setOut(new PrintStream(OutputStream.nullOutputStream())); if (!LOUD) System.setErr(new PrintStream(OutputStream.nullOutputStream()));
        GuiBase.setInterface(new GuiDesktop());
        FModel.initialize(null, q -> { q.setPref(FPref.LOAD_CARD_SCRIPTS_LAZILY, true); q.setPref(FPref.UI_LANGUAGE, "en-US"); return null; });
        String part = ""; for (String l : Files.readAllLines(Path.of(args[0]))) if (l.startsWith("= ")) part = l.substring(2); else if (!l.startsWith("#") && !l.isBlank()) PLACES.computeIfAbsent(part, x -> new ArrayList<>()).add(l.split("\\|"));
        out.println("ready"); out.flush();
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
        for (String l; (l = in.readLine()) != null; ) {
            String[] j = l.split("\t", -1), at = j[4].split(";"); int limit = Integer.parseInt(j[3]); most = 1;
            place = new ArrayList<>(PLACES.get(at[0])); for (int k = 1; k < at.length; k++) place.add(at[k].split("\\|"));
            // outcome -> [seen, seen without anybody declining or an opponent choosing, seen where only you declined]
            Map<String, int[]> seen = new TreeMap<>(); Map<String, Integer> bad = new TreeMap<>(); int n = 0, quiet = 0, none = 0; long t = System.nanoTime();
            for (; n < limit && quiet < (most < 2 ? limit > 200 ? 60 : 4 : Math.max(10 + 2 * most, 8 + 2 * seen.size()) * (limit > 200 ? 6 : 1)); n++) {
                long seed = (j[0] + j[1]).hashCode() * 31L + n; seed = seed * 0x9E3779B97F4A7C15L; seed ^= seed >>> 29; R = new Random(seed); MyRandom.setRandom(new Random(seed)); declined = foe = false; odd = null; String s = null;
                try { s = scene(j[0], j[1], j[2].equals("1")); } catch (Throwable x) { StackTraceElement[] st = x.getStackTrace(); odd = x + (st.length > 0 ? " at " + st[0] : ""); if (LOUD) x.printStackTrace(); }
                if (odd != null) { bad.merge(odd, 1, Integer::sum); quiet++; continue; }
                if (s == null) { none++; quiet++; continue; }
                int[] k = seen.get(s); if (k == null) { seen.put(s, k = new int[3]); quiet = 0; } else quiet++;
                k[0]++; if (!declined && !foe) k[1]++; if (declined && !foe) k[2]++;
            }
            StringBuilder b = new StringBuilder("{\"card\":" + quote(j[0]) + ",\"scene\":" + quote(j[1]) + ",\"at\":" + quote(j[4]) + ",\"n\":" + n + ",\"none\":" + none + ",\"ms\":" + (System.nanoTime() - t) / 1000000 + ",\"full\":" + (n < most) + ",\"bad\":{");
            String c = ""; for (var e : bad.entrySet()) { b.append(c).append(quote(e.getKey())).append(':').append(e.getValue()); c = ","; }
            b.append("},\"out\":{"); c = ""; for (var e : seen.entrySet()) { b.append(c).append(quote(e.getKey())).append(":[").append(e.getValue()[0]).append(',').append(e.getValue()[1]).append(',').append(e.getValue()[2]).append(']'); c = ","; }
            out.println(b.append("}}")); out.flush();
        }
        System.exit(0);
    }
}
