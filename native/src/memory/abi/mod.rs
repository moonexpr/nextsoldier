//! What differs between the two C++ ABIs GMod's servers are built with, and the host's choice of
//! one: MSVC's for win64's server.dll (`msvc`), Itanium's for linux64's server.so (`itanium`).
//! Both are always compiled, so their tests run on any host; one build binds the one server its
//! target runs (`host`, which `layout` re-exports, so `layout::UPDATE` is the host's slot), and
//! reads its classes by `HostRtti`. Every build but Linux's keeps MSVC's: macOS too, whose tests
//! read win64's server.dll.
//!
//! Destructors differ in kind, not only in place: MSVC's one slot takes a flag saying whether to
//! free, Itanium's two are a complete destructor (D1) and a deleting one (D0). `Teardown` says
//! which is wanted, `Destructors` holds a class's, and each module installs and calls them its way.

pub mod itanium;
pub mod msvc;
#[cfg(test)]
pub(crate) mod record;

#[cfg(target_os = "linux")]
pub use itanium as host;
#[cfg(not(target_os = "linux"))]
pub use msvc as host;

/// The host's type information: the one its server's compiler wrote.
#[cfg(target_os = "linux")]
pub use crate::memory::rtti::Itanium as HostRtti;
/// The host's type information: the one its server's compiler wrote.
#[cfg(not(target_os = "linux"))]
pub use crate::memory::rtti::Msvc as HostRtti;

/// What a destructor call is to do with the object's memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teardown {
    /// Destroy it and leave its memory: MSVC's `flags` 0, Itanium's complete destructor (D1).
    InPlace,
    /// Destroy it and free its memory: MSVC's `flags & 1`, Itanium's deleting destructor (D0).
    AndFree,
}

impl Teardown {
    /// What an MSVC scalar deleting destructor's `flags` ask for.
    pub fn from_flags(flags: u32) -> Teardown {
        if flags & 1 != 0 {
            Teardown::AndFree
        } else {
            Teardown::InPlace
        }
    }

    /// The `flags` an MSVC scalar deleting destructor is called with for this.
    pub fn flags(self) -> u32 {
        match self {
            Teardown::InPlace => 0,
            Teardown::AndFree => 1,
        }
    }
}

/// A class's destructors as its vtable holds them (absolute addresses): the one that leaves the
/// memory and the one that frees it. MSVC has one function for both (`flags`), so both fields hold
/// it; Itanium has D1 and D0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destructors {
    /// MSVC's scalar deleting destructor, or Itanium's complete destructor (D1).
    pub in_place: usize,
    /// MSVC's scalar deleting destructor again, or Itanium's deleting destructor (D0).
    pub and_free: usize,
}

impl Destructors {
    /// An `abi` class's, from its primary table's first two slots: MSVC's scalar deleting
    /// destructor (and what follows it, unread), or Itanium's D1 and D0.
    pub fn read(abi: Abi, first: [usize; 2]) -> Destructors {
        match abi {
            Abi::Msvc => Destructors {
                in_place: first[msvc::DESTRUCTOR],
                and_free: first[msvc::DESTRUCTOR],
            },
            Abi::Itanium => Destructors {
                in_place: first[itanium::COMPLETE_DESTRUCTOR],
                and_free: first[itanium::DELETING_DESTRUCTOR],
            },
        }
    }

    /// MSVC's: the one slot's function, for both.
    pub fn msvc(primary: &[usize]) -> Option<Destructors> {
        let scalar = *primary.get(msvc::DESTRUCTOR)?;
        Some(Destructors {
            in_place: scalar,
            and_free: scalar,
        })
    }

    /// Itanium's: the complete and deleting destructors' slots.
    pub fn itanium(primary: &[usize]) -> Option<Destructors> {
        Some(Destructors {
            in_place: *primary.get(itanium::COMPLETE_DESTRUCTOR)?,
            and_free: *primary.get(itanium::DELETING_DESTRUCTOR)?,
        })
    }

