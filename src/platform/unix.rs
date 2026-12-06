use crate::config::{GREEN_MAX_MS, PING_INTERVAL_MS, YELLOW_MAX_MS};
use crate::ping;
use crate::state::{AppState, PingStatus};
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

/// Lightweight, zero-dependency live terminal dashboard for Linux and macOS.
pub fn run() {
    let router = ping::detect_default_gateway();
    let mut state = AppState::new(true, router);

    // Optional CLI argument: `ping_widget 185.x.x.x` or `ping_widget example.com:443`
    if let Some(arg) = std::env::args().nth(1) {
        state.add_custom_server(&arg);
    }

    loop {
        let host = state.current_target().host.clone();
        let name = state.current_target().name.clone();
        let result = ping::measure_ping(&host);
        state.record_result(result);

        if let Some(gw) = state.router_host.clone() {
            state.router_status = ping::measure_ping(&gw);
        }

        let stats = state.stats();
        let (color_code, status_str) = match state.status {
            PingStatus::Online(ms) if ms <= GREEN_MAX_MS => ("\x1b[32m", format!("{ms} ms")),
            PingStatus::Online(ms) if ms <= YELLOW_MAX_MS => ("\x1b[33m", format!("{ms} ms")),
            PingStatus::Online(ms) => ("\x1b[31m", format!("{ms} ms")),
            PingStatus::Offline => ("\x1b[31m", "OFFLINE".to_string()),
            PingStatus::Checking => ("\x1b[37m", "...".to_string()),
        };

        let spark: String = state
            .history
            .iter()
            .rev()
            .take(40)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|s| match s {
                Some(ms) if *ms <= 40 => '▁',
                Some(ms) if *ms <= 80 => '▂',
                Some(ms) if *ms <= 100 => '▄',
                Some(ms) if *ms <= 150 => '▆',
                Some(_) => '▇',
                None => '×',
            })
            .collect();

        print!("\x1b[2J\x1b[H");
        println!("=== Internet Ping Monitor ({host} - {name}) ===");
        println!("Current : {color_code}{status_str}\x1b[0m");
        println!(
            "Stats   : AVG {:?} ms | MIN {:?} | MAX {:?} | JITTER {:?} | LOSS {:.1}%",
            stats.avg_ms.unwrap_or(0),
            stats.min_ms.unwrap_or(0),
            stats.max_ms.unwrap_or(0),
            stats.jitter_ms.unwrap_or(0),
            stats.loss_pct
        );
        println!("History : [{spark}] ({} samples)", stats.count);
        println!("Tip     : Run `ping_widget <your-ip>` to monitor a custom server. Ctrl+C to exit.");
        let _ = io::stdout().flush();

        thread::sleep(Duration::from_millis(PING_INTERVAL_MS));
    }
}
