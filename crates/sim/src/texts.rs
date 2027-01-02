//! What the game says: menus, the HUD, and the messages of the rules. All of it is in
//! `assets/data/texts.ron`, in sections, and is asked for by its key, "section.name":
//! `text("menu.back")`, or `say!("hud.units", n = 3)` where something is filled in.

use std::collections::BTreeMap;
use std::sync::{LazyLock, OnceLock};

/// The file as it was when this was built.
pub const EMBEDDED: &str = include_str!("../../../assets/data/texts.ron");

type Texts = BTreeMap<String, String>;

static BUILT_IN: LazyLock<Texts> = LazyLock::new(|| parse(EMBEDDED).expect("texts.ron"));
static CHANGED: OnceLock<Texts> = OnceLock::new();

fn parse(file: &str) -> Result<Texts, String> {
    let sections: BTreeMap<String, Texts> = ron::from_str(file).map_err(|e| e.to_string())?;
    Ok(sections.into_iter().flat_map(|(s, all)| all.into_iter().map(move |(k, t)| (format!("{s}.{k}"), t))).collect())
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

/// Use the texts of this file from now on; whatever it lacks is as it was built in. Only
/// the first call counts, and it has to come before anything is said. Returns what is
/// wrong with the file, if something is.
pub fn load(file: &str) -> Vec<String> {
    let mut texts = match parse(file) {
        Ok(t) => t,
        Err(e) => return vec![format!("texts.ron can't be read, so the texts built in are used: {e}")],
    };
    let mut wrong = vec![];
    texts.retain(|key, text| {
        let Some(own) = BUILT_IN.get(key) else {
            wrong.push(format!("texts.ron: nothing asks for {key}"));
            return false;
        };
        for gap in gaps(text).iter().filter(|g| !gaps(own).contains(g)) {
            wrong.push(format!("texts.ron: {key} has no {{{gap}}}, only: {}", gaps(own).join(", ")));
        }
        true
    });
    let _ = CHANGED.set(texts);
    wrong
}

/// The text of this key.
pub fn text(key: &str) -> &'static str {
    let changed = CHANGED.get().and_then(|t| t.get(key));
    changed.or_else(|| BUILT_IN.get(key)).unwrap_or_else(|| panic!("texts.ron has no {key}"))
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

/// The text of a key with its gaps filled in: `say!("hud.left", ore: ".0" = 12.3)`. What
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
    use std::path::Path;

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
            let Some(text) = BUILT_IN.get(key) else { panic!("texts.ron has no {key}") };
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
        assert_eq!(load("this is no file").len(), 1);
        assert_eq!(text("menu.back"), "Back");
    }
}
