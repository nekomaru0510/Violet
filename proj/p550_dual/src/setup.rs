//! Setup Container

extern crate alloc;
use alloc::boxed::Box;

extern crate violet;

use violet::system::container::create_container;
use violet::system::config::{SystemConfig, ContainerConfig};
use violet::kernel::syscall::vsi::create_task;

use violet::environment::resource::*;

/* Device Driver */
use violet::driver::board::sifive_u::clint_timer::ClintTimer;
use violet::driver::board::sifive_u::plic::Plic;
use violet::driver::generic::uart16550::Uart;

/* MMIO */
pub static UART_BASE: usize = 0x5090_0000;
static UART_CLOCK_FREQ: usize = 200_000_000;
static UART_BAUDRATE: usize = 115200;
static UART_REG_SHIFT: usize = 2;
static UART_REG_IO_WIDTH: usize = 4;
static CLINT_TIMER_BASE: usize = 0x0200_0000;
pub static PLIC_BASE: usize = 0x0C00_0000;

use super::vm_linux::boot_linux;
use super::vm_freertos::boot_freertos;

use violet::app_init;
app_init!(setup);

pub const NUM_OF_CONTAINERS: usize = 1;
pub const NUM_OF_CPUS: usize = 4;
pub const STACK_SIZE: usize = 0x10000; // creating the Linux VM needs about 41KiB at opt-level 0

violet::system_config! {
    SYSTEM_CONFIG: SystemConfig<NUM_OF_CONTAINERS> = SystemConfig {
        num_of_cpus: NUM_OF_CPUS,
        stack_size: STACK_SIZE,
        max_vms: 2, // Linux and FreeRTOS
        // The Linux guest RAM is 8GiB, mapped with 4KiB pages on demand (2MiB per table)
        max_page_tables: 4096,
        num_of_containers: 1,
        container: [
            ContainerConfig {
                id: 1,
                num_of_cpus: NUM_OF_CPUS,
                cores: 0b1111,
                bsp: 0,
            },
        ],
    }
}

fn setup() {
    create_container();

    init_environment();
    init_task();
}

fn init_environment() {
    let resources = get_mut_resources();

    let uart = Uart::new(UART_BASE, UART_CLOCK_FREQ, UART_BAUDRATE, UART_REG_SHIFT, UART_REG_IO_WIDTH);
    uart.init();
    match resources.register(Resource::Serial(Box::new(uart))) {
        Ok(_) => (),
        Err(e) => panic!("Failed to register Serial: {:?}", e),
    }

    match resources.register(Resource::Intc(Box::new(Plic::new(PLIC_BASE)))) {
        Ok(_) => (),
        Err(e) => panic!("Failed to register Intc: {:?}", e),
    }

    match resources.register(Resource::Timer(Box::new(ClintTimer::new(CLINT_TIMER_BASE)))) {
        Ok(_) => (),
        Err(e) => panic!("Failed to register Timer: {:?}", e),
    }
}

fn init_task() {
    // Boot Linux on core 1
    create_task(2, boot_linux, 1);
    // Boot FreeRTOS on core 0
    create_task(3, boot_freertos, 0);
}
