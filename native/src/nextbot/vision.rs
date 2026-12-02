//! A CLuaNextBot's `IVision`, in Rust: `CLuaNextBotVision` looks for the hostile among what it
//! may look at, remembers them as a bot should (`known`), and answers the engine's questions
//! of it. It is `base_nextbot2`'s `sv_vision.lua` and the Lua of `nextsoldier.senses.vision`,
//! moved here, with what reaches the engine asked through [`World`] and what a class thinks
//! asked through [`Opinion`].
//!
//! A look is every [`scan_interval`] of the bot's urgency, from 1 s at ease to 0.2 s: the
//! hostile within its range, in its cone or near it or noticed (its enemy, whoever hurt it, a
//! noise it heard), by a line from its eyes to their centre or their eyes. What its PVS leaves
//! out is not traced, except what it knows of and on every fifth look.
//!
//! Re-entrancy: a class answering [`Opinion`] may ask this vision again while it looks. Its
//! enemy is then the one it had when the look began; anything else unknown to it is read as
//! unknown.

use super::known::{
    scan_interval, Estimate, Event, Known, Track, Tuning, Unsettled, SCAN_MAX, SCAN_MIN, V3,
};
use super::relations::{Faction, Factions, Relation, Relations};
use super::world::{by_teams, Disposition, Opinion, Urgency, World};
use crate::body::attention::{Attention, Lifetime, Point};
use crate::component::{Entity, Vector, Vision};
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
/// How long being hurt keeps it violent about it, falling off over the span.
pub const HURT_SPAN: f64 = 5.0;
/// How violent a hostile it heard lately counts, and an enemy fought in sight.
pub const HEARD_VIOLENCE: f64 = 0.5;
/// See [`HEARD_VIOLENCE`].
pub const FIGHT_VIOLENCE: f64 = 1.0;
/// How long a hostile noise it heard keeps its source noticed.
pub const HEARD_NOTICE: f64 = 2.0;
/// Every this-many'th look is a full one, tracing for what its PVS leaves out.
pub const FULL_LOOK: u64 = 5;
/// How long what its class said of another (how it regards them) is taken to hold: a class's
/// relations change rarely, and its answer is a call into Lua.
pub const DISPOSITION_TTL: f64 = 1.0;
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
    threats: Threats,
    pacing: Pacing,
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
                unseen: true,
                track,
            },
            hostility: Hostility::Opinion,
            threats: Threats::Opinion,
            pacing: Pacing::Opinion,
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
        if let Some(threats) = overrides.threats {
            self.threats = threats;
        }
        if let Some(pacing) = overrides.pacing {
            self.pacing = pacing;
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
    /// Who it is hostile to ([`Hostility::Opinion`]).
    pub hostility: Option<Hostility>,
    /// Which of two threats is the more dangerous ([`Threats::Opinion`]).
    pub threats: Option<Threats>,
    /// How its looks are paced ([`Pacing::Opinion`]).
    pub pacing: Option<Pacing>,
    /// Its relations' disposition toward anyone they do not name ([`Disposition::Neutral`]).
    pub default_disposition: Option<Disposition>,
    /// Its relations' disposition toward one sharing a faction with it ([`Disposition::Like`]).
    pub ally_disposition: Option<Disposition>,
}

/// Who a bot is hostile to: what its class says ([`Opinion::disposition`], a call into its class
/// a second for each it may see), or the teams its world says each body fights for
/// ([`by_teams`], as TF2's bots: no call).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hostility {
    /// Its class's say.
    #[default]
    Opinion,
    /// The teams' (`by_teams`).
    Teams,
    /// Its own relations, as its class set them ([`Relations`]): no call.
    Relations,
}

/// Which of two threats is the more dangerous.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Threats {
    /// Its class's say ([`Opinion::more_dangerous`], a call into its class each comparison).
    #[default]
    Opinion,
    /// Its own ranking, no call: the one it pinned ([`CLuaNextBotVision::pin`]), then the higher
    /// priority of its relations, then the nearer.
    Ranked,
}

