OUTPUT_ARCH("riscv")

ENTRY(_start);
EXTERN(abort);

SECTIONS
{
    __HEAP_SIZE = 0x20000;

    .reset : 
    {
        KEEP(*(.reset.boot));
    } > RAM

    /* text: Program code section */
    .text :
    {
        *(.text. text.*);
    } > RAM

    /* rodata: Read-only data */
    .rodata :
    {
        *(.rdata .rodata. rodata.*);
    } > RAM

    /* data: Writable data */
    .data :
    {
        *(.data .data.*);
    } > RAM

    /* init_calls: application initialize functions */
    .init_calls :
    {
        __INIT_CALLS_1_START = .;
        *(.init_calls.1.start);
        . += 8;
        *(.init_calls.1.end);
        __INIT_CALLS_2_START = .;
        *(.init_calls.2.start);
        . += 8;
        *(.init_calls.2.end);
    } > RAM

    /* system_config: system configuration */
    .system_config :
    {
        __SYSTEM_CONFIG_START = .;
        *(.system_config.start);
    } > RAM

    /* bss: zero-initialized data, cleared at boot (kernel::boot_init) */
    .bss (NOLOAD) :
    {
        __BSS_START = .;
        *(.sbss .sbss.*);
        *(.bss .bss.*);
        . = ALIGN(8);
        __BSS_END = .;
    } > RAM

    .heap (NOLOAD) :
    {
        *(.heap .heap.*);
        . = ALIGN(0x1000);
        __HEAP_BASE = .;
        . += __HEAP_SIZE;
        __HEAP_END = .;
    } > RAM

    /* root_page_table: root page tables of VMs, defined by system_config! */
    .root_page_table (NOLOAD) :
    {
        . = ALIGN(0x4000);
        __ROOT_PAGE_TABLE_START = .;
        *(.root_page_table .root_page_table.*)
        __ROOT_PAGE_TABLE_END = .;
    } > RAM

    /* page_table: page tables below the root, defined by system_config! */
    .page_table (NOLOAD) :
    {
        . = ALIGN(0x1000);
        __PAGE_TABLE_START = .;
        *(.page_table .page_table.*)
        __PAGE_TABLE_END = .;
    } > RAM

    /* stack: per-CPU stacks, defined by system_config! in the project */
    .stack (NOLOAD) :
    {
        . = ALIGN(0x1000);
        __STACK_START = .;
        *(.stack .stack.*)
    } > RAM

    /DISCARD/ :
    {
      *(.eh_frame);
    }

}