    /// The host's, read from a primary table.
    pub fn host(primary: &[usize]) -> Option<Destructors> {
        match Abi::HOST {
            Abi::Msvc => Destructors::msvc(primary),
            Abi::Itanium => Destructors::itanium(primary),
        }
    }
}

/// Destroys `object` by its class's destructors (`original`, as `Destructors` read them) the
/// `abi`'s way: MSVC's `(this, flags)`, Itanium's D1 or D0 `(this)`. Gives back `object`, as
/// MSVC's does.
///
/// # Safety
/// `original` are the destructors of `object`'s class, laid out by `abi`, and `object` is not
/// used after `Teardown::AndFree`.
pub unsafe fn destroy(abi: Abi, object: usize, original: Destructors, how: Teardown) -> usize {
    match abi {
        Abi::Msvc => {
            // SAFETY: the caller's: `in_place` is the class's scalar deleting destructor.
            let scalar: unsafe extern "C" fn(usize, u32) -> usize =
                std::mem::transmute(original.in_place);
            scalar(object, how.flags())
        }
        Abi::Itanium => {
            let which = match how {
                Teardown::InPlace => original.in_place,
                Teardown::AndFree => original.and_free,
            };
            // SAFETY: the caller's: D1 and D0 take `this` alone.
            let destructor: unsafe extern "C" fn(usize) = std::mem::transmute(which);
            destructor(object);
            object
        }
    }
}

/// Puts MSVC's destructor hook over a primary table: the one slot, `hook(this, flags)`. An
/// Action's IContextualQuery table keeps the engine's thunk (as before this split).
pub fn install_msvc_destructor(primary: &mut [usize], hook: usize) {
    primary[msvc::DESTRUCTOR] = hook;
}

/// Puts Itanium's destructor hooks over a primary table and its IContextualQuery table: D1 and D0
/// in the primary's two slots, and the query table's two thunks (each `this - 8`, then ours), so
/// no path into the class's own D0 frees what is not the engine's to free.
pub fn install_itanium_destructors(
    primary: &mut [usize],
    query: &mut [usize],
    hooks: Destructors,
    thunks: Destructors,
) {
    install_itanium_primary_destructors(primary, hooks);
    query[0] = thunks.in_place;
    query[1] = thunks.and_free;
}

/// Puts Itanium's D1 and D0 hooks over a primary table alone: one whose objects' IContextualQuery
/// table is one `install_itanium_destructors` made already (an adopted root shares its actions').
pub fn install_itanium_primary_destructors(primary: &mut [usize], hooks: Destructors) {
    primary[itanium::COMPLETE_DESTRUCTOR] = hooks.in_place;
    primary[itanium::DELETING_DESTRUCTOR] = hooks.and_free;
}

/// Answers IIntention's IContextualQuery answer `answer` (0 for ShouldPickUp, the first) with
/// `hook` in every table that holds it: the query table always, and on Itanium the primary
/// table's copy too, where its overriders put the same answers. Patching only one would leave the
/// engine asking the other.
pub fn set_intention_answer(
    abi: Abi,
    primary: &mut [usize],
    query: &mut [usize],
    answer: usize,
    hook: usize,
) {
    let (in_primary, in_query) = match abi {
        Abi::Msvc => (
            msvc::INTENTION_PRIMARY_ANSWERS,
            msvc::INTENTION_QUERY_ANSWERS,
        ),
        Abi::Itanium => (
            itanium::INTENTION_PRIMARY_ANSWERS,
            itanium::INTENTION_QUERY_ANSWERS,
        ),
    };
    query[in_query.start + answer] = hook;
    if let Some(in_primary) = in_primary {
        primary[in_primary.start + answer] = hook;
    }
}

/// Which C++ ABI, and with it which calling convention, code and tables are laid out by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abi {
    /// MSVC's, win64: `this` in `rcx`, bodies with no frame.
    Msvc,
    /// Itanium's, GCC's on Linux (System V): `this` in `rdi`, frame pointers kept.
    Itanium,
}

