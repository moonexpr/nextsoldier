//! A CLuaNextBot's `IVision`, in Rust: `CLuaNextBotVision` looks for the hostile among what it
//! may look at, remembers them as a bot should (`known`), and answers the engine's questions
//! of it. It is `base_nextbot2`'s `sv_vision.lua` and the Lua of `nextsoldier.senses.vision`,
//! moved here, with what reaches the engine asked through [`World`]. Its class (Lua) configures
//! it (relations, a pinned threat, its urgency) and hears what changed after each look
//! (`take_events`, `take_looks`); it never calls into Lua.
//!
//! A look is every [`scan_interval`] of the bot's urgency, from 1 s at ease to 0.2 s: the
//! hostile within its range, in its cone or near it or noticed (its enemy, whoever hurt it, a
//! noise it heard), by a line from its eyes to their centre or their eyes. What its PVS leaves
//! out is not traced, except what it knows of and on every fifth look.

use super::closest::near_threat_rank;
use super::known::{
    scan_interval, Estimate, Event, Known, Track, Tuning, Unsettled, SCAN_MAX, SCAN_MIN, V3,
};
use super::relations::{Faction, Factions, Relation, Relations};
use crate::engine::component_world::{by_teams, Disposition, Urgency, World};
use crate::nb_attention::attention::{Attention, Lifetime, Point};
use crate::nb_player::component::{Entity, Vector, Vision};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// IVision's answer for "never": what `GetTimeSinceVisible` is when nothing was ever visible.
pub const NEVER: f32 = 9_999_999_999.9;
/// How far it sees, in units.
pub const SIGHT_RANGE: f32 = 15_000.0;
/// How wide it sees (the whole cone), in degrees; near DrGBase's, which the war's orders were
/// tuned against.
pub const FIELD_OF_VIEW: f32 = 150.0;
/// What is this near is noticed wherever it stands.
pub const NOTICE_NEAR: f32 = 200.0;
/// How soon it recognizes what it sees, and how long it remembers (DrGBase's SpotDuration).
pub const REACTION: f64 = 0.1;
/// See [`REACTION`].
pub const MEMORY: f64 = 30.0;
/// How long being hurt keeps it stressed, falling off over the span.
pub const HURT_SPAN: f64 = 5.0;
/// How stressful a hostile it heard lately counts, and an enemy fought in sight.
pub const HEARD_STRESS: f64 = 0.5;
/// See [`HEARD_STRESS`].
pub const FIGHT_STRESS: f64 = 1.0;
/// How long a hostile noise it heard keeps its source noticed.
pub const HEARD_NOTICE: f64 = 2.0;
/// Seconds an enemy heard but never seen is remembered from its first hearing (L4D2's
/// audible timeout).
pub const AUDIBLE_MEMORY: f64 = 5.0;
/// A noise within `HEARING_NEAR` is always heard; one beyond `HEARING_FAR` never; between, the
/// chance falls from 1 to 0 with the range (L4D2's sb_near_hearing_range, sb_far_hearing_range).
pub const HEARING_NEAR: f32 = 500.0;
/// See [`HEARING_NEAR`].
pub const HEARING_FAR: f32 = 1500.0;
/// Seconds after hearing an enemy before it is recognized: a reaction drawn between these
/// (L4D2's 0.3 to 1.0).
pub const HEARD_REACTION_MIN: f64 = 0.3;
/// See [`HEARD_REACTION_MIN`].
pub const HEARD_REACTION_MAX: f64 = 1.0;

/// The host's draws for one hearing, each from 0 up to 1: whether the noise is heard at its
/// range (`chance`, heard while below the chance of hearing) and how long the reaction takes
/// (`delay`, the way from [`HEARD_REACTION_MIN`] to [`HEARD_REACTION_MAX`]). Zeroes: heard for
/// sure, recognized after the least reaction.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeardDraws {
    pub chance: f64,
    pub delay: f64,
}

/// The chance of hearing a noise `range` away, from 1 within [`HEARING_NEAR`] to 0 at
/// [`HEARING_FAR`].
pub fn hearing_chance(range: f32) -> f64 {
    if range < HEARING_NEAR {
        return 1.0;
    }
    if range >= HEARING_FAR {
        return 0.0;
    }
    1.0 - f64::from((range - HEARING_NEAR) / (HEARING_FAR - HEARING_NEAR))
}

/// How long a hearing's reaction takes, for a draw of `delay`.
pub fn heard_reaction(delay: f64) -> f64 {
    HEARD_REACTION_MIN + (HEARD_REACTION_MAX - HEARD_REACTION_MIN) * delay.clamp(0.0, 1.0)
}
/// Every this-many'th look is a full one, tracing for what its PVS leaves out.
pub const FULL_LOOK: u64 = 5;
/// Looks are phased over this many parts of the shortest interval.
pub const PHASES: u64 = 8;

/// How wide it sees, the whole cone, in degrees: more than none and no more than all the way
/// round. Made only by [`FieldOfView::new`], so one that exists is one sight can have.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct FieldOfView(f32);

impl FieldOfView {
    /// [`FIELD_OF_VIEW`].
    pub const DEFAULT: FieldOfView = FieldOfView(FIELD_OF_VIEW);

    /// `degrees` as a field of view, or none when sight cannot be that wide (none, less, past
    /// all the way round, not a number).
    pub fn new(degrees: f32) -> Option<FieldOfView> {
        (degrees > 0.0 && degrees <= 360.0).then_some(FieldOfView(degrees))
    }

    /// Its degrees.
    pub fn degrees(self) -> f32 {
        self.0
    }

    /// The cosine of half of it: what a direction's cosine to the facing must reach to be in it.
    fn cos_half(self) -> f32 {
        (self.0.to_radians() / 2.0).cos()
    }
}

/// A time sight can take, in seconds: finite, and none or more.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Seconds(f64);

impl Seconds {
    /// `seconds`, or none when it is less than none or not a finite number.
    pub fn new(seconds: f64) -> Option<Seconds> {
        (seconds.is_finite() && seconds >= 0.0).then_some(Seconds(seconds))
    }

    /// Its seconds.
    pub fn get(self) -> f64 {
        self.0
    }
}

/// A distance sight can take, in units: finite, and none or more.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Distance(f32);

impl Distance {
    /// `units`, or none when it is less than none or not a finite number.
    pub fn new(units: f32) -> Option<Distance> {
        (units.is_finite() && units >= 0.0).then_some(Distance(units))
    }

    /// `units`, or none when it is not more than none: a reach that reaches somewhere.
    pub fn positive(units: f32) -> Option<Distance> {
        Distance::new(units).filter(|d| d.0 > 0.0)
    }

    /// Its units.
    pub fn get(self) -> f32 {
        self.0
    }
}

/// How it sees: what the profile and the class give it, held to what sight can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    range: f32,
    field_of_view: FieldOfView,
    notice_near: f32,
    phase: f64,
    cull_by_pvs: bool,
    tuning: Tuning,
    hostility: Hostility,
    /// Toward anyone its relations do not name, and one sharing a faction with it.
    default_disposition: Disposition,
    ally_disposition: Disposition,
}

impl Settings {
    /// The base's sight, its looks `phase` (0 to 1: its entity index over [`PHASES`]) of the
    /// way through the shortest interval, reading motion with `track`. `cull_by_pvs`: whether
    /// its class lets looks skip what its PVS leaves out.
    pub fn new(phase: f64, cull_by_pvs: bool, track: Track) -> Settings {
        Settings {
            range: SIGHT_RANGE,
            field_of_view: FieldOfView::DEFAULT,
            notice_near: NOTICE_NEAR,
            phase: phase.clamp(0.0, 1.0),
            cull_by_pvs,
            tuning: Tuning {
                reaction: REACTION,
                memory: MEMORY,
                audible_memory: AUDIBLE_MEMORY,
                unseen: true,
                track,
            },
            hostility: Hostility::Relations,
            default_disposition: Disposition::Neutral,
            ally_disposition: Disposition::Like,
        }
    }

