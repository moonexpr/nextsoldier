//! What the binding reads of the server's binary before it binds, for the host's ABI: the classes
//! it hooks or calls by their type information, their vtables' slots, where their subobjects sit,
//! and the checks that the code at those slots is what the binding was written against. Pure over
//! an `Image`, so the tests hold it to a server.dll or server.so file as `bind` holds it to the
//! running one; `bind` adds the module's base to what it finds.
//!
//! The one thing it cannot read from a file is the entity list: gEntList is a static the server's
//! own code constructs, its vptr written only once the module runs (`entity_list`).

use crate::memory::abi::{itanium, msvc, Abi, HostRtti};
use crate::memory::image::Image;
use crate::memory::layout::{
    ACTION_CLASS, ACTION_SLOTS, BASE_INTENTION_CLASS, BEHAVIOR_CLASS, BOT_CLASS, COMPONENT_GET_BOT,
    ENTITY_LIST_CLASS, FIRST_CONTAINED, INTENTION_CLASS, INTENTION_QUERY, INTENTION_RESET,
    INTENTION_SLOTS, PLAYER_CLASS, QUERY_SLOTS, RESET_SCAN, RETURNS_BEHAVIOR, RETURNS_BOT,
    ROOT_CLASS,
};
use crate::memory::rtti::{Class, Rtti, Table};
use crate::memory::x86;

/// The classes the binding reads, as their RVAs and slots (each slot an RVA), checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// Action<CLuaNextBot>'s primary slots.
    pub action: Vec<usize>,
    /// Action<CLuaNextBot>'s IContextualQuery slots.
    pub query: Vec<usize>,
    /// CLuaBehaviour's primary vtable.
    pub root: usize,
    /// CLuaBehaviour's primary slots.
    pub root_slots: Vec<usize>,
    /// CLuaNextBot's primary vtable.
    pub bot: usize,
    /// Where a CLuaNextBot holds its INextBot.
    pub nextbot_offset: usize,
    /// CLuaNextBotIntention's primary vtable.
    pub intention: usize,
    /// CLuaNextBotIntention's primary slots.
    pub intention_slots: Vec<usize>,
    /// CLuaNextBotIntention's IContextualQuery vtable.
    pub intention_query: usize,
    /// NextBotPlayer<CGMOD_Player>'s primary vtable.
    pub player: usize,
    /// Where a NextBotPlayer<CGMOD_Player> holds its INextBot.
    pub player_nextbot_offset: usize,
    /// The plain IIntention's primary vtable.
    pub base_intention: usize,
    /// The plain IIntention's primary slots.
    pub base_intention_slots: Vec<usize>,
    /// Behavior<CLuaNextBot>'s two vtables: its primary and its IContextualQuery's.
    pub behavior: (usize, usize),
    /// CGlobalEntityList's primary vtable, which gEntList points at once constructed.
    pub entity_list_table: usize,
}

impl Server {
    /// CLuaNextBotIntention::Reset, which builds a Behavior over a fresh CLuaBehaviour.
    pub fn intention_reset(&self) -> usize {
        self.intention_slots[INTENTION_RESET]
    }
}

/// The classes the binding asks the type information for.
const WANTED: [Class; 8] = [
    ACTION_CLASS,
    ROOT_CLASS,
    BOT_CLASS,
    INTENTION_CLASS,
    ENTITY_LIST_CLASS,
    PLAYER_CLASS,
    BASE_INTENTION_CLASS,
    BEHAVIOR_CLASS,
];

