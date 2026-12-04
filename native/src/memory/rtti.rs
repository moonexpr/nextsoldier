//! The C++ classes in an image, found by their compiler's run-time type information: server.dll
//! and server.so export no symbols for them, but each class names itself in its type information,
//! and each of its vtables points at that. MSVC's (`Msvc`): a type descriptor named
//! `.?AVCLuaNextBot@@`, a complete object locator before each vtable. Itanium's (`Itanium`, GCC's
//! on Linux): a typeinfo object pointing at the mangled name `11CLuaNextBot`, and a vtable group
//! whose every table is `offset-to-top, typeinfo, slots...`.
//!
//! Either is read in one pass over the image per layer (names, what points at them, what points
//! at that), whatever the number of classes asked: a server reads this as a map loads.

use crate::memory::error::ImageError;
use crate::memory::image::{u64_at, Image};
use std::collections::HashMap;

/// A class the binding reads, by what it is rather than by any compiler's name for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// INextBotEventResponder.
    EventResponder,
    /// IContextualQuery.
    ContextualQuery,
    /// INextBotComponent.
    Component,
    /// INextBot.
    NextBot,
    /// IIntention: the plain intention a bot player has.
    Intention,
    /// CLuaNextBot::CLuaNextBotIntention.
    LuaNextBotIntention,
    /// IVision.
    Vision,
    /// CLuaNextBotVision.
    LuaNextBotVision,
    /// IBody.
    Body,
    /// CLuaNextBotBody.
    LuaNextBotBody,
    /// CKnownEntity.
    KnownEntity,
    /// Action<CLuaNextBot>.
    Action,
    /// CLuaBehaviour: GMod's root action, which calls Lua.
    LuaBehaviour,
    /// Behavior<CLuaNextBot>.
    Behavior,
    /// CLuaNextBot.
    LuaNextBot,
    /// NextBotPlayer<CGMOD_Player>.
    NextBotPlayer,
    /// CBaseEntity.
    BaseEntity,
    /// CGlobalEntityList.
    GlobalEntityList,
    /// CGMOD_Player.
    GmodPlayer,
    /// ILocomotion.
    Locomotion,
    /// The engine binary's CEngineTraceServer.
    EngineTraceServer,
    /// The engine binary's CVEngineServer.
    VEngineServer,
}

impl Class {
    /// Every class, in declaration order.
    pub const ALL: [Class; 22] = [
        Class::EventResponder,
        Class::ContextualQuery,
        Class::Component,
        Class::NextBot,
        Class::Intention,
        Class::LuaNextBotIntention,
        Class::Vision,
        Class::LuaNextBotVision,
        Class::Body,
        Class::LuaNextBotBody,
        Class::KnownEntity,
        Class::Action,
        Class::LuaBehaviour,
        Class::Behavior,
        Class::LuaNextBot,
        Class::NextBotPlayer,
        Class::BaseEntity,
        Class::GlobalEntityList,
        Class::GmodPlayer,
        Class::Locomotion,
        Class::EngineTraceServer,
        Class::VEngineServer,
    ];
}

/// One vtable of a class: where an object's vptr points (its slot 0, the address point), and the
/// offset in the object of the subobject whose vptr it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    /// The address point, as an RVA.
    pub rva: usize,
    /// Where in the object its vptr sits.
    pub offset: usize,
}

/// A compiler's type information: the name it gives a class, and how its vtables are found.
pub trait Rtti {
    /// The class's name as this compiler's type information spells it.
    fn name(&self, class: Class) -> &'static str;

    /// The vtables of each of `wanted` the image holds, by object offset; a class it does not
    /// hold is left out. Refused when the image names a class ambiguously.
    fn classes(
        &self,
        image: &Image,
        wanted: &[Class],
    ) -> Result<HashMap<Class, Vec<Table>>, ImageError>;

    /// The vtables of `class`, by object offset; refused when the image does not hold it.
    fn vtables(&self, image: &Image, class: Class) -> Result<Vec<Table>, ImageError> {
        self.classes(image, &[class])?
            .remove(&class)
            .ok_or(ImageError::NoClass(self.name(class)))
    }
}

/// MSVC's RTTI: a type descriptor named `.?AV…@@`, complete object locators naming it and
/// themselves, and a pointer to a locator before each vtable.
#[derive(Clone, Copy, Debug, Default)]
pub struct Msvc;

