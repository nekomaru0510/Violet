//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! RISC-V instructions

use core::arch::asm;
use core::arch::riscv64::{fence_i, hlvx_hu, hlvx_wu};
use core::ptr::{read_unaligned, write_unaligned};

pub mod csr;
pub mod env;
pub mod format;
pub mod load;
pub mod ret;
pub mod store;
pub mod wfi;

pub enum Instruction {}

impl Instruction {
    pub fn fetch(addr: usize) -> usize {
        Self::mask(unsafe { read_unaligned(addr as *const usize) })
    }

    /// Write a compressed (2-byte) instruction at addr (2-byte aligned).
    /// This hart fetches the new instruction afterwards (fence.i).
    pub fn write16(addr: usize, inst: u16) {
        unsafe {
            write_unaligned(addr as *mut u16, inst);
            fence_i();
        }
    }

    /// Write a 32-bit (4-byte) instruction at addr (2-byte aligned).
    /// This hart fetches the new instruction afterwards (fence.i).
    pub fn write32(addr: usize, inst: u32) {
        unsafe {
            write_unaligned(addr as *mut u32, inst);
            fence_i();
        }
    }

    /// Fetch a guest instruction at addr (a guest virtual address, 2-byte aligned)
    /// through the guest's address translation
    pub fn fetch_in_vm(addr: usize) -> usize {
        // A 4-byte aligned word never crosses a page
        if addr & 0x3 == 0 {
            return Self::mask(unsafe { hlvx_wu(addr as *const u32) } as usize);
        }
        // Read the upper half only for a 32-bit instruction: a compressed one can be
        // the last 2 bytes of a page, and the next page may not be executable
        let low = unsafe { hlvx_hu(addr as *const u16) } as usize;
        if Self::is_compressed(low) {
            return low;
        }
        let high = unsafe { hlvx_hu((addr + 2) as *const u16) } as usize;
        low | (high << 16)
    }

    pub fn len(inst: usize) -> usize {
        if Self::is_compressed(inst) {
            2
        } else {
            4
        }
    }

    pub fn is_compressed(inst: usize) -> bool {
        if inst & (0b11 << 0) == 0b11 {
            false
        } else {
            true
        }
    }

    fn mask(inst: usize) -> usize {
        if Self::is_compressed(inst) {
            inst & 0x0000_ffff
        } else {
            inst & 0xffff_ffff
        }
    }

    pub fn ecall(
        ext: i32,
        fid: i32,
        arg0: usize,
        arg1: usize,
        arg2: usize,
        arg3: usize,
        arg4: usize,
        arg5: usize,
    ) -> (usize, usize) {
        let mut val: usize;
        let mut err: usize;
        unsafe {
            asm! ("
            .align 8
                    ecall
            ",
            inout("a0") arg0 => err,
            inout("a1") arg1 => val,
            in("a2") arg2,
            in("a3") arg3,
            in("a4") arg4,
            in("a5") arg5,
            in("a6") fid,
            in("a7") ext,
        );

            return (err, val);
        }
    }

    pub fn sret(next_addr: usize, arg1: usize, arg2: usize) {
        if next_addr == 0 {
            unsafe {
                asm! ("
                .align 8
                        la  a0, 1f
                        csrw sepc, a0
                        sret
                1:
                        nop
                ",
                options(nostack)
                );
            }
        } else {
            unsafe {
                asm! ("
                .align 8
                        csrw sepc, {0}
                        addi a0, {1}, 0
                        addi a1, {2}, 0
                        sret
                ",
                in(reg) next_addr, in(reg) arg1, in(reg) arg2,
                options(nostack)
                );
            }
        }
    }

    pub fn wfi() {
        unsafe {
            asm! ("
            .align 8
                    wfi
            ");
        }
    }
}

#[test_case]
fn test_inst() -> Result<(), &'static str> {
    let inst = 0xfcf43423;
    if Instruction::len(inst) == 4 {
        Ok(())
    } else {
        Err("Failed to calc instruction length")
    }
}

#[test_case]
fn test_fetch_in_vm() -> Result<(), &'static str> {
    // The unit tests run with bare guest translation, so guest addresses are host addresses
    #[repr(C, align(4))]
    struct Code([u16; 8]);
    // c.li a0, 0 at offset 2; sd at offset 4 (4-byte aligned) and at offset 10 (not)
    let code = Code([0x0000, 0x4501, 0x3423, 0xfcf4, 0x0000, 0x3423, 0xfcf4, 0x0000]);
    let base = code.0.as_ptr() as usize;

    if Instruction::fetch_in_vm(base + 2) != 0x4501 {
        return Err("Failed to fetch a compressed instruction at a 2-byte aligned address");
    }
    if Instruction::fetch_in_vm(base + 4) != 0xfcf4_3423 {
        return Err("Failed to fetch a 32-bit instruction at a 4-byte aligned address");
    }
    if Instruction::fetch_in_vm(base + 10) != 0xfcf4_3423 {
        return Err("Failed to fetch a 32-bit instruction at a 2-byte aligned address");
    }
    Ok(())
}

#[test_case]
fn test_write_instruction() -> Result<(), &'static str> {
    // Writes only the bytes of the instruction, at a 2-byte aligned address
    let mut buf: [u16; 8] = [0xffff; 8];
    let base = buf.as_mut_ptr() as usize;
    Instruction::write32(base + 2, 0x1020_0073); // sret
    Instruction::write16(base + 6, 0x4501);      // c.li a0, 0
    if Instruction::fetch(base + 2) != 0x1020_0073 {
        return Err("write32: wrong instruction");
    }
    if Instruction::fetch(base + 6) != 0x4501 {
        return Err("write16: wrong instruction");
    }
    if buf[0] != 0xffff || buf[4] != 0xffff {
        return Err("wrote outside the instruction");
    }
    Ok(())
}
