use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const BACKLIGHT_DIR: &str = "/sys/class/backlight";

/// Step size as a fraction of max brightness (10%).
const STEP_FRACTION: u64 = 10;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let device = find_backlight_device()?;
    println!("Using backlight device: {}", device.display());

    let brightness_path = device.join("brightness");
    let max_path = device.join("max_brightness");

    let current = read_value(&brightness_path)?;
    let max = read_value(&max_path)?;

    if max == 0 {
        return Err(format!(
            "invalid max_brightness (0) in {}",
            max_path.display()
        ));
    }

    // Compute a step of ~10% of max, but always at least 1 so it makes progress.
    let step = (max * STEP_FRACTION / 100).max(1);
    let new = (current + step).min(max);

    write_value(&brightness_path, new)?;

    let old_pct = percentage(current, max);
    let new_pct = percentage(new, max);

    if new == current {
        println!("Brightness already at maximum: {current}/{max} ({new_pct}%)");
    } else {
        println!(
            "Brightness increased: {current}/{max} ({old_pct}%) -> {new}/{max} ({new_pct}%)"
        );
    }

    Ok(())
}

/// Auto-detect the first available backlight device under `/sys/class/backlight`.
fn find_backlight_device() -> Result<PathBuf, String> {
    let entries = fs::read_dir(BACKLIGHT_DIR).map_err(|e| {
        format!("cannot read backlight directory {BACKLIGHT_DIR}: {e}")
    })?;

    // Collect device names so we can pick deterministically (sorted by name).
    let mut devices: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("error reading entry in {BACKLIGHT_DIR}: {e}"))?;
        let path = entry.path();
        // A valid backlight device exposes a `brightness` file.
        if path.join("brightness").exists() {
            devices.push(path);
        }
    }

    devices.sort();

    devices.into_iter().next().ok_or_else(|| {
        format!("no backlight device found under {BACKLIGHT_DIR}")
    })
}

/// Read and parse an unsigned integer value from a sysfs file.
fn read_value(path: &Path) -> Result<u64, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| describe_io_error("read", path, &e))?;
    let trimmed = raw.trim();
    trimmed
        .parse::<u64>()
        .map_err(|e| format!("cannot parse '{trimmed}' in {}: {e}", path.display()))
}

/// Write an unsigned integer value to a sysfs file.
fn write_value(path: &Path, value: u64) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| describe_io_error("open for writing", path, &e))?;
    file.write_all(value.to_string().as_bytes())
        .map_err(|e| describe_io_error("write", path, &e))?;
    Ok(())
}

/// Produce a friendly error message, adding a hint for permission problems.
fn describe_io_error(action: &str, path: &Path, e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::PermissionDenied {
        format!(
            "permission denied trying to {action} {}: try running with sudo",
            path.display()
        )
    } else {
        format!("failed to {action} {}: {e}", path.display())
    }
}

/// Compute a rounded percentage of `value` relative to `max`.
fn percentage(value: u64, max: u64) -> u64 {
    if max == 0 {
        0
    } else {
        // Round to nearest integer percent.
        (value * 100 + max / 2) / max
    }
}
