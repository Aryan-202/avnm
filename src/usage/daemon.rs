use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use chrono::Local;

use crate::{backend::command::run_command, storage::usage};

const SERVICE_PATH: &str = "/etc/systemd/system/avnm-usage.service";
const SERVICE_NAME: &str = "avnm-usage.service";

pub fn run_collector(interface: &str) {
    let interval_secs: f64 = 5.0;
    let running = Arc::new(AtomicBool::new(true));
    let r = Arc::clone(&running);

    // Handle SIGINT (Ctrl+C) and SIGTERM (systemctl stop / reboot)
    let _ = ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    });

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
        if !running.load(Ordering::SeqCst) {
            break;
        }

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

    // Always flush remaining in-memory counts on shutdown
    let _ = child.kill();
    if let Err(e) = usage::save_usage(&history) {
        eprintln!("Failed to flush usage on shutdown: {e}");
    }
}

pub fn install_systemd_service(interface: &str) -> io::Result<()> {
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

    fs::write(SERVICE_PATH, service_content)?;
    run_command("systemctl", &["daemon-reload"])?;
    run_command("systemctl", &["enable", "--now", SERVICE_NAME])?;

    Ok(())
}

pub fn uninstall_systemd_service() -> io::Result<()> {
    // Stop and disable if present (ignore errors if already stopped/disabled)
    let _ = run_command("systemctl", &["disable", "--now", SERVICE_NAME]);

    if Path::new(SERVICE_PATH).exists() {
        fs::remove_file(SERVICE_PATH)?;
    }

    run_command("systemctl", &["daemon-reload"])?;
    Ok(())
}

pub fn is_service_active() -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", SERVICE_NAME])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}