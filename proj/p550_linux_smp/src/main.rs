//! Running an SMP Linux on virtual machine with violet
#![no_main]
#![no_std]
#![feature(used_with_arg)]

pub mod setup;
pub mod vm_linux;

extern crate violet;