/// Itanium's RTTI, GCC's on Linux: the mangled type name, the typeinfo object pointing at it,
/// and each vtable of the class's group pointing at the typeinfo after its offset-to-top.
#[derive(Clone, Copy, Debug, Default)]
pub struct Itanium;

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl Rtti for Msvc {
    fn name(&self, class: Class) -> &'static str {
        match class {
            Class::EventResponder => ".?AVINextBotEventResponder@@",
            Class::ContextualQuery => ".?AVIContextualQuery@@",
            Class::Component => ".?AVINextBotComponent@@",
            Class::NextBot => ".?AVINextBot@@",
            Class::Intention => ".?AVIIntention@@",
            Class::LuaNextBotIntention => ".?AVCLuaNextBotIntention@CLuaNextBot@@",
            Class::Vision => ".?AVIVision@@",
            Class::LuaNextBotVision => ".?AVCLuaNextBotVision@@",
            Class::Body => ".?AVIBody@@",
            Class::LuaNextBotBody => ".?AVCLuaNextBotBody@@",
            Class::KnownEntity => ".?AVCKnownEntity@@",
            Class::Action => ".?AV?$Action@VCLuaNextBot@@@@",
            Class::LuaBehaviour => ".?AVCLuaBehaviour@@",
            Class::Behavior => ".?AV?$Behavior@VCLuaNextBot@@@@",
            Class::LuaNextBot => ".?AVCLuaNextBot@@",
            Class::NextBotPlayer => ".?AV?$NextBotPlayer@VCGMOD_Player@@@@",
            Class::BaseEntity => ".?AVCBaseEntity@@",
            Class::GlobalEntityList => ".?AVCGlobalEntityList@@",
            Class::GmodPlayer => ".?AVCGMOD_Player@@",
            Class::Locomotion => ".?AVILocomotion@@",
            Class::EngineTraceServer => ".?AVCEngineTraceServer@@",
            Class::VEngineServer => ".?AVCVEngineServer@@",
        }
    }

    fn classes(
        &self,
        image: &Image,
        wanted: &[Class],
    ) -> Result<HashMap<Class, Vec<Table>>, ImageError> {
        let names: HashMap<&[u8], Class> = wanted
            .iter()
            .map(|&class| (self.name(class).as_bytes(), class))
            .collect();
        // type descriptor -> its class: the name sits 16 bytes into the descriptor
        let mut named: HashMap<u32, Class> = HashMap::new();
        for (segment, bytes) in image.data() {
            for at in 0..bytes.len().saturating_sub(4) {
                if &bytes[at..at + 3] != b".?A" {
                    continue;
                }
                let Some(end) = bytes[at..].iter().take(512).position(|b| *b == 0) else {
                    continue;
                };
                if let Some(&class) = names.get(&bytes[at..at + end]) {
                    if at >= 16 {
                        named.entry((segment.rva + at - 16) as u32).or_insert(class);
                    }
                }
            }
        }
        // locator -> (its class, the offset of its vtable in the object)
        let mut located: HashMap<u64, (Class, usize)> = HashMap::new();
        for (segment, bytes) in image.data() {
            for at in (0..bytes.len().saturating_sub(24)).step_by(4) {
                if u32_at(bytes, at) != Some(1) {
                    continue;
                }
                let Some(&class) = u32_at(bytes, at + 12).and_then(|d| named.get(&d)) else {
                    continue;
                };
                // a locator names itself last: what tells it from any other data
                let own = segment.rva + at;
                if u32_at(bytes, at + 20) == Some(own as u32) {
                    let offset = u32_at(bytes, at + 4).unwrap_or(0) as usize;
                    located.insert(image.base + own as u64, (class, offset));
                }
            }
        }
        let mut found: HashMap<Class, Vec<Table>> = HashMap::new();
        for (segment, bytes) in image.data() {
            for at in (0..bytes.len().saturating_sub(8)).step_by(8) {
                if let Some(&(class, offset)) = u64_at(bytes, at).and_then(|v| located.get(&v)) {
                    let tables = found.entry(class).or_default();
                    if !tables.iter().any(|t| t.offset == offset) {
                        tables.push(Table {
                            rva: segment.rva + at + 8,
                            offset,
                        });
                    }
                }
            }
        }
        for tables in found.values_mut() {
            tables.sort_by_key(|t| t.offset);
        }
        Ok(found)
    }
}

