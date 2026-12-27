use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

use chrono::Local;

use crate::storage::usage;

pub fn run_collector(interface: &str) {
    let interval_secs: f64 = 5.0;

    let Ok(mut child) = Command::new("nethogs")
        .args(["-t", "-d", "5", interface])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        eprintln!("Failed to start nethogs. Install it with: sudo apt install nethogs");
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };

    let mut history = usage::load_usage();
    let reader = BufReader::new(stdout);
    let mut dirty_ticks = 0u32;

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();

        if trimmed.starts_with("Refreshing:") {
            dirty_ticks += 1;
            // Flush to disk every ~30 seconds (6 ticks * 5s)
            if dirty_ticks >= 6 {
                if let Err(e) = usage::save_usage(&history) {
                    eprintln!("Failed to save usage: {e}");
                }
                dirty_ticks = 0;
            }
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }

        let tx_kbps = parts[1].parse::<f64>().unwrap_or(0.0);
        let rx_kbps = parts[2].parse::<f64>().unwrap_or(0.0);
        if tx_kbps == 0.0 && rx_kbps == 0.0 {
            continue;
        }

        // Convert "/usr/bin/firefox/1234/1000" -> "firefox"
        let segs: Vec<&str> = parts[0].split('/').collect();
        let raw_name = if segs.len() >= 3 {
            segs[segs.len() - 3]
        } else {
            parts[0]
        };
        let app_name = raw_name.trim().to_string();

        let month_key = Local::now().format("%Y-%m").to_string();
        let entry = history
            .monthly_apps
            .entry(month_key)
            .or_default()
            .entry(app_name)
            .or_default();

        entry.rx_bytes += (rx_kbps * 1024.0 * interval_secs) as u64;
        entry.tx_bytes += (tx_kbps * 1024.0 * interval_secs) as u64;
    }
}

pub fn install_systemd_service(interface: &str) -> std::io::Result<()> {
    let exe_path = std::env::current_exe()?;
    let service_content = format!(
        "[Unit]\n\
         Description=avnm per-app monthly network usage collector\n\
         After=network-online.target\n\
         \n\
         [Service]\n\
         ExecStart={} usage --daemon\n\
         Restart=always\n\
         RestartSec=5\n\
         Environment=AVNM_INTERFACE={interface}\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        exe_path.display()
    );

    std::fs::write("/etc/systemd/system/avnm-usage.service", service_content)?;

    crate::backend::command::run_command("systemctl", &["daemon-reload"])?;
    crate::backend::command::run_command("systemctl", &["enable", "--now", "avnm-usage.service"])?;

    Ok(())
}