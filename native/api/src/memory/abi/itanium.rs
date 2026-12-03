//! Action<CLuaNextBot>'s slots as GCC lays them out by the Itanium C++ ABI in GMod's linux64
//! server.so: two destructor slots (complete, then deleting), so every slot after them is one
//! further on than MSVC's, and IContextualQuery's table at +8 opening with two destructor thunks.
//! Written from `layout/linux64.json` (each slot named from TF2's symbolled server_srv.so), which
//! the engine crate's test holds every constant to.

/// INextBotEventResponder's 43, then Action's own.
pub const ACTION_SLOTS: usize = 92;
/// IContextualQuery's table at +8: its two destructor thunks, then its 8 answers.
pub const QUERY_SLOTS: usize = 10;

/// The complete object destructor (D1, `(this)`): destroys, frees nothing.
pub const COMPLETE_DESTRUCTOR: usize = 0;
/// The deleting destructor (D0, `(this)`): D1, then `operator delete`.
pub const DELETING_DESTRUCTOR: usize = 1;
/// Action's GetName.
pub const GET_NAME: usize = 43;
/// Action's OnStart.
pub const ON_START: usize = 46;
/// Action's Update.
pub const UPDATE: usize = 47;
/// Action's OnEnd.
pub const ON_END: usize = 48;
/// Action's OnSuspend.
pub const ON_SUSPEND: usize = 49;
/// Action's OnResume.
pub const ON_RESUME: usize = 50;
/// Action's InitialContainedAction.
pub const INITIAL_CONTAINED: usize = 51;

// INextBotEventResponder's events on Action, in the SDK's order, each MSVC's + 1.
/// OnLeaveGround.
pub const ON_LEAVE_GROUND: usize = 52;
/// OnLandOnGround.
pub const ON_LAND_ON_GROUND: usize = 53;
/// OnContact.
pub const ON_CONTACT: usize = 54;
/// OnMoveToSuccess.
pub const ON_MOVE_TO_SUCCESS: usize = 55;
/// OnMoveToFailure.
pub const ON_MOVE_TO_FAILURE: usize = 56;
/// OnStuck.
pub const ON_STUCK: usize = 57;
/// OnUnStuck.
pub const ON_UNSTUCK: usize = 58;
/// OnIgnite.
pub const ON_IGNITE: usize = 63;
/// OnInjured.
pub const ON_INJURED: usize = 64;
/// OnKilled.
pub const ON_KILLED: usize = 65;
/// OnOtherKilled.
pub const ON_OTHER_KILLED: usize = 66;
/// OnSight.
pub const ON_SIGHT: usize = 67;
/// OnLostSight.
pub const ON_LOST_SIGHT: usize = 68;
/// OnSound.
pub const ON_SOUND: usize = 69;
/// OnWeaponFired.
pub const ON_WEAPON_FIRED: usize = 71;
/// OnNavAreaChanged.
pub const ON_NAV_AREA_CHANGED: usize = 72;
/// OnPickUp.
pub const ON_PICK_UP: usize = 74;
/// OnDrop.
pub const ON_DROP: usize = 75;
/// OnCommandString.
pub const ON_COMMAND_STRING: usize = 83;

/// IContextualQuery's ShouldHurry, in the table at +8.
pub const SHOULD_HURRY: usize = 3;
/// IContextualQuery's ShouldRetreat.
pub const SHOULD_RETREAT: usize = 4;

/// INextBotEventResponder's OnCommandString, on an INextBot.
pub const RESPONDER_COMMAND_STRING: usize = 35;
/// INextBotEventResponder's first event (OnLeaveGround): after its two destructors and its two
/// contained-responder accessors.
pub const RESPONDER_FIRST_EVENT: usize = 4;

/// CLuaBehaviour's handlers, which call the bot's `NEXTBOT` hooks: the same twelve events as
/// MSVC's, each a slot further on.
pub const LUA_HANDLERS: [usize; 12] = [52, 53, 54, 57, 58, 63, 64, 65, 66, 67, 68, 72];

/// The rest of what CLuaBehaviour overrides: GetName, OnStart and Update.
pub const LUA_LIFECYCLE: [usize; 3] = [GET_NAME, ON_START, UPDATE];
