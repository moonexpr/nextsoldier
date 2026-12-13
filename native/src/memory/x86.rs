//! The x86-64 instructions the binding looks for in the engine's binary, built from the field
//! offsets and slots they read, so a pattern names its offset rather than carrying a copy of it.
//!
//! Every one reads `this` where the engine's compiler passes it (`THIS`: `rcx` under MSVC,
//! `rdi` under GCC), and a function that is nothing but such instructions is recognised as its
//! compiler writes one (`is_only`). An instruction here is its
//! opcode, then ModRM (which register, and how the memory operand is addressed), then the
//! displacement (one byte when the field is below `0x80`, else four, little-endian), then any
//! immediate:
//!
//! ```text
//! 48       8B      41          28      C3
//! REX.W    MOV     ModRM       disp8   ret        mov rax, [rcx+0x28]; ret
//!          r, r/m  01 000 001
//!                  mod reg rm: [rcx+disp8], rax
//! ```

/// `ret`.
const RET: u8 = 0xC3;
/// REX with W set: a 64-bit operand.
const REX_W: u8 = 0x48;
/// `8B /r`: `mov r, r/m`.
const MOV_LOAD: u8 = 0x8B;
/// `8D /r`: `lea r, m`.
const LEA: u8 = 0x8D;
/// `F3 0F 10 /r`: `movss xmm, m32`.
const MOVSS_LOAD: [u8; 3] = [0xF3, 0x0F, 0x10];
/// `F3 0F 11 /r`: `movss m32, xmm`.
const MOVSS_STORE: [u8; 3] = [0xF3, 0x0F, 0x11];
/// `81 /n id`: an ALU operation on a dword with a 32-bit immediate.
const ALU_IMM32: u8 = 0x81;
/// `83 /n ib`: the same with an 8-bit immediate, sign-extended to 32 bits by the CPU.
const ALU_IMM8: u8 = 0x83;
/// `80 /n ib`: an ALU operation on a byte.
const ALU_BYTE: u8 = 0x80;
/// The ALU operations, in ModRM's reg field: `or` `/1`, `and` `/4`, `cmp` `/7`.
const OR: u8 = 1;
const AND: u8 = 4;
const CMP: u8 = 7;
/// `0F 94 /0`: `sete r/m8`.
const SETE: [u8; 2] = [0x0F, 0x94];
/// `FF /4`: `jmp r/m64`.
const JMP_INDIRECT: (u8, u8) = (0xFF, 4);

/// The registers by number, as ModRM names them (`rax`/`eax`/`al` and `xmm0` alike are 0).
const RAX: u8 = 0;
/// `this`, in the engine's calling convention: MSVC's `rcx`.
#[cfg(not(engine = "linux64"))]
const THIS: u8 = 1;
/// `this`, in the engine's calling convention: SysV's `rdi`.
#[cfg(engine = "linux64")]
const THIS: u8 = 7;
/// `xmm0`, where a float is returned.
pub const XMM0: u8 = 0;
/// Where a method's first argument is passed when it is a float: MSVC counts `this` (`xmm1`).
#[cfg(not(engine = "linux64"))]
pub const FIRST_FLOAT: u8 = 1;
/// Where a method's first argument is passed when it is a float: SysV counts floats alone.
#[cfg(engine = "linux64")]
pub const FIRST_FLOAT: u8 = 0;
/// Where a method's second argument is passed when both are floats.
pub const SECOND_FLOAT: u8 = FIRST_FLOAT + 1;

/// ModRM's mod field: `[reg]`, `[reg+disp8]`, `[reg+disp32]`, a register itself.
const INDIRECT: u8 = 0b00;
const DISP8: u8 = 0b01;
const DISP32: u8 = 0b10;
const DIRECT: u8 = 0b11;

/// ModRM: `mode`, then `reg` (a register, or the operation of a group opcode), then `rm`.
const fn modrm(mode: u8, reg: u8, rm: u8) -> u8 {
    mode << 6 | reg << 3 | rm
}

