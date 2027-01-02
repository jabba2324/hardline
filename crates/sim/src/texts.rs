//! What the game says: menus, the HUD, and the messages of the rules. All of it is in
//! `assets/data/texts`, a file for each screen or topic, and is asked for by its file
//! and key: `text("lobby.leave")` is `leave` in `lobby.ron`, and
//! `say!("side_panel.units", units = 3)` fills something in.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

type Texts = BTreeMap<String, String>;

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        /// The files as they were when this was built.
        const FILES: &[(&str, &str)] = &[$(($name, include_str!(concat!("../../../assets/data/texts/", $name, ".ron")))),*];
    };
}

files!["answers", "building", "hud", "lobby", "main_menu", "match_menu", "news", "options", "orders", "places", "server", "side_panel", "units", "words"];

static BUILT_IN: LazyLock<Texts> = LazyLock::new(|| FILES.iter().flat_map(|(name, file)| parse(name, file).unwrap_or_else(|e| panic!("{name}.ron: {e}"))).collect());
static CHANGED: OnceLock<Texts> = OnceLock::new();

/// The texts of a file, with its name before every key.
fn parse(name: &str, file: &str) -> Result<Texts, String> {
    let texts: Texts = ron::from_str(file).map_err(|e| e.to_string())?;
    Ok(texts.into_iter().map(|(k, t)| (format!("{name}.{k}"), t)).collect())
}

/// What is filled into a text, in the order it comes.
fn gaps(text: &str) -> Vec<&str> {
    pieces(text).into_iter().filter_map(Result::err).collect()
}

/// A text in pieces: as it is written, or the name of what belongs there.
fn pieces(text: &str) -> Vec<Result<&str, &str>> {
    let (mut out, mut rest) = (vec![], text);
    while let Some((a, b)) = rest.find('{').and_then(|a| Some((a, a + rest[a..].find('}')?))) {
        if a > 0 {
            out.push(Ok(&rest[..a]));
        }
        out.push(Err(&rest[a + 1..b]));
        rest = &rest[b + 1..];
    }
    if !rest.is_empty() {
        out.push(Ok(rest));
    }
    out
}

/// Use the texts in this folder from now on; whatever it lacks is as it was built in.
/// Only the first call counts, and it has to come before anything is said. Returns what
/// is wrong with the files, if something is.
pub fn load(folder: &Path) -> Vec<String> {
    let (mut texts, mut wrong) = (Texts::new(), vec![]);
    for (name, _) in FILES {
        if let Ok(file) = std::fs::read_to_string(folder.join(name).with_extension("ron")) {
            texts.append(&mut check(name, &file, &mut wrong));
        }
    }
    let _ = CHANGED.set(texts);
    wrong
}

/// What can be used of a file.
fn check(name: &str, file: &str, wrong: &mut Vec<String>) -> Texts {
    let mut texts = parse(name, file).unwrap_or_else(|e| {
        wrong.push(format!("{name}.ron can't be read, so the texts built in are used: {e}"));
        Texts::new()
    });
    texts.retain(|key, text| {
        let Some(own) = BUILT_IN.get(key) else {
            wrong.push(format!("{name}.ron: nothing asks for {key}"));
            return false;
        };
        for gap in gaps(text).iter().filter(|g| !gaps(own).contains(g)) {
            wrong.push(format!("{name}.ron: {key} has no {{{gap}}}, only: {}", gaps(own).join(", ")));
        }
        true
    });
    texts
}

/// The text of this key.
pub fn text(key: &str) -> &'static str {
    let changed = CHANGED.get().and_then(|t| t.get(key));
    changed.or_else(|| BUILT_IN.get(key)).unwrap_or_else(|| panic!("there is no text {key}"))
}

/// The same with its gaps filled in. Use `say!`.
pub fn fill(key: &str, with: &[(&str, String)]) -> String {
    let mut out = String::new();
    for p in pieces(text(key)) {
        match p {
            Ok(t) => out += t,
            Err(gap) => match with.iter().find(|w| w.0 == gap) {
                Some(w) => out += &w.1,
                None => out += &format!("{{{gap}}}"),
            },
        }
    }
    out
}

/// What was filled into a gap of this text, if the message is or has in it what this
/// key says. A server may have other texts than we do, most likely those built in.
pub fn heard<'a>(message: &'a str, key: &str, gap: &str) -> Option<&'a str> {
    [Some(text(key)), BUILT_IN.get(key).map(String::as_str)].into_iter().flatten().find_map(|t| read(message, t, gap))
}

