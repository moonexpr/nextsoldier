//! The server's datamaps: what each entity class declares of its fields for saving and
//! restoring (`BEGIN_DATADESC`), each field an entry naming it, with its type and its offset in
//! the class. A field the binding reads is read from here rather than compiled, since a GMod
//! update moves `CBaseEntity`'s fields (`docs/nextbot2-linux-plan.md` §5).
//!
//! A class's `datamap_t` is `{ dataDesc, dataNumFields, dataClassName, baseMap, ... }`, static data
//! holding only its name until the class's `DataMapInit` runs at static init and fills in its
//! entries, a function-local static array of `typedescription_t`, and their count:
//!
//! ```text
//! lea  rax, [rip + entries]            ; &dataDesc[1]: dataDesc[0] is the empty FIELD_VOID entry
//! mov  dword ptr [rip + map + 8], N    ; dataNumFields
//! mov  qword ptr [rip + map], rax      ; dataDesc
//! ```
//!
//! That code is read rather than the map's words, so the reader finds the same entries in the
//! server's file as in its running process. An entry is `{ fieldType i32 @0, fieldName @8,
//! fieldOffset i32 @16, ... }`, `ENTRY_SIZE` bytes as GCC lays GMod's linux64
//! `typedescription_t` out. Only the class's own entries are read: another class may name a field
//! alike (a struct's `m_fFlags` at 0).

use crate::memory::error::LayoutError;
use crate::memory::image::Image;

/// A `typedescription_t` in GMod's linux64 server.so (its member function pointer, `inputFunc`,
/// two words under the Itanium ABI).
pub const ENTRY_SIZE: usize = 0x68;
/// Where an entry holds its field's name, a `const char*`.
const NAME: usize = 8;
/// Where an entry holds its field's offset in the class, an `int`.
const OFFSET: usize = 16;

/// A field's `fieldtype_t`: the types of the fields the binding reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum FieldType {
    /// `FIELD_VOID`: the empty entry each class's entries begin with.
    Void = 0,
    /// `FIELD_VECTOR`.
    Vector = 3,
    /// `FIELD_INTEGER`.
    Integer = 5,
    /// `FIELD_CHARACTER`.
    Character = 8,
}

/// One class's datamap: where its entries are (an RVA) and how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Datamap {
    class: &'static str,
    entries: usize,
    count: usize,
}

impl Datamap {
    /// The datamap of `class` (its name as the server spells it, `CBaseEntity`), as its
    /// `DataMapInit` fills it in.
    pub fn of(image: &Image, class: &'static str) -> Result<Datamap, LayoutError> {
        let maps: Vec<usize> = image
            .strings(class)
            .into_iter()
            .flat_map(|name| image.pointers_to(name, false))
            .filter_map(|at| at.checked_sub(CLASS_NAME))
            .collect();
        if maps.is_empty() {
            return Err(LayoutError::NoDatamap(class.into()));
        }
        let mut filled: Vec<(usize, usize)> = Vec::new();
        for map in maps {
            for found in fills(image, map) {
                if !filled.contains(&found) {
                    filled.push(found);
                }
            }
        }
        let [(entries, count)] = filled[..] else {
            return Err(LayoutError::Unfilled(class.into()));
        };
        let map = Datamap {
            class,
            entries,
            count,
        };
        // dataDesc[0], before the entries, is BEGIN_DATADESC's empty one: no type, no name
        let empty = entries.checked_sub(ENTRY_SIZE);
        let begins = empty.is_some_and(|at| {
            image.word(at).map(|w| w as u32) == Some(FieldType::Void as u32)
                && image.word(at + NAME) == Some(0)
        });
        if !begins {
            return Err(LayoutError::NotEntries(class.into()));
        }
        Ok(map)
    }

