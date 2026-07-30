use std::{thread, time::Duration};

use anyhow::{bail, Result};

use crate::i2c::{read, write};

fn sleep_ms(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

// ── RGB strip registers ───────────────────────────────────────────────────────
const RGB_MODE: u8 = 0x90; // 0=static 1=breath 2=loop
const RGB_SPEED: u8 = 0x91; // brightness (static) / speed (breath/loop)
const RGB_R: u8 = 0x92;
const RGB_G: u8 = 0x93;
const RGB_B: u8 = 0x94;
const RGB_LOOP_R0: u8 = 0x95;
const RGB_LOOP_G0: u8 = 0x96;
const RGB_LOOP_B0: u8 = 0x97;
const RGB_LOOP_R1: u8 = 0x98;
const RGB_LOOP_G1: u8 = 0x99;
const RGB_LOOP_B1: u8 = 0x9A;

// ── Status LED registers ──────────────────────────────────────────────────────
const SET_HDD: u8 = 0xA0; // bit-set: HDD / power / network bank
const CLR_HDD: u8 = 0xB0; // bit-clear: same bank
const SET_NVME: u8 = 0xA1; // bit-set: NVMe bank
const CLR_NVME: u8 = 0xB1; // bit-clear: NVMe bank

struct Led {
    set: u8,
    clr: u8,
    w_mask: u8,
    y_mask: u8,
    mode_w: u8,
    mode_y: u8,
}

fn led_info(name: &str) -> Result<Led> {
    let info = match name {
        "power" => Led { set: SET_HDD, clr: CLR_HDD, w_mask: 0x01, y_mask: 0x02, mode_w: 0x50, mode_y: 0x51 },
        "hdd1" => Led { set: SET_HDD, clr: CLR_HDD, w_mask: 0x04, y_mask: 0x08, mode_w: 0x52, mode_y: 0x53 },
        "hdd0" => Led { set: SET_HDD, clr: CLR_HDD, w_mask: 0x10, y_mask: 0x20, mode_w: 0x54, mode_y: 0x55 },
        "network" | "net" => Led { set: SET_HDD, clr: CLR_HDD, w_mask: 0x40, y_mask: 0x80, mode_w: 0x56, mode_y: 0x57 },
        "nvme0" => Led { set: SET_NVME, clr: CLR_NVME, w_mask: 0x01, y_mask: 0x02, mode_w: 0x58, mode_y: 0x59 },
        "nvme1" => Led { set: SET_NVME, clr: CLR_NVME, w_mask: 0x04, y_mask: 0x08, mode_w: 0x5A, mode_y: 0x5B },
        "nvme2" => Led { set: SET_NVME, clr: CLR_NVME, w_mask: 0x10, y_mask: 0x20, mode_w: 0x5C, mode_y: 0x5D },
        "nvme3" => Led { set: SET_NVME, clr: CLR_NVME, w_mask: 0x40, y_mask: 0x80, mode_w: 0x5E, mode_y: 0x5F },
        _ => bail!(
            "unknown device '{name}' — valid: power, hdd0, hdd1, network, nvme0, nvme1, nvme2, nvme3, all"
        ),
    };
    Ok(info)
}

const ALL_DEVICES: &[&str] = &["power", "hdd1", "hdd0", "network", "nvme0", "nvme1", "nvme2", "nvme3"];

// ── Status LED control ────────────────────────────────────────────────────────

pub fn led_on(device: &str, white: bool, yellow: bool) -> Result<()> {
    if device == "all" {
        // Phase 1: prime ALL mode registers before touching any set/clear register.
        // Interleaving mode writes with set/clear writes to the same bank register
        // causes some LEDs to be ignored by the controller.
        for &d in ALL_DEVICES {
            let led = led_info(d)?;
            write(led.mode_w, 0x00)?;
            write(led.mode_y, 0x00)?;
        }
        // Phase 2: accumulate masks per bank, then write once per register.
        let (mut hdd_on, mut hdd_off) = (0u8, 0u8);
        let (mut nvm_on, mut nvm_off) = (0u8, 0u8);
        for &d in ALL_DEVICES {
            let led = led_info(d)?;
            let (on, off) = if led.set == SET_HDD {
                (&mut hdd_on, &mut hdd_off)
            } else {
                (&mut nvm_on, &mut nvm_off)
            };
            if white  { *on  |= led.w_mask; } else { *off |= led.w_mask; }
            if yellow { *on  |= led.y_mask; } else { *off |= led.y_mask; }
        }
        // Let the controller process all mode-register writes before the state writes.
        sleep_ms(20);
        if hdd_on  != 0 { write(SET_HDD,  hdd_on)?;  }
        if hdd_off != 0 { write(CLR_HDD,  hdd_off)?; }
        if nvm_on  != 0 { write(SET_NVME, nvm_on)?;  }
        if nvm_off != 0 { write(CLR_NVME, nvm_off)?; }
    } else {
        let led = led_info(device)?;
        write(led.mode_w, 0x00)?;
        write(led.mode_y, 0x00)?;
        if white  { write(led.set, led.w_mask)?; } else { write(led.clr, led.w_mask)?; }
        if yellow { write(led.set, led.y_mask)?; } else { write(led.clr, led.y_mask)?; }
    }
    Ok(())
}

pub fn led_off(device: &str) -> Result<()> {
    if device == "all" {
        return all_off();
    }
    let led = led_info(device)?;
    write(led.clr, led.w_mask)?;
    write(led.clr, led.y_mask)?;
    Ok(())
}

pub fn status_leds_off() -> Result<()> {
    for reg in 0x50u8..=0x5F {
        write(reg, 0x00)?;
    }
    sleep_ms(20);
    write(CLR_HDD, 0xFF)?;
    write(CLR_NVME, 0xFF)
}

pub fn all_off() -> Result<()> {
    status_leds_off()?;
    rgb_off()
}

// ── RGB strip control ─────────────────────────────────────────────────────────

pub fn rgb_solid(r: u8, g: u8, b: u8, brightness: u8) -> Result<()> {
    write(RGB_MODE, 0)?;
    write(RGB_SPEED, brightness)?;
    write(RGB_R, r)?;
    write(RGB_G, g)?;
    write(RGB_B, b)
}

pub fn rgb_breath(r: u8, g: u8, b: u8, speed: u8) -> Result<()> {
    write(RGB_MODE, 1)?;
    write(RGB_SPEED, speed)?;
    write(RGB_R, r)?;
    write(RGB_G, g)?;
    write(RGB_B, b)
}

pub fn rgb_loop(r0: u8, g0: u8, b0: u8, r1: u8, g1: u8, b1: u8, speed: u8) -> Result<()> {
    write(RGB_MODE, 2)?;
    write(RGB_SPEED, speed)?;
    write(RGB_LOOP_R0, r0)?;
    write(RGB_LOOP_G0, g0)?;
    write(RGB_LOOP_B0, b0)?;
    write(RGB_LOOP_R1, r1)?;
    write(RGB_LOOP_G1, g1)?;
    write(RGB_LOOP_B1, b1)
}

pub fn rgb_off() -> Result<()> {
    write(RGB_MODE, 0)?;
    write(RGB_SPEED, 0)?;
    write(RGB_R, 0)?;
    write(RGB_G, 0)?;
    write(RGB_B, 0)
}

// ── Status query ──────────────────────────────────────────────────────────────

pub fn status() -> Result<()> {
    let mode  = read(0x90)?;
    let level = read(0x91)?;
    let r = read(0x92)?;
    let g = read(0x93)?;
    let b = read(0x94)?;

    if mode == 0 && level == 0 && r == 0 && g == 0 && b == 0 {
        println!("RGB strip  off");
        return Ok(());
    }

    let info = match mode {
        0 => format!("solid  {}  brightness={level}", crate::color::name_for(r, g, b)),
        1 => format!("breath  {}  speed={level}", crate::color::name_for(r, g, b)),
        2 => {
            let r0 = read(0x95)?; let g0 = read(0x96)?; let b0 = read(0x97)?;
            let r1 = read(0x98)?; let g1 = read(0x99)?; let b1 = read(0x9A)?;
            format!("loop  {}\u{2192}{}  speed={level}",
                crate::color::name_for(r0, g0, b0),
                crate::color::name_for(r1, g1, b1))
        }
        n => format!("unknown mode 0x{n:02X}"),
    };
    println!("RGB strip  {info}");
    Ok(())
}
