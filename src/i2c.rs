use std::{thread, time::Duration};

use anyhow::{Context, Result};
use i2cdev::core::I2CDevice;
use i2cdev::linux::LinuxI2CDevice;

const BUS: u8 = 0;
const ADDR: u16 = 0x26;

fn open() -> Result<LinuxI2CDevice> {
    let path = format!("/dev/i2c-{BUS}");
    LinuxI2CDevice::new(&path, ADDR).with_context(|| {
        format!("cannot open {path} — load the i2c-dev kernel module and ensure read/write permission (try: sudo modprobe i2c-dev)")
    })
}

pub fn write(reg: u8, val: u8) -> Result<()> {
    open()?
        .smbus_write_byte_data(reg, val)
        .with_context(|| format!("i2c write failed: reg=0x{reg:02X} val=0x{val:02X}"))?;
    // The LED controller needs time to process each write — matches the ~10 ms
    // inter-write gap that the original binary had via subprocess overhead.
    thread::sleep(Duration::from_millis(10));
    Ok(())
}

pub fn read(reg: u8) -> Result<u8> {
    open()?
        .smbus_read_byte_data(reg)
        .with_context(|| format!("i2c read failed: reg=0x{reg:02X}"))
}