    /// These settings with what a host said of its bot's sight in place of the base's; each
    /// value one sight can have, as its type holds.
    pub fn with(mut self, overrides: Overrides) -> Settings {
        if let Some(reaction) = overrides.reaction {
            self.tuning.reaction = reaction.get();
        }
        if let Some(memory) = overrides.memory {
            self.tuning.memory = memory.get();
        }
        if let Some(range) = overrides.range {
            self.range = range.get();
        }
        if let Some(fov) = overrides.field_of_view {
            self.field_of_view = fov;
        }
        if let Some(near) = overrides.notice_near {
            self.notice_near = near.get();
        }
        if let Some(hostility) = overrides.hostility {
            self.hostility = hostility;
        }
        if let Some(disposition) = overrides.default_disposition {
            self.default_disposition = disposition;
        }
        if let Some(disposition) = overrides.ally_disposition {
            self.ally_disposition = disposition;
        }
        self
    }
}

/// What a host may say of its bot's sight in place of the base's, as a mode tunes its own
/// (the AI war's bot players: its difficulty's reaction, TF2's 90 degrees); each none keeps
/// the base's. Parsed from a host by [`super::sight_host::parse`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overrides {
    /// Seconds in sight before an enemy is recognized ([`REACTION`]).
    pub reaction: Option<Seconds>,
    /// Seconds out of sight before a recognized enemy is forgotten ([`MEMORY`]).
    pub memory: Option<Seconds>,
    /// How far it sees ([`SIGHT_RANGE`]), more than none.
    pub range: Option<Distance>,
    /// How wide it sees, the whole cone, in degrees ([`FIELD_OF_VIEW`]).
    pub field_of_view: Option<FieldOfView>,
    /// What is this near is noticed wherever it stands ([`NOTICE_NEAR`]).
    pub notice_near: Option<Distance>,
    /// Who it is hostile to ([`Hostility::Relations`]).
    pub hostility: Option<Hostility>,
    /// Its relations' disposition toward anyone they do not name ([`Disposition::Neutral`]).
    pub default_disposition: Option<Disposition>,
    /// Its relations' disposition toward one sharing a faction with it ([`Disposition::Like`]).
    pub ally_disposition: Option<Disposition>,
}

/// Who a bot is hostile to: whom its own relations say ([`Relations`], as its class set
/// them), or the teams its world says each body fights for ([`by_teams`], as TF2's bots).
/// Neither calls into Lua.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hostility {
    /// Its relations'.
    #[default]
    Relations,
    /// The teams' (`by_teams`).
    Teams,
}

/// A look it took, as its battery pays for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Seconds until its next.
    pub interval: f64,
    /// How much quicker than its slowest it looked: [`SCAN_MIN`] over its interval, 1 at its
    /// quickest.
    pub quickness: f64,
}

/// An entity's place in the order of phases.
pub fn phase_of(entity_index: usize) -> f64 {
    (entity_index as u64 % PHASES) as f64 / PHASES as f64
}

/// What a bot has gone through since its last look, which its next look reads.
struct State {
    known: Known,
    next_look: f64,
    looks: u64,
    /// The hostile it heard, noticed wherever they stand until their time.
    noticed: HashMap<Entity, f64>,
    /// Who last hurt it, noticed wherever they stand, and when.
    attacker: Option<Entity>,
    hurt_at: f64,
    /// The last look that saw anyone, and the one before.
    seen_at: Option<f64>,
    events: Vec<Event>,
    range: f32,
    field_of_view: FieldOfView,
}

/// How far its focus's point may move before the move is told (units): a head following
/// someone is told where they went, not every step.
pub const FOCUS_MOVED: f64 = 4.0;

/// What changed in where its head looks, since it was last told ([`CLuaNextBotVision::take_focus_change`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FocusChange {
    /// It looks at `point`, kept under `key`, asked at `priority`.
    On {
        key: u32,
        point: Point,
        priority: i32,
    },
    /// It looks at nothing.
    Lost,
}

/// A CLuaNextBot's `IVision`.
pub struct CLuaNextBotVision {
    me: Entity,
    world: Rc<dyn World>,
    settings: Settings,
    state: RefCell<State>,
    /// Its contact as of the last look, readable while it looks.
    contact: Cell<Option<Entity>>,
    /// Its relations toward others, as its class set them.
    relations: RefCell<Relations>,
    /// The factions each entity is in, its own among them: every vision's one book.
    factions: Rc<RefCell<Factions>>,
    /// The threat its orders keep to, first of any when it ranks them.
    pin: Cell<Option<Entity>>,
    /// Its urgency as its class last set it; at ease until then.
    urgency: Cell<Urgency>,
    /// The looks it took since they were last taken, for its class's battery to pay for.
    looks: RefCell<Vec<Look>>,
    /// What its head is asked to look at: its own until its body's is shared with it
    /// (`share_attention`), so the body's own requests (the engine's `AimHeadTowards`) and
    /// its class's are one.
    attention: RefCell<Rc<RefCell<Attention>>>,
    /// Its focus as last told: its key, its point and its priority.
    told: Cell<Option<(u32, Point, i32)>>,
}

fn distance(a: Point, b: Point) -> f64 {
    let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (x * x + y * y + z * z).sqrt()
}

fn point(v: Vector) -> V3 {
    [v.0[0] as f64, v.0[1] as f64, v.0[2] as f64]
}

fn dot(a: Vector, b: Vector) -> f32 {
    a.0[0] * b.0[0] + a.0[1] * b.0[1] + a.0[2] * b.0[2]
}

fn minus(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]])
}

