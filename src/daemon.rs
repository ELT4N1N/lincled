use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::Result;

pub enum Source {
    Block(String),
    Net(String),
}

pub struct Monitor {
    pub led: &'static str,
    pub source: Source,
}

pub fn run(monitors: Vec<Monitor>, interval_ms: u64) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    {
        let r = running.clone();
        ctrlc::set_handler(move || r.store(false, Ordering::SeqCst))?;
    }

    // Power LED on steadily; all others off until activity is detected.
    // RGB strip is left untouched — managed independently.
    crate::control::status_leds_off()?;
    crate::control::led_on("power", true, false)?;

    let mut prev: HashMap<&'static str, u64> =
        monitors.iter().map(|m| (m.led, sample(&m.source))).collect();
    let mut lit: HashMap<&'static str, bool> =
        monitors.iter().map(|m| (m.led, false)).collect();

    loop {
        thread::sleep(Duration::from_millis(interval_ms));
        if !running.load(Ordering::SeqCst) {
            break;
        }
        for m in &monitors {
            let cur = sample(&m.source);
            let active = cur != prev[m.led];
            prev.insert(m.led, cur);
            if active != lit[m.led] {
                *lit.get_mut(m.led).unwrap() = active;
                if active {
                    crate::control::led_on(m.led, true, false)?;
                } else {
                    crate::control::led_off(m.led)?;
                }
            }
        }
    }

    crate::control::status_leds_off()?;
    Ok(())
}

fn sample(source: &Source) -> u64 {
    match source {
        Source::Block(dev)  => block_counter(dev),
        Source::Net(iface)  => net_counter(iface),
    }
}

fn block_counter(dev: &str) -> u64 {
    let Ok(s) = fs::read_to_string(format!("/sys/block/{dev}/stat")) else { return 0 };
    let mut f = s.split_whitespace();
    let reads: u64 = f.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    for _ in 0..3 { f.next(); } // skip reads_merged, sectors_read, ms_reading
    let writes: u64 = f.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    reads.wrapping_add(writes)
}

fn net_counter(iface: &str) -> u64 {
    let stat = |name: &str| -> u64 {
        fs::read_to_string(format!("/sys/class/net/{iface}/statistics/{name}"))
            .ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
    };
    stat("rx_bytes").wrapping_add(stat("tx_bytes"))
}
