//! Action<CLuaNextBot>'s slots as MSVC lays them out in GMod's win64 server.dll: one destructor
//! slot (`(this, flags)`), overloads grouped, and IContextualQuery's table holding thunks only.
//! `layout/win64.json`'s `layout_rs` records each (the engine crate's test holds them to it).

/// INextBotEventResponder's 42, then Action's own.
pub const ACTION_SLOTS: usize = 91;
/// IContextualQuery's table at +8: its destructor, then its 8 answers.
pub const QUERY_SLOTS: usize = 9;

/// The scalar deleting destructor, `(this, flags)`: `flags & 1` frees.
pub const DESTRUCTOR: usize = 0;
/// Action's GetName.
pub const GET_NAME: usize = 42;
/// Action's OnStart.
pub const ON_START: usize = 45;
/// Action's Update.
pub const UPDATE: usize = 46;
/// Action's OnEnd.
pub const ON_END: usize = 47;
/// Action's OnSuspend.
pub const ON_SUSPEND: usize = 48;
/// Action's OnResume.
pub const ON_RESUME: usize = 49;
/// Action's InitialContainedAction.
pub const INITIAL_CONTAINED: usize = 50;

// INextBotEventResponder's events on Action, in the SDK's order (NextBotBehavior.h): the twelve
// CLuaBehaviour overrides (LUA_HANDLERS, which root.rs holds to the binary) are GMod's NEXTBOT
// hooks, and fall where the SDK's order puts those events.
/// OnLeaveGround.
pub const ON_LEAVE_GROUND: usize = 51;
/// OnLandOnGround.
pub const ON_LAND_ON_GROUND: usize = 52;
/// OnContact.
pub const ON_CONTACT: usize = 53;
/// OnMoveToSuccess.
pub const ON_MOVE_TO_SUCCESS: usize = 54;
/// OnMoveToFailure.
pub const ON_MOVE_TO_FAILURE: usize = 55;
/// OnStuck.
pub const ON_STUCK: usize = 56;
/// OnUnStuck.
pub const ON_UNSTUCK: usize = 57;
/// OnIgnite.
pub const ON_IGNITE: usize = 62;
/// OnInjured.
pub const ON_INJURED: usize = 63;
/// OnKilled.
pub const ON_KILLED: usize = 64;
/// OnOtherKilled.
pub const ON_OTHER_KILLED: usize = 65;
/// OnSight.
pub const ON_SIGHT: usize = 66;
/// OnLostSight.
pub const ON_LOST_SIGHT: usize = 67;
/// OnSound.
pub const ON_SOUND: usize = 68;
/// OnWeaponFired.
pub const ON_WEAPON_FIRED: usize = 70;
/// OnNavAreaChanged.
pub const ON_NAV_AREA_CHANGED: usize = 71;
/// OnPickUp.
pub const ON_PICK_UP: usize = 73;
/// OnDrop.
pub const ON_DROP: usize = 74;
/// OnCommandString.
pub const ON_COMMAND_STRING: usize = 82;

/// IContextualQuery's ShouldHurry, in the table at +8.
pub const SHOULD_HURRY: usize = 2;
/// IContextualQuery's ShouldRetreat.
pub const SHOULD_RETREAT: usize = 3;

/// INextBotEventResponder's OnCommandString, on an INextBot: the event's way in.
pub const RESPONDER_COMMAND_STRING: usize = 34;
/// INextBotEventResponder's first event (OnLeaveGround): after its destructor and its two
/// contained-responder accessors.
pub const RESPONDER_FIRST_EVENT: usize = 3;

/// CLuaBehaviour's handlers, which call the bot's `NEXTBOT` hooks: OnLeaveGround,
/// OnLandOnGround, OnContact, OnStuck, OnUnStuck, OnIgnite, OnInjured, OnKilled,
/// OnOtherKilled, OnSight (OnEntitySight), OnLostSight (OnEntitySightLost), OnNavAreaChanged.
pub const LUA_HANDLERS: [usize; 12] = [51, 52, 53, 56, 57, 62, 63, 64, 65, 66, 67, 71];

/// The rest of what CLuaBehaviour overrides: its name, and its OnStart and Update, which call
/// `BehaveStart` and `BehaveUpdate`. The root answers these itself.
pub const LUA_LIFECYCLE: [usize; 3] = [GET_NAME, ON_START, UPDATE];