impl Abi {
    /// The host's.
    #[cfg(target_os = "linux")]
    pub const HOST: Abi = Abi::Itanium;
    /// The host's.
    #[cfg(not(target_os = "linux"))]
    pub const HOST: Abi = Abi::Msvc;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_teardown_reads_and_writes_msvc_flags() {
        assert_eq!(Teardown::from_flags(0), Teardown::InPlace);
        assert_eq!(Teardown::from_flags(1), Teardown::AndFree);
        assert_eq!(Teardown::from_flags(3), Teardown::AndFree);
        assert_eq!(Teardown::InPlace.flags(), 0);
        assert_eq!(Teardown::AndFree.flags(), 1);
    }

    #[test]
    fn test_destructors_are_read_from_each_abis_slots() {
        let primary = [0x10, 0x20, 0x30];
        assert_eq!(
            Destructors::msvc(&primary),
            Some(Destructors {
                in_place: 0x10,
                and_free: 0x10
            })
        );
        assert_eq!(
            Destructors::itanium(&primary),
            Some(Destructors {
                in_place: 0x10,
                and_free: 0x20
            })
        );
        assert_eq!(Destructors::itanium(&primary[..1]), None);
        assert_eq!(
            Destructors::read(Abi::Itanium, [0x10, 0x20]),
            Destructors {
                in_place: 0x10,
                and_free: 0x20
            }
        );
        assert_eq!(
            Destructors::read(Abi::Msvc, [0x10, 0x20]),
            Destructors {
                in_place: 0x10,
                and_free: 0x10
            }
        );
    }

    #[test]
    fn test_install_itanium_destructors_takes_both_slots_and_both_thunks() {
        let mut primary = [0usize; 4];
        let mut query = [0usize; 4];
        install_itanium_destructors(
            &mut primary,
            &mut query,
            Destructors {
                in_place: 1,
                and_free: 2,
            },
            Destructors {
                in_place: 3,
                and_free: 4,
            },
        );
        assert_eq!((primary, query), ([1, 2, 0, 0], [3, 4, 0, 0]));
        let mut primary = [0usize; 3];
        install_itanium_primary_destructors(
            &mut primary,
            Destructors {
                in_place: 5,
                and_free: 6,
            },
        );
        assert_eq!(
            primary,
            [5, 6, 0],
            "a table whose query table is ours already"
        );
        let mut primary = [0usize; 2];
        install_msvc_destructor(&mut primary, 9);
        assert_eq!(primary, [9, 0]);
    }

    thread_local! {
        static CALLED: std::cell::Cell<(usize, usize, u32)> = const { std::cell::Cell::new((0, 0, 9)) };
    }

    extern "C" fn scalar(this: usize, flags: u32) -> usize {
        CALLED.with(|c| c.set((1, this, flags)));
        this
    }

    extern "C" fn complete(this: usize) {
        CALLED.with(|c| c.set((2, this, 0)));
    }

    extern "C" fn deleting(this: usize) {
        CALLED.with(|c| c.set((3, this, 0)));
    }

    /// MSVC's one destructor is told by its flags; Itanium's two are told apart by which is
    /// called.
    #[test]
    fn test_destroy_calls_each_abis_destructor_its_way() {
        let msvc = Destructors {
            in_place: scalar as *const () as usize,
            and_free: scalar as *const () as usize,
        };
        let itanium = Destructors {
            in_place: complete as *const () as usize,
            and_free: deleting as *const () as usize,
        };
        let cases = [
            (Abi::Msvc, msvc, Teardown::InPlace, (1, 0x50, 0)),
            (Abi::Msvc, msvc, Teardown::AndFree, (1, 0x50, 1)),
            (Abi::Itanium, itanium, Teardown::InPlace, (2, 0x50, 0)),
            (Abi::Itanium, itanium, Teardown::AndFree, (3, 0x50, 0)),
        ];
        for (abi, destructors, how, called) in cases {
            // SAFETY: the destructors are this test's, each taking what `destroy` passes.
            let returned = unsafe { destroy(abi, 0x50, destructors, how) };
            assert_eq!(returned, 0x50);
            assert_eq!(CALLED.with(|c| c.get()), called, "{abi:?} {how:?}");
        }
    }

