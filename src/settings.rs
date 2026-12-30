//! What the player has chosen and should still be so next time: a small file with
//! a line for each.

use bevy::prelude::warn;
use std::path::PathBuf;

fn file() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(target_os = "windows") {
        var("APPDATA")?.join("Hardline")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/Hardline")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?.join("hardline")
    };
    Some(dir.join("settings"))
}

fn find<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == name).map(|(_, v)| v.trim())
}

/// The text with this line changed, or added.
fn with(text: &str, name: &str, value: &str) -> String {
    let others = text.lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != name));
    others.map(|l| format!("{l}\n")).chain([format!("{name} = {value}\n")]).collect()
}

pub fn get(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file()?).ok()?;
    find(&text, name).map(str::to_owned)
}

pub fn set(name: &str, value: &str) {
    let Some(file) = file() else { return };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let saved = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, with(&text, name, value)));
    if let Err(e) = saved {
        warn!("can't save the settings: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_for_each_setting() {
        let text = with(&with("", "title-battle", "off"), "colour", "blue");
        assert_eq!((find(&text, "title-battle"), find(&text, "colour"), find(&text, "sound")), (Some("off"), Some("blue"), None));
        let text = with(&text, "title-battle", "on");
        assert_eq!((find(&text, "title-battle"), text.lines().count()), (Some("on"), 2));
    }
}
