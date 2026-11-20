//! Values the engine passes, as the pure interfaces (`behavior::act`, `component`) see them:
//! a point, and handles to what the engine holds. A handle can be held, compared and handed
//! back to the binding; nothing pure looks inside one.

/// A point or direction in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector(pub [f32; 3]);

/// An entity the engine passed (a CBaseEntity*), as a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entity(usize);

/// An action the engine passed (the one before, after or over this one), as a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionRef(usize);

// only the win64 binding makes and reads handles; other builds compile them for their tests
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
impl Entity {
    /// The handle of the entity at `address`; none for null.
    pub(crate) fn from_raw(address: usize) -> Option<Self> {
        (address != 0).then_some(Entity(address))
    }

    /// The address the engine passed.
    pub(crate) fn raw(self) -> usize {
        self.0
    }
}

#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
impl ActionRef {
    /// The handle of the action at `address`; none for null.
    pub(crate) fn from_raw(address: usize) -> Option<Self> {
        (address != 0).then_some(ActionRef(address))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_from_raw_null_is_none() {
        assert_eq!(Entity::from_raw(0), None);
        assert_eq!(Entity::from_raw(8).map(Entity::raw), Some(8));
    }

    #[test]
    fn test_action_ref_from_raw_null_is_none() {
        assert_eq!(ActionRef::from_raw(0), None);
        assert!(ActionRef::from_raw(16).is_some());
    }
}
