use std::path::{Path, PathBuf};

use gpiocdev::chip::Chip;
use napi::{Error, Result};

const DEFAULT_CHIP: &str = "/dev/gpiochip0";
const SOC_GPIO_LABEL_PREFIX: &str = "pinctrl-bcm2";

pub(crate) fn open_default_chip() -> Result<PathBuf> {
    let path = PathBuf::from(DEFAULT_CHIP);
    match chip_label(&path) {
        Some(label) if label.starts_with(SOC_GPIO_LABEL_PREFIX) => Ok(path),
        Some(label) => Err(Error::from_reason(format!(
            "{DEFAULT_CHIP} is '{label}', expected SoC GPIO controller"
        ))),
        None => Err(Error::from_reason(format!("cannot open {DEFAULT_CHIP}"))),
    }
}

fn chip_label(path: &Path) -> Option<String> {
    Chip::from_path(path)
        .ok()?
        .info()
        .ok()
        .map(|info| info.label)
}
