//! The x86-64 instructions the binding looks for in the server, built from the field offsets and
//! slots they read, so a pattern names its offset rather than carrying a copy of it; and the
//! readers of code that stand on instruction boundaries (`matches`, `decode`, `same_code`).
//!
//! Every builder takes the ABI (`Abi`) whose code it matches: `this` is in `rcx` under MSVC's
//! x64 calling convention and in `rdi` under System V's (GCC's, Itanium's C++ ABI). GCC keeps
//! frame pointers in GMod's server.so, so its bodies may be wrapped in, and interleaved with,
//! `push rbp; mov rbp, rsp; ... pop rbp`: `matches` skips those, MSVC's patterns compare exactly.
//! An instruction here is its opcode, then ModRM (which register, and how the memory operand is addressed), then the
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

use crate::memory::abi::Abi;

/// The registers by number, as ModRM names them (`rax`/`eax`/`al` and `xmm0` alike are 0).
const RAX: u8 = 0;
const RCX: u8 = 1;
const RDI: u8 = 7;

/// The register `this` is passed in under `abi`.
pub const fn this_register(abi: Abi) -> u8 {
    match abi {
        Abi::Msvc => RCX,
        Abi::Itanium => RDI,
    }
}

/// The `xmm` register a member function's float argument arrives in: the `position`th argument
/// after `this` (from 1), with `floats_before` float arguments before it. MSVC counts every
/// argument's position (`this` is the first); System V counts only the floats.
pub const fn float_argument(abi: Abi, position: usize, floats_before: usize) -> u8 {
    match abi {
        Abi::Msvc => position as u8,
        Abi::Itanium => floats_before as u8,
    }
}
/// `xmm0`, where a float is returned.
pub const XMM0: u8 = 0;
/// `xmm1`, the second argument when it is a float.
pub const XMM1: u8 = 1;
/// `xmm2`, the third argument when it is a float.
pub const XMM2: u8 = 2;

/// ModRM's mod field: `[reg]`, `[reg+disp8]`, `[reg+disp32]`, a register itself.
const INDIRECT: u8 = 0b00;
const DISP8: u8 = 0b01;
const DISP32: u8 = 0b10;
const DIRECT: u8 = 0b11;

/// ModRM: `mode`, then `reg` (a register, or the operation of a group opcode), then `rm`.
const fn modrm(mode: u8, reg: u8, rm: u8) -> u8 {
    mode << 6 | reg << 3 | rm
}

/// A field below `0x80`, as the one byte the CPU sign-extends.
const fn disp8(field: usize) -> u8 {
    assert!(field < 0x80, "a disp8 field is below 0x80");
    field as u8
}

/// A field as four little-endian bytes.
const fn disp32(field: usize) -> [u8; 4] {
    (field as u32).to_le_bytes()
}

/// `mov rax, [this+field]; ret`: a getter returning a pointer field below `0x80`.
pub const fn returns_qword_at(abi: Abi, field: usize) -> [u8; 5] {
    [
        REX_W,
        MOV_LOAD,
        modrm(DISP8, RAX, this_register(abi)),
        disp8(field),
        RET,
    ]
}

/// `lea rax, [this+field]; ret`: a getter returning the address of a field below `0x80`.
pub const fn returns_address_of(abi: Abi, field: usize) -> [u8; 5] {
    [
        REX_W,
        LEA,
        modrm(DISP8, RAX, this_register(abi)),
        disp8(field),
        RET,
    ]
}

