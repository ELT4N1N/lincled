mod color;
mod control;
mod daemon;
mod i2c;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

use control::{all_off, led_off, led_on, rgb_breath, rgb_loop, rgb_off, rgb_solid, status};

/// Lincstation N2 LED controller
///
/// Controls status LEDs (power / hdd0 / hdd1 / network / nvme0-3) and the RGB strip
/// via I2C bus 0, device 0x26. Requires read/write access to /dev/i2c-0.
#[derive(Parser)]
#[command(name = "lincled", version)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Control the RGB strip
    Rgb {
        #[command(subcommand)]
        mode: RgbCmd,
    },
    /// Control individual status LEDs
    Led {
        #[command(subcommand)]
        action: LedCmd,
    },
    /// Turn off all LEDs and the RGB strip
    Off,
    /// Run as a daemon, flashing LEDs on device activity (designed for systemd)
    Daemon {
        /// Polling interval in milliseconds
        #[arg(long, default_value = "200")]
        interval: u64,
        /// Block device for nvme0 LED
        #[arg(long, default_value = "nvme0n1")]
        nvme0: String,
        /// Block device for nvme1 LED
        #[arg(long, default_value = "nvme1n1")]
        nvme1: String,
        /// Block device for nvme2 LED
        #[arg(long, default_value = "nvme2n1")]
        nvme2: String,
        /// Block device for nvme3 LED
        #[arg(long, default_value = "nvme3n1")]
        nvme3: String,
        /// Block device for hdd0 LED
        #[arg(long, default_value = "sda")]
        hdd0: String,
        /// Block device for hdd1 LED
        #[arg(long, default_value = "sdb")]
        hdd1: String,
        /// Network interface for network LED
        #[arg(long, default_value = "eth0")]
        network: String,
    },
}

// ── RGB subcommands ───────────────────────────────────────────────────────────

#[derive(Subcommand)]
enum RgbCmd {
    /// Solid color
    Solid {
        /// Color name (red, green, blue, white, yellow, cyan, magenta, orange, purple, pink)
        /// or hex (#RRGGBB) or rgb(R,G,B)
        color: String,
        /// Brightness 0–255
        #[arg(long, short, default_value = "255")]
        brightness: u8,
    },
    /// Breathing / pulsing effect
    Breath {
        /// Color name or hex (#RRGGBB) or rgb(R,G,B)
        color: String,
        /// Speed 0–255 (higher = faster)
        #[arg(long, short, default_value = "128")]
        speed: u8,
    },
    /// Loop / cycle between two colors
    Loop {
        /// First color
        color0: String,
        /// Second color
        color1: String,
        /// Speed 0–255 (higher = faster)
        #[arg(long, short, default_value = "128")]
        speed: u8,
    },
    /// Turn off the RGB strip
    Off,
    /// Show current RGB strip configuration (reads registers directly)
    Status,
}

// ── LED subcommands ───────────────────────────────────────────────────────────

#[derive(Clone, ValueEnum)]
enum LedColor {
    /// White channel only (normal state)
    White,
    /// Yellow channel only (warning state)
    Yellow,
    /// Both channels (alert state)
    Both,
}

const VALID_DEVICES: [&str; 9] =
    ["power", "hdd0", "hdd1", "network", "nvme0", "nvme1", "nvme2", "nvme3", "all"];

#[derive(Subcommand)]
enum LedCmd {
    /// Turn on a status LED
    #[command(arg_required_else_help = true)]
    On {
        #[arg(value_parser = VALID_DEVICES)]
        device: String,
        /// Which color channel(s) to activate
        #[arg(long, short, default_value = "white")]
        color: LedColor,
    },
    /// Turn off a status LED
    #[command(arg_required_else_help = true)]
    Off {
        #[arg(value_parser = VALID_DEVICES)]
        device: String,
    },
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Cmd::Rgb { mode } => match mode {
            RgbCmd::Solid { color, brightness } => {
                let (r, g, b) = color::parse(&color)?;
                rgb_solid(r, g, b, brightness)?;
            }
            RgbCmd::Breath { color, speed } => {
                let (r, g, b) = color::parse(&color)?;
                rgb_breath(r, g, b, speed)?;
            }
            RgbCmd::Loop { color0, color1, speed } => {
                let (r0, g0, b0) = color::parse(&color0)?;
                let (r1, g1, b1) = color::parse(&color1)?;
                rgb_loop(r0, g0, b0, r1, g1, b1, speed)?;
            }
            RgbCmd::Off => rgb_off()?,
            RgbCmd::Status => status()?,
        },

        Cmd::Led { action } => match action {
            LedCmd::On { device, color } => {
                let (white, yellow) = match color {
                    LedColor::White => (true, false),
                    LedColor::Yellow => (false, true),
                    LedColor::Both => (true, true),
                };
                led_on(&device, white, yellow)?;
            }
            LedCmd::Off { device } => led_off(&device)?,
        },

        Cmd::Off => all_off()?,
        Cmd::Daemon { interval, nvme0, nvme1, nvme2, nvme3, hdd0, hdd1, network } => {
            use daemon::{Monitor, Source};
            daemon::run(vec![
                Monitor { led: "nvme0",   source: Source::Block(nvme0)   },
                Monitor { led: "nvme1",   source: Source::Block(nvme1)   },
                Monitor { led: "nvme2",   source: Source::Block(nvme2)   },
                Monitor { led: "nvme3",   source: Source::Block(nvme3)   },
                Monitor { led: "hdd0",    source: Source::Block(hdd0)    },
                Monitor { led: "hdd1",    source: Source::Block(hdd1)    },
                Monitor { led: "network", source: Source::Net(network)   },
            ], interval)?;
        }
    }

    Ok(())
}