fn length(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

impl CLuaNextBotVision {
    /// The vision of `me`, looking through `world`, reading who is in which
    /// faction from `factions` (every vision's one book); its first look comes in a phase of
    /// the shortest interval, so bots made together do not look on one tick.
    pub fn new(
        me: Entity,
        world: Rc<dyn World>,
        factions: Rc<RefCell<Factions>>,
        settings: Settings,
    ) -> CLuaNextBotVision {
        let now = world.now();
        CLuaNextBotVision {
            me,
            world,
            settings,
            state: RefCell::new(State {
                known: Known::new(settings.tuning),
                next_look: now + SCAN_MIN * settings.phase,
                looks: 0,
                noticed: HashMap::new(),
                attacker: None,
                hurt_at: f64::NEG_INFINITY,
                seen_at: None,
                events: Vec::new(),
                range: settings.range,
                field_of_view: settings.field_of_view,
            }),
            contact: Cell::new(None),
            relations: RefCell::new(Relations::new(
                settings.default_disposition,
                settings.ally_disposition,
            )),
            factions,
            pin: Cell::new(None),
            urgency: Cell::new(Urgency::AT_EASE),
            looks: RefCell::new(Vec::new()),
            attention: RefCell::new(Rc::new(RefCell::new(Attention::new()))),
            told: Cell::new(None),
        }
    }

    /// Its body's attention, from now on its own.
    pub fn share_attention(&self, attention: Rc<RefCell<Attention>>) {
        *self.attention.borrow_mut() = attention;
    }

    /// Asks its head to look at `point`, kept under `key`, at `priority`, for `seconds` more
    /// than none; a lifetime that is not more than none is no request.
    pub fn attend(&self, key: u32, point: Point, priority: i32, seconds: f64) {
        if let Some(lifetime) = Lifetime::new(seconds) {
            let now = self.world.now();
            self.attention
                .borrow()
                .borrow_mut()
                .track(now, key, point, priority, lifetime);
        }
    }

    /// Drops what is kept under `key` (an entity removed, a request taken back).
    pub fn unattend(&self, key: u32) {
        self.attention.borrow().borrow_mut().forget(key);
    }

    /// What its head looks at now: its key, its point and how pressing it was asked to be.
    pub fn focus(&self) -> Option<(u32, Point, i32)> {
        let now = self.world.now();
        self.attention.borrow().borrow_mut().focus_request(now)
    }

    /// Where its head looks, if that changed since it was last told: another key or
    /// priority, the point moved more than [`FOCUS_MOVED`], or nothing to look at.
    pub fn take_focus_change(&self) -> Option<FocusChange> {
        let now = self.focus();
        let told = self.told.get();
        let changed = match (told, now) {
            (None, None) => false,
            (Some((key, point, priority)), Some((now_key, now_point, now_priority))) => {
                key != now_key
                    || priority != now_priority
                    || distance(point, now_point) > FOCUS_MOVED
            }
            _ => true,
        };
        if !changed {
            return None;
        }
        self.told.set(now);
        Some(match now {
            Some((key, point, priority)) => FocusChange::On {
                key,
                point,
                priority,
            },
            None => FocusChange::Lost,
        })
    }

    /// The enemy it settled on, as of its last look.
    pub fn enemy(&self) -> Option<Entity> {
        self.contact.get()
    }

    /// Whether `who` is in sight as of the last look.
    pub fn visible(&self, who: Entity) -> bool {
        self.state.borrow().known.visible(who)
    }

    /// Whether `who` is recognized as of `now`: in sight for the reaction time, or so once.
    pub fn recognized(&self, who: Entity, now: f64) -> bool {
        self.state.borrow().known.recognized(who, now)
    }

    /// Where it believes `who` is at `at`, and how fast it goes then; none for one it does
    /// not know.
    pub fn estimate(&self, who: Entity, at: f64) -> Option<Estimate> {
        self.state.borrow().known.estimate(who, at)
    }

    /// Where it last saw `who` (its centre), as GMod's `NPC:GetEnemyLastKnownPos` and the SDK's
    /// `CKnownEntity::GetLastKnownPosition`; none for one it does not know.
    pub fn enemy_last_known_pos(&self, who: Entity) -> Option<V3> {
        let sighting = self.state.borrow().known.last_known(who)?;
        Some(sighting.position)
    }

    /// Its contact picked again for what its knowledge changed ([`Self::ranks_above`]), then
    /// taken, with the events.
    fn settle(&self, unsettled: Unsettled) {
        let settled = unsettled.pick(&|a, b| self.ranks_above(a, b));
        let mut state = self.state.borrow_mut();
        let events = state.known.settle(settled);
        self.contact.set(state.known.contact());
        state.events.extend(events);
    }

    /// What changed in what it knows since this was last asked, in order: its class's
    /// `OnSpotted`, `OnLost`, `OnNewEnemy`, `OnLastEnemy` follow them.
    pub fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut self.state.borrow_mut().events)
    }

    /// It was hurt by `attacker`: noticed at the next look, wherever it stands.
    pub fn hurt(&self, attacker: Entity) {
        let now = self.world.now();
        let mut state = self.state.borrow_mut();
        state.attacker = Some(attacker);
        state.hurt_at = now;
    }

    /// It heard `who`, a hostile source, at `at`, by `draws`: heard at all by its range
    /// ([`hearing_chance`]; a bot with no body hears everything), then known where it was
    /// heard, noticed for its next looks wherever it stands, and recognized after its reaction
    /// ([`heard_reaction`]) unless it already was.
    pub fn hear(&self, who: Entity, at: Vector, draws: HeardDraws) {
        if let Some(me) = self.world.body_of(self.me) {
            let chance = hearing_chance(length(minus(at, me.eyes)));
            if draws.chance >= chance {
                return;
            }
        }
        let now = self.world.now();
        let unsettled = {
            let mut state = self.state.borrow_mut();
            state.noticed.insert(who, now + HEARD_NOTICE);
            state
                .known
                .hear(now, who, point(at), heard_reaction(draws.delay))
        };
        self.settle(unsettled);
    }

    /// `who` is no more (the engine removed the entity): forgotten at once, as a thing it
    /// noticed, was hurt by or knew of, and its contact picked again.
    pub fn forget(&self, who: Entity) {
        let unsettled = {
            let mut state = self.state.borrow_mut();
            state.noticed.remove(&who);
            if state.attacker == Some(who) {
                state.attacker = None;
            }
            state.known.forget(who)
        };
        self.relations.borrow_mut().forget(who);
        if self.pin.get() == Some(who) {
            self.pin.set(None);
        }
        self.settle(unsettled);
    }

    /// The threat its orders keep to, or none: the first of any when it ranks threats.
    pub fn pin(&self, threat: Option<Entity>) {
        self.pin.set(threat);
    }

    /// The threat it keeps to.
    pub fn pinned(&self) -> Option<Entity> {
        self.pin.get()
    }

    /// Its urgency from now on, as its class says when it changes.
    pub fn set_urgency(&self, urgency: Urgency) {
        self.urgency.set(urgency);
    }

    /// The looks it took since this was last asked, in order, for its battery to pay for.
    pub fn take_looks(&self) -> Vec<Look> {
        std::mem::take(&mut self.looks.borrow_mut())
    }

    /// Whether `a` ranks above `b`: the pinned; then one close
    /// ([`CLOSE_THREAT_RANGE`](super::closest::CLOSE_THREAT_RANGE)) over
    /// one not, and of two close the one needing the smaller turn of the head (L4D2's
    /// ThreatSelector: so close, the turn counts for more than the danger); then the higher
    /// priority of its relations; then the nearer to it (one with no body is the farthest).
    fn ranks_above(&self, a: Entity, b: Entity) -> bool {
        match self.pin.get() {
            Some(p) if p == a => return true,
            Some(p) if p == b => return false,
            _ => {}
        }
        let me = self.world.body_of(self.me);
        if let (Some(me), Some(body_a), Some(body_b)) =
            (me, self.world.body_of(a), self.world.body_of(b))
        {
            if let Some(above) =
                near_threat_rank(me.eyes.0, me.facing.0, body_a.center.0, body_b.center.0)
            {
                return above;
            }
        }
        let (pa, pb) = (self.disposition(a).priority, self.disposition(b).priority);
        if pa != pb {
            return pa > pb;
        }
        let Some(me) = me else {
            return false;
        };
        let away = |who| {
            self.world
                .body_of(who)
                .map_or(f32::INFINITY, |body| length(minus(body.center, me.center)))
        };
        away(a) < away(b)
    }

    /// Its relation toward `other`, or none to clear it.
    pub fn relate(&self, other: Entity, relation: Option<Relation>) {
        self.relations.borrow_mut().set_entity(other, relation);
    }

    /// Its relation toward everyone in `faction`, or none to clear it.
    pub fn relate_faction(&self, faction: Faction, relation: Option<Relation>) {
        self.relations.borrow_mut().set_faction(faction, relation);
    }

    /// It is in `faction` too.
    pub fn join(&self, faction: Faction) {
        self.factions.borrow_mut().join(self.me, faction);
    }

    /// It is no longer in `faction`.
    pub fn leave(&self, faction: &Faction) {
        self.factions.borrow_mut().leave(self.me, faction);
    }

    /// The factions it is in, by name.
    pub fn factions(&self) -> Vec<Faction> {
        self.factions.borrow().of(self.me).iter().cloned().collect()
    }

    /// How its relations regard `other` ([`Relations::regard`]), whatever its hostility.
    pub fn disposition(&self, other: Entity) -> Relation {
        let factions = self.factions.borrow();
        self.relations
            .borrow()
            .regard(other, factions.of(self.me), factions.of(other))
    }

    /// How stressed it is now, from 0 to 1: an enemy fought in sight, being hurt
    /// lately (falling off over [`HURT_SPAN`]), a hostile heard lately.
    pub fn stress(&self, now: f64) -> f64 {
        let state = self.state.borrow();
        let mut stress = (1.0 - (now - state.hurt_at) / HURT_SPAN).max(0.0);
        if state
            .known
            .contact()
            .is_some_and(|enemy| state.known.visible(enemy))
        {
            stress = stress.max(FIGHT_STRESS);
        }
        if state.noticed.values().any(|until| *until > now) {
            stress = stress.max(HEARD_STRESS);
        }
        stress
    }

    /// A look at the bot's own pace: nothing before its time, else the hostile in sight
    /// found, its knowledge updated and its class told what its urgency was.
    pub fn look(&self) {
        let now = self.world.now();
        let (looks, noticed, attacker, enemy, range, fov) = {
            let state = self.state.borrow();
            if now < state.next_look {
                return;
            }
            (
                state.looks,
                state.noticed.clone(),
                state.attacker,
                self.contact.get(),
                state.range,
                state.field_of_view,
            )
        };
        let urgency = self.urgency.get();
        let interval = if urgency.exhausted {
            SCAN_MAX
        } else {
            scan_interval(
                urgency.hurry,
                urgency.stress.max(self.stress(now)),
                urgency.adherence,
            )
        };
        self.looks.borrow_mut().push(Look {
            interval,
            quickness: SCAN_MIN / interval,
        });
        let seen = self.sight(now, looks, &noticed, attacker, enemy, range, fov);
        let pruned = {
            let mut state = self.state.borrow_mut();
            state.next_look = now + interval;
            state.looks += 1;
            state.noticed.retain(|_, until| *until > now);
            if !seen.is_empty() {
                state.seen_at = Some(now);
            }
            state.known.prune(&|who| self.world.body_of(who).is_some())
        };
        let told = self.state.borrow().events.len();
        self.settle(pruned);
        let updated = self.state.borrow_mut().known.update(now, &seen);
        self.settle(updated);
        self.tell_sight(told, &seen);
    }

    /// Tells the world each change of sight among its events from `from` on, once nothing of
    /// its state is borrowed: what the engine runs on being told may ask the vision again.
    fn tell_sight(&self, from: usize, seen: &[(Entity, V3)]) {
        let changes: Vec<(Entity, bool)> = self.state.borrow().events[from..]
            .iter()
            .filter_map(|event| match event {
                Event::Sight(who) => Some((*who, true)),
                Event::LostSight(who) => Some((*who, false)),
                _ => None,
            })
            .collect();
        for (who, sighted) in changes {
            let at = seen
                .iter()
                .find(|(other, _)| sighted && *other == who)
                .map(|(_, at)| Vector(at.map(|axis| axis as f32)));
            self.world.tell_sight(self.me, who, at);
        }
    }

    /// How it regards `other`, by its hostility: its relations, or the teams. No call into Lua.
    fn regard(&self, other: Entity) -> Disposition {
        match self.settings.hostility {
            Hostility::Relations => self.disposition(other).disposition,
            Hostility::Teams => match (self.world.body_of(self.me), self.world.body_of(other)) {
                (Some(me), Some(them)) => by_teams(me.team, them.team),
                _ => Disposition::Neutral,
            },
        }
    }

    /// The hostile in sight at `now`, and where.
    #[allow(clippy::too_many_arguments)] // one look's inputs, read once from its state
    fn sight(
        &self,
        now: f64,
        looks: u64,
        noticed: &HashMap<Entity, f64>,
        attacker: Option<Entity>,
        enemy: Option<Entity>,
        range: f32,
        fov: FieldOfView,
    ) -> Vec<(Entity, V3)> {
        let Some(me) = self.world.body_of(self.me) else {
            return Vec::new();
        };
        let (eye, facing) = (me.eyes, me.facing);
        let cos_half = fov.cos_half();
        let culls =
            self.settings.cull_by_pvs && self.world.culls_by_pvs() && looks % FULL_LOOK != 0;
        // the PVS it stands in, made once for the look, if the look uses it
        let pvs = if culls {
            self.world.pvs_from(me.center)
        } else {
            None
        };
        let mut seen = Vec::new();
        for other in self.world.bodies().iter() {
            if other.who == self.me {
                continue;
            }
            let to = minus(other.center, eye);
            let distance = length(to);
            if distance > range || !self.regard(other.who).hostile() {
                continue;
            }
            let known_of = Some(other.who) == enemy
                || Some(other.who) == attacker
                || noticed.get(&other.who).is_some_and(|until| *until > now);
            let in_view = distance <= self.settings.notice_near
                || known_of
                || dot(to, facing) >= cos_half * distance;
            if !in_view {
                continue;
            }
            // what its PVS leaves out it cannot see: no trace for it, but for what it knows of,
            // and on its full looks (and where it stands outside the map, there is no PVS)
            if culls && !known_of {
                if let Some(pvs) = &pvs {
                    if !self.world.in_pvs(pvs, other.center) && !self.world.in_pvs(pvs, other.eyes)
                    {
                        continue;
                    }
                }
            }
            let clear = self
                .world
                .line_clear(eye, other.center, self.me, Some(other.who))
                || self
                    .world
                    .line_clear(eye, other.eyes, self.me, Some(other.who));
            if clear {
                seen.push((other.who, point(other.center)));
            }
        }
        seen
    }
}

