//SPDX-License-Identifier: MIT 
//SPDX-FileCopyrightText: 2025 Ryosuke Yamamoto <yama05rymy@gmail.com> 

pub const MAX_CONTAINERS: usize = 1; // todo fix

#[allow(improper_ctypes)]
extern "C" {
    static mut __SYSTEM_CONFIG_START: SystemConfig<MAX_CONTAINERS>;
}

/* 
 * Configuration about the entire system
 * The boot code reads num_of_cpus and stack_size before Rust runs,
 * so keep them first (see the offset checks below).
 */
#[repr(C)]
pub struct SystemConfig<const NUM_OF_CONTAINERS: usize> {
    pub num_of_cpus: usize,
    /// Size of each of the kernel stack and the trap stack of a CPU
    pub stack_size: usize,
    /// Maximum number of virtual machines (sizes the root page table pool)
    pub max_vms: usize,
    /// Number of the non-root page tables for address translation of all VMs
    /// (sizes the page table pool; each one maps 2MiB of guest memory with 4KiB pages)
    pub max_page_tables: usize,
    pub num_of_containers: usize,
    pub container: [ContainerConfig; NUM_OF_CONTAINERS],
}

/* 
 * Configuration referenced when creating a container
 */
pub struct ContainerConfig {
    pub id: usize,          // Container ID
    pub num_of_cpus: usize, // Number of CPUs in Container
    pub cores: u64,         // Bitmap of cores
    pub bsp: usize,         // BootStrap Processor in Container
}

/* 
 * Get Container ID from Core ID
 * notice: Use only when creating a container
 */
pub fn get_container_id(core_id: usize) -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        match config.container
            .iter()
            .find(|c| (c.cores & (1 << core_id as u64) != 0)) {
                Some(c) => c.id,
                None => 0,
            }
    }
}

pub fn get_container_bsp(container_id: usize) -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        config.container[container_id-1].bsp // todo fix
    }
}

pub fn get_num_of_cpus() -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        config.num_of_cpus
    }
}

pub fn get_stack_size() -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        config.stack_size
    }
}

pub fn get_max_vms() -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        config.max_vms
    }
}

pub fn get_max_page_tables() -> usize {
    unsafe {
        let config = &__SYSTEM_CONFIG_START;
        config.max_page_tables
    }
}

/// Offsets that the boot code (arch/rv64/boot.rs) reads
const _: () = assert!(core::mem::offset_of!(SystemConfig<1>, num_of_cpus) == 0);
const _: () = assert!(core::mem::offset_of!(SystemConfig<1>, stack_size) == 8);

/// Define the system configuration, and the per-CPU stacks and the page
/// table pools sized from it
///
/// ```ignore
/// violet::system_config! {
///     SYSTEM_CONFIG: SystemConfig<NUM_OF_CONTAINERS> = SystemConfig { ... }
/// }
/// ```
#[macro_export]
macro_rules! system_config {
    ($name:ident : $ty:ty = $config:expr) => {
        pub const $name: $ty = $config;

        const _: () = assert!($name.stack_size % 16 == 0);

        #[used(linker)]
        #[link_section = ".system_config.start"]
        static __VIOLET_SYSTEM_CONFIG: $ty = $name;

        #[used(linker)]
        #[link_section = ".stack"]
        static mut __VIOLET_CPU_STACKS: $crate::system::stack::CpuStacks<
            { $name.num_of_cpus },
            { $name.stack_size },
        > = $crate::system::stack::CpuStacks::new();

        #[used(linker)]
        #[link_section = ".root_page_table"]
        static mut __VIOLET_ROOT_PAGE_TABLES: [$crate::environment::RootPageTable; $name.max_vms] =
            [$crate::environment::RootPageTable::empty(); $name.max_vms];

        #[used(linker)]
        #[link_section = ".page_table"]
        static mut __VIOLET_PAGE_TABLES: [$crate::environment::PageTable; $name.max_page_tables] =
            [$crate::environment::PageTable::empty(); $name.max_page_tables];
    };
}