/// ModRM and displacement of `[this + field]` with `reg`: one byte of displacement when the
/// field is below `0x80` (the CPU sign-extends it), else four, as both compilers choose.
fn at_field(reg: u8, field: usize) -> Vec<u8> {
    if field < 0x80 {
        vec![modrm(DISP8, reg, THIS), field as u8]
    } else {
        let mut bytes = vec![modrm(DISP32, reg, THIS)];
        bytes.extend((field as u32).to_le_bytes());
        bytes
    }
}

fn with(prefix: &[u8], operand: Vec<u8>, suffix: &[u8]) -> Vec<u8> {
    [prefix, &operand, suffix].concat()
}

/// `mov rax, [this+field]`: a pointer field read.
pub fn load_qword(field: usize) -> Vec<u8> {
    with(&[REX_W, MOV_LOAD], at_field(RAX, field), &[])
}

/// `lea rax, [this+field]`: a field's address.
pub fn address_of(field: usize) -> Vec<u8> {
    with(&[REX_W, LEA], at_field(RAX, field), &[])
}

/// `mov eax, [this+field]`: a dword field read.
pub fn load_dword(field: usize) -> Vec<u8> {
    with(&[MOV_LOAD], at_field(RAX, field), &[])
}

/// `movss xmm0, [this+field]`: a float field read.
pub fn load_float(field: usize) -> Vec<u8> {
    with(&MOVSS_LOAD, at_field(XMM0, field), &[])
}

/// `movss [this+field], xmm`: a float argument kept in a field.
pub fn store_float(field: usize, xmm: u8) -> Vec<u8> {
    with(&MOVSS_STORE, at_field(xmm, field), &[])
}

/// `cmp byte ptr [this+field], 0` then `sete al`: whether a byte field is zero.
pub fn byte_is_zero(field: usize) -> [Vec<u8>; 2] {
    let [sete, sete_op] = SETE;
    [
        with(&[ALU_BYTE], at_field(CMP, field), &[0x00]),
        vec![sete, sete_op, modrm(DIRECT, 0, RAX)],
    ]
}

/// `mov al, 1`, as MSVC answers true; `mov eax, 1`, as GCC does.
#[cfg(not(engine = "linux64"))]
pub const TRUE: &[u8] = &[0xB0, 0x01];
/// `mov al, 1`, as MSVC answers true; `mov eax, 1`, as GCC does.
#[cfg(engine = "linux64")]
pub const TRUE: &[u8] = &[0xB8, 0x01, 0x00, 0x00, 0x00];

/// How much of a function `is_only` reads at most: the longest of these functions, with GCC's
/// frame around it.
pub const ONLY_SPAN: usize = 24;

/// Whether the function `code` begins is nothing but `instructions`, in order, and a return,
/// as the engine's compiler writes such a function. MSVC writes exactly that. GMod's GCC keeps
/// the frame pointer and schedules around it (`push rbp; lea rax, [rdi+0x42c]; mov rbp, rsp;
/// pop rbp; ret`), so there the frame's three instructions may stand anywhere between.
pub fn is_only(code: &[u8], instructions: &[&[u8]]) -> bool {
    const FRAME: [&[u8]; 3] = [&[0x55], &[0x48, 0x89, 0xE5], &[0x5D]];
    let frame: &[&[u8]] = if cfg!(engine = "linux64") {
        &FRAME
    } else {
        &[]
    };
    let (mut rest, mut wanted) = (code, instructions);
    loop {
        if let Some(part) = frame.iter().find(|part| rest.starts_with(part)) {
            rest = &rest[part.len()..];
        } else if let Some((first, more)) = wanted.split_first().filter(|w| rest.starts_with(w.0)) {
            rest = &rest[first.len()..];
            wanted = more;
        } else {
            return wanted.is_empty() && rest.first() == Some(&RET);
        }
    }
}

