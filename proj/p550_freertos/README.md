# p550_freertos

FreeRTOS on physical core 0, using the `vmmode` addon.

| Category     | Details                          |
| ------------ | -------------------------------- |
| Environment  | SiFive HiFive Premier P550       |
| Architecture | RISC-V (64bit, H-extension)      |
| GuestOS      | FreeRTOS (RISC-V_RV64_SiFive_HiFive-Premier-P550_GCC demo) |

## 1. Build the development environment

Run from the repository root:

```sh
docker build -f proj/p550_freertos/Dockerfile -t violet-p550 .
docker run --rm -it --privileged --security-opt apparmor=unconfined \
  -v "$PWD:/workspaces/Violet" violet-p550 bash
```

The Dockerfile builds the tools, guest images and debug bootchain, including the
required FreeRTOS image:

```text
/opt/riscv/FreeRTOS/FreeRTOS/Demo/RISC-V_RV64_SiFive_HiFive-Premier-P550_GCC/build/RTOSDemo.bin
```

## 2. Install the debug bootloader

Follow the [debug bootloader instructions](../../addon/violet_debug_bootloader/README.md).
Connect the board's USB/JTAG/UART interface. The launchers use `/dev/ttyUSB2`
for the console (115200 baud) and `/dev/ttyUSB3` for management. Adjust the scripts
if your device numbering differs.

## 3. Build and launch

Inside the container, run from this directory:

```sh
cargo build --locked
./tools/run.sh
```

For debugging, use `./tools/debug.sh`;
it uploads the images and leaves the target halted, with GDB on `localhost:3333`.