    /// The offset of the class's own field `name`, which must be of type `kind`.
    pub fn field(&self, image: &Image, name: &str, kind: FieldType) -> Result<usize, LayoutError> {
        let wanted = [name.as_bytes(), b"\0"].concat();
        let named = (0..self.count)
            .map(|i| self.entries + i * ENTRY_SIZE)
            .filter(|&entry| {
                image
                    .word(entry + NAME)
                    .map(|word| word.wrapping_sub(image.base) as usize)
                    .and_then(|string| image.code(string, wanted.len()))
                    == Some(&wanted[..])
            });
        let mut offsets: Vec<i32> = Vec::new();
        for entry in named {
            let found = image.word(entry).map_or(-1, |w| w as u32 as i32);
            if found != kind as i32 {
                return Err(LayoutError::WrongType {
                    class: self.class.into(),
                    name: name.into(),
                    found,
                    wanted: kind as i32,
                });
            }
            let offset = image.word(entry + OFFSET).map_or(-1, |w| w as u32 as i32);
            if !offsets.contains(&offset) {
                offsets.push(offset);
            }
        }
        match offsets[..] {
            [offset] if offset >= 0 => Ok(offset as usize),
            [] => Err(LayoutError::NoField {
                class: self.class.into(),
                name: name.into(),
            }),
            _ => Err(LayoutError::Ambiguous {
                class: self.class.into(),
                name: name.into(),
                offsets,
            }),
        }
    }
}

/// Where a `datamap_t` holds its class's name: after `dataDesc` and `dataNumFields`.
const CLASS_NAME: usize = 16;
/// Where it holds its entries' count, `dataNumFields`.
const COUNT: usize = 8;
/// How far before the store of `dataDesc` its `lea`, and how far either side of it the store of
/// `dataNumFields`, may be.
const NEAR: usize = 0x40;

/// `mov qword ptr [rip + disp32], r64`: REX.W `89`, a store of a register.
const STORE: u8 = 0x89;
/// `lea r64, [rip + disp32]`: REX.W `8D`, a load of an address.
const LEA: u8 = 0x8D;

/// The RIP-relative `opcode` (REX.W, then ModRM mod 00 r/m 101: `STORE` or `LEA`) at `at` in
/// `code` (at `rva`): its register and the address it stores to or loads.
fn rip_relative(code: &[u8], at: usize, rva: usize, opcode: u8) -> Option<(u8, usize)> {
    let [rex, op, modrm, d0, d1, d2, d3] = *code.get(at..at + 7)? else {
        return None;
    };
    if rex & 0xFB != 0x48 || op != opcode || modrm & 0xC7 != 0x05 {
        return None;
    }
    let register = (rex & 4) << 1 | (modrm >> 3) & 7;
    let end = (rva + at + 7) as i64;
    Some((
        register,
        (end + i32::from_le_bytes([d0, d1, d2, d3]) as i64) as usize,
    ))
}

/// The `mov dword ptr [rip + disp32], imm32` (`C7 05`) at `at` in `code` (at `rva`): its target and
/// its immediate.
fn store_dword(code: &[u8], at: usize, rva: usize) -> Option<(usize, u32)> {
    let [0xC7, 0x05, d0, d1, d2, d3, i0, i1, i2, i3] = *code.get(at..at + 10)? else {
        return None;
    };
    let end = (rva + at + 10) as i64;
    Some((
        (end + i32::from_le_bytes([d0, d1, d2, d3]) as i64) as usize,
        u32::from_le_bytes([i0, i1, i2, i3]),
    ))
}

/// Each (entries, count) the code fills the `datamap_t` at `map` with: a store of a register into
/// its `dataDesc` that a `lea` of the same register shortly before loaded, and a store of an
/// immediate into its `dataNumFields` near it.
fn fills(image: &Image, map: usize) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (segment, code) in image.all().filter(|(s, _)| s.executable) {
        let rva = segment.rva;
        for at in 0..code.len() {
            let Some((register, target)) = rip_relative(code, at, rva, STORE) else {
                continue;
            };
            if target != map {
                continue;
            }
            let loaded = (at.saturating_sub(NEAR)..at).rev().find_map(|from| {
                rip_relative(code, from, rva, LEA).filter(|(r, _)| *r == register)
            });
            let counted = (at.saturating_sub(NEAR)..(at + NEAR).min(code.len()))
                .find_map(|from| store_dword(code, from, rva).filter(|(t, _)| *t == map + COUNT));
            if let (Some((_, entries)), Some((_, count))) = (loaded, counted) {
                found.push((entries, count as usize));
            }
        }
    }
    found
}