/// Is that what this key says?
pub fn says(message: &str, key: &str) -> bool {
    heard(message, key, "").is_some()
}

fn read<'a>(message: &'a str, text: &str, gap: &str) -> Option<&'a str> {
    let (mut rest, mut open, mut found) = (message, None, "");
    for p in pieces(text) {
        match p {
            Err(name) => open = Some(name),
            Ok(t) => {
                let at = rest.find(t)?;
                if open.take().is_some_and(|n| n == gap) {
                    found = &rest[..at];
                }
                rest = &rest[at + t.len()..];
            }
        }
    }
    Some(if open.is_some_and(|n| n == gap) { rest } else { found })
}

/// The text of a key with its gaps filled in: `say!("hud.iron_ore_left", left: ".0" = 12.3)`. What
/// comes after the colon is how to write a number, as in `format!`.
#[macro_export]
macro_rules! say {
    ($key:literal $(, $name:ident $(: $how:literal)? = $value:expr)* $(,)?) => {
        $crate::texts::fill($key, &[$((stringify!($name), format!(concat!("{", $(":", $how,)? "}"), $value))),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// All sources but those of the tests.
    fn sources(at: &Path, out: &mut String) {
        for f in std::fs::read_dir(at).unwrap().map(|f| f.unwrap().path()) {
            if f.is_dir() {
                sources(&f, out);
            } else if f.extension().is_some_and(|e| e == "rs") && !f.ends_with("texts.rs") {
                *out += &std::fs::read_to_string(f).unwrap();
            }
        }
    }

    #[test]
    fn every_text_is_there_and_is_used() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut all = String::new();
        sources(&root.join("src"), &mut all);
        for c in ["client", "net", "server", "sim"] {
            sources(&root.join("crates").join(c).join("src"), &mut all);
        }
        let words: BTreeSet<&str> = all.split('"').collect();
        for key in BUILT_IN.keys() {
            assert!(words.contains(key.as_str()), "nothing asks for {key}");
        }
        let calls = all.match_indices("text(\"").chain(all.match_indices("say!(\"")).map(|(i, w)| (all[..i].chars().next_back(), &all[i + w.len()..]));
        for (before, call) in calls {
            // Something else with a name like that.
            if before.is_some_and(|c| c == '.' || c == '_' || c.is_alphanumeric()) {
                continue;
            }
            let (key, rest) = call.split_once('"').unwrap();
            let Some(text) = BUILT_IN.get(key) else { panic!("there is no text {key}") };
            // As far as can be told from here, what it needs is given.
            for gap in gaps(text) {
                assert!(rest.contains(&format!(" {gap} = ")) || rest.contains(&format!(" {gap}: \"")), "{key} needs {gap}");
            }
        }
    }

    #[test]
    fn gaps_are_filled_and_read_again() {
        let t = "{name}'s {what} under attack at {q},{r}";
        assert_eq!(gaps(t), ["name", "what", "q", "r"]);
        let m = "Ada's Barracks under attack at 3,-4";
        assert_eq!(read(m, t, "what"), Some("Barracks"));
        assert_eq!((read(m, t, "r"), read(m, t, "name")), (Some("-4"), Some("Ada")));
        assert_eq!(read("Barracks destroyed", t, "what"), None);
        // With something before or after it.
        assert!(read("Barracks is offline. Careful", "is offline", "").is_some());
    }

    #[test]
    fn a_file_with_mistakes_does_no_harm() {
        let mut wrong = vec![];
        assert!(check("lobby", "this is no file", &mut wrong).is_empty() && wrong.len() == 1);
        let texts = check("lobby", r#"{ "leave": "Go {away}", "nonsense": "x", "practice": "ALONE" }"#, &mut wrong);
        assert_eq!(texts.keys().collect::<Vec<_>>(), ["lobby.leave", "lobby.practice"]);
        assert_eq!(wrong.len(), 3, "{wrong:?}");
    }

    #[test]
    fn every_file_is_read() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/texts");
        let mut there: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "ron")).collect();
        there.sort();
        let names: Vec<_> = there.iter().map(|f| f.file_stem().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, FILES.iter().map(|f| f.0).collect::<Vec<_>>());
    }
}