impl Vision for CLuaNextBotVision {
    fn answers(&self, name: &str) -> bool {
        matches!(
            name,
            "Reset"
                | "Update"
                | "GetTimeSinceVisible"
                | "GetMaxVisionRange"
                | "GetMinRecognizeTime"
                | "IsIgnored"
                | "IsVisibleEntityNoticed"
                | "GetDefaultFieldOfView"
                | "GetFieldOfView"
                | "SetFieldOfView"
                | "IsLineOfSightClear"
                | "IsLineOfSightClearToEntity"
        )
    }

    fn reset(&self) -> Option<()> {
        let now = self.world.now();
        let mut state = self.state.borrow_mut();
        state.known.forget_all();
        state.noticed.clear();
        state.attacker = None;
        state.hurt_at = f64::NEG_INFINITY;
        state.seen_at = None;
        state.events.clear();
        state.looks = 0;
        state.next_look = now + SCAN_MIN * self.settings.phase;
        self.contact.set(None);
        Some(())
    }

    fn update(&self, _interval: f32) -> Option<()> {
        self.look();
        Some(())
    }

    fn time_since_visible(&self, _team: i32) -> Option<f32> {
        let now = self.world.now();
        let state = self.state.borrow();
        if state.known.each().any(|who| state.known.visible(who)) {
            return Some(0.0);
        }
        Some(state.seen_at.map_or(NEVER, |at| (now - at) as f32))
    }

    fn max_vision_range(&self) -> Option<f32> {
        Some(self.state.borrow().range)
    }

    fn min_recognize_time(&self) -> Option<f32> {
        Some(self.settings.tuning.reaction as f32)
    }

    /// Whoever is untargetable is ignored.
    fn is_ignored(&self, entity: Option<Entity>) -> Option<bool> {
        Some(entity.is_some_and(|who| self.world.body_of(who).is_none()))
    }

    fn is_visible_entity_noticed(&self, entity: Option<Entity>) -> Option<bool> {
        let who = entity?;
        let now = self.world.now();
        let state = self.state.borrow();
        Some(state.known.visible(who) && state.known.recognized(who, now))
    }

    fn default_field_of_view(&self) -> Option<f32> {
        Some(self.settings.field_of_view.degrees())
    }

    fn field_of_view(&self) -> Option<f32> {
        Some(self.state.borrow().field_of_view.degrees())
    }

    /// One sight cannot have ([`FieldOfView::new`]) is left to the engine's own.
    fn set_field_of_view(&self, degrees: f32) -> Option<()> {
        self.state.borrow_mut().field_of_view = FieldOfView::new(degrees)?;
        Some(())
    }

    fn is_line_of_sight_clear(&self, at: Vector) -> Option<bool> {
        let eye = self.world.body_of(self.me)?.eyes;
        Some(self.world.line_clear(eye, at, self.me, None))
    }