    /// Each ABI's engine interface slots are where clang's dump of the SDK's `IEngineTrace` and
    /// `IVEngineServer` puts them (`layout/sdk2013.json`, `sdk_layout.py`): neither interface has
    /// a destructor or an overload before them, so the two ABIs agree. GMod's `CVEngineServer`
    /// has the SDK's slots and more after them.
    #[test]
    fn test_engine_slots_match_sdk2013_dump() -> Result<(), Box<dyn std::error::Error>> {
        let json = super::record::read("sdk2013.json")?;
        let abis = [
            (
                "msvc",
                [
                    msvc::ENGINE_TRACE_RAY,
                    msvc::ENGINE_CLUSTER_FOR_ORIGIN,
                    msvc::ENGINE_PVS_FOR_CLUSTER,
                    msvc::ENGINE_CLUSTER_COUNT,
                ],
                (msvc::ENGINE_TRACE_SLOTS, msvc::ENGINE_SERVER_SLOTS),
            ),
            (
                "itanium",
                [
                    itanium::ENGINE_TRACE_RAY,
                    itanium::ENGINE_CLUSTER_FOR_ORIGIN,
                    itanium::ENGINE_PVS_FOR_CLUSTER,
                    itanium::ENGINE_CLUSTER_COUNT,
                ],
                (itanium::ENGINE_TRACE_SLOTS, itanium::ENGINE_SERVER_SLOTS),
            ),
        ];
        for (abi, [trace_ray, cluster, pvs, count], (trace_slots, server_slots)) in abis {
            let vtables = json
                .get("abis")
                .and_then(|abis| abis.get(abi))
                .and_then(|abi| abi.get("vtables"))
                .ok_or(format!("sdk2013.json has no {abi} vtables"))?;
            let slots = |class: &str| -> Result<Vec<String>, String> {
                let table = vtables
                    .get(class)
                    .ok_or(format!("sdk2013.json has no {abi} {class}"))?;
                Ok(table
                    .items()
                    .iter()
                    .filter_map(|slot| slot.text().map(str::to_owned))
                    .collect())
            };
            let trace = slots("IEngineTrace")?;
            let server = slots("IVEngineServer")?;
            let named = |table: &[String], slot: usize, name: &str| {
                table.get(slot).is_some_and(|entry| entry.contains(name))
            };
            assert!(named(&trace, trace_ray, "::TraceRay("), "{abi} TraceRay");
            assert!(
                named(&server, cluster, "::GetClusterForOrigin("),
                "{abi} GetClusterForOrigin"
            );
            assert!(
                named(&server, pvs, "::GetPVSForCluster("),
                "{abi} GetPVSForCluster"
            );
            assert!(
                named(&server, count, "::GetClusterCount("),
                "{abi} GetClusterCount"
            );
            assert_eq!(trace.len(), trace_slots, "{abi} IEngineTrace's slots");
            assert!(
                server.len() <= server_slots,
                "{abi} GMod's CVEngineServer has the SDK's {} and more",
                server.len()
            );
        }
        Ok(())
    }

    /// IIntention's answers on Itanium are in both tables: one patched alone leaves the engine
    /// asking the other.
    #[test]
    fn test_set_intention_answer_patches_every_table_holding_it() {
        let mut primary = vec![0usize; itanium::INTENTION_SLOTS];
        let mut query = vec![0usize; itanium::QUERY_SLOTS];
        set_intention_answer(Abi::Itanium, &mut primary, &mut query, 1, 0xAB);
        assert_eq!(primary[48], 0xAB, "the primary table's ShouldHurry");
        assert_eq!(query[3], 0xAB, "the query table's ShouldHurry");
        assert_eq!(primary.iter().filter(|s| **s != 0).count(), 1);
        assert_eq!(query.iter().filter(|s| **s != 0).count(), 1);

        let mut primary = vec![0usize; msvc::INTENTION_SLOTS];
        let mut query = vec![0usize; msvc::QUERY_SLOTS];
        set_intention_answer(Abi::Msvc, &mut primary, &mut query, 1, 0xAB);
        assert_eq!(query[2], 0xAB);
        assert!(primary.iter().all(|s| *s == 0), "MSVC repeats none");
    }
}