/// The most negative offset-to-top a table of a group may have: a subobject is never a megabyte
/// into its object. What tells a table from a typeinfo's base list pointing at the same typeinfo.
const DEEPEST_SUBOBJECT: i64 = 0x10_0000;

impl Rtti for Itanium {
    fn name(&self, class: Class) -> &'static str {
        match class {
            Class::EventResponder => "22INextBotEventResponder",
            Class::ContextualQuery => "16IContextualQuery",
            Class::Component => "17INextBotComponent",
            Class::NextBot => "8INextBot",
            Class::Intention => "10IIntention",
            Class::LuaNextBotIntention => "N11CLuaNextBot20CLuaNextBotIntentionE",
            Class::Vision => "7IVision",
            Class::LuaNextBotVision => "17CLuaNextBotVision",
            Class::Body => "5IBody",
            Class::LuaNextBotBody => "15CLuaNextBotBody",
            Class::KnownEntity => "12CKnownEntity",
            Class::Action => "6ActionI11CLuaNextBotE",
            Class::LuaBehaviour => "13CLuaBehaviour",
            Class::Behavior => "8BehaviorI11CLuaNextBotE",
            Class::LuaNextBot => "11CLuaNextBot",
            Class::NextBotPlayer => "13NextBotPlayerI12CGMOD_PlayerE",
            Class::BaseEntity => "11CBaseEntity",
            Class::GlobalEntityList => "17CGlobalEntityList",
            Class::GmodPlayer => "12CGMOD_Player",
            Class::Locomotion => "11ILocomotion",
            Class::EngineTraceServer => "18CEngineTraceServer",
            Class::VEngineServer => "14CVEngineServer",
        }
    }

    fn classes(
        &self,
        image: &Image,
        wanted: &[Class],
    ) -> Result<HashMap<Class, Vec<Table>>, ImageError> {
        let names: Vec<&'static str> = wanted.iter().map(|c| self.name(*c)).collect();
        // each name wherever it ends a string, merged tails too, by its address
        let named: HashMap<u64, usize> = image
            .suffixes_of(&names)
            .into_iter()
            .map(|(which, rva)| (image.base.wrapping_add(rva as u64), which))
            .collect();
        // a typeinfo's name pointer follows its vptr: the typeinfo is the word before
        let mut typeinfos: Vec<Vec<usize>> = vec![Vec::new(); wanted.len()];
        for (at, word) in data_words(image) {
            if let (Some(which), Some(typeinfo)) = (named.get(&word), at.checked_sub(8)) {
                typeinfos[*which].push(typeinfo);
            }
        }
        let mut class_of: HashMap<u64, usize> = HashMap::new();
        for (which, found) in typeinfos.iter().enumerate() {
            match found.as_slice() {
                [] => {}
                [typeinfo] => {
                    class_of.insert(image.base.wrapping_add(*typeinfo as u64), which);
                }
                _ => return Err(ImageError::AmbiguousClass(names[which], found.len())),
            }
        }
        // a table of the group: its offset-to-top, the typeinfo, then code at its address point
        let mut found: HashMap<Class, Vec<Table>> = HashMap::new();
        for (at, word) in data_words(image) {
            let Some(which) = class_of.get(&word) else {
                continue;
            };
            let Some(top) = at.checked_sub(8).and_then(|t| image.word(t)) else {
                continue;
            };
            let top = top as i64;
            let first = image
                .word(at + 8)
                .map(|w| w.wrapping_sub(image.base) as usize);
            if top > 0 || top <= -DEEPEST_SUBOBJECT || !first.is_some_and(|f| image.is_code(f)) {
                continue;
            }
            found.entry(wanted[*which]).or_default().push(Table {
                rva: at + 8,
                offset: top.unsigned_abs() as usize,
            });
        }
        for tables in found.values_mut() {
            tables.sort_by_key(|table| table.offset);
        }
        Ok(found)
    }
}

