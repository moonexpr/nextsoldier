//! Where each `Hook` an act may answer sits in Action<CLuaNextBot>'s vtables: the primary
//! one (Action's own and INextBotEventResponder's) or IContextualQuery's, at `layout`'s
//! slots. Data only, so it is held by tests on every platform; `lift` installs by it.

use crate::memory::action::*;
use crate::nb_intention::act::Hook;

/// A slot of one of an Action's two vtables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// The primary vtable, at +0.
    Primary(usize),
    /// IContextualQuery's, at the layout's `query` offset.
    Query(usize),
}

/// How far Action's own event slots sit past INextBotEventResponder's: both lists are in the
/// SDK's order, the responder's after its destructor and two contained-responder accessors
/// (from 3 in win64's server.dll), Action's from `ON_LEAVE_GROUND` (51 there), so an event's
/// Action slot is its responder slot plus this. Itanium's second destructor slot moves both
/// by one, and leaves this as it is.
pub const RESPONDER_TO_ACTION: usize = ON_COMMAND_STRING - RESPONDER_COMMAND_STRING;

/// Every hook, in `Hook`'s order.
pub const HOOKS: [Hook; 28] = [
    Hook::InitialContained,
    Hook::OnStart,
    Hook::Update,
    Hook::OnEnd,
    Hook::OnSuspend,
    Hook::OnResume,
    Hook::OnLeaveGround,
    Hook::OnLandOnGround,
    Hook::OnContact,
    Hook::OnMoveToSuccess,
    Hook::OnMoveToFailure,
    Hook::OnStuck,
    Hook::OnUnStuck,
    Hook::OnIgnite,
    Hook::OnInjured,
    Hook::OnKilled,
    Hook::OnOtherKilled,
    Hook::OnSight,
    Hook::OnLostSight,
    Hook::OnSound,
    Hook::OnWeaponFired,
    Hook::OnNavAreaChanged,
    Hook::OnPickUp,
    Hook::OnDrop,
    Hook::OnCommandString,
    Hook::ShouldHurry,
    Hook::ShouldRetreat,
    Hook::IsHindrance,
];

/// The slot `hook` answers.
pub fn slot(hook: Hook) -> Slot {
    use Slot::{Primary, Query};
    match hook {
        Hook::InitialContained => Primary(INITIAL_CONTAINED),
        Hook::OnStart => Primary(ON_START),
        Hook::Update => Primary(UPDATE),
        Hook::OnEnd => Primary(ON_END),
        Hook::OnSuspend => Primary(ON_SUSPEND),
        Hook::OnResume => Primary(ON_RESUME),
        Hook::OnLeaveGround => Primary(ON_LEAVE_GROUND),
        Hook::OnLandOnGround => Primary(ON_LAND_ON_GROUND),
        Hook::OnContact => Primary(ON_CONTACT),
        Hook::OnMoveToSuccess => Primary(ON_MOVE_TO_SUCCESS),
        Hook::OnMoveToFailure => Primary(ON_MOVE_TO_FAILURE),
        Hook::OnStuck => Primary(ON_STUCK),
        Hook::OnUnStuck => Primary(ON_UNSTUCK),
        Hook::OnIgnite => Primary(ON_IGNITE),
        Hook::OnInjured => Primary(ON_INJURED),
        Hook::OnKilled => Primary(ON_KILLED),
        Hook::OnOtherKilled => Primary(ON_OTHER_KILLED),
        Hook::OnSight => Primary(ON_SIGHT),
        Hook::OnLostSight => Primary(ON_LOST_SIGHT),
        Hook::OnSound => Primary(ON_SOUND),
        Hook::OnWeaponFired => Primary(ON_WEAPON_FIRED),
        Hook::OnNavAreaChanged => Primary(ON_NAV_AREA_CHANGED),
        Hook::OnPickUp => Primary(ON_PICK_UP),
        Hook::OnDrop => Primary(ON_DROP),
        Hook::OnCommandString => Primary(ON_COMMAND_STRING),
        Hook::ShouldHurry => Query(SHOULD_HURRY),
        Hook::ShouldRetreat => Query(SHOULD_RETREAT),
        Hook::IsHindrance => Query(IS_HINDRANCE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_slot_each_hook_has_its_own() {
        let slots: HashSet<Slot> = HOOKS.iter().map(|h| slot(*h)).collect();
        assert_eq!(slots.len(), HOOKS.len());
        let hooks: HashSet<Hook> = HOOKS.into_iter().collect();
        assert_eq!(hooks.len(), HOOKS.len(), "each hook once");
    }

    #[test]
    fn test_slot_each_lies_within_its_vtable_past_the_destructor() {
        for hook in HOOKS {
            match slot(hook) {
                Slot::Primary(at) => assert!(
                    (GET_NAME + 1..ACTION_SLOTS).contains(&at),
                    "{hook:?} at {at}: Action's own or an event's, not a responder's query"
                ),
                Slot::Query(at) => assert!((1..QUERY_SLOTS).contains(&at), "{hook:?} at {at}"),
            }
        }
    }

    #[test]
    fn test_slot_responders_keep_the_sdks_order() {
        let order = [
            Hook::OnLeaveGround,
            Hook::OnLandOnGround,
            Hook::OnContact,
            Hook::OnMoveToSuccess,
            Hook::OnMoveToFailure,
            Hook::OnStuck,
            Hook::OnUnStuck,
            Hook::OnIgnite,
            Hook::OnInjured,
            Hook::OnKilled,
            Hook::OnOtherKilled,
            Hook::OnSight,
            Hook::OnLostSight,
            Hook::OnSound,
            Hook::OnWeaponFired,
            Hook::OnNavAreaChanged,
            Hook::OnPickUp,
            Hook::OnDrop,
            Hook::OnCommandString,
        ];
        let at: Vec<usize> = order
            .iter()
            .map(|h| match slot(*h) {
                Slot::Primary(at) => at,
                Slot::Query(_) => panic!("{h:?} is an event"),
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        assert!(at[0] > INITIAL_CONTAINED, "the events follow Action's own");
    }

    #[test]
    fn test_responder_to_action_holds_for_command_string() {
        assert_eq!(
            RESPONDER_COMMAND_STRING + RESPONDER_TO_ACTION,
            ON_COMMAND_STRING
        );
    }
}