    fn is_line_of_sight_clear_to_entity(&self, entity: Option<Entity>) -> Option<bool> {
        let who = entity?;
        let (eye, center) = (
            self.world.body_of(self.me)?.eyes,
            self.world.body_of(who)?.center,
        );
        Some(self.world.line_clear(eye, center, self.me, Some(who)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::component_world::{Body, Disposition, Pvs, Urgency};
    use crate::nb_vision::closest::CLOSE_THREAT_RANGE;
    use std::collections::HashSet;

    fn who(n: usize) -> Entity {
        Entity::from_raw(n).expect("a nonzero handle")
    }

    fn at(x: f32, y: f32) -> Vector {
        Vector([x, y, 0.0])
    }

    const TRACK: Track = Track {
        alpha: 0.5,
        beta: 0.4,
        gamma: 0.0,
    };

    /// A world as a table: where each is, who is hostile and what blocks sight.
    struct Table {
        now: Cell<f64>,
        places: RefCell<HashMap<Entity, Vector>>,
        untargetable: RefCell<HashSet<Entity>>,
        dead: RefCell<HashSet<Entity>>,
        walled: RefCell<HashSet<Entity>>,
        outside_pvs: RefCell<HashSet<Entity>>,
        traces: Cell<u32>,
        pvs_made: Cell<u32>,
        pvs_tests: Cell<u32>,
        culls: Cell<bool>,
        /// The team each fights for; none said is unassigned.
        teams: RefCell<HashMap<Entity, i32>>,
    }

    impl Table {
        fn new() -> Rc<Table> {
            Rc::new(Table {
                now: Cell::new(0.0),
                places: RefCell::default(),
                untargetable: RefCell::default(),
                dead: RefCell::default(),
                walled: RefCell::default(),
                outside_pvs: RefCell::default(),
                traces: Cell::new(0),
                pvs_made: Cell::new(0),
                pvs_tests: Cell::new(0),
                culls: Cell::new(true),
                teams: RefCell::default(),
            })
        }

        fn put(&self, who: Entity, at: Vector) {
            self.places.borrow_mut().insert(who, at);
        }
    }

    impl World for Table {
        fn now(&self) -> f64 {
            self.now.get()
        }
        fn bodies(&self) -> Rc<[Body]> {
            let mut all: Vec<Body> = self
                .places
                .borrow()
                .iter()
                .filter(|(who, _)| {
                    !self.untargetable.borrow().contains(who) && !self.dead.borrow().contains(who)
                })
                .map(|(who, at)| Body {
                    who: *who,
                    center: *at,
                    eyes: *at,
                    facing: Vector([1.0, 0.0, 0.0]),
                    team: self.teams.borrow().get(who).copied().unwrap_or(0),
                })
                .collect();
            all.sort_by_key(|body| body.who.raw());
            all.into()
        }
        fn line_clear(&self, _: Vector, _: Vector, _: Entity, target: Option<Entity>) -> bool {
            self.traces.set(self.traces.get() + 1);
            target.is_none_or(|t| !self.walled.borrow().contains(&t))
        }
        fn pvs_from(&self, _: Vector) -> Option<Pvs> {
            self.pvs_made.set(self.pvs_made.get() + 1);
            Some(Pvs(Vec::new()))
        }
        fn in_pvs(&self, _: &Pvs, point: Vector) -> bool {
            self.pvs_tests.set(self.pvs_tests.get() + 1);
            let outside = self.outside_pvs.borrow();
            !self
                .places
                .borrow()
                .iter()
                .any(|(who, at)| outside.contains(who) && *at == point)
        }
        fn culls_by_pvs(&self) -> bool {
            self.culls.get()
        }
    }

    const ME: usize = 1;

    /// A hearing heard for sure, recognized after the least reaction.
    const SURE: HeardDraws = HeardDraws {
        chance: 0.0,
        delay: 0.0,
    };

    #[test]
    fn test_hearing_chance_is_sure_near_nil_far_and_falls_between() {
        assert_eq!(hearing_chance(HEARING_NEAR - 1.0), 1.0);
        assert_eq!(hearing_chance(HEARING_FAR), 0.0);
        let half = (HEARING_NEAR + HEARING_FAR) / 2.0;
        assert!((hearing_chance(half) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_heard_reaction_spans_l4d2s() {
        assert_eq!(heard_reaction(0.0), HEARD_REACTION_MIN);
        assert_eq!(heard_reaction(1.0), HEARD_REACTION_MAX);
        assert_eq!(
            heard_reaction(2.0),
            HEARD_REACTION_MAX,
            "a draw past 1 is held"
        );
    }

    #[test]
    fn test_hear_a_noise_beyond_the_far_hearing_range_is_not_heard() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-2000.0, 0.0));
        vision.hear(who(2), at(-2000.0, 0.0), SURE);
        assert_eq!(vision.enemy(), None);
        assert!(!vision.recognized(who(2), 0.0));
    }

    #[test]
    fn test_hear_a_noise_between_the_ranges_is_heard_by_the_draw() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-1000.0, 0.0));
        // half way out: a chance of a half
        let missed = HeardDraws {
            chance: 0.6,
            delay: 0.0,
        };
        vision.hear(who(2), at(-1000.0, 0.0), missed);
        assert_eq!(vision.enemy(), None, "the draw above the chance: unheard");
        let heard = HeardDraws {
            chance: 0.4,
            delay: 0.0,
        };
        vision.hear(who(2), at(-1000.0, 0.0), heard);
        look_at(&vision, &world, HEARD_REACTION_MIN);
        assert_eq!(vision.enemy(), Some(who(2)));
    }

