#![no_main]
#![no_std]
#![feature(used_with_arg)]

pub mod setup;
pub mod vm_linux;
pub mod vm_freertos;

extern crate violet;
use violet::kernel::syscall::vsi::create_task;

use crate::vm_linux::boot_linux;
use crate::vm_freertos::boot_freertos;

pub fn main() {
    // Boot Linux on core 1
    create_task(2, boot_linux, 1);
    // Boot FreeRTOS on core 0
    create_task(3, boot_freertos, 0);
}
