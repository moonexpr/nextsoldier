//! The x86-64 instructions the binding looks for in server.dll, built from the field offsets and
//! slots they read, so a pattern names its offset rather than carrying a copy of it.
//!
//! Every one reads `this` in `rcx` (the MSVC x64 calling convention). An instruction here is its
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
const RCX: u8 = 1;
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

/// `mov rax, [rcx+field]; ret`: a getter returning a pointer field below `0x80`.
pub const fn returns_qword_at(field: usize) -> [u8; 5] {
    [REX_W, MOV_LOAD, modrm(DISP8, RAX, RCX), disp8(field), RET]
}

/// `lea rax, [rcx+field]; ret`: a getter returning the address of a field below `0x80`.
pub const fn returns_address_of(field: usize) -> [u8; 5] {
    [REX_W, LEA, modrm(DISP8, RAX, RCX), disp8(field), RET]
}

/// `mov eax, [rcx+field]; ret`: a getter returning a dword field.
pub const fn returns_dword_at(field: usize) -> [u8; 7] {
    let d = disp32(field);
    [
        MOV_LOAD,
        modrm(DISP32, RAX, RCX),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss xmm0, [rcx+field]; ret`: a getter returning a float field.
pub const fn returns_float_at(field: usize) -> [u8; 9] {
    let [a, b, c] = MOVSS_LOAD;
    let d = disp32(field);
    [
        a,
        b,
        c,
        modrm(DISP32, XMM0, RCX),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss [rcx+field], xmm; ret`: a setter storing its float argument in `xmm`.
pub const fn stores_float_at(field: usize, xmm: u8) -> [u8; 9] {
    let [a, b, c] = MOVSS_STORE;
    let d = disp32(field);
    [
        a,
        b,
        c,
        modrm(DISP32, xmm, RCX),
        d[0],
        d[1],
        d[2],
        d[3],
        RET,
    ]
}

/// `movss [rcx+field], xmm`: a float argument kept in a field below `0x80`.
pub const fn store_float(field: usize, xmm: u8) -> [u8; 5] {
    let [a, b, c] = MOVSS_STORE;
    [a, b, c, modrm(DISP8, xmm, RCX), disp8(field)]
}

/// `cmp byte ptr [rcx+field], 0; sete al; ret`: whether a byte field is zero.
pub const fn returns_byte_is_zero(field: usize) -> [u8; 11] {
    let d = disp32(field);
    let [sete, sete_op] = SETE;
    [
        ALU_BYTE,
        modrm(DISP32, CMP, RCX),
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

/// `op dword ptr [rcx+field], imm`, as MSVC encodes it: the short `83` form whenever the
/// immediate survives sign-extension from a byte (as i32, within -128..=127), else `81`. For a
/// mask of all ones but one bit, that is a mask of `0xFFFF_FF80` or more.
fn alu_dword(op: u8, field: usize, imm: u32) -> Vec<u8> {
    let target = [modrm(DISP8, op, RCX), disp8(field)];
    match i8::try_from(imm as i32) {
        Ok(byte) => [&[ALU_IMM8][..], &target, &[byte as u8]].concat(),
        Err(_) => [&[ALU_IMM32][..], &target, &imm.to_le_bytes()].concat(),
    }
}

/// `or dword ptr [rcx+field], bits`.
pub fn or_dword(field: usize, bits: u32) -> Vec<u8> {
    alu_dword(OR, field, bits)
}

/// `and dword ptr [rcx+field], mask`.
pub fn and_dword(field: usize, mask: u32) -> Vec<u8> {
    alu_dword(AND, field, mask)
}

/// `mov rax, [rcx]; jmp qword ptr [rax+slot*8]`: a call passed on, as a tail call, to another
/// slot of the object's own vtable.
pub const fn jump_through_vtable(slot: usize) -> [u8; 7] {
    let (jmp, jmp_op) = JMP_INDIRECT;
    [
        REX_W,
        MOV_LOAD,
        modrm(INDIRECT, RAX, RCX),
        REX_W,
        jmp,
        modrm(DISP8, jmp_op, RAX),
        disp8(slot * 8),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each builder against the bytes MSVC wrote in GMod's server.dll (2026.04.29).

    #[test]
    fn test_returns_qword_at_is_mov_rax_then_ret() {
        assert_eq!(returns_qword_at(0x28), [0x48, 0x8B, 0x41, 0x28, 0xC3]);
        assert_eq!(returns_qword_at(0x10), [0x48, 0x8B, 0x41, 0x10, 0xC3]);
    }

    #[test]
    fn test_returns_address_of_is_lea_rax_then_ret() {
        assert_eq!(returns_address_of(0x0C), [0x48, 0x8D, 0x41, 0x0C, 0xC3]);
    }

    #[test]
    fn test_returns_dword_at_is_mov_eax_disp32_then_ret() {
        assert_eq!(
            returns_dword_at(0x2A4),
            [0x8B, 0x81, 0xA4, 0x02, 0x00, 0x00, 0xC3]
        );
    }

    #[test]
    fn test_returns_float_at_and_stores_float_at_are_movss_disp32_then_ret() {
        assert_eq!(
            returns_float_at(0x260),
            [0xF3, 0x0F, 0x10, 0x81, 0x60, 0x02, 0x00, 0x00, 0xC3]
        );
        assert_eq!(
            stores_float_at(0x260, XMM1),
            [0xF3, 0x0F, 0x11, 0x89, 0x60, 0x02, 0x00, 0x00, 0xC3]
        );
    }

    #[test]
    fn test_store_float_is_movss_disp8() {
        assert_eq!(store_float(0x74, XMM1), [0xF3, 0x0F, 0x11, 0x49, 0x74]);
        assert_eq!(store_float(0x78, XMM2), [0xF3, 0x0F, 0x11, 0x51, 0x78]);
    }

    #[test]
    fn test_returns_byte_is_zero_is_cmp_sete_ret() {
        assert_eq!(
            returns_byte_is_zero(0x168),
            [0x80, 0xB9, 0x68, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0, 0xC3]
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
    fn test_jump_through_vtable_reads_rcx_then_jumps_to_the_slot() {
        assert_eq!(
            jump_through_vtable(4),
            [0x48, 0x8B, 0x01, 0x48, 0xFF, 0x60, 0x20]
        );
    }
}