/// `op dword ptr [this+field], imm`, as the compilers encode it: the short `83` form whenever
/// the immediate survives sign-extension from a byte (as i32, within -128..=127), else `81`.
/// For a mask of all ones but one bit, that is a mask of `0xFFFF_FF80` or more.
fn alu_dword(op: u8, field: usize, imm: u32) -> Vec<u8> {
    match i8::try_from(imm as i32) {
        Ok(byte) => with(&[ALU_IMM8], at_field(op, field), &[byte as u8]),
        Err(_) => with(&[ALU_IMM32], at_field(op, field), &imm.to_le_bytes()),
    }
}

/// `or dword ptr [this+field], bits`.
pub fn or_dword(field: usize, bits: u32) -> Vec<u8> {
    alu_dword(OR, field, bits)
}

/// `and dword ptr [this+field], mask`.
pub fn and_dword(field: usize, mask: u32) -> Vec<u8> {
    alu_dword(AND, field, mask)
}

/// `mov rax, [this]; jmp qword ptr [rax+slot*8]`: a call passed on, as a tail call, to another
/// slot of the object's own vtable.
pub fn jump_through_vtable(slot: usize) -> Vec<u8> {
    let (jmp, jmp_op) = JMP_INDIRECT;
    let displacement = slot * 8;
    let target = if displacement < 0x80 {
        vec![modrm(DISP8, jmp_op, RAX), displacement as u8]
    } else {
        let mut bytes = vec![modrm(DISP32, jmp_op, RAX)];
        bytes.extend((displacement as u32).to_le_bytes());
        bytes
    };
    with(
        &[REX_W, MOV_LOAD, modrm(INDIRECT, RAX, THIS), REX_W, jmp],
        target,
        &[],
    )
}

#[cfg(test)]
mod tests {

    // Each builder against the bytes MSVC wrote in GMod's server.dll (2026.04.29).
    #[cfg(not(engine = "linux64"))]
    mod msvc {
        use super::super::*;

        #[test]
        fn test_load_qword_is_mov_rax() {
            assert_eq!(load_qword(0x28), [0x48, 0x8B, 0x41, 0x28]);
            assert_eq!(load_qword(0x10), [0x48, 0x8B, 0x41, 0x10]);
        }

        #[test]
        fn test_address_of_is_lea_rax() {
            assert_eq!(address_of(0x0C), [0x48, 0x8D, 0x41, 0x0C]);
        }

        #[test]
        fn test_load_dword_is_mov_eax_disp32() {
            assert_eq!(load_dword(0x2A4), [0x8B, 0x81, 0xA4, 0x02, 0x00, 0x00]);
        }

        #[test]
        fn test_load_float_and_store_float_are_movss() {
            assert_eq!(
                load_float(0x260),
                [0xF3, 0x0F, 0x10, 0x81, 0x60, 0x02, 0x00, 0x00]
            );
            assert_eq!(
                store_float(0x260, FIRST_FLOAT),
                [0xF3, 0x0F, 0x11, 0x89, 0x60, 0x02, 0x00, 0x00]
            );
            assert_eq!(
                store_float(0x74, FIRST_FLOAT),
                [0xF3, 0x0F, 0x11, 0x49, 0x74]
            );
            assert_eq!(
                store_float(0x78, SECOND_FLOAT),
                [0xF3, 0x0F, 0x11, 0x51, 0x78]
            );
        }

        #[test]
        fn test_byte_is_zero_is_cmp_then_sete() {
            assert_eq!(
                byte_is_zero(0x168).concat(),
                [0x80, 0xB9, 0x68, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0]
            );
        }

