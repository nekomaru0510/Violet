//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

//! Boot code for RISC-V 64-bit architecture
use core::arch::asm;

/// Entry point called at violet startup
#[cfg(target_arch = "riscv64")]
#[link_section = ".reset.boot"]
#[export_name = "_start"]
#[naked]
#[no_mangle]
pub extern "C" fn _start() {
    unsafe {
        asm! ("
        .option norvc
        .option norelax
        .align 8
                /* a0 ... hartid */
                /* sp = __STACK_START + (hartid + 1) * stack_size */
                la      t0, __SYSTEM_CONFIG_START
                ld      t1, 0(t0)           /* num_of_cpus */
                bgeu    a0, t1, 2f          /* no stack for this hart */
                ld      t1, 8(t0)           /* stack_size */
                addi    t0, a0, 1
                mul     t0, t0, t1
                la      sp, __STACK_START
                add     sp, sp, t0

                j       setup_boot
        2:
                wfi
                j       2b
        ",
        options(noreturn)
        );
    }
}

/// Entry point for AP
#[cfg(target_arch = "riscv64")]
#[export_name = "_start_ap"]
#[naked]
#[no_mangle]
pub extern "C" fn _start_ap() {
    unsafe {
        asm! ("
        .align 8
                /* a0 ... hartid, a1 ... next function */
                /* sp = __STACK_START + (hartid + 1) * stack_size */
                la      t0, __SYSTEM_CONFIG_START
                ld      t1, 0(t0)           /* num_of_cpus */
                bgeu    a0, t1, 2f          /* no stack for this hart */
                ld      t1, 8(t0)           /* stack_size */
                addi    t0, a0, 1
                mul     t0, t0, t1
                la      sp, __STACK_START
                add     sp, sp, t0

                j       setup_ap
        2:
                wfi
                j       2b
        ",
        options(noreturn)
        );
    }
}
