# UnboundOS

UnboundOS is an experimental, independent operating system project for the
NumWorks N0120 calculator.
UnboundOS is a fork from LibreCalc

<img width="697" height="634" alt="lg_color" src="https://github.com/user-attachments/assets/c9992110-0ae9-4afd-af30-e312ecd3476c" />



*Create by the AI*

## Installation

For installation, you have several options: using the DFU vulnerabilities in the NumWorks recovery mode, or switching the N0120's STM32H7 microcontroller to RDP 0 mode.  
I do not recommend installation via DFU vulnerabilities, as there is an excessively high risk of "bricking" the calculator.  
Instead, I suggest setting the calculator to RDP0 mode—for instance, by using a Raspberry Pi 4. With RDP0, even if something goes wrong during the installation process, you can still recover the calculator; whereas with a DFU vulnerability, that is not always guaranteed.  


## Apps

Do you have the application's .vin ready to flash? you can go to the online tool to flash (ONLY works for UnboundOS, ABI 1.0 minimum) available [here](https://unboundos.charles-elie.fr/)  

Are you a developer and would you like to port your app to UnboundOS? see the example app [here](https://github.com/InformatiquePro/UnboundOS/tree/dev/examples/hello-world)  
*Note : many LibreCalc apps can be compatible, the basics being the same. However, a compatibility check remains necessary.*

## Themes
You can flash LCTH v1/v2 `.theme` bundles and LCTH v3 `.themes` bundles (up to 1 MiB) using the [web-based flasher](https://unboundos.charles-elie.fr/).
Do you want to create your own theme? 
Do you want to create your themes graphically? You can try out the [web-based editor](https://unboundos.charles-elie.fr/editor/).  
If you are using Firefox, you must enable `dom.webgpu.enabled` as well as `gfx.webrender.all` (You can enable this in about:config).  
If you are using Chromium-based navigator, you must enable `enable-vulkan`, `pdf-use-skia-renderer` and `skia-graphite` (You can enable this in chrome://flags).  

If you want to create and dev your theme, see the example and learn how to build one [here](https://github.com/InformatiquePro/UnboundOS/tree/dev/themes).  

## NWA
UnboundOS is now compatible with NWA with some bugs, and a long transfer but it works now!  
you can flash the nwa app from the [online flasher](https://unboundos.charles-elie.fr/)  

## Workspace
- `bootloader/` is the bootloader that lives in the internal flash. Its goal is to boot the kernel from external flash, and to provide a DFU interface for flashing.
- `kernel/` is the kernel that lives in the external flash. It is responsible for providing safe access to the hardware for the userspace.
- `hardware/` is the shared hardware library.

## Requirements for build

All UnboundOS builds are created on Manjaro Linux. They should work on any Linux distribution, but not on Windows or macOS.  

- Rustup
- GNU Make
- Python 3
- `arm-none-eabi-gcc`, for the computer algebra system ([Eigenmath](vendor/eigenmath/README.md), in C)

Rustup reads `rust-toolchain.toml` and installs the pinned compiler, formatter,
linter, editor engine, and Cortex-M target.

## Build

```sh
make all
```

This creates:

- `build/librecalc-bootloader.{elf,bin}`
- `build/librecalc-bootloader-table.bin`
- `build/librecalc-bootloader.dfu`, containing the bootloader and its matching Epsilon call table.
- `build/librecalc-kernel.{elf,bin}`
- `build/librecalc.dfu`, containing all three images.
- `build/librecalc-ext.dfu`, containing all except for the bootloader.

Build only the bootloader with `make bootloader`, or builtin apps + the kernel with `make kernel`.

Use `build/librecalc-bootloader.dfu` to update the bootloader and call table together
while keeping the external firmware.

## Emulator and visual tests

UnboundOS runs in the [N0120 emulator](https://github.com/NumCrack/N0120-Emulator/).
Clone it next to this repository, then:

```sh
make emulator      # build ../N0120-Emulator
make run           # open build/librecalc.dfu in the emulator (set Keyboard: Revised)
make visual-test   # replay tests/visual/scenarios.txt and compare screenshots
```

See [AGENTS.md](AGENTS.md) for headless screenshots, GDB, and known emulator limitations.

## License

UnboundOS is licensed under the GNU General Public License version 3 only.
See [LICENSE](LICENSE).


The UnboundOS Project is not affiliated with, or endorsed by NumWorks SAS.

## Exam

UnboundOS is not intended for use during examinations and therefore does not comply with the French circular 2015-178.  
We are not responsible for any fraudulent use of UnboundOS.  
  
*Note : UnboundOS is do with AI*  
<img width="590" height="93" alt="lg_black_name" src="https://github.com/user-attachments/assets/8f7aa0a8-169b-48fa-aacd-974c193a08ec" />