/// `mov eax, [this+field]; ret`: a getter returning a dword field.
pub const fn returns_dword_at(abi: Abi, field: usize) -> [u8; 7] {
    let d = disp32(field);
    [
        MOV_LOAD,
        modrm(DISP32, RAX, this_register(abi)),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss xmm0, [this+field]; ret`: a getter returning a float field.
pub const fn returns_float_at(abi: Abi, field: usize) -> [u8; 9] {
    let [a, b, c] = MOVSS_LOAD;
    let d = disp32(field);
    [
        a,
        b,
        c,
        modrm(DISP32, XMM0, this_register(abi)),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss [this+field], xmm; ret`: a setter storing its float argument in `xmm`.
pub const fn stores_float_at(abi: Abi, field: usize, xmm: u8) -> [u8; 9] {
    let [a, b, c] = MOVSS_STORE;
    let d = disp32(field);
    [
        a,
        b,
        c,
        modrm(DISP32, xmm, this_register(abi)),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss [this+field], xmm`: a float argument kept in a field below `0x80`.
pub const fn store_float(abi: Abi, field: usize, xmm: u8) -> [u8; 5] {
    let [a, b, c] = MOVSS_STORE;
    [a, b, c, modrm(DISP8, xmm, this_register(abi)), disp8(field)]
}

/// `cmp byte ptr [this+field], 0; sete al; ret`: whether a byte field is zero.
pub const fn returns_byte_is_zero(abi: Abi, field: usize) -> [u8; 11] {
    let d = disp32(field);
    let [sete, sete_op] = SETE;
    [
        ALU_BYTE,
        modrm(DISP32, CMP, this_register(abi)),
        d[0],
        d[1],
        d[2],
        d[3],
        0x00,
        sete,
        sete_op,
        modrm(DIRECT, 0, RAX),
        RET,
    ]
}

/// `op dword ptr [this+field], imm`, as MSVC and GCC encode it: the short `83` form whenever the
/// immediate survives sign-extension from a byte (as i32, within -128..=127), else `81`. For a
/// mask of all ones but one bit, that is a mask of `0xFFFF_FF80` or more. The field is a disp8
/// below `0x80`, else a disp32.
fn alu_dword(abi: Abi, op: u8, field: usize, imm: u32) -> Vec<u8> {
    let target = if field < 0x80 {
        vec![modrm(DISP8, op, this_register(abi)), disp8(field)]
    } else {
        [&[modrm(DISP32, op, this_register(abi))][..], &disp32(field)].concat()
    };
    match i8::try_from(imm as i32) {
        Ok(byte) => [&[ALU_IMM8][..], &target, &[byte as u8]].concat(),
        Err(_) => [&[ALU_IMM32][..], &target, &imm.to_le_bytes()].concat(),
    }
}

/// `or dword ptr [this+field], bits`.
pub fn or_dword(abi: Abi, field: usize, bits: u32) -> Vec<u8> {
    alu_dword(abi, OR, field, bits)
}

/// `and dword ptr [this+field], mask`.
pub fn and_dword(abi: Abi, field: usize, mask: u32) -> Vec<u8> {
    alu_dword(abi, AND, field, mask)
}

/// `lea this, [this+field]`: `this` moved onto a member, with a disp32.
pub const fn lea_this(abi: Abi, field: usize) -> [u8; 7] {
    let d = disp32(field);
    let this = this_register(abi);
    [
        REX_W,
        LEA,
        modrm(DISP32, this, this),
        d[0],
        d[1],
        d[2],
        d[3],
    ]
}

/// `mov rax, [this]; jmp qword ptr [rax+slot*8]`: a call passed on, as a tail call, to another
/// slot of the object's own vtable.
pub const fn jump_through_vtable(abi: Abi, slot: usize) -> [u8; 7] {
    let (jmp, jmp_op) = JMP_INDIRECT;
    [
        REX_W,
        MOV_LOAD,
        modrm(INDIRECT, RAX, this_register(abi)),
        REX_W,
        jmp,
        modrm(DISP8, jmp_op, RAX),
        disp8(slot * 8),
    ]
}

/// The frame GCC keeps around (and within) a body: `push rbp`, `mov rbp, rsp`, `pop rbp`,
/// `leave`. No instruction a pattern expects begins with these bytes.
const GCC_FRAME: [&[u8]; 4] = [&[0x55], &[0x48, 0x89, 0xE5], &[0x5D], &[0xC9]];

/// Whether the body `code` is the instructions `expected`, in order, from its first byte, with
/// GCC's frame instructions allowed between them at instruction boundaries; what follows the
/// last is not read.
pub fn matches(code: &[u8], expected: &[&[u8]]) -> bool {
    let mut at = 0;
    let mut wanted = expected.iter();
    let mut next = wanted.next();
    while let Some(instruction) = next {
        let rest = &code[at..];
        if rest.starts_with(instruction) {
            at += instruction.len();
            next = wanted.next();
        } else if let Some(frame) = GCC_FRAME.iter().find(|f| rest.starts_with(f)) {
            at += frame.len();
        } else {
            return false;
        }
    }
    true
}

/// Whether `code` is `expected` as code built for `abi`: exactly (MSVC's bodies have no frame),
/// or instruction by instruction around GCC's frame (`matches`).
pub fn matches_for(abi: Abi, code: &[u8], expected: &[&[u8]]) -> bool {
    match abi {
        Abi::Msvc => code.starts_with(&expected.concat()),
        Abi::Itanium => matches(code, expected),
    }
}

/// What an instruction does to the flow of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Goes on to the next.
    Next,
    /// A call, which returns to the next.
    Call,
    /// A conditional jump.
    Branch,
    /// An unconditional jump: the body goes no further here.
    Jump,
    /// A return.
    Return,
}

/// One instruction of a body, decoded as far as comparing bodies needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction {
    /// Where it is (an RVA).
    pub rva: usize,
    /// Its bytes, with any RIP-relative displacement and relative branch target zeroed: what two
    /// copies of one body at different addresses share.
    pub masked: Vec<u8>,
    /// Where its RIP-relative operand or relative branch lands (an RVA), if it has one.
    pub target: Option<usize>,
    /// What it does to the flow.
    pub flow: Flow,
}

impl Instruction {
    /// Whether it is one of GCC's frame instructions.
    pub fn is_frame(&self) -> bool {
        GCC_FRAME.contains(&self.masked.as_slice())
    }
}

/// The instructions of the body at `rva` (`code` its bytes from there), up to and with the first
/// return or unconditional jump; None when an instruction is not one this decoder knows (general
/// purpose and SSE encodings, no VEX) or the bytes end first.
pub fn decode(code: &[u8], rva: usize) -> Option<Vec<Instruction>> {
    let mut body = Vec::new();
    let mut at = 0;
    loop {
        let instruction = decode_one(code.get(at..)?, rva + at)?;
        at += instruction.masked.len();
        let flow = instruction.flow;
        body.push(instruction);
        if matches!(flow, Flow::Jump | Flow::Return) {
            return Some(body);
        }
    }
}

/// The instructions of `code` (at `rva`) straight through, past jumps and returns, to where
/// the bytes end or an instruction is not one this decoder knows: for a body whose branches
/// lead forward to code read in the same pass (a function GCC laid out with its cold paths after).
pub fn decode_through(code: &[u8], rva: usize) -> Vec<Instruction> {
    let mut body = Vec::new();
    let mut at = 0;
    while let Some(instruction) = code.get(at..).and_then(|rest| decode_one(rest, rva + at)) {
        at += instruction.masked.len();
        body.push(instruction);
    }
    body
}

/// The longest an x86 instruction may be.
const MAX_LENGTH: usize = 15;

/// What follows an opcode: whether a ModRM does, the immediate's size, and a relative operand's.
struct Operands {
    modrm: bool,
    immediate: usize,
    relative: usize,
    flow: Flow,
}

impl Operands {
    const fn new(modrm: bool, immediate: usize) -> Operands {
        Operands {
            modrm,
            immediate,
            relative: 0,
            flow: Flow::Next,
        }
    }

    const fn relative(size: usize, flow: Flow) -> Operands {
        Operands {
            modrm: false,
            immediate: 0,
            relative: size,
            flow,
        }
    }
}

/// The legacy prefixes: operand and address size, the repeats and lock, and the segments.
fn is_prefix(byte: u8) -> bool {
    matches!(
        byte,
        0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65
    )
}

/// The one-byte map's operands for `opcode`; `z` is an `Iz` immediate's size (2 under `66`, else
/// 4), `v` a `mov r, imm` one's (8 under REX.W), `a` a `moffs` one's. None where 64-bit mode has
/// no such instruction, or where it is VEX's or EVEX's.
fn one_byte(opcode: u8, z: usize, v: usize, a: usize) -> Option<Operands> {
    Some(match opcode {
        0x06 | 0x07 | 0x0E | 0x16 | 0x17 | 0x1E | 0x1F | 0x27 | 0x2F | 0x37 | 0x3F => return None,
        0x00..=0x3F => match opcode & 7 {
            0..=3 => Operands::new(true, 0),
            4 => Operands::new(false, 1),
            _ => Operands::new(false, z),
        },
        0x50..=0x5F => Operands::new(false, 0),
        0x63 => Operands::new(true, 0),
        0x68 => Operands::new(false, z),
        0x69 => Operands::new(true, z),
        0x6A => Operands::new(false, 1),
        0x6B => Operands::new(true, 1),
        0x6C..=0x6F => Operands::new(false, 0),
        0x70..=0x7F => Operands::relative(1, Flow::Branch),
        0x80 | 0x83 => Operands::new(true, 1),
        0x81 => Operands::new(true, z),
        0x84..=0x8F => Operands::new(true, 0),
        0x90..=0x99 | 0x9B..=0x9F => Operands::new(false, 0),
        0xA0..=0xA3 => Operands::new(false, a),
        0xA4..=0xA7 | 0xAA..=0xAF => Operands::new(false, 0),
        0xA8 => Operands::new(false, 1),
        0xA9 => Operands::new(false, z),
        0xB0..=0xB7 => Operands::new(false, 1),
        0xB8..=0xBF => Operands::new(false, v),
        0xC0 | 0xC1 | 0xC6 => Operands::new(true, 1),
        0xC7 => Operands::new(true, z),
        0xC2 => Operands {
            flow: Flow::Return,
            ..Operands::new(false, 2)
        },
        0xC3 => Operands {
            flow: Flow::Return,
            ..Operands::new(false, 0)
        },
        0xC8 => Operands::new(false, 3),
        0xC9 | 0xCC | 0xF1 | 0xF4 | 0xF5 | 0xF8..=0xFD | 0xD7 | 0xEC..=0xEF => {
            Operands::new(false, 0)
        }
        0xCD | 0xE4..=0xE7 => Operands::new(false, 1),
        0xD0..=0xD3 | 0xD8..=0xDF | 0xFE | 0xFF => Operands::new(true, 0),
        0xE0..=0xE3 => Operands::relative(1, Flow::Branch),
        0xE8 => Operands::relative(4, Flow::Call),
        0xE9 => Operands::relative(4, Flow::Jump),
        0xEB => Operands::relative(1, Flow::Jump),
        // F6 and F7 take an immediate only as `test` (/0, /1): the caller adds it
        0xF6 | 0xF7 => Operands::new(true, 0),
        _ => return None,
    })
}

/// The two-byte map's (`0F xx`) operands; `0F 38` and `0F 3A` are read by the caller.
fn two_byte(opcode: u8) -> Option<Operands> {
    Some(match opcode {
        0x04 | 0x0A | 0x0C | 0x0F | 0x24..=0x27 | 0x36 | 0x39 | 0x3B..=0x3F => return None,
        0x05..=0x09 | 0x0B | 0x0E | 0x30..=0x35 | 0x37 | 0x77 | 0xA0..=0xA2 | 0xA8..=0xAA => {
            Operands::new(false, 0)
        }
        0xC8..=0xCF => Operands::new(false, 0),
        0x80..=0x8F => Operands::relative(4, Flow::Branch),
        0x70..=0x73 | 0xA4 | 0xAC | 0xBA | 0xC2 | 0xC4..=0xC6 => Operands::new(true, 1),
        _ => Operands::new(true, 0),
    })
}

fn decode_one(code: &[u8], rva: usize) -> Option<Instruction> {
    let byte = |at: usize| code.get(at).copied();
    let mut at = 0;
    let (mut operand16, mut address32, mut wide) = (false, false, false);
    loop {
        let b = byte(at)?;
        if is_prefix(b) {
            operand16 |= b == 0x66;
            address32 |= b == 0x67;
        } else if b & 0xF0 == 0x40 {
            wide = b & 8 != 0;
        } else {
            break;
        }
        at += 1;
    }
    let z = if operand16 { 2 } else { 4 };
    let opcode = byte(at)?;
    at += 1;
    let mut operands = if opcode == 0x0F {
        let second = byte(at)?;
        at += 1;
        match second {
            0x38 => {
                at += 1;
                Operands::new(true, 0)
            }
            0x3A => {
                at += 1;
                Operands::new(true, 1)
            }
            _ => two_byte(second)?,
        }
    } else {
        let v = if wide { 8 } else { z };
        let a = if address32 { 4 } else { 8 };
        one_byte(opcode, z, v, a)?
    };
    // the RIP-relative displacement's place in the instruction, if it has one
    let mut rip = None;
    if operands.modrm {
        let modrm = byte(at)?;
        at += 1;
        let (mode, reg, rm) = (modrm >> 6, (modrm >> 3) & 7, modrm & 7);
        match (opcode, reg) {
            (0xF6, 0 | 1) => operands.immediate = 1,
            (0xF7, 0 | 1) => operands.immediate = z,
            (0xFF, 2 | 3) => operands.flow = Flow::Call,
            (0xFF, 4 | 5) => operands.flow = Flow::Jump,
            _ => {}
        }
        if mode != 3 {
            let mut displacement = match mode {
                1 => 1,
                2 => 4,
                _ => 0,
            };
            if rm == 4 {
                let sib = byte(at)?;
                at += 1;
                if mode == 0 && sib & 7 == 5 {
                    displacement = 4;
                }
            } else if mode == 0 && rm == 5 {
                rip = Some(at);
                displacement = 4;
            }
            at += displacement;
        }
    }
    at += operands.immediate;
    let relative = at;
    at += operands.relative;
    if at > MAX_LENGTH || at > code.len() {
        return None;
    }
    let mut masked = code[..at].to_vec();
    let end = rva + at;
    let mut target = None;
    if let Some(place) = rip {
        let displacement = i32::from_le_bytes(code[place..place + 4].try_into().ok()?);
        target = Some(end.wrapping_add_signed(displacement as isize));
        masked[place..place + 4].fill(0);
    }
    if operands.relative != 0 {
        let offset = match operands.relative {
            1 => code[relative] as i8 as isize,
            _ => i32::from_le_bytes(code[relative..relative + 4].try_into().ok()?) as isize,
        };
        target = Some(end.wrapping_add_signed(offset));
        masked[relative..].fill(0);
    }
    Some(Instruction {
        rva,
        masked,
        target,
        flow: operands.flow,
    })
}

/// Whether the bodies at `a` and `b` (their bytes, from their RVAs) are the same code: as many
/// instructions to their first return or jump, equal but for their RIP-relative displacements and
/// branch targets. GCC does not fold identical bodies, so one class's copy of another's function
/// is at another address; this tells it from an override. Undecodable code is no match.
pub fn same_code(a: (&[u8], usize), b: (&[u8], usize)) -> bool {
    match (decode(a.0, a.1), decode(b.0, b.1)) {
        (Some(a), Some(b)) => {
            a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.masked == b.masked)
        }
        _ => false,
    }
}

/// How far a non-virtual thunk moves `this` before it jumps to the function it stands for: its
/// body `sub rdi, imm; jmp` (GCC's frame allowed around it), the subobject's offset in its
/// object. None for any other body.
pub fn thunk_adjustment(code: &[u8], rva: usize) -> Option<usize> {
    let body: Vec<Instruction> = decode(code, rva)?
        .into_iter()
        .filter(|i| !i.is_frame())
        .collect();
    let [sub, jump] = body.as_slice() else {
        return None;
    };
    if jump.flow != Flow::Jump {
        return None;
    }
    match sub.masked.as_slice() {
        // sub rdi, imm32
        [REX_W, ALU_IMM32, 0xEF, a, b, c, d] => {
            usize::try_from(i32::from_le_bytes([*a, *b, *c, *d])).ok()
        }
        // sub rdi, imm8
        [REX_W, ALU_IMM8, 0xEF, a] => usize::try_from(*a as i8).ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::abi::Abi;

    // Each builder against the bytes MSVC wrote in GMod's server.dll (2026.04.29).

    #[test]
    fn test_returns_qword_at_is_mov_rax_then_ret() {
        assert_eq!(
            returns_qword_at(Abi::Msvc, 0x28),
            [0x48, 0x8B, 0x41, 0x28, 0xC3]
        );
        assert_eq!(
            returns_qword_at(Abi::Msvc, 0x10),
            [0x48, 0x8B, 0x41, 0x10, 0xC3]
        );
    }

    #[test]
    fn test_returns_address_of_is_lea_rax_then_ret() {
        assert_eq!(
            returns_address_of(Abi::Msvc, 0x0C),
            [0x48, 0x8D, 0x41, 0x0C, 0xC3]
        );
    }

    #[test]
    fn test_returns_dword_at_is_mov_eax_disp32_then_ret() {
        assert_eq!(
            returns_dword_at(Abi::Msvc, 0x2A4),
            [0x8B, 0x81, 0xA4, 0x02, 0x00, 0x00, 0xC3]
        );
    }

    #[test]
    fn test_returns_float_at_and_stores_float_at_are_movss_disp32_then_ret() {
        assert_eq!(
            returns_float_at(Abi::Msvc, 0x260),
            [0xF3, 0x0F, 0x10, 0x81, 0x60, 0x02, 0x00, 0x00, 0xC3]
        );
        assert_eq!(
            stores_float_at(Abi::Msvc, 0x260, XMM1),
            [0xF3, 0x0F, 0x11, 0x89, 0x60, 0x02, 0x00, 0x00, 0xC3]
        );
    }

    #[test]
    fn test_store_float_is_movss_disp8() {
        assert_eq!(
            store_float(Abi::Msvc, 0x74, XMM1),
            [0xF3, 0x0F, 0x11, 0x49, 0x74]
        );
        assert_eq!(
            store_float(Abi::Msvc, 0x78, XMM2),
            [0xF3, 0x0F, 0x11, 0x51, 0x78]
        );
    }

    #[test]
    fn test_returns_byte_is_zero_is_cmp_sete_ret() {
        assert_eq!(
            returns_byte_is_zero(Abi::Msvc, 0x168),
            [0x80, 0xB9, 0x68, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0, 0xC3]
        );
    }

    #[test]
    fn test_or_and_and_take_the_short_form_while_the_immediate_sign_extends() {
        assert_eq!(or_dword(Abi::Msvc, 0x08, 0x1), [0x83, 0x49, 0x08, 0x01]);
        assert_eq!(or_dword(Abi::Msvc, 0x08, 0x7F), [0x83, 0x49, 0x08, 0x7F]);
        assert_eq!(
            or_dword(Abi::Msvc, 0x08, 0x80),
            [0x81, 0x49, 0x08, 0x80, 0x00, 0x00, 0x00]
        );
        assert_eq!(and_dword(Abi::Msvc, 0x08, !0x1), [0x83, 0x61, 0x08, 0xFE]);
        assert_eq!(
            and_dword(Abi::Msvc, 0x08, 0xFFFF_FF80),
            [0x83, 0x61, 0x08, 0x80]
        );
        assert_eq!(
            and_dword(Abi::Msvc, 0x08, !0x800),
            [0x81, 0x61, 0x08, 0xFF, 0xF7, 0xFF, 0xFF]
        );
    }

    #[test]
    fn test_jump_through_vtable_reads_rcx_then_jumps_to_the_slot() {
        assert_eq!(
            jump_through_vtable(Abi::Msvc, 4),
            [0x48, 0x8B, 0x01, 0x48, 0xFF, 0x60, 0x20]
        );
    }

    // GCC's, as GMod's server.so has them -------------------------------------------------

    /// A bot player's input on Linux: its buttons' word at the player's +0x33a8, past a disp8.
    #[test]
    fn test_or_and_and_take_a_disp32_for_a_field_past_0x80() {
        assert_eq!(
            or_dword(Abi::Itanium, 0x33A8, 0x1),
            [0x83, 0x8F, 0xA8, 0x33, 0x00, 0x00, 0x01],
            "PressFireButton"
        );
        assert_eq!(
            or_dword(Abi::Itanium, 0x33A8, 0x800),
            [0x81, 0x8F, 0xA8, 0x33, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00],
            "PressMeleeButton"
        );
        assert_eq!(
            and_dword(Abi::Itanium, 0x33A8, !0x1),
            [0x83, 0xA7, 0xA8, 0x33, 0x00, 0x00, 0xFE],
            "ReleaseFireButton"
        );
    }

    #[test]
    fn test_lea_this_is_lea_this_disp32() {
        assert_eq!(
            lea_this(Abi::Itanium, 0x3408),
            [0x48, 0x8D, 0xBF, 0x08, 0x34, 0x00, 0x00],
            "SetButtonScale's timer"
        );
        assert_eq!(
            lea_this(Abi::Msvc, 0x68),
            [0x48, 0x8D, 0x89, 0x68, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn test_x86_matches_skips_gcc_frame() {
        let getter = returns_qword_at(Abi::Itanium, 0x20);
        let (load, ret) = getter.split_at(4);
        // push rbp; mov rbp, rsp; mov rax, [rdi+0x20]; pop rbp; ret
        let framed = [0x55, 0x48, 0x89, 0xE5, 0x48, 0x8B, 0x47, 0x20, 0x5D, 0xC3];
        assert!(matches(&framed, &[load, ret]));
        // push rbp; lea rax, [rdi+0x42c]; mov rbp, rsp; pop rbp; ret: the frame interleaved
        let lea = [0x48, 0x8D, 0x87, 0x2C, 0x04, 0x00, 0x00];
        let interleaved = [
            0x55, 0x48, 0x8D, 0x87, 0x2C, 0x04, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0xC3,
        ];
        assert!(matches(&interleaved, &[&lea, &[0xC3]]));
        assert!(matches(&getter, &[load, ret]), "no frame at all");
        assert!(!matches(&framed, &[&lea, &[0xC3]]), "another instruction");
        assert!(!matches(&framed[..9], &[load, ret]), "cut before its ret");
        assert!(
            !matches(&[0x90, 0x48, 0x8B, 0x47, 0x20, 0xC3], &[load, ret]),
            "a nop is no frame"
        );
        assert!(matches_for(Abi::Itanium, &framed, &[load, ret]));
        assert!(
            !matches_for(Abi::Msvc, &framed, &[load, ret]),
            "MSVC's compare exactly"
        );
    }

    #[test]
    fn test_float_argument_counts_positions_on_msvc_and_floats_on_sysv() {
        // Update(this, me, float): xmm2 on win64, xmm0 on SysV
        assert_eq!(float_argument(Abi::Msvc, 2, 0), XMM2);
        assert_eq!(float_argument(Abi::Itanium, 2, 0), XMM0);
        // SetMaxVisionRange(this, float)
        assert_eq!(float_argument(Abi::Msvc, 1, 0), XMM1);
        assert_eq!(this_register(Abi::Itanium), RDI);
        assert_eq!(
            returns_qword_at(Abi::Itanium, 0x28),
            [0x48, 0x8B, 0x47, 0x28, 0xC3]
        );
    }

    /// TryContinue's body, as Action<CLuaNextBot> has it and CLuaBehaviour copies it.
    const TRY_CONTINUE: [u8; 38] = [
        0x55, 0x48, 0x89, 0xF8, 0x48, 0xC7, 0x47, 0x08, 0x00, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5,
        0x48, 0xC7, 0x47, 0x10, 0x00, 0x00, 0x00, 0x00, 0xC7, 0x47, 0x18, 0x01, 0x00, 0x00, 0x00,
        0xC7, 0x07, 0x00, 0x00, 0x00, 0x00, 0x5D, 0xC3,
    ];

    /// A body read straight through its jumps and returns, to where the bytes end or stop
    /// decoding: the code after an unconditional jump (a branch's target) is kept.
    #[test]
    fn test_decode_through_reads_past_jumps_to_the_end() {
        // jmp +2; ret; int3; nop; then a cut-short call
        let code = [0xEB, 0x02, 0xC3, 0xCC, 0x90, 0xE8, 0x00];
        let body = decode_through(&code, 0x100);
        let rvas: Vec<usize> = body.iter().map(|i| i.rva).collect();
        assert_eq!(rvas, [0x100, 0x102, 0x103, 0x104]);
        assert_eq!(body[0].flow, Flow::Jump);
        assert_eq!(body[0].target, Some(0x104));
        assert!(
            decode_through(&[0xC4, 0xE2], 0).is_empty(),
            "VEX is not decoded"
        );
    }

    #[test]
    fn test_decode_reads_a_gcc_body_to_its_ret() -> Result<(), &'static str> {
        let mut code = TRY_CONTINUE.to_vec();
        code.extend_from_slice(&[0x90; 4]);
        let body = decode(&code, 0xC0_4840).ok_or("decodes")?;
        let lengths: Vec<usize> = body.iter().map(|i| i.masked.len()).collect();
        assert_eq!(lengths, [1, 3, 8, 3, 8, 7, 6, 1, 1]);
        assert_eq!(body.last().map(|i| i.flow), Some(Flow::Return));
        assert!(body[0].is_frame() && body[3].is_frame() && body[7].is_frame());
        assert_eq!(decode(&TRY_CONTINUE[..37], 0), None, "cut before its ret");
        assert_eq!(decode(&[0xC5, 0xF8, 0x77], 0), None, "VEX is not decoded");
        Ok(())
    }

    #[test]
    fn test_decode_resolves_rip_relative_operands_and_branches() -> Result<(), &'static str> {
        // CLuaBehaviour's D1 at 0xC04510: lea rax, [rip+0xc7e159]; push rbp; mov [rdi], rax;
        // lea rax, [rip+0xc7e43e]; mov rbp, rsp; mov [rdi+8], rax; pop rbp; jmp 0xC043A0
        let code = [
            0x48, 0x8D, 0x05, 0x59, 0xE1, 0xC7, 0x00, 0x55, 0x48, 0x89, 0x07, 0x48, 0x8D, 0x05,
            0x3E, 0xE4, 0xC7, 0x00, 0x48, 0x89, 0xE5, 0x48, 0x89, 0x47, 0x08, 0x5D, 0xE9, 0x71,
            0xFE, 0xFF, 0xFF, 0x90,
        ];
        let body = decode(&code, 0xC0_4510).ok_or("decodes")?;
        assert_eq!(body.len(), 8);
        assert_eq!(body[0].target, Some(0x188_2670));
        assert_eq!(body[0].masked, [0x48, 0x8D, 0x05, 0, 0, 0, 0]);
        assert_eq!(body[3].target, Some(0x188_2960));
        assert_eq!(body[7].flow, Flow::Jump);
        assert_eq!(body[7].target, Some(0xC0_43A0));
        Ok(())
    }

    #[test]
    fn test_same_code_tells_a_copy_from_an_override() {
        assert!(same_code(
            (&TRY_CONTINUE, 0xC0_4840),
            (&TRY_CONTINUE, 0xC0_40D0)
        ));
        // call rel32 to wherever, then ret: copies calling one function from two places
        let a = [0xE8, 0x10, 0x00, 0x00, 0x00, 0xC3];
        let b = [0xE8, 0x20, 0x00, 0x00, 0x00, 0xC3];
        assert!(same_code((&a, 0x1000), (&b, 0x1010)));
        let mut other = TRY_CONTINUE;
        other[26] = 0x02; // another result
        assert!(!same_code((&TRY_CONTINUE, 0), (&other, 0)));
        assert!(
            !same_code((&TRY_CONTINUE, 0), (&TRY_CONTINUE[..10], 0)),
            "undecodable"
        );
    }

    #[test]
    fn test_thunk_adjustment_reads_sub_rdi_then_jmp() {
        // CLuaNextBot's INextBot thunks: sub rdi, 0x2258; jmp
        let thunk = [
            0x48, 0x81, 0xEF, 0x58, 0x22, 0x00, 0x00, 0xE9, 0x10, 0x00, 0x00, 0x00,
        ];
        assert_eq!(thunk_adjustment(&thunk, 0x1000), Some(0x2258));
        // a query table's: sub rdi, 8; jmp
        let short = [0x48, 0x83, 0xEF, 0x08, 0xEB, 0x10];
        assert_eq!(thunk_adjustment(&short, 0x1000), Some(8));
        assert_eq!(thunk_adjustment(&[0xC3], 0x1000), None, "no thunk");
        let called = [0x48, 0x83, 0xEF, 0x08, 0xE8, 0, 0, 0, 0, 0xC3];
        assert_eq!(
            thunk_adjustment(&called, 0x1000),
            None,
            "a call, not a jump"
        );
    }
}
