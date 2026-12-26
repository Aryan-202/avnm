use std::io;

use crate::backend::command::run_command;

pub fn check_ap_sta_support() -> Result<bool, io::Error> {
    let output = run_command("iw", &["phy"])?;
    let mut in_combinations  = false;

    for line in output.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("valid interface combinations:") {
            in_combinations = true;
            continue;
        }

        if in_combinations {
            // stops when we reach the next section
            if !line.starts_with('\t') && !line.starts_with(' ') && !trimmed.is_empty() {
                in_combinations = false;
                continue;
            }

            if trimmed.contains("managed") && trimmed.contains("AP") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}