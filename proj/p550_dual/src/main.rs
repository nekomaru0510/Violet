//! Running Linux and FreeRTOS on separate pCPUs with violet
#![no_main]
#![no_std]
#![feature(used_with_arg)]

pub mod setup;
pub mod vm_linux;
pub mod vm_freertos;

extern crate violet;
