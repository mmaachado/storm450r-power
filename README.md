# storm450r-power

`storm450r-power` is a Rust userspace utility for diagnosing and applying a suspend/resume workaround for the Avell STORM 450r with NVIDIA graphics on Linux.

The project is inspired by the practical suspend/power-management flow used by [`system76-power`](https://github.com/pop-os/system76-power), but targets a much narrower use case, machines that resume from suspend with a black screen or an inconsistent GPU state.

## Project Goals

This project aims to provide a small, auditable, machine-focused tool that:

- detects whether the current system matches the supported STORM 450r profile
- inspects the active sleep mode (`s2idle` or `deep`)
- recommends the appropriate NVIDIA power-management module option
- generates the corresponding `modprobe.d` configuration
- verifies whether the NVIDIA suspend/resume systemd units are present

The current implementation is intentionally conservative. It does not try to replace the kernel, install GPU drivers, or patch desktop-environment power settings.

## Why This Is a Userspace Tool

Although this project was motivated by a Linux graphics/power issue, the practical workaround lives in userspace integration:

- NVIDIA kernel module parameters
- systemd suspend/resume units
- initramfs regeneration and distro-specific integration

For that reason, `storm450r-power` starts as a Rust userspace tool rather than a Linux kernel driver.

## Features

- Machine-profile detection via `/sys/class/dmi/id`
- Sleep-mode inspection via `/sys/power/mem_sleep`
- GPU discovery via `/sys/bus/pci/devices`
- NVIDIA suspend/resume unit checks under systemd
- Safe dry-run mode before writing configuration

## Current Behavior

The current decision logic is:

- if the active sleep mode contains `[s2idle]`, use `NVreg_EnableS0ixPowerManagement=1`
- otherwise, use `NVreg_PreserveVideoMemoryAllocations=1`

The generated configuration is written to:

```text
/etc/modprobe.d/storm450r-power.conf
```

## Requirements

Before building or using the project, make sure you have:

- Linux with `systemd`
- the proprietary NVIDIA driver installed
- Rust and Cargo available locally
- root privileges for writing to `/etc/modprobe.d`

Check your Rust toolchain with:

```bash
rustc --version
cargo --version
```

If Rust is not installed yet, the standard setup is:

```bash
curl https://sh.rustup.rs -sSf | sh
source "$HOME/.cargo/env"
```

## Installation

### Install from Source

Clone the repository and build it locally:

```bash
git clone https://github.com/your-user/storm450r-power.git
cd storm450r-power
cargo build --release
```

To install the executable into your local Cargo binary directory:

```bash
cargo install --path .
```

If `$HOME/.cargo/bin` is already in your `PATH`, the binary will be available as:

```bash
storm450r-power
```

### Install as a Binary

If you prefer to install the compiled binary manually after a release build:

```bash
cargo build --release
sudo install -Dm755 target/release/storm450r-power /usr/local/bin/storm450r-power
```

After that, verify the installation with:

```bash
storm450r-power status
```

Note: prebuilt release artifacts are not documented in this repository yet. At the moment, the binary installation flow assumes you build the release binary locally first.

## Build

For a development build:

```bash
cargo build
```

For an optimized release build:

```bash
cargo build --release
```

## Test

Run the automated test suite with:

```bash
cargo test
```

Recommended validation steps during development:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## Usage

Check the current machine state:

```bash
storm450r-power status
```

Print the configuration file that would be generated:

```bash
storm450r-power print-files
```

Preview the changes without writing files:

```bash
storm450r-power apply --dry-run
```

Apply the configuration:

```bash
sudo storm450r-power apply
```

If you are running directly from source instead of an installed binary:

```bash
cargo run --status
cargo run --print-files
cargo run --apply --dry-run
sudo cargo run --apply
```

## Post-Install Steps

After running `apply`, you should still make sure the NVIDIA suspend/resume integration is enabled on the host system:

```bash
sudo systemctl enable nvidia-suspend.service nvidia-resume.service nvidia-hibernate.service
```

Depending on your distribution, rebuild the initramfs as needed:

Arch Linux:

```bash
sudo mkinitcpio -P
```

Fedora:

```bash
sudo dracut --regenerate-all --force
```

Debian/Ubuntu:

```bash
sudo update-initramfs -u
```

Then reboot and validate suspend/resume behavior:

```bash
sudo reboot
```

## Project Status

This is an early-stage project focused on one hardware profile: the Avell STORM 450r with NVIDIA graphics. The current implementation should be treated as a targeted utility and a foundation for future work, not as a general-purpose Linux power-management framework.
