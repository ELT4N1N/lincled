# lincled

CLI tool and systemd daemon for controlling the status LEDs and RGB strip on the **Lincstation N2** via I2C.

The I2C protocol was reverse-engineered from the [original Go binary (`go_8130_led_linux`)](https://github.com/fmiguelmmartins/lincstation_boot/blob/main/led/go_8130_led_linux) that ships with the device. All register mappings are documented in `Complete i2cset LED Control.txt`.

Written using [Claude Code](https://claude.ai/code).

## Hardware

| | |
|---|---|
| I2C bus | 0 (`/dev/i2c-0`) |
| Device address | 0x26 |
| Status LEDs | power, hdd0, hdd1, network, nvme0–nvme3 |
| RGB strip | one strip, registers 0x90–0x9A |

Each status LED has two channels: **white** (normal/idle) and **yellow** (warning/alert).

## Prerequisites

The `i2c-dev` kernel module must be loaded and `/dev/i2c-0` must be accessible:

```sh
sudo modprobe i2c-dev
```

To load it automatically on boot:

```sh
echo i2c-dev | sudo tee /etc/modules-load.d/i2c-dev.conf
```

To use `lincled` without `sudo`, add your user to the `i2c` group:

```sh
sudo usermod -aG i2c $USER   # log out and back in to take effect
```

## Installation

### Debian package (recommended)

```sh
sudo dpkg -i lincled_*.deb
```

Installs the binary to `/usr/local/bin/lincled` and the unit file to `/lib/systemd/system/lincled.service`. The service is **not** enabled or started automatically — enable it manually if desired.

### From source

Requires a [Rust toolchain](https://rustup.rs):

```sh
cargo build --release
sudo install -m755 target/release/lincled /usr/local/bin/lincled
```

## Command reference

### Status LEDs

Valid device names: `power`, `hdd0`, `hdd1`, `network`, `nvme0`, `nvme1`, `nvme2`, `nvme3`, `all`

```sh
lincled led on <device>                    # white channel (default)
lincled led on <device> --color white
lincled led on <device> --color yellow
lincled led on <device> --color both       # both channels simultaneously
lincled led off <device>
```

Calling `lincled led on` or `lincled led off` without a device name prints the full help including the device list.

### Turn everything off

```sh
lincled off                                # all status LEDs + RGB strip
```

### RGB strip

```sh
lincled rgb solid  blue --brightness 200
lincled rgb breath cyan --speed 128
lincled rgb loop   red blue --speed 64
lincled rgb off
lincled rgb status
```

**Color formats** — named colors: `red`, `green`, `blue`, `white`, `yellow`, `cyan`, `magenta`, `orange`, `purple`, `pink`; hex: `#RRGGBB`; function: `rgb(R,G,B)`

**Brightness / speed** — 0–255; default brightness 255, default speed 128

### Daemon

Polls block device and network statistics and flashes the corresponding LED whenever activity is detected. The power LED stays on steadily as a system-running indicator. Designed to run as a systemd service (foreground, no self-daemonisation).

```sh
lincled daemon [OPTIONS]
```

| Option | Default | Description |
|---|---|---|
| `--interval <MS>` | 200 | Polling interval in milliseconds |
| `--nvme0 <DEV>` | `nvme0n1` | Block device for nvme0 LED |
| `--nvme1 <DEV>` | `nvme1n1` | Block device for nvme1 LED |
| `--nvme2 <DEV>` | `nvme2n1` | Block device for nvme2 LED |
| `--nvme3 <DEV>` | `nvme3n1` | Block device for nvme3 LED |
| `--hdd0 <DEV>` | `sda` | Block device for hdd0 LED |
| `--hdd1 <DEV>` | `sdb` | Block device for hdd1 LED |
| `--network <IF>` | `eth0` | Network interface for network LED |

Block devices are read from `/sys/block/<dev>/stat` (reads + writes counter). Network activity is read from `/sys/class/net/<iface>/statistics/`. Devices or interfaces that do not exist are silently ignored — the LED stays off.

On `SIGTERM` or `SIGINT` the daemon turns off all LEDs before exiting.

## Systemd service

The Debian package enables the service automatically. Manual management:

```sh
sudo systemctl enable lincled
sudo systemctl start  lincled
sudo systemctl status lincled
sudo journalctl -u lincled -f
```

To override device names without editing the unit file, use a drop-in:

```sh
sudo systemctl edit lincled
```

```ini
[Service]
ExecStart=
ExecStart=/usr/local/bin/lincled daemon --hdd0 sdb --hdd1 sdc --network enp3s0
```

## Building the Debian package

Requires `dpkg-deb` (`apt install dpkg` or equivalent):

```sh
# Native build (detects host architecture)
./build-deb.sh

# Cross-compile for arm64
rustup target add aarch64-unknown-linux-gnu
./build-deb.sh aarch64-unknown-linux-gnu
```

For arm64 cross-compilation a suitable linker is also needed, e.g. `gcc-aarch64-linux-gnu`. Add to `~/.cargo/config.toml`:

```toml
[target.aarch64-unknown-linux-gnu]
linker = "aarch64-linux-gnu-gcc"
```

## Technical notes

- Each I2C write is followed by a 10 ms delay. The LED controller requires settling time between register writes, particularly when setting mode registers before state registers. This matches the inter-write latency of the original Go binary, which achieved it via subprocess overhead from shelling out to `i2cset`.
- Status LED on/off state is not readable from hardware. Registers 0xA0/0xA1 are bit-set registers and 0xB0/0xB1 are bit-clear registers; reading them back does not reflect the accumulated LED state.
- The Go firmware writes only 0x00 (solid) to the status LED mode registers (0x50–0x5F). The hardware controller may support additional mode values analogous to the RGB strip's mode field (0x90), but none are confirmed by binary analysis of the firmware.