/// How its looks are paced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pacing {
    /// Its class is asked its urgency each look ([`Opinion::urgency`]) and told each look's cost
    /// ([`Opinion::looked`]).
    #[default]
    Opinion,
    /// Its class sets its urgency when it changes ([`CLuaNextBotVision::set_urgency`]); each
    /// look's cost is queued for it ([`CLuaNextBotVision::take_looks`]). No call.
    Set,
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
    opinion: Rc<dyn Opinion>,
    settings: Settings,
    state: RefCell<State>,
    /// Its contact as of the last look, readable while it looks.
    contact: Cell<Option<Entity>>,
    /// How its class regards others, and until when that holds.
    regards: RefCell<HashMap<Entity, (Disposition, f64)>>,
    /// Its relations toward others, as its class set them.
    relations: RefCell<Relations>,
    /// The factions each entity is in, its own among them: every vision's one book.
    factions: Rc<RefCell<Factions>>,
    /// The threat its orders keep to, first of any when it ranks them.
    pin: Cell<Option<Entity>>,
    /// Its urgency as its class last set it ([`Pacing::Set`]); at ease until then.
    urgency: Cell<Urgency>,
    /// The looks it took since they were last taken ([`Pacing::Set`]).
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
    /// The vision of `me`, looking through `world` and asking `opinion`, reading who is in which
    /// faction from `factions` (every vision's one book); its first look comes in a phase of
    /// the shortest interval, so bots made together do not look on one tick.
    pub fn new(
        me: Entity,
        world: Rc<dyn World>,
        opinion: Rc<dyn Opinion>,
        factions: Rc<RefCell<Factions>>,
        settings: Settings,
    ) -> CLuaNextBotVision {
        let now = world.now();
        CLuaNextBotVision {
            me,
            world,
            opinion,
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
            regards: RefCell::new(HashMap::new()),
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

    /// Its contact picked again for what its knowledge changed, then taken, with the events.
    /// Its class is asked which threat is the more dangerous with its state not borrowed: its
    /// class is Lua, which may ask this vision back (`opinion`'s one way in, so every borrow of
    /// `state` is held only over plain Rust and the engine's world, and never fails).
    fn settle(&self, unsettled: Unsettled) {
        let settled = match self.settings.threats {
            Threats::Opinion => unsettled.pick(&|a, b| self.opinion.more_dangerous(a, b)),
            Threats::Ranked => unsettled.pick(&|a, b| self.ranks_above(a, b)),
        };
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

    /// It heard `who`, a hostile source, at `at`: known where it was heard, noticed for its
    /// next looks wherever it stands.
    pub fn hear(&self, who: Entity, at: Vector) {
        let now = self.world.now();
        let unsettled = {
            let mut state = self.state.borrow_mut();
            state.noticed.insert(who, now + HEARD_NOTICE);
            state.known.hear(now, who, point(at))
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

    /// Its urgency from now on, as its class says when it changes ([`Pacing::Set`]).
    pub fn set_urgency(&self, urgency: Urgency) {
        self.urgency.set(urgency);
    }

    /// The looks it took since this was last asked, in order, for its battery to pay for.
    pub fn take_looks(&self) -> Vec<Look> {
        std::mem::take(&mut self.looks.borrow_mut())
    }

    /// Whether `a` ranks above `b` ([`Threats::Ranked`]): the pinned, then the higher priority
    /// of its relations, then the nearer to it (one with no body is the farthest).
    fn ranks_above(&self, a: Entity, b: Entity) -> bool {
        match self.pin.get() {
            Some(p) if p == a => return true,
            Some(p) if p == b => return false,
            _ => {}
        }
        let (pa, pb) = (self.disposition(a).priority, self.disposition(b).priority);
        if pa != pb {
            return pa > pb;
        }
        let Some(me) = self.world.body_of(self.me) else {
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

    /// How violent it is about it now, from 0 to 1: an enemy fought in sight, being hurt
    /// lately (falling off over [`HURT_SPAN`]), a hostile heard lately.
    pub fn violence(&self, now: f64) -> f64 {
        let state = self.state.borrow();
        let mut violence = (1.0 - (now - state.hurt_at) / HURT_SPAN).max(0.0);
        if state
            .known
            .contact()
            .is_some_and(|enemy| state.known.visible(enemy))
        {
            violence = violence.max(FIGHT_VIOLENCE);
        }
        if state.noticed.values().any(|until| *until > now) {
            violence = violence.max(HEARD_VIOLENCE);
        }
        violence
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
        let urgency = match self.settings.pacing {
            Pacing::Opinion => self.opinion.urgency(now),
            Pacing::Set => self.urgency.get(),
        };
        let interval = if urgency.exhausted {
            SCAN_MAX
        } else {
            scan_interval(
                urgency.hurry,
                urgency.violence.max(self.violence(now)),
                urgency.adherence,
            )
        };
        match self.settings.pacing {
            Pacing::Opinion => self.opinion.looked(interval),
            Pacing::Set => self.looks.borrow_mut().push(Look {
                interval,
                quickness: SCAN_MIN / interval,
            }),
        }
        let seen = self.sight(now, looks, &noticed, attacker, enemy, range, fov);
        let pruned = {
            let mut state = self.state.borrow_mut();
            state.next_look = now + interval;
            state.looks += 1;
            state.noticed.retain(|_, until| *until > now);
            if !seen.is_empty() {
                state.seen_at = Some(now);
            }
            self.regards
                .borrow_mut()
                .retain(|_, (_, until)| *until > now);
            state.known.prune(&|who| self.world.body_of(who).is_some())
        };
        self.settle(pruned);
        let updated = self.state.borrow_mut().known.update(now, &seen);
        self.settle(updated);
    }

    /// How its class regards `other`, asked at most once in [`DISPOSITION_TTL`].
    fn regard(&self, other: Entity, now: f64) -> Disposition {
        if self.settings.hostility == Hostility::Relations {
            return self.disposition(other).disposition;
        }
        if let Some((disposition, until)) = self.regards.borrow().get(&other) {
            if *until > now {
                return *disposition;
            }
        }
        let disposition = match self.settings.hostility {
            Hostility::Opinion => self.opinion.disposition(other),
            Hostility::Teams => match (self.world.body_of(self.me), self.world.body_of(other)) {
                (Some(me), Some(them)) => by_teams(me.team, them.team),
                _ => Disposition::Neutral,
            },
            Hostility::Relations => self.disposition(other).disposition,
        };
        self.regards
            .borrow_mut()
            .insert(other, (disposition, now + DISPOSITION_TTL));
        disposition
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
        let culls = self.settings.cull_by_pvs
            && self.world.culls_by_pvs()
            && !looks.is_multiple_of(FULL_LOOK);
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
            if distance > range || !self.regard(other.who, now).hostile() {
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
    use super::super::world::{Body, Disposition, Pvs, Urgency};
    use super::*;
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

    /// Hates everyone but the bot's friends; the lower handle is the more dangerous.
    struct Hates {
        friends: RefCell<HashSet<Entity>>,
        urgency: Cell<Urgency>,
        looked: RefCell<Vec<f64>>,
        asked: Cell<u32>,
        /// How often it was asked which threat is the more dangerous.
        compared: Cell<u32>,
    }

    impl Hates {
        fn new() -> Rc<Hates> {
            Rc::new(Hates {
                friends: RefCell::default(),
                urgency: Cell::new(Urgency::AT_EASE),
                looked: RefCell::default(),
                asked: Cell::new(0),
                compared: Cell::new(0),
            })
        }
    }

    impl Opinion for Hates {
        fn disposition(&self, other: Entity) -> Disposition {
            self.asked.set(self.asked.get() + 1);
            if self.friends.borrow().contains(&other) {
                Disposition::Like
            } else {
                Disposition::Hate
            }
        }
        fn more_dangerous(&self, a: Entity, b: Entity) -> bool {
            self.compared.set(self.compared.get() + 1);
            a.raw() < b.raw()
        }
        fn urgency(&self, _: f64) -> Urgency {
            self.urgency.get()
        }
        fn looked(&self, interval: f64) {
            self.looked.borrow_mut().push(interval);
        }
    }

    const ME: usize = 1;

    fn bot(world: &Rc<Table>, opinion: &Rc<Hates>) -> CLuaNextBotVision {
        world.put(who(ME), at(0.0, 0.0));
        CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.0, true, TRACK),
        )
    }

    /// Looks at `time`, however long after the last look that is.
    fn look_at(vision: &CLuaNextBotVision, world: &Table, time: f64) {
        world.now.set(time);
        vision.look();
    }

    /// Hates as `Hates` does, but asks the bot's vision, while it is asked which threat is the
    /// more dangerous, what it knows of them: as a Lua `MoreDangerous` may.
    struct AsksBack {
        vision: RefCell<std::rc::Weak<CLuaNextBotVision>>,
        answers: RefCell<Vec<(bool, bool)>>,
    }

    impl Opinion for AsksBack {
        fn disposition(&self, _: Entity) -> Disposition {
            Disposition::Hate
        }
        fn more_dangerous(&self, a: Entity, b: Entity) -> bool {
            if let Some(vision) = self.vision.borrow().upgrade() {
                let now = vision.world.now();
                self.answers
                    .borrow_mut()
                    .push((vision.visible(a), vision.estimate(a, now).is_some()));
            }
            a.raw() < b.raw()
        }
        fn urgency(&self, _: f64) -> Urgency {
            Urgency::AT_EASE
        }
        fn looked(&self, _: f64) {}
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
    fn test_opinion_asking_the_vision_back_while_it_picks_a_contact_is_answered() {
        let world = Table::new();
        let opinion = Rc::new(AsksBack {
            vision: RefCell::new(std::rc::Weak::new()),
            answers: RefCell::default(),
        });
        world.put(who(ME), at(0.0, 0.0));
        let vision = Rc::new(CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.0, true, TRACK),
        ));
        *opinion.vision.borrow_mut() = Rc::downgrade(&vision);
        world.put(who(2), at(500.0, 0.0));
        world.put(who(3), at(600.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        vision.hear(who(4), at(700.0, 0.0));
        vision.forget(who(2));
        let answers = opinion.answers.borrow();
        assert!(!answers.is_empty(), "it was asked to compare");
        assert!(
            answers
                .iter()
                .all(|&(visible, estimated)| visible && estimated),
            "{answers:?}: each threat compared is in sight and estimated"
        );
        assert_eq!(
            vision.enemy(),
            Some(who(3)),
            "the contact picked after 2 left"
        );
    }

    // Attention ---------------------------------------------------------------------------

    #[test]
    fn test_take_focus_change_a_request_is_told_once() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        vision.attend(7, [10.0, 0.0, 64.0], 2, 1.0);
        vision.take_focus_change();
        world.now.set(2.0);
        assert_eq!(vision.take_focus_change(), Some(FocusChange::Lost));
        assert_eq!(vision.take_focus_change(), None, "told already");
    }

    #[test]
    fn test_take_focus_change_something_more_pressing_takes_the_focus() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        vision.attend(7, [10.0, 0.0, 64.0], 1, 3.0);
        vision.unattend(7);
        assert_eq!(vision.focus(), None);
    }

    #[test]
    fn test_share_attention_the_bodys_requests_are_its_own() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(1000.0, 0.0));
        world.put(who(3), at(-1000.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
        assert!(!vision.visible(who(3)), "behind it, beyond what is near");
    }

    #[test]
    fn test_look_what_is_near_is_seen_wherever_it_stands() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(-150.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_look_beyond_its_range_is_not_seen() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(SIGHT_RANGE + 1.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
    }

    #[test]
    fn test_look_a_friend_and_the_untargetable_are_not_looked_for() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(100.0, 0.0));
        world.put(who(3), at(100.0, 10.0));
        opinion.friends.borrow_mut().insert(who(2));
        world.untargetable.borrow_mut().insert(who(3));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)) && !vision.visible(who(3)));
    }

    #[test]
    fn test_look_a_wall_between_hides_it_unless_its_eyes_see_past() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        world.walled.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
        assert_eq!(world.traces.get(), 2, "its centre, then its eyes");
    }

    #[test]
    fn test_look_the_pvs_cull_skips_the_trace_for_what_it_leaves_out() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.0, false, TRACK),
        );
        world.put(who(2), at(500.0, 0.0));
        world.outside_pvs.borrow_mut().insert(who(2));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 5.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_look_one_pvs_a_look_however_many_it_looks_at() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.culls.set(false);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(world.pvs_made.get(), 0);
    }

    #[test]
    fn test_look_how_its_class_regards_another_is_asked_once_a_second() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 0.5);
        assert_eq!(opinion.asked.get(), 1, "held for DISPOSITION_TTL");
        opinion.urgency.set(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 1.0);
        look_at(&vision, &world, 1.2);
        assert_eq!(opinion.asked.get(), 2, "asked again once it has run out");
    }

    #[test]
    fn test_look_a_body_that_left_the_list_is_forgotten_not_looked_for() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        opinion.urgency.set(Urgency {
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        world.put(who(3), at(500.0, 20.0));
        look_at(&vision, &world, 0.5);
        assert!(!vision.visible(who(3)), "the next look is a second after");
        look_at(&vision, &world, 1.0);
        assert!(vision.visible(who(3)));
    }

    #[test]
    fn test_look_costs_what_its_interval_says_and_is_told_to_its_class() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        look_at(&vision, &world, 0.0);
        opinion.urgency.set(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 1.0);
        let told = opinion.looked.borrow().clone();
        assert_eq!(told.len(), 2);
        assert_eq!(told[0], SCAN_MAX);
        assert!((told[1] - SCAN_MIN).abs() < 1e-12);
    }

    #[test]
    fn test_set_urgency_paces_its_looks_and_each_looks_cost_is_queued_not_told() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot_with(
            &world,
            &opinion,
            Overrides {
                pacing: Some(Pacing::Set),
                ..Overrides::default()
            },
        );
        opinion.urgency.set(Urgency {
            hurry: 1.0,
            ..Urgency::AT_EASE
        });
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
        assert!(opinion.looked.borrow().is_empty(), "its class is not told");
        let looks = vision.take_looks();
        assert_eq!(looks.len(), 3);
        assert_eq!(
            looks[0].interval, SCAN_MAX,
            "at ease until set: its class's hurry unread"
        );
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        opinion.urgency.set(Urgency {
            hurry: 1.0,
            exhausted: true,
            ..Urgency::AT_EASE
        });
        look_at(&vision, &world, 0.0);
        assert_eq!(opinion.looked.borrow()[0], SCAN_MAX);
    }

    #[test]
    fn test_look_the_first_look_is_phased_within_the_shortest_interval() {
        let (world, opinion) = (Table::new(), Hates::new());
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.5, true, TRACK),
        );
        look_at(&vision, &world, 0.05);
        assert!(
            opinion.looked.borrow().is_empty(),
            "not yet: phased by half"
        );
        look_at(&vision, &world, SCAN_MIN * 0.5);
        assert_eq!(opinion.looked.borrow().len(), 1);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        opinion.urgency.set(Urgency {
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        opinion.urgency.set(Urgency {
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(-1000.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.visible(who(2)));
        vision.hurt(who(2));
        look_at(&vision, &world, 1.0);
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_hear_a_noise_is_noticed_for_two_seconds_and_known_where_it_was() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        // two heard: the one more dangerous is its enemy, which it looks for wherever it walks
        world.put(who(2), at(-1000.0, 0.0));
        world.put(who(3), at(-1000.0, 50.0));
        vision.hear(who(2), at(-900.0, 0.0));
        vision.hear(who(3), at(-900.0, 50.0));
        assert_eq!(vision.enemy(), Some(who(2)), "pursued out of sight");
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(3)), "noticed behind it");
        look_at(&vision, &world, 3.0);
        assert!(!vision.visible(who(3)), "its time has run out");
        assert!(vision.visible(who(2)), "its enemy is looked for still");
    }

    #[test]
    fn test_forget_an_entity_removed_is_known_no_more_and_the_contact_is_picked_again() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        world.put(who(3), at(500.0, 30.0));
        opinion.urgency.set(Urgency {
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        look_at(&vision, &world, 0.0);
        assert!(!vision.recognized(who(2), 0.05));
        assert!(vision.recognized(who(2), REACTION));
        assert!(!vision.recognized(who(9), 5.0), "one it does not know");
    }

    #[test]
    fn test_forget_someone_unknown_changes_nothing() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        vision.forget(who(9));
        assert!(vision.take_events().is_empty());
        assert_eq!(vision.enemy(), None);
    }

    #[test]
    fn test_violence_rises_when_hurt_and_falls_off() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        assert_eq!(vision.violence(0.0), 0.0);
        vision.hurt(who(2));
        assert_eq!(vision.violence(0.0), 1.0);
        assert!((vision.violence(2.5) - 0.5).abs() < 1e-12);
        assert_eq!(vision.violence(HURT_SPAN), 0.0);
    }

    #[test]
    fn test_violence_a_noise_heard_counts_for_half() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        vision.hear(who(2), at(1.0, 0.0));
        assert_eq!(vision.violence(0.0), HEARD_VIOLENCE);
    }

    #[test]
    fn test_time_since_visible_is_never_until_something_was_seen() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(1.0, 0.0));
        assert_eq!(vision.is_ignored(Some(who(2))), Some(false));
        world.untargetable.borrow_mut().insert(who(2));
        assert_eq!(vision.is_ignored(Some(who(2))), Some(true));
        assert_eq!(vision.is_ignored(None), Some(false));
    }

    #[test]
    fn test_is_visible_entity_noticed_needs_sight_and_recognition() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        opinion.urgency.set(Urgency {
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        vision.hurt(who(2));
        look_at(&vision, &world, 0.0);
        assert!(vision.visible(who(2)));
        assert_eq!(vision.reset(), Some(()));
        assert!(!vision.visible(who(2)));
        assert_eq!(vision.enemy(), None);
        assert_eq!(vision.violence(0.0), 0.0);
        assert!(vision.take_events().is_empty());
    }

    #[test]
    fn test_update_is_a_look() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        world.put(who(2), at(500.0, 0.0));
        assert_eq!(vision.update(0.1), Some(()));
        assert!(vision.visible(who(2)));
    }

    #[test]
    fn test_answers_only_what_it_has() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        assert!(Vision::answers(&vision, "GetFieldOfView"));
        assert!(!Vision::answers(&vision, "AddKnownEntity"));
    }

    #[test]
    fn test_max_vision_range_and_reaction_time() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
        assert_eq!(vision.max_vision_range(), Some(SIGHT_RANGE));
        assert_eq!(vision.min_recognize_time(), Some(REACTION as f32));
    }

    fn bot_with(world: &Rc<Table>, opinion: &Rc<Hates>, overrides: Overrides) -> CLuaNextBotVision {
        world.put(who(ME), at(0.0, 0.0));
        CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
            Rc::new(RefCell::new(Factions::default())),
            Settings::new(0.0, true, TRACK).with(overrides),
        )
    }

    fn faction(name: &str) -> Faction {
        Faction::new(name).expect("a name")
    }

    #[test]
    fn test_relations_hostility_sees_whom_its_relations_hate_and_asks_its_class_nothing() {
        let (world, opinion) = (Table::new(), Hates::new());
        let book = Rc::new(RefCell::new(Factions::default()));
        world.put(who(ME), at(0.0, 0.0));
        let vision = CLuaNextBotVision::new(
            who(ME),
            world.clone(),
            opinion.clone(),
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
        assert_eq!(opinion.asked.get(), 0, "no call into its class");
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

    /// A bot ranking threats itself, with `world`'s enemies 2 (far) and 3 (near) in sight from
    /// its first look, recognized at its second.
    fn ranking(world: &Rc<Table>, opinion: &Rc<Hates>) -> CLuaNextBotVision {
        let vision = bot_with(
            world,
            opinion,
            Overrides {
                threats: Some(Threats::Ranked),
                ..Overrides::default()
            },
        );
        world.put(who(2), at(900.0, 0.0));
        world.put(who(3), at(300.0, 0.0));
        vision
    }

    #[test]
    fn test_ranked_threats_the_nearer_is_the_contact_and_its_class_is_not_asked() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = ranking(&world, &opinion);
        look_at(&vision, &world, 0.0);
        look_at(&vision, &world, 1.0);
        assert_eq!(vision.enemy(), Some(who(3)));
        assert_eq!(opinion.compared.get(), 0, "no call into its class");
    }

    #[test]
    fn test_ranked_threats_a_higher_priority_outranks_the_nearer() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = ranking(&world, &opinion);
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
    fn test_ranked_threats_the_pinned_outranks_all_until_unpinned_or_gone() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = ranking(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
        let (world, opinion) = (Table::new(), Hates::new());
        let reaction = REACTION * 10.0;
        let vision = bot_with(
            &world,
            &opinion,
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
        let (world, opinion) = (Table::new(), Hates::new());
        let memory = MEMORY / 10.0;
        let vision = bot_with(
            &world,
            &opinion,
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot_with(
            &world,
            &opinion,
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
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot_with(
            &world,
            &opinion,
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
    fn test_with_hostility_by_teams_sees_the_other_game_teams_and_never_asks_its_class() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot_with(
            &world,
            &opinion,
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
        assert_eq!(
            opinion.asked.get(),
            0,
            "its class is not asked who it is hostile to"
        );
    }

    #[test]
    fn test_enemy_last_known_pos_is_where_it_was_last_seen_and_none_once_forgotten() {
        let (world, opinion) = (Table::new(), Hates::new());
        let vision = bot(&world, &opinion);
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
