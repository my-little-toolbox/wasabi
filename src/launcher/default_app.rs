//! Explorateur par défaut : la ligne `inode/directory` de la section
//! `[Default Applications]` d'un `mimeapps.list`.

use crate::apps::desktop_entry::list;

const SECTION: &str = "[Default Applications]";
const MIME: &str = "inode/directory";

/// L'application choisie est-elle `id` ?
pub fn is_default(text: &str, id: &str) -> bool {
    choices(text).first().is_some_and(|first| first == id)
}

/// `text` avec `id` en premier choix, ou sans lui. Les autres choix restent
/// derrière : retirer `id` rend sa place au précédent.
pub fn with_default(text: &str, id: &str, enabled: bool) -> String {
    let mut ids = choices(text);
    ids.retain(|other| other != id);
    if enabled {
        ids.insert(0, id.to_owned());
    }
    let mut line = (!ids.is_empty()).then(|| format!("{MIME}={};\n", ids.join(";")));

    let mut out = String::new();
    let mut inside = false;
    for current in text.lines() {
        if current.trim().starts_with('[') {
            inside = current.trim() == SECTION;
        } else if inside && is_choice(current) {
            continue;
        }
        out += current;
        out.push('\n');
        if inside && let Some(line) = line.take() {
            out += &line;
        }
    }
    if let Some(line) = line {
        if !out.is_empty() {
            out.push('\n');
        }
        out += &format!("{SECTION}\n{line}");
    }
    out
}

fn is_choice(line: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(key, _)| key.trim() == MIME)
}

fn choices(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut ids = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == SECTION;
        } else if inside
            && is_choice(line)
            && let Some((_, value)) = line.split_once('=')
        {
            ids.extend(list(value));
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "wasabi.desktop";

    #[test]
    fn gives_its_place_back_to_the_former_choice() {
        let before = "# à moi\n[Added Associations]\ninode/directory=code.desktop;\n\n\
                      [Default Applications]\ninode/directory=thunar.desktop;\n\
                      text/plain=nano.desktop\n";
        let after = with_default(before, ID, true);
        assert!(is_default(&after, ID));
        assert_eq!(after, before.replace("=thunar", "=wasabi.desktop;thunar"));
        assert_eq!(with_default(&after, ID, true), after);
        assert_eq!(with_default(&after, ID, false), before);
    }

    #[test]
    fn creates_the_section_and_leaves_no_empty_choice() {
        let text = with_default("", ID, true);
        assert_eq!(
            text,
            "[Default Applications]\ninode/directory=wasabi.desktop;\n"
        );
        assert_eq!(with_default(&text, ID, false), "[Default Applications]\n");
        assert_eq!(with_default("", ID, false), "");
        // Une association seulement ajoutée n'est pas un choix par défaut.
        let added = "[Added Associations]\ninode/directory=wasabi.desktop;\n";
        assert!(!is_default(added, ID));
        assert!(with_default(added, ID, true).starts_with(added));
    }
}
