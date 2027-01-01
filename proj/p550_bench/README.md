# p550_bench

Interrupt latency benchmark (`proj/bench/interrupt-bench`) on physical core 0.

| Category     | Details                          |
| ------------ | -------------------------------- |
| Environment  | SiFive HiFive Premier P550       |
| Architecture | RISC-V (64bit, H-extension)      |
| GuestOS      | interrupt-bench (bare-metal S-mode benchmark) |

## 1. Build the development environment

Run from the repository root:

```sh
docker build -f proj/p550_bench/Dockerfile -t violet-p550 .
docker run --rm -it --privileged --security-opt apparmor=unconfined \
  -v "$PWD:/workspaces/Violet" violet-p550 bash
```

The Dockerfile builds the tools and the debug bootchain.

## 2. Install the debug bootloader

Follow the [debug bootloader instructions](../../addon/violet_debug_bootloader/README.md).
Connect the board's USB/JTAG/UART interface. The launchers use `/dev/ttyUSB2`
for the console (115200 baud) and `/dev/ttyUSB3` for management. Adjust the scripts
if your device numbering differs.

## 3. Build and launch

Inside the container, build the benchmark guest first, then Violet, from this directory:

```sh
(cd ../bench/interrupt-bench && cargo build --locked)
cargo build --locked
./tools/run.sh
```

For debugging, use `./tools/debug.sh`;
it uploads the images and leaves the target halted, with GDB on `localhost:3333`.
