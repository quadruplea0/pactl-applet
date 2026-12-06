use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::ffi::CString;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct AppVolume {
    pub index: u32,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}

pub fn list_app_volumes() -> Result<Vec<AppVolume>, String> {
    Python::attach(|py| {
        let code = CString::new(include_str!("pactl.py")).map_err(|error| error.to_string())?;
        let globals = PyDict::new(py);
        globals
            .set_item("__name__", "pactl")
            .map_err(|error| error.to_string())?;
        py.run(code.as_c_str(), Some(&globals), None)
            .map_err(|error| error.to_string())?;

        let app_volumes = globals
            .get_item("app_volumes")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "pactl.py did not define app_volumes()".to_string())?;

        let apps = app_volumes
            .call0()
            .map_err(|error| error.to_string())?
            .extract::<Vec<(u32, String, f32, bool)>>()
            .map_err(|error| error.to_string())?;

        Ok(apps
            .into_iter()
            .map(|(index, name, volume, muted)| AppVolume {
                index,
                name,
                volume,
                muted,
            })
            .collect())
    })
}

pub fn set_volume(index: u32, percent: f32) -> Result<(), String> {
    let index = index.to_string();
    let percent = format!("{percent:.0}%");
    let output = Command::new("pactl")
        .arg("set-sink-input-volume")
        .arg(&index)
        .arg(&percent)
        .output()
        .map_err(|error| format!("failed to run pactl: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

pub fn set_mute(index: u32, muted: bool) -> Result<(), String> {
    let index = index.to_string();
    let output = Command::new("pactl")
        .arg("set-sink-input-mute")
        .arg(&index)
        .arg(if muted { "1" } else { "0" })
        .output()
        .map_err(|error| format!("failed to run pactl: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