/// The offset of `class`'s field `name`, of type `kind`, as the class's datamap gives it.
pub fn field(
    image: &Image,
    class: &'static str,
    name: &str,
    kind: FieldType,
) -> Result<usize, LayoutError> {
    Datamap::of(image, class)?.field(image, name, kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::image::Segment;
    use std::error::Error;

    const BASE: u64 = 0x10_0000;
    const CODE: usize = 0x1000;
    const DATA: usize = 0x4000;
    /// Where the fixture's datamap_t is, in its data.
    const MAP: usize = DATA;
    /// Where its strings are, in its data.
    const STRINGS: usize = DATA + 0x40;
    /// Where its entries' array is (dataDesc[0], the empty entry).
    const ARRAY: usize = DATA + 0x100;
    /// Another class's entries, naming a field alike.
    const OTHER: usize = DATA + 0x400;

    /// The string `text` stands at `STRINGS + at`.
    const STRING_AT: [(&str, usize); 4] = [
        ("CWidget", 0),
        ("m_iTeamNum", 0x10),
        ("m_fFlags", 0x20),
        ("m_lifeState", 0x30),
    ];

    fn string(text: &str) -> usize {
        STRING_AT
            .iter()
            .find(|(t, _)| *t == text)
            .map_or(0, |(_, at)| STRINGS + at)
    }

    fn put(data: &mut [u8], rva: usize, bytes: &[u8]) {
        let at = rva - DATA;
        data[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn pointer(rva: usize) -> [u8; 8] {
        (BASE + rva as u64).to_le_bytes()
    }

    /// An entry at `rva`: its type, its name's string, its offset.
    fn entry(data: &mut [u8], rva: usize, kind: i32, name: &str, offset: i32) {
        put(data, rva, &kind.to_le_bytes());
        if !name.is_empty() {
            put(data, rva + NAME, &pointer(string(name)));
        }
        put(data, rva + OFFSET, &offset.to_le_bytes());
    }

    /// CWidget's datamap and entries (`m_iTeamNum` an integer at 0x2D4, `m_lifeState` a
    /// character at 0x198, `m_fFlags` an integer at 0x1C4), another class's `m_fFlags` at 0.
    fn data() -> Vec<u8> {
        let mut data = vec![0u8; 0x800];
        put(&mut data, MAP + 16, &pointer(string("CWidget")));
        for (text, at) in STRING_AT {
            put(&mut data, STRINGS + at, text.as_bytes());
        }
        let first = ARRAY + ENTRY_SIZE;
        entry(
            &mut data,
            first,
            FieldType::Integer as i32,
            "m_iTeamNum",
            0x2D4,
        );
        entry(&mut data, first + ENTRY_SIZE, 8, "m_lifeState", 0x198);
        entry(&mut data, first + 2 * ENTRY_SIZE, 5, "m_fFlags", 0x1C4);
        entry(&mut data, OTHER + ENTRY_SIZE, 5, "m_fFlags", 0);
        data
    }

    /// CWidget's DataMapInit: `lea rax, [rip + entries]; mov dword [rip + map + 8], count;
    /// mov [rip + map], rax; ret`, at CODE.
    fn code(count: u32) -> Vec<u8> {
        let rip = |at: usize, len: usize, target: usize| {
            ((target as i64 - (CODE + at + len) as i64) as i32).to_le_bytes()
        };
        let mut code = vec![0x48, 0x8D, 0x05];
        code.extend(rip(0, 7, ARRAY + ENTRY_SIZE));
        code.extend([0xC7, 0x05]);
        code.extend(rip(7, 10, MAP + 8));
        code.extend(count.to_le_bytes());
        code.extend([0x48, 0x89, 0x05]);
        code.extend(rip(17, 7, MAP));
        code.push(0xC3);
        code.resize(0x40, 0xCC);
        code
    }

    fn image<'a>(code: &'a [u8], data: &'a [u8]) -> Image<'a> {
        Image::new(
            BASE,
            vec![
                (
                    Segment {
                        rva: CODE,
                        size: code.len(),
                        executable: true,
                        writable: false,
                    },
                    code,
                ),
                (
                    Segment {
                        rva: DATA,
                        size: data.len(),
                        executable: false,
                        writable: true,
                    },
                    data,
                ),
            ],
        )
    }

    #[test]
    fn test_field_reads_the_class_entry_of_its_name() -> Result<(), Box<dyn Error>> {
        let (code, data) = (code(3), data());
        let image = image(&code, &data);
        let map = Datamap::of(&image, "CWidget")?;
        assert_eq!(map.field(&image, "m_iTeamNum", FieldType::Integer)?, 0x2D4);
        assert_eq!(
            map.field(&image, "m_lifeState", FieldType::Character)?,
            0x198
        );
        Ok(())
    }

    /// Another class's entry of the same name (at 0) is not the class's.
    #[test]
    fn test_field_reads_only_the_classs_own_entries() -> Result<(), Box<dyn Error>> {
        let (code, data) = (code(3), data());
        let image = image(&code, &data);
        assert_eq!(
            field(&image, "CWidget", "m_fFlags", FieldType::Integer)?,
            0x1C4
        );
        Ok(())
    }

    #[test]
    fn test_field_refuses_an_entry_of_another_type() -> Result<(), Box<dyn Error>> {
        let (code, data) = (code(3), data());
        let image = image(&code, &data);
        let why = field(&image, "CWidget", "m_lifeState", FieldType::Integer);
        assert_eq!(
            why,
            Err(LayoutError::WrongType {
                class: "CWidget".into(),
                name: "m_lifeState".into(),
                found: 8,
                wanted: 5
            })
        );
        Ok(())
    }

    /// An entry past the count the class's DataMapInit sets is not its.
    #[test]
    fn test_field_refuses_a_name_past_the_count() {
        let (code, data) = (code(2), data());
        let image = image(&code, &data);
        assert_eq!(
            field(&image, "CWidget", "m_fFlags", FieldType::Integer),
            Err(LayoutError::NoField {
                class: "CWidget".into(),
                name: "m_fFlags".into()
            })
        );
    }

    #[test]
    fn test_field_refuses_two_entries_at_different_offsets() {
        let code = code(4);
        let mut data = data();
        entry(&mut data, ARRAY + 4 * ENTRY_SIZE, 5, "m_fFlags", 0x1C8);
        let image = image(&code, &data);
        assert_eq!(
            field(&image, "CWidget", "m_fFlags", FieldType::Integer),
            Err(LayoutError::Ambiguous {
                class: "CWidget".into(),
                name: "m_fFlags".into(),
                offsets: vec![0x1C4, 0x1C8]
            })
        );
    }

    #[test]
    fn test_of_refuses_a_class_no_datamap_names() {
        let (code, data) = (code(3), data());
        let image = image(&code, &data);
        assert_eq!(
            Datamap::of(&image, "CGadget"),
            Err(LayoutError::NoDatamap("CGadget".into()))
        );
    }

    #[test]
    fn test_of_refuses_a_datamap_no_code_fills() {
        let code = vec![0xC3; 0x40];
        let data = data();
        let image = image(&code, &data);
        assert_eq!(
            Datamap::of(&image, "CWidget"),
            Err(LayoutError::Unfilled("CWidget".into()))
        );
    }

    /// Entries that do not begin with the empty FIELD_VOID one are not read.
    #[test]
    fn test_of_refuses_entries_not_after_an_empty_one() {
        let code = code(3);
        let mut data = data();
        entry(&mut data, ARRAY, 5, "m_fFlags", 0);
        let image = image(&code, &data);
        assert_eq!(
            Datamap::of(&image, "CWidget"),
            Err(LayoutError::NotEntries("CWidget".into()))
        );
    }

    /// The five fields of CBaseEntity the binding reads, in the linux64 server.so
    /// `NEXTSOLDIER_SERVER_SO` names: as `docs/nextbot2-linux-plan.md` §0 read them (each win64's
    /// plus 0x30).
    #[test]
    fn test_field_reads_cbaseentitys_fields_in_the_servers_binary() -> Result<(), Box<dyn Error>> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&bytes)?;
        let map = Datamap::of(&image, "CBaseEntity")?;
        let read = [
            ("m_iTeamNum", FieldType::Integer, 0x2D4),
            ("m_lifeState", FieldType::Character, 0x198),
            ("m_fFlags", FieldType::Integer, 0x1C4),
            ("m_iEFlags", FieldType::Integer, 0x1C0),
            ("m_vecAbsVelocity", FieldType::Vector, 0x304),
        ];
        for (name, kind, wanted) in read {
            assert_eq!(map.field(&image, name, kind)?, wanted, "{name}");
        }
        Ok(())
    }
}