        #[test]
        fn test_or_and_and_take_the_short_form_while_the_immediate_sign_extends() {
            assert_eq!(or_dword(0x08, 0x1), [0x83, 0x49, 0x08, 0x01]);
            assert_eq!(or_dword(0x08, 0x7F), [0x83, 0x49, 0x08, 0x7F]);
            assert_eq!(
                or_dword(0x08, 0x80),
                [0x81, 0x49, 0x08, 0x80, 0x00, 0x00, 0x00]
            );
            assert_eq!(and_dword(0x08, !0x1), [0x83, 0x61, 0x08, 0xFE]);
            assert_eq!(and_dword(0x08, 0xFFFF_FF80), [0x83, 0x61, 0x08, 0x80]);
            assert_eq!(
                and_dword(0x08, !0x800),
                [0x81, 0x61, 0x08, 0xFF, 0xF7, 0xFF, 0xFF]
            );
        }

        #[test]
        fn test_jump_through_vtable_reads_this_then_jumps_to_the_slot() {
            assert_eq!(
                jump_through_vtable(4),
                [0x48, 0x8B, 0x01, 0x48, 0xFF, 0x60, 0x20]
            );
        }

        #[test]
        fn test_is_only_takes_the_instructions_then_a_return_and_nothing_else() {
            let getter = [0x48, 0x8B, 0x41, 0x28, 0xC3];
            assert!(is_only(&getter, &[&load_qword(0x28)]));
            assert!(!is_only(&getter, &[&load_qword(0x10)]), "another field");
            assert!(!is_only(&getter[..4], &[&load_qword(0x28)]), "cut short");
            let framed = [0x55, 0x48, 0x8B, 0x41, 0x28, 0x5D, 0xC3];
            assert!(
                !is_only(&framed, &[&load_qword(0x28)]),
                "MSVC keeps no frame"
            );
        }
    }

    // Each against the bytes GCC wrote in GMod's linux64 server.so (build 27328237).
    #[cfg(engine = "linux64")]
    mod gcc {
        use super::super::*;

        #[test]
        fn test_builders_read_this_in_rdi() {
            assert_eq!(load_qword(0x28), [0x48, 0x8B, 0x47, 0x28]);
            assert_eq!(
                address_of(0x42C),
                [0x48, 0x8D, 0x87, 0x2C, 0x04, 0x00, 0x00]
            );
            assert_eq!(load_dword(0x2D4), [0x8B, 0x87, 0xD4, 0x02, 0x00, 0x00]);
            assert_eq!(
                byte_is_zero(0x198).concat(),
                [0x80, 0xBF, 0x98, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0]
            );
        }

        #[test]
        fn test_is_only_reads_through_the_frame_gcc_keeps() {
            // CLuaNextBotIntention::FirstContainedResponder
            let first = [0x55, 0x48, 0x89, 0xE5, 0x48, 0x8B, 0x47, 0x28, 0x5D, 0xC3];
            assert!(is_only(&first, &[&load_qword(0x28)]));
            assert!(!is_only(&first, &[&load_qword(0x10)]), "another field");
            // CBaseEntity::GetRefEHandle: the frame scheduled around the instruction
            let handle = [
                0x55, 0x48, 0x8D, 0x87, 0x2C, 0x04, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0xC3,
            ];
            assert!(is_only(&handle, &[&address_of(0x42C)]));
            // CBaseEntity::IsAlive: push; cmp; mov rbp, rsp; pop; sete; ret
            let alive = [
                0x55, 0x80, 0xBF, 0x98, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0x0F, 0x94,
                0xC0, 0xC3,
            ];
            let [cmp, sete] = byte_is_zero(0x198);
            assert!(is_only(&alive, &[&cmp, &sete]));
            assert!(!is_only(&alive[..15], &[&cmp, &sete]), "cut short");
            assert!(!is_only(&alive, &[&cmp]), "more than was asked");
            // CGMOD_Player::IsPlayer
            let player = [
                0x55, 0xB8, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0xC3,
            ];
            assert!(is_only(&player, &[TRUE]));
        }
    }
}
