use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc::Sender,
};

#[derive(Debug, Clone)]
pub struct AppUsage {
    pub name: String,
    pub pid: String,
    pub tx_kbps: f64,
    pub rx_kbps: f64,
}

pub fn stream_per_app_usage(interface: &str, tx: Sender<Vec<AppUsage>>) {
    let Ok(mut child) = Command::new("nethogs")
        .args(["-t", "-d", "1", interface])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };

    let reader = BufReader::new(stdout);
    let mut batch: Vec<AppUsage> = Vec::new();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();

        if trimmed.starts_with("Refreshing:") {
            if !batch.is_empty() {
                // Sort highest total bandwidth first
                batch.sort_by(|a, b| {
                    (b.rx_kbps + b.tx_kbps)
                        .partial_cmp(&(a.rx_kbps + a.tx_kbps))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                if tx.send(std::mem::take(&mut batch)).is_err() {
                    let _ = child.kill();
                    return;
                }
            }
            continue;
        }

        // Typical nethogs -t line: "/usr/bin/firefox/1234/1000\t12.34\t56.78"
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 3 {
            let proc_col = parts[0];
            let tx_kbps = parts[1].parse::<f64>().unwrap_or(0.0);
            let rx_kbps = parts[2].parse::<f64>().unwrap_or(0.0);

            if rx_kbps == 0.0 && tx_kbps == 0.0 {
                continue;
            }

            let segs: Vec<&str> = proc_col.split('/').collect();
            let (name, pid) = if segs.len() >= 3 {
                let p = segs[segs.len() - 2].to_string();
                let n = segs[segs.len() - 3].to_string();
                (n, p)
            } else {
                (proc_col.to_string(), "-".to_string())
            };

            batch.push(AppUsage {
                name,
                pid,
                tx_kbps,
                rx_kbps,
            });
        }
    }

    let _ = child.kill();
}