/// Reads and checks the host's server binary in `image`: every class, its shape, the code at the
/// slots the binding relies on; or what did not check out, by name.
pub fn read(image: &Image) -> Result<Server, String> {
    let rtti = HostRtti;
    let classes = rtti.classes(image, &WANTED).map_err(|e| e.to_string())?;
    let tables = |class: Class| -> Result<&Vec<Table>, String> {
        classes
            .get(&class)
            .ok_or_else(|| format!("{} is not in the server's binary", rtti.name(class)))
    };
    let vtable = |class: Class, at: usize| -> Result<usize, String> {
        tables(class)?
            .get(at)
            .map(|t| t.rva)
            .ok_or_else(|| format!("{} has no vtable {at}", rtti.name(class)))
    };
    let action = tables(ACTION_CLASS)?;
    if action.len() != 2 || action[1].offset != 8 {
        return Err("Action<CLuaNextBot> is not an event responder and a query at +8".into());
    }
    let primary = image.slots(action[0].rva);
    let query = image.slots(action[1].rva);
    if primary.len() != ACTION_SLOTS || query.len() != QUERY_SLOTS {
        return Err(format!(
            "Action<CLuaNextBot> has {} and {} slots",
            primary.len(),
            query.len()
        ));
    }
    let root = vtable(ROOT_CLASS, 0)?;
    let root_slots = image.slots(root);
    match Abi::HOST {
        Abi::Msvc => crate::nb_intention::root::check(&primary, &root_slots)?,
        Abi::Itanium => crate::nb_intention::root::check_itanium(
            image,
            &primary,
            &root_slots,
            tables(ROOT_CLASS)?,
        )?,
    }
    let intention = vtable(INTENTION_CLASS, 0)?;
    let intention_slots = image.slots(intention);
    if intention_slots.len() != INTENTION_SLOTS {
        return Err(format!(
            "CLuaNextBotIntention has {} slots, not {INTENTION_SLOTS}",
            intention_slots.len()
        ));
    }
    if !image.loads_address(intention_slots[INTENTION_RESET], RESET_SCAN, root) {
        return Err("CLuaNextBotIntention's Reset no longer builds a CLuaBehaviour".into());
    }
    if !returns(image, intention_slots[FIRST_CONTAINED], &RETURNS_BEHAVIOR) {
        return Err("CLuaNextBotIntention no longer holds its Behavior at +0x28".into());
    }
    let bots = tables(BOT_CLASS)?;
    let bot_offset = nextbot_offset(image, "CLuaNextBot", bots, CompiledAt::Bot)?;
    let entity_list_table = vtable(ENTITY_LIST_CLASS, 0)?;
    let players = tables(PLAYER_CLASS)?;
    let player_nextbot_offset =
        nextbot_offset(image, "NextBotPlayer", players, CompiledAt::Player)?;
    let base_intention = vtable(BASE_INTENTION_CLASS, 0)?;
    let base_intention_slots = image.slots(base_intention);
    if base_intention_slots.len() != INTENTION_SLOTS
        || !returns(image, base_intention_slots[COMPONENT_GET_BOT], &RETURNS_BOT)
    {
        return Err("IIntention is not as it was read".into());
    }
    let intention_tables = tables(INTENTION_CLASS)?;
    if intention_tables.get(1).map(|t| t.offset) != Some(INTENTION_QUERY) {
        return Err("CLuaNextBotIntention no longer holds its query at +0x20".into());
    }
    let behaviors = tables(BEHAVIOR_CLASS)?;
    if behaviors.len() != 2 || behaviors[1].offset != 8 {
        return Err("Behavior<CLuaNextBot> is not an event responder and a query at +8".into());
    }
    Ok(Server {
        action: primary,
        query,
        root,
        root_slots,
        bot: bots[0].rva,
        nextbot_offset: bot_offset,
        intention,
        intention_slots,
        intention_query: intention_tables[1].rva,
        player: players[0].rva,
        player_nextbot_offset,
        base_intention,
        base_intention_slots,
        behavior: (behaviors[0].rva, behaviors[1].rva),
        entity_list_table,
    })
}

/// Whether the getter at `rva` is `getter` (`mov rax, [this+field]; ret`), as the host's compiler
/// writes it: exactly on MSVC, around GCC's frame on Itanium.
fn returns(image: &Image, rva: usize, getter: &[u8; 5]) -> bool {
    image
        .code_upto(rva, 32)
        .is_some_and(|code| x86::matches_for(Abi::HOST, code, &[&getter[..4], &getter[4..]]))
}

/// Which class's INextBot win64's compiled offset is for.
#[derive(Clone, Copy)]
enum CompiledAt {
    Bot,
    Player,
}

/// Where the class whose vtables are `tables` holds its INextBot. On MSVC the compiled offset,
/// held to the type information (J3: a move refuses); on Itanium read from the binary, twice:
/// the type information's offset-to-top of its one INextBot table (a secondary table of
/// INextBot's slot count), and the displacement its first slot's thunk moves `this` back by. The
/// two must agree.
fn nextbot_offset(
    image: &Image,
    name: &str,
    tables: &[Table],
    compiled: CompiledAt,
) -> Result<usize, String> {
    match Abi::HOST {
        Abi::Msvc => {
            let (offset, any) = match compiled {
                CompiledAt::Bot => (msvc::INEXTBOT_OFFSET, false),
                CompiledAt::Player => (msvc::PLAYER_INEXTBOT_OFFSET, true),
            };
            let held = if any {
                tables.iter().any(|t| t.offset == offset)
            } else {
                tables.get(1).map(|t| t.offset) == Some(offset)
            };
            if !held {
                return Err(format!(
                    "{name} no longer holds its INextBot at +{offset:#x}"
                ));
            }
            Ok(offset)
        }
        Abi::Itanium => {
            let found: Vec<&Table> = tables
                .iter()
                .skip(1)
                .filter(|t| image.slots(t.rva).len() == itanium::NEXTBOT_SLOTS)
                .collect();
            let [table] = found.as_slice() else {
                return Err(format!(
                    "{name} has {} tables of INextBot's {} slots, not one",
                    found.len(),
                    itanium::NEXTBOT_SLOTS
                ));
            };
            let thunk = image.slots(table.rva)[0];
            let adjusts = image
                .code_upto(thunk, 64)
                .and_then(|code| x86::thunk_adjustment(code, thunk));
            if adjusts != Some(table.offset) {
                return Err(format!(
                    "{name}'s INextBot is at +{:#x} by its type information, but its thunk \
                     adjusts by {}",
                    table.offset,
                    adjusts.map_or("nothing it reads".to_owned(), |a| format!("{a:#x}"))
                ));
            }
            Ok(table.offset)
        }
    }
}

/// Where gEntList is, from CGlobalEntityList's vtable at `table`, in a running module: on MSVC
/// the first pointer to it in the image's data, as win64's binding always read it; on Itanium the
/// one in the writable segment (gEntList is in `.bss`, its vptr written by its constructor), and
/// none where there is not exactly one.
pub fn entity_list(image: &Image, table: usize) -> Option<usize> {
    match Abi::HOST {
        Abi::Msvc => image.pointer_to(table),
        Abi::Itanium => match image.pointers_to(table, true).as_slice() {
            [one] => Some(*one),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::image::Segment;
    use std::error::Error;

    /// The server binary this host's binding reads, as a file: linux64's server.so on Linux,
    /// win64's server.dll elsewhere.
    fn server_file() -> Option<Vec<u8>> {
        match Abi::HOST {
            Abi::Itanium => crate::memory::image::server_so(),
            Abi::Msvc => crate::memory::image::server_dll(),
        }
    }

    fn parse(bytes: &[u8]) -> Result<Image<'_>, Box<dyn Error>> {
        Ok(match Abi::HOST {
            Abi::Itanium => crate::memory::elf::parse_file(bytes)?,
            Abi::Msvc => crate::memory::pe::parse(bytes, None)?,
        })
    }

    /// The running build, when this machine has its file: every class found and checked, the
    /// INextBot read where its type information and its thunks agree (linux64's live build:
    /// 0x2258 and 0x3318, each 8 past the record's), the intention's slots as many as the ABI says.
    #[test]
    fn test_read_holds_against_the_servers_binary() -> Result<(), Box<dyn Error>> {
        let Some(bytes) = server_file() else {
            return Ok(());
        };
        let image = parse(&bytes)?;
        let server = read(&image)?;
        assert_eq!(server.action.len(), ACTION_SLOTS);
        assert_eq!(server.query.len(), QUERY_SLOTS);
        assert_eq!(server.root_slots.len(), ACTION_SLOTS);
        assert_eq!(server.intention_slots.len(), INTENTION_SLOTS);
        let tables = HostRtti.classes(&image, &WANTED)?;
        let bots = tables.get(&BOT_CLASS).ok_or("no CLuaNextBot")?;
        assert_eq!(server.nextbot_offset, bots[1].offset);
        if Abi::HOST == Abi::Itanium {
            assert_eq!(server.nextbot_offset, 0x2258);
            assert_eq!(server.player_nextbot_offset, 13080);
        }
        assert!(image.loads_address(server.intention_reset(), RESET_SCAN, server.root));
        Ok(())
    }

    /// A word-sized image of one writable part holding `words`, and a code part, for
    /// `entity_list`.
    fn data(words: &[u64]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn test_entity_list_is_the_one_pointer_in_writable_data() {
        let table = 0x100;
        let writable = data(&[0, table as u64, 0]);
        let other = data(&[table as u64]);
        let part = |rva, bytes: &[u8], writable| {
            (
                Segment {
                    rva,
                    size: bytes.len(),
                    executable: false,
                    writable,
                },
                bytes.to_vec(),
            )
        };
        let parts = [part(0x1000, &other, false), part(0x2000, &writable, true)];
        let image = Image::new(0, parts.iter().map(|(s, b)| (*s, &b[..])).collect());
        let found = entity_list(&image, table);
        match Abi::HOST {
            Abi::Itanium => assert_eq!(found, Some(0x2008), "the writable one, not the first"),
            Abi::Msvc => assert_eq!(found, Some(0x1000), "the first, as win64 always read it"),
        }
    }

    #[test]
    fn test_entity_list_refuses_two_in_writable_data_on_itanium() {
        let table = 0x100;
        let writable = data(&[table as u64, table as u64]);
        let image = Image::new(
            0,
            vec![(
                Segment {
                    rva: 0x2000,
                    size: writable.len(),
                    executable: false,
                    writable: true,
                },
                &writable[..],
            )],
        );
        let found = entity_list(&image, table);
        if Abi::HOST == Abi::Itanium {
            assert_eq!(found, None);
        }
    }
}