    #[test]
    fn test_hear_an_enemy_is_recognized_after_the_reaction_drawn() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-5000.0, 0.0));
        vision.hear(
            who(2),
            at(-400.0, 0.0),
            HeardDraws {
                chance: 0.0,
                delay: 1.0,
            },
        );
        assert_eq!(vision.enemy(), None, "heard, not yet recognized");
        assert!(!vision.recognized(who(2), HEARD_REACTION_MAX - 0.1));
        assert!(vision.recognized(who(2), HEARD_REACTION_MAX));
        look_at(&vision, &world, HEARD_REACTION_MAX + 0.1);
        assert_eq!(vision.enemy(), Some(who(2)), "pursued once recognized");
    }

    /// The base's sight, hating anyone its relations do not name.
    fn hating() -> Settings {
        Settings::new(0.0, true, TRACK).with(Overrides {
            default_disposition: Some(Disposition::Hate),
            ..Overrides::default()
        })
    }

    fn bot(world: &Rc<Table>) -> CLuaNextBotVision {
        world.put(who(ME), at(0.0, 0.0));
        CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            Rc::new(RefCell::new(Factions::default())),
            hating(),
        )
    }

    /// Looks at `time`, however long after the last look that is.
    fn look_at(vision: &CLuaNextBotVision, world: &Table, time: f64) {
        world.now.set(time);
        vision.look();
    }

    #[test]
    fn test_field_of_view_is_more_than_none_and_no_more_than_all_the_way_round() {
        assert_eq!(FieldOfView::new(90.0).map(FieldOfView::degrees), Some(90.0));
        assert_eq!(
            FieldOfView::new(360.0).map(FieldOfView::degrees),
            Some(360.0)
        );
        for refused in [0.0, -10.0, 360.5, f32::NAN, f32::INFINITY] {
            assert_eq!(FieldOfView::new(refused), None, "{refused}");
        }
        assert_eq!(FieldOfView::DEFAULT.degrees(), FIELD_OF_VIEW);
    }

    #[test]
    fn test_take_focus_change_a_request_is_told_once() {
        let world = Table::new();
        let vision = bot(&world);
        vision.attend(7, [10.0, 0.0, 64.0], 2, 3.0);
        assert_eq!(
            vision.take_focus_change(),
            Some(FocusChange::On {
                key: 7,
                point: [10.0, 0.0, 64.0],
                priority: 2
            })
        );
        assert_eq!(vision.take_focus_change(), None, "told already");
    }

    #[test]
    fn test_take_focus_change_a_point_that_barely_moves_is_no_change() {
        let world = Table::new();
        let vision = bot(&world);
        vision.attend(7, [10.0, 0.0, 64.0], 2, 3.0);
        vision.take_focus_change();
        vision.attend(7, [10.0 + FOCUS_MOVED / 2.0, 0.0, 64.0], 2, 3.0);
        assert_eq!(vision.take_focus_change(), None, "within FOCUS_MOVED");
        vision.attend(7, [10.0 + FOCUS_MOVED * 2.0, 0.0, 64.0], 2, 3.0);
        assert!(
            matches!(
                vision.take_focus_change(),
                Some(FocusChange::On { key: 7, .. })
            ),
            "moved"
        );
    }

    #[test]
    fn test_take_focus_change_a_request_that_runs_out_is_lost() {
        let world = Table::new();
        let vision = bot(&world);
        vision.attend(7, [10.0, 0.0, 64.0], 2, 1.0);
        vision.take_focus_change();
        world.now.set(2.0);
        assert_eq!(vision.take_focus_change(), Some(FocusChange::Lost));
        assert_eq!(vision.take_focus_change(), None, "told already");
    }

    #[test]
    fn test_take_focus_change_something_more_pressing_takes_the_focus() {
        let world = Table::new();
        let vision = bot(&world);
        vision.attend(7, [10.0, 0.0, 64.0], 1, 3.0);
        vision.take_focus_change();
        vision.attend(8, [0.0, 10.0, 64.0], 3, 3.0);
        assert!(matches!(
            vision.take_focus_change(),
            Some(FocusChange::On {
                key: 8,
                priority: 3,
                ..
            })
        ));
    }

    #[test]
    fn test_unattend_drops_its_request() {
        let world = Table::new();
        let vision = bot(&world);
        vision.attend(7, [10.0, 0.0, 64.0], 1, 3.0);
        vision.unattend(7);
        assert_eq!(vision.focus(), None);
    }

    #[test]
    fn test_share_attention_the_bodys_requests_are_its_own() {
        let world = Table::new();
        let vision = bot(&world);
        let shared = Rc::new(RefCell::new(Attention::new()));
        vision.share_attention(Rc::clone(&shared));
        let lifetime = Lifetime::new(3.0).expect("a positive lifetime");
        shared
            .borrow_mut()
            .track(0.0, 9, [1.0, 2.0, 3.0], 1, lifetime);
        assert_eq!(vision.focus(), Some((9, [1.0, 2.0, 3.0], 1)));
    }

    #[test]
    fn test_look_sees_the_hostile_ahead_and_not_behind() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(1000.0, 0.0));
        world.put(who(3), at(-1000.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
        assert!(!vision.visible(who(3)), "behind it, beyond what is near");
    }

    #[test]
    fn test_look_what_is_near_is_seen_wherever_it_stands() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-150.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_look_beyond_its_range_is_not_seen() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(SIGHT_RANGE + 1.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
    }

    #[test]
    fn test_look_a_friend_and_the_untargetable_are_not_looked_for() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(100.0, 0.0));
        world.put(who(3), at(100.0, 10.0));
        vision.relate(
            who(2),
            Some(Relation {
                disposition: Disposition::Like,
                priority: 0,
            }),
        );
        world.untargetable.borrow_mut().insert(who(3));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)) && !vision.visible(who(3)));
    }

    #[test]
    fn test_look_a_wall_between_hides_it_unless_its_eyes_see_past() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        world.walled.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
        assert_eq!(world.traces.get(), 2, "its centre, then its eyes");
    }

    #[test]
    fn test_look_the_pvs_cull_skips_the_trace_for_what_it_leaves_out() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        world.outside_pvs.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        // the first look is a full one: looks % FULL_LOOK == 0
        assert!(vision.visible(who(2)));
        world.traces.set(0);
        look_at(&vision, &world, 5.0);
        assert!(!vision.visible(who(2)));
        assert_eq!(
            world.traces.get(),
            0,
            "no trace for what its PVS leaves out"
        );
    }

    #[test]
    fn test_look_every_fifth_look_traces_for_all() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        world.outside_pvs.borrow_mut().insert(who(2));
        let mut full = Vec::new();
        for n in 0..10 {
            world.traces.set(0);
            look_at(&vision, &world, n as f64 * 2.0);
            full.push(world.traces.get() > 0);
        }
        assert_eq!(
            full,
            [true, false, false, false, false, true, false, false, false, false]
        );
    }

    #[test]
    fn test_look_the_cull_is_off_when_the_world_says_so() {
        let world = Table::new();
        let vision = bot(&world);
        world.culls.set(false);
        world.put(who(2), at(500.0, 0.0));
        world.outside_pvs.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 5.0);
        assert!(vision.visible(who(2)));
        assert_eq!(world.pvs_tests.get(), 0);
    }

    #[test]
    fn test_look_a_class_that_never_culls_traces_for_all() {
        let world = Table::new();
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.0, false, TRACK).with(Overrides {
                default_disposition: Some(Disposition::Hate),
                ..Overrides::default()
            }),
        );
        world.put(who(2), at(500.0, 0.0));
        world.outside_pvs.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 5.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_look_one_pvs_a_look_however_many_it_looks_at() {
        let world = Table::new();
        let vision = bot(&world);
        for n in 2..8 {
            world.put(who(n), at(500.0, n as f32 * 10.0));
        }
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(
            world.pvs_made.get(),
            1,
            "the first look is a full one; the second culls"
        );
        assert!(
            world.pvs_tests.get() >= 6,
            "each candidate is tested against it"
        );
    }

    #[test]
    fn test_look_no_pvs_is_made_when_looks_do_not_cull() {
        let world = Table::new();
        let vision = bot(&world);
        world.culls.set(false);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(world.pvs_made.get(), 0);
    }

    #[test]
    fn test_look_a_body_that_left_the_list_is_forgotten_not_looked_for() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 0.2);
        assert_eq!(vision.enemy(), Some(who(2)));
        world.untargetable.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.4);
        assert_eq!(vision.enemy(), None, "not in the list, so not alive to it");
    }

    #[test]
    fn test_look_not_before_its_time() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        world.put(who(3), at(500.0, 20.0));
        look_at(&vision, &world, 0.5);
        assert!(!vision.visible(who(3)), "the next look is a second after");
        look_at(&vision, &world, 1.0);
        assert!(vision.visible(who(3)));
    }

    #[test]
    fn test_set_urgency_paces_its_looks_and_each_looks_cost_is_queued() {
        let world = Table::new();
        let vision = bot(&world);
        look_at(&vision, &world, 0.0);
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 1.0);
        vision.set_urgency(Urgency {
            exhausted: true,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 1.2);
        let looks = vision.take_looks();
        assert_eq!(looks.len(), 3);
        assert_eq!(looks[0].interval, SCAN_MAX, "at ease until set");
        assert!((looks[1].interval - SCAN_MIN).abs() < 1e-12);
        assert!((looks[1].quickness - 1.0).abs() < 1e-12, "its quickest");
        assert_eq!(looks[2].interval, SCAN_MAX, "exhausted: its slowest");
        assert!(vision.take_looks().is_empty(), "taken");
    }

    #[test]
    fn test_urgency_is_finite_numbers_only() {
        assert!(Urgency::new(0.5, 0.0, 1.0, false).is_some());
        assert!(
            Urgency::new(2.0, -1.0, 0.0, true).is_some(),
            "held to 0..1 where it is read"
        );
        assert_eq!(Urgency::new(f64::NAN, 0.0, 1.0, false), None);
        assert_eq!(Urgency::new(0.0, f64::INFINITY, 1.0, false), None);
    }

    #[test]
    fn test_look_exhausted_it_looks_at_its_slowest() {
        let world = Table::new();
        let vision = bot(&world);
        vision.set_urgency(Urgency {
            hurry: 1.0,
            exhausted: true,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        assert_eq!(vision.take_looks()[0].interval, SCAN_MAX);
    }

    #[test]
    fn test_look_the_first_look_is_phased_within_the_shortest_interval() {
        let world = Table::new();
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.5, true, TRACK),
        );
        look_at(&vision, &world, 0.05);
        assert!(vision.take_looks().is_empty(), "not yet: phased by half");
        look_at(&vision, &world, SCAN_MIN * 0.5);
        assert_eq!(vision.take_looks().len(), 1);
    }

    #[test]
    fn test_phase_of_spreads_entity_indexes_over_eighths() {
        assert_eq!(phase_of(0), 0.0);
        assert_eq!(phase_of(4), 0.5);
        assert_eq!(phase_of(8), 0.0);
        assert!(phase_of(7) < 1.0);
    }

    #[test]
    fn test_look_an_enemy_seen_long_enough_is_the_contact_and_events_are_taken_once() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 0.2);
        assert_eq!(vision.enemy(), Some(who(2)));
        assert_eq!(
            vision.take_events(),
            [Event::Sight(who(2)), Event::Contact(who(2))]
        );
        assert!(vision.take_events().is_empty());
    }

    #[test]
    fn test_look_the_dead_are_forgotten_before_they_are_ranked() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 0.2);
        vision.take_events();
        world.dead.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.4);
        assert_eq!(vision.enemy(), None);
        assert_eq!(vision.take_events(), [Event::ContactLost(who(2))]);
    }

    #[test]
    fn test_hurt_the_attacker_is_noticed_behind_it() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-1000.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
        vision.hurt(who(2));
        look_at(&vision, &world, 1.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_hear_a_noise_is_noticed_for_two_seconds_and_known_where_it_was() {
        let world = Table::new();
        let vision = bot(&world);
        // two heard: the one more dangerous is its enemy, which it looks for wherever it walks
        world.put(who(2), at(-1000.0, 0.0));
        world.put(who(3), at(-1000.0, 50.0));
        vision.hear(who(2), at(-900.0, 0.0), SURE);
        vision.hear(who(3), at(-900.0, 50.0), SURE);
        assert_eq!(
            vision.enemy(),
            None,
            "heard, not recognized before the reaction"
        );
        look_at(&vision, &world, HEARD_REACTION_MIN);
        assert_eq!(vision.enemy(), Some(who(2)), "pursued out of sight");
        assert!(vision.visible(who(3)), "noticed behind it");
        look_at(&vision, &world, 3.0);
        assert!(!vision.visible(who(3)), "its time has run out");
        assert!(vision.visible(who(2)), "its enemy is looked for still");
    }

    #[test]
    fn test_forget_an_entity_removed_is_known_no_more_and_the_contact_is_picked_again() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        world.put(who(3), at(500.0, 30.0));
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 0.2);
        assert_eq!(vision.enemy(), Some(who(2)));
        vision.take_events();
        vision.hurt(who(2));
        vision.forget(who(2));
        assert_eq!(vision.enemy(), Some(who(3)));
        assert!(!vision.visible(who(2)));
        assert_eq!(vision.take_events(), [Event::Contact(who(3))],);
    }

    #[test]
    fn test_forget_whoever_hurt_it_is_noticed_no_more() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(-1000.0, 0.0));
        vision.hurt(who(2));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)), "noticed behind it, having hurt it");
        vision.forget(who(2));
        look_at(&vision, &world, 1.0);
        assert!(!vision.visible(who(2)));
    }

    #[test]
    fn test_recognized_after_the_reaction_time_in_sight() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.recognized(who(2), 0.05));
        assert!(vision.recognized(who(2), REACTION));
        assert!(!vision.recognized(who(9), 5.0), "one it does not know");
    }

    #[test]
    fn test_forget_someone_unknown_changes_nothing() {
        let world = Table::new();
        let vision = bot(&world);
        vision.forget(who(9));
        assert!(vision.take_events().is_empty());
        assert_eq!(vision.enemy(), None);
    }

    #[test]
    fn test_stress_rises_when_hurt_and_falls_off() {
        let world = Table::new();
        let vision = bot(&world);
        assert_eq!(vision.stress(0.0), 0.0);
        vision.hurt(who(2));
        assert_eq!(vision.stress(0.0), 1.0);
        assert!((vision.stress(2.5) - 0.5).abs() < 1e-12);
        assert_eq!(vision.stress(HURT_SPAN), 0.0);
    }

    #[test]
    fn test_stress_a_noise_heard_counts_for_half() {
        let world = Table::new();
        let vision = bot(&world);
        vision.hear(who(2), at(1.0, 0.0), SURE);
        assert_eq!(vision.stress(0.0), HEARD_STRESS);
    }

    #[test]
    fn test_time_since_visible_is_never_until_something_was_seen() {
        let world = Table::new();
        let vision = bot(&world);
        assert_eq!(vision.time_since_visible(-2), Some(NEVER));
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert_eq!(vision.time_since_visible(-2), Some(0.0));
        world.dead.borrow_mut().insert(who(2));
        look_at(&vision, &world, 1.0);
        world.now.set(4.0);
        assert_eq!(
            vision.time_since_visible(-2),
            Some(4.0),
            "since the look that saw it"
        );
    }

    #[test]
    fn test_field_of_view_is_held_to_what_sight_can_be() {
        let world = Table::new();
        let vision = bot(&world);
        assert_eq!(vision.field_of_view(), Some(FIELD_OF_VIEW));
        assert_eq!(vision.set_field_of_view(60.0), Some(()));
        assert_eq!(vision.field_of_view(), Some(60.0));
        assert_eq!(vision.default_field_of_view(), Some(FIELD_OF_VIEW));
        for refused in [0.0, -5.0, 400.0, f32::NAN] {
            assert_eq!(vision.set_field_of_view(refused), None, "{refused}");
        }
        assert_eq!(vision.field_of_view(), Some(60.0));
    }

    #[test]
    fn test_look_a_narrower_field_of_view_misses_what_a_wider_sees() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(1000.0, 800.0));
        vision.set_field_of_view(60.0);
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
        vision.set_field_of_view(150.0);
        look_at(&vision, &world, 1.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_is_ignored_the_untargetable_and_the_unknown() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(1.0, 0.0));
        assert_eq!(vision.is_ignored(Some(who(2))), Some(false));
        world.untargetable.borrow_mut().insert(who(2));
        assert_eq!(vision.is_ignored(Some(who(2))), Some(true));
        assert_eq!(vision.is_ignored(None), Some(false));
    }

    #[test]
    fn test_is_visible_entity_noticed_needs_sight_and_recognition() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        vision.set_urgency(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        assert_eq!(vision.is_visible_entity_noticed(Some(who(2))), Some(false));
        world.now.set(0.2);
        look_at(&vision, &world, 0.2);
        assert_eq!(vision.is_visible_entity_noticed(Some(who(2))), Some(true));
        assert_eq!(vision.is_visible_entity_noticed(None), None);
    }

    #[test]
    fn test_line_of_sight_to_a_point_and_to_an_entity() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        assert_eq!(vision.is_line_of_sight_clear(at(9.0, 9.0)), Some(true));
        assert_eq!(
            vision.is_line_of_sight_clear_to_entity(Some(who(2))),
            Some(true)
        );
        world.walled.borrow_mut().insert(who(2));
        assert_eq!(
            vision.is_line_of_sight_clear_to_entity(Some(who(2))),
            Some(false)
        );
        assert_eq!(vision.is_line_of_sight_clear_to_entity(None), None);
    }

    #[test]
    fn test_reset_begins_again() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        vision.hurt(who(2));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
        assert_eq!(vision.reset(), Some(()));
        assert!(!vision.visible(who(2)));
        assert_eq!(vision.enemy(), None);
        assert_eq!(vision.stress(0.0), 0.0);
        assert!(vision.take_events().is_empty());
    }

    #[test]
    fn test_update_is_a_look() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        assert_eq!(vision.update(0.1), Some(()));
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_answers_only_what_it_has() {
        let world = Table::new();
        let vision = bot(&world);
        assert!(Vision::answers(&vision, "GetFieldOfView"));
        assert!(!Vision::answers(&vision, "AddKnownEntity"));
    }

    #[test]
    fn test_max_vision_range_and_reaction_time() {
        let world = Table::new();
        let vision = bot(&world);
        assert_eq!(vision.max_vision_range(), Some(SIGHT_RANGE));
        assert_eq!(vision.min_recognize_time(), Some(REACTION as f32));
    }

    fn bot_with(world: &Rc<Table>, overrides: Overrides) -> CLuaNextBotVision {
        world.put(who(ME), at(0.0, 0.0));
        CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            Rc::new(RefCell::new(Factions::default())),
            hating().with(overrides),
        )
    }

    fn faction(name: &str) -> Faction {
        Faction::new(name).expect("a name")
    }

    #[test]
    fn test_relations_hostility_sees_whom_its_relations_hate() {
        let world = Table::new();
        let book = Rc::new(RefCell::new(Factions::default()));
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            Rc::clone(&book),
            Settings::new(0.0, true, TRACK).with(Overrides {
                hostility: Some(Hostility::Relations),
                ..Overrides::default()
            }),
        );
        vision.join(faction("blue"));
        vision.relate_faction(
            faction("red"),
            Some(Relation {
                disposition: Disposition::Hate,
                priority: 1,
            }),
        );
        book.borrow_mut().join(who(2), faction("red"));
        book.borrow_mut().join(who(3), faction("blue"));
        world.put(who(2), at(500.0, 0.0));
        world.put(who(3), at(600.0, 0.0));
        world.put(who(4), at(700.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)), "red: hated");
        assert!(!vision.visible(who(3)), "blue: its own, liked");
        assert!(!vision.visible(who(4)), "in none: the default, neutral");
        assert_eq!(
            vision.disposition(who(3)),
            Relation {
                disposition: Disposition::Like,
                priority: 0
            }
        );
        assert_eq!(vision.factions(), [faction("blue")]);
        vision.leave(&faction("blue"));
        assert!(
            book.borrow().of(who(ME)).is_empty(),
            "its own in the one book"
        );
    }

    /// A bot, with `world`'s enemies 2 (far) and 3 (near) in sight from
    /// its first look, recognized at its second.
    fn ranking(world: &Rc<Table>) -> CLuaNextBotVision {
        let vision = bot(world);
        world.put(who(2), at(900.0, 0.0));
        world.put(who(3), at(300.0, 0.0));
        vision
    }

    #[test]
    fn test_ranked_threats_the_nearer_is_the_contact() {
        let world = Table::new();
        let vision = ranking(&world);
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(vision.enemy(), Some(who(3)));
    }

    #[test]
    fn test_ranked_threats_a_higher_priority_outranks_the_nearer() {
        let world = Table::new();
        let vision = ranking(&world);
        vision.relate(
            who(2),
            Some(Relation {
                disposition: Disposition::Hate,
                priority: 5,
            }),
        );
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(vision.enemy(), Some(who(2)));
    }

    #[test]
    fn test_ranked_threats_a_close_one_outranks_a_higher_priority_farther_off() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(900.0, 0.0));
        world.put(who(3), at(-150.0, 0.0));
        vision.relate(
            who(2),
            Some(Relation {
                disposition: Disposition::Hate,
                priority: 5,
            }),
        );
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(
            vision.enemy(),
            Some(who(3)),
            "within CLOSE_THREAT_RANGE, behind it"
        );
        assert!(150.0 < CLOSE_THREAT_RANGE);
    }

    #[test]
    fn test_ranked_threats_of_two_close_the_smaller_turn_of_the_head_outranks_the_nearer() {
        let world = Table::new();
        let vision = bot(&world);
        // the table's bodies all face +x
        world.put(who(2), at(0.0, 150.0));
        world.put(who(3), at(-100.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(
            vision.enemy(),
            Some(who(2)),
            "beside it, not the nearer one behind it"
        );
    }

    #[test]
    fn test_ranked_threats_the_pinned_outranks_a_close_one() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(900.0, 0.0));
        world.put(who(3), at(100.0, 0.0));
        vision.pin(Some(who(2)));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(vision.enemy(), Some(who(2)));
    }

    #[test]
    fn test_ranked_threats_the_pinned_outranks_all_until_unpinned_or_gone() {
        let world = Table::new();
        let vision = ranking(&world);
        vision.pin(Some(who(2)));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(vision.enemy(), Some(who(2)), "pinned, though farther");
        vision.pin(None);
        look_at(&vision, &world, 2.0);
        assert_eq!(vision.enemy(), Some(who(3)), "unpinned: the nearer");
        vision.pin(Some(who(2)));
        vision.forget(who(2));
        assert_eq!(vision.pinned(), None, "the pinned forgotten with it");
    }

    #[test]
    fn test_forget_drops_its_relation_toward_the_gone() {
        let world = Table::new();
        let vision = bot(&world);
        let liked = Relation {
            disposition: Disposition::Like,
            priority: 3,
        };
        vision.relate(who(2), Some(liked));
        assert_eq!(vision.disposition(who(2)), liked);
        vision.forget(who(2));
        assert_eq!(vision.disposition(who(2)).priority, 0, "the default again");
    }

    #[test]
    fn test_with_nothing_said_keeps_the_base_sight() {
        assert_eq!(
            Settings::new(0.5, true, TRACK).with(Overrides::default()),
            Settings::new(0.5, true, TRACK)
        );
    }

    #[test]
    fn test_with_a_slower_reaction_recognizes_later() {
        let world = Table::new();
        let reaction = REACTION * 10.0;
        let vision = bot_with(
            &world,
            Overrides {
                reaction: Seconds::new(reaction),
                ..Overrides::default()
            },
        );
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(
            !vision.recognized(who(2), REACTION),
            "the base's reaction is too soon"
        );
        assert!(vision.recognized(who(2), reaction));
        assert_eq!(vision.min_recognize_time(), Some(reaction as f32));
    }

    #[test]
    fn test_with_a_shorter_memory_forgets_sooner() {
        let world = Table::new();
        let memory = MEMORY / 10.0;
        let vision = bot_with(
            &world,
            Overrides {
                memory: Seconds::new(memory),
                ..Overrides::default()
            },
        );
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        world.put(who(2), at(SIGHT_RANGE + 1.0, 0.0));
        look_at(&vision, &world, 2.0);
        assert!(
            vision.estimate(who(2), 2.0).is_some(),
            "out of sight, remembered"
        );
        look_at(&vision, &world, 2.0 + memory);
        assert!(
            vision.estimate(who(2), 2.0 + memory).is_none(),
            "forgotten after its memory"
        );
    }

    #[test]
    fn test_with_a_shorter_range_and_a_narrower_view_sees_less() {
        let world = Table::new();
        let vision = bot_with(
            &world,
            Overrides {
                range: Distance::positive(1000.0),
                field_of_view: FieldOfView::new(90.0),
                ..Overrides::default()
            },
        );
        world.put(who(2), at(1500.0, 0.0));
        world.put(who(3), at(500.0, 700.0));
        world.put(who(4), at(500.0, 100.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)), "beyond its range");
        assert!(
            !vision.visible(who(3)),
            "outside its 90 degrees, within the base's 150"
        );
        assert!(vision.visible(who(4)));
        assert_eq!(vision.max_vision_range(), Some(1000.0));
        assert_eq!(vision.default_field_of_view(), Some(90.0));
    }

    #[test]
    fn test_with_a_wider_notice_sees_what_is_near_behind() {
        let world = Table::new();
        let vision = bot_with(
            &world,
            Overrides {
                notice_near: Distance::new(NOTICE_NEAR * 2.0),
                ..Overrides::default()
            },
        );
        world.put(who(2), at(-NOTICE_NEAR * 1.5, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_with_hostility_by_teams_sees_the_other_game_teams() {
        let world = Table::new();
        let vision = bot_with(
            &world,
            Overrides {
                hostility: Some(Hostility::Teams),
                ..Overrides::default()
            },
        );
        let teams = [(ME, 2), (2, 3), (3, 2), (4, 0), (5, 5)];
        for (n, team) in teams {
            world.teams.borrow_mut().insert(who(n), team);
        }
        for n in 2..=5 {
            world.put(who(n), at(500.0, n as f32 * 10.0));
        }
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)), "the other side");
        assert!(!vision.visible(who(3)), "its own side");
        assert!(!vision.visible(who(4)), "on no game team");
        assert!(vision.visible(who(5)), "a third game team, fighting both");
    }

    #[test]
    fn test_enemy_last_known_pos_is_where_it_was_last_seen_and_none_once_forgotten() {
        let world = Table::new();
        let vision = bot(&world);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        world.put(who(2), at(SIGHT_RANGE + 1.0, 0.0));
        look_at(&vision, &world, 2.0);
        assert!(!vision.visible(who(2)));
        assert_eq!(
            vision.enemy_last_known_pos(who(2)),
            Some([500.0, 0.0, 0.0]),
            "where it last saw it"
        );
        assert_eq!(
            vision.enemy_last_known_pos(who(9)),
            None,
            "one it never knew"
        );
        vision.forget(who(2));
        assert_eq!(vision.enemy_last_known_pos(who(2)), None, "forgotten");
    }

    #[test]
    fn test_seconds_and_distance_are_what_sight_can_take() {
        assert_eq!(Seconds::new(0.0).map(Seconds::get), Some(0.0));
        assert_eq!(Seconds::new(2.5).map(Seconds::get), Some(2.5));
        for refused in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(Seconds::new(refused), None, "{refused}");
        }
        assert_eq!(Distance::new(0.0).map(Distance::get), Some(0.0));
        assert_eq!(Distance::positive(0.0), None, "a reach reaches somewhere");
        assert_eq!(Distance::positive(1.0).map(Distance::get), Some(1.0));
        for refused in [-5.0, f32::NAN, f32::INFINITY] {
            assert_eq!(Distance::new(refused), None, "{refused}");
        }
    }
}