/// Every 8-aligned word of the image's data, with its RVA.
fn data_words<'i>(image: &'i Image) -> impl Iterator<Item = (usize, u64)> + 'i {
    image.data().flat_map(|(segment, bytes)| {
        let skip = (8 - segment.rva % 8) % 8;
        (skip..bytes.len().saturating_sub(7))
            .step_by(8)
            .filter_map(move |at| Some((segment.rva + at, u64_at(bytes, at)?)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::elf;
    use crate::memory::elf::fixture::Elf;
    use crate::memory::image::Segment;
    use std::error::Error;

    const BASE: u64 = 0x1_8000_0000;
    const WIDGET: Class = Class::LuaBehaviour;

    // MSVC --------------------------------------------------------------------------------

    /// .text at 0x1000, .rdata at 0x2000 holding a class: its descriptor, a locator at 0x2100,
    /// and a vtable of two code slots at 0x2208.
    fn widget() -> Vec<u8> {
        let name = Msvc.name(WIDGET);
        let mut b = vec![0u8; 0x3000];
        b[0x2010..0x2010 + name.len()].copy_from_slice(name.as_bytes());
        let locator = [1u32, 0x40, 0, 0x2000, 0, 0x2100];
        for (i, v) in locator.iter().enumerate() {
            b[0x2100 + 4 * i..0x2100 + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (at, v) in [
            (0x2200, BASE + 0x2100),
            (0x2208, BASE + 0x1010),
            (0x2210, BASE + 0x1020),
        ] {
            b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    fn sections(bytes: &[u8]) -> Image<'_> {
        Image::new(
            BASE,
            vec![
                (
                    Segment {
                        rva: 0x1000,
                        size: 0x1000,
                        executable: true,
                        writable: false,
                    },
                    &bytes[0x1000..0x2000],
                ),
                (
                    Segment {
                        rva: 0x2000,
                        size: 0x1000,
                        executable: false,
                        writable: false,
                    },
                    &bytes[0x2000..0x3000],
                ),
            ],
        )
    }

    #[test]
    fn test_msvc_finds_a_class_by_its_name_with_its_vtable_and_slots() -> Result<(), ImageError> {
        let bytes = widget();
        let image = sections(&bytes);
        let tables = Msvc.vtables(&image, WIDGET)?;
        assert_eq!(
            tables,
            vec![Table {
                rva: 0x2208,
                offset: 0x40
            }]
        );
        assert_eq!(image.slots(0x2208), vec![0x1010, 0x1020]);
        Ok(())
    }

    #[test]
    fn test_msvc_classes_come_from_one_pass_and_a_missing_one_is_left_out() -> Result<(), ImageError>
    {
        let bytes = widget();
        let found = Msvc.classes(&sections(&bytes), &[WIDGET, Class::Action])?;
        assert_eq!(found.get(&WIDGET).map(Vec::len), Some(1));
        assert!(!found.contains_key(&Class::Action));
        Ok(())
    }

    #[test]
    fn test_msvc_refuses_a_class_it_does_not_hold_by_name() {
        let bytes = widget();
        assert_eq!(
            Msvc.vtables(&sections(&bytes), Class::Action),
            Err(ImageError::NoClass(".?AV?$Action@VCLuaNextBot@@@@"))
        );
    }

    #[test]
    fn test_msvc_wants_a_locator_naming_itself() {
        let mut bytes = widget();
        bytes[0x2114..0x2118].copy_from_slice(&0x9999u32.to_le_bytes());
        assert!(Msvc.vtables(&sections(&bytes), WIDGET).is_err());
    }

    // Itanium -----------------------------------------------------------------------------

    /// Where the fixture puts each thing (RVAs, base 0, as a file is read).
    const TEXT: u64 = 0x1000;
    const RODATA: u64 = 0x2000;
    const RELRO: u64 = 0x3000;
    /// The typeinfo of the widget (`__si`, deriving from the base below) and of its base.
    const TYPEINFO: u64 = RELRO;
    const BASE_TYPEINFO: u64 = RELRO + 0x40;
    /// The widget's group: its primary table at +0, a second at +0x18.
    const GROUP: u64 = RELRO + 0x80;

    /// A shared object with a class in it as GCC lays one out: its name in `.rodata` (its base's
    /// too, and a pointer type's name, `P13CLuaBehaviour`, whose tail is the widget's name the
    /// linker merged), a `__si` typeinfo in `.data.rel.ro` whose base pointer points at the base's
    /// typeinfo, and a two-table group. Every pointer is an R_X86_64_RELATIVE relocation over a
    /// zero, as lld writes them; the typeinfos' own vptrs are left zero, bound by symbol.
    fn itanium_widget() -> Vec<u8> {
        let name = Itanium.name(WIDGET);
        let mut rodata = vec![0u8; 0x100];
        let merged = format!("P{name}");
        rodata[0x10..0x10 + merged.len()].copy_from_slice(merged.as_bytes());
        let widget_name = RODATA + 0x11;
        rodata[0x40..0x46].copy_from_slice(b"5Base\0");
        let base_name = RODATA + 0x40;
        let mut relro = vec![0u8; 0x100];
        let mut relocations = Vec::new();
        let mut pointer = |at: u64, to: u64| relocations.push((at, to));
        // __si typeinfo: vptr (bound by symbol), name, base typeinfo
        pointer(TYPEINFO + 8, widget_name);
        pointer(TYPEINFO + 16, BASE_TYPEINFO);
        // the base's __class_type_info: vptr, name
        pointer(BASE_TYPEINFO + 8, base_name);
        // the group: offset-to-top 0, typeinfo, two slots; offset-to-top -0x18, typeinfo, one slot
        pointer(GROUP + 8, TYPEINFO);
        pointer(GROUP + 16, TEXT + 0x10);
        pointer(GROUP + 24, TEXT + 0x20);
        relro[(GROUP - RELRO) as usize + 32..][..8].copy_from_slice(&(-0x18i64).to_le_bytes());
        pointer(GROUP + 40, TYPEINFO);
        pointer(GROUP + 48, TEXT + 0x30);
        Elf::new()
            .section(".text", TEXT, vec![0xC3; 0x100], elf::fixture::CODE)
            .section(".rodata", RODATA, rodata, elf::fixture::READ)
            .section(".data.rel.ro", RELRO, relro, elf::fixture::WRITE)
            .relative(&relocations)
            .build()
    }

    #[test]
    fn test_itanium_classes_finds_a_group_by_its_typeinfo() -> Result<(), Box<dyn Error>> {
        let file = itanium_widget();
        let image = elf::parse_file(&file)?;
        let tables = Itanium.vtables(&image, WIDGET)?;
        assert_eq!(
            tables,
            vec![
                Table {
                    rva: (GROUP + 16) as usize,
                    offset: 0
                },
                Table {
                    rva: (GROUP + 48) as usize,
                    offset: 0x18
                }
            ]
        );
        assert_eq!(image.slots(tables[0].rva), vec![0x1010, 0x1020]);
        assert_eq!(image.slots(tables[1].rva), vec![0x1030]);
        Ok(())
    }

    /// The widget's `__si` typeinfo points at its base's typeinfo after its name pointer: a word
    /// equal to the base's typeinfo, as each of the base's vtables holds, but after a pointer (a
    /// large positive word), not an offset-to-top. The base has no vtable here: none is found.
    #[test]
    fn test_itanium_classes_skips_typeinfo_base_lists() -> Result<(), Box<dyn Error>> {
        let file = itanium_widget();
        let image = elf::parse_file(&file)?;
        let found = Itanium.classes(&image, &[WIDGET, Class::Action])?;
        assert_eq!(found.get(&WIDGET).map(Vec::len), Some(2));
        assert!(!found.contains_key(&Class::Action), "not in the binary");
        Ok(())
    }

    #[test]
    fn test_itanium_classes_refuses_a_name_two_typeinfos_point_at() -> Result<(), Box<dyn Error>> {
        let mut file = itanium_widget();
        // a second typeinfo-shaped pointer to the name, in data no relocation touches
        let image = elf::parse_file(&file)?;
        let name = image.suffixes(Itanium.name(WIDGET))[0] as u64;
        let at = elf::fixture::file_offset(&file, ".data.rel.ro").ok_or("no .data.rel.ro")? + 0xF0;
        file[at..at + 8].copy_from_slice(&name.to_le_bytes());
        let image = elf::parse_file(&file)?;
        assert_eq!(
            Itanium.vtables(&image, WIDGET),
            Err(ImageError::AmbiguousClass("13CLuaBehaviour", 2))
        );
        Ok(())
    }

    /// The names each compiler gives the classes, held to the layout records read from the
    /// binaries (`layout/win64.json`, `layout/linux64.json`, their `classes`' `rtti`).
    #[test]
    fn test_names_match_the_layout_records() -> Result<(), Box<dyn Error>> {
        use crate::memory::abi::record;
        for (file, rtti) in [
            ("win64.json", &Msvc as &dyn Rtti),
            ("linux64.json", &Itanium as &dyn Rtti),
        ] {
            let json = record::read(file)?;
            let classes = json.get("classes").ok_or("no classes")?;
            for (name, class) in record::RECORD_CLASSES {
                let recorded = classes
                    .get(name)
                    .and_then(|c| c.get("rtti"))
                    .and_then(record::Json::text)
                    .ok_or(format!("{file}: no {name}"))?;
                assert_eq!(rtti.name(class), recorded, "{file}: {name}");
            }
        }
        Ok(())
    }

    /// A plain class's Itanium name is its MSVC name's identifier after the identifier's length
    /// (the engine binary's classes are in no layout record to hold them to).
    #[test]
    fn test_itanium_names_of_plain_classes_count_their_identifier() {
        for class in Class::ALL {
            let msvc = Msvc.name(class);
            let Some(ident) = msvc
                .strip_prefix(".?AV")
                .and_then(|rest| rest.strip_suffix("@@"))
                .filter(|ident| !ident.contains(['@', '?', '$']))
            else {
                continue;
            };
            assert_eq!(
                Itanium.name(class),
                format!("{}{ident}", ident.len()),
                "{class:?}"
            );
        }
    }

    /// GMod's linux64 engine.so, when NEXTSOLDIER_ENGINE_SO names it: the interfaces' classes,
    /// one table each.
    #[test]
    fn test_engine_so_has_the_interfaces_classes() -> Result<(), Box<dyn Error>> {
        let Some(file) = crate::memory::image::engine_so() else {
            return Ok(());
        };
        let image = elf::parse_file(&file)?;
        for class in [Class::EngineTraceServer, Class::VEngineServer] {
            assert_eq!(Itanium.vtables(&image, class)?.len(), 1, "{class:?}");
        }
        Ok(())
    }

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: every class the layout
    /// record holds, found with as many tables, each with as many slots, as recorded. Where a
    /// table sits is the binary's to say, not the record's (an update that grows an object moves
    /// its subobjects, not its slots): each secondary table's offset is the one its thunks
    /// adjust `this` by. And CLuaBehaviour holds to the root's Itanium rule.
    #[test]
    fn test_server_so_has_the_classes_the_binding_needs() -> Result<(), Box<dyn Error>> {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        use crate::memory::abi::record;
        use crate::memory::x86;
        let image = elf::parse_file(&file)?;
        let wanted: Vec<Class> = record::RECORD_CLASSES.iter().map(|(_, c)| *c).collect();
        let found = Itanium.classes(&image, &wanted)?;
        let json = record::read("linux64.json")?;
        let classes = json.get("classes").ok_or("no classes")?;
        for (name, class) in record::RECORD_CLASSES {
            let recorded: Vec<i64> = classes
                .get(name)
                .and_then(|c| c.get("tables"))
                .ok_or(format!("the record has no {name}"))?
                .items()
                .iter()
                .map(|t| t.get("slots").and_then(record::Json::number).unwrap_or(-1))
                .collect();
            let tables = found.get(&class).ok_or(format!("{name} not found"))?;
            let read: Vec<i64> = tables
                .iter()
                .map(|t| image.slots(t.rva).len() as i64)
                .collect();
            assert_eq!(read, recorded, "{name}: slots per table");
        }
        // a secondary table's thunks move `this` back by the subobject's offset
        for (class, table) in [(Class::LuaNextBot, 1), (Class::NextBotPlayer, 2)] {
            let tables = found.get(&class).ok_or("not found")?;
            let thunk = *image.slots(tables[table].rva).first().ok_or("no slots")?;
            let code = image.code_upto(thunk, 64).ok_or("no code")?;
            assert_eq!(
                x86::thunk_adjustment(code, thunk),
                Some(tables[table].offset),
                "{class:?}'s table {table}"
            );
        }
        let action = found.get(&Class::Action).ok_or("no Action")?;
        let root = found.get(&Class::LuaBehaviour).ok_or("no CLuaBehaviour")?;
        crate::nb_intention::root::check_itanium(
            &image,
            &image.slots(action[0].rva),
            &image.slots(root[0].rva),
            root,
        )?;
        Ok(())
    }
}
