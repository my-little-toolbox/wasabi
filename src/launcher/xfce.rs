//! Explorateur de XFCE : `xdg-open` et le raccourci « Gestionnaire de
//! fichiers » y suivent la ligne `FileManager=` de `xfce4/helpers.rc`, pas
//! `mimeapps.list`. Elle nomme un fichier de `xfce4/helpers/`, qui dit quoi
//! lancer.

use std::path::Path;

/// Nom du fichier de Wasabi, sans `.desktop`.
pub const ID: &str = "wasabi";
const KEY: &str = "FileManager";
/// Choix que Wasabi a remplacé, à rétablir.
const FORMER: &str = "X-Wasabi-Former=";
/// Caractères que XFCE n'accepte pas dans un chemin.
pub const REFUSED: [char; 3] = [';', '%', '"'];
const COMMAND: &str = "X-XFCE-CommandsWithParameter=";

/// Explorateur choisi. Vide : XFCE prend celui du système.
pub fn choice(rc: &str) -> Option<&str> {
    rc.lines().find_map(value).filter(|id| !id.is_empty())
}

fn value(line: &str) -> Option<&str> {
    let (key, value) = line.split_once('=')?;
    (key.trim() == KEY).then_some(value.trim())
}

/// `rc` avec ce choix, ou sans choix. Les autres lignes ne changent pas.
pub fn with_choice(rc: &str, id: Option<&str>) -> String {
    let mut out: String = rc
        .lines()
        .filter(|line| value(line).is_none())
        .flat_map(|line| [line, "\n"])
        .collect();
    if let Some(id) = id {
        out.insert_str(0, &format!("{KEY}={id}\n"));
    }
    out
}

/// Fichier de Wasabi pour XFCE. `None` si le chemin ne peut pas s'y écrire.
pub fn helper(appimage: &Path, former: Option<&str>) -> Option<String> {
    // Essayé avec XFCE 4.20 : `;` sépare des commandes, `%` commence un code
    // et `"` n'est accepté sous aucune forme.
    let path = appimage
        .to_str()
        .filter(|path| !path.contains(REFUSED) && !path.chars().any(char::is_control))?;
    // Guillemets du shell, sans l'échappement des fichiers `.desktop`.
    let program = format!("'{}'", path.replace('\'', r"'\''"));
    Some(format!(
        "[Desktop Entry]\nVersion=1.0\nType=X-XFCE-Helper\nName=Wasabi\nIcon=wasabi\n\
         X-XFCE-Category={KEY}\nX-XFCE-Commands={program}\n{COMMAND}{program} \"%s\"\n\
         {FORMER}{}\n",
        former.unwrap_or_default()
    ))
}

pub fn former(helper: &str) -> Option<&str> {
    helper
        .lines()
        .find_map(|line| line.strip_prefix(FORMER))
        .filter(|id| !id.is_empty())
}

/// Programme que lance ce fichier : premier mot, à la façon du shell.
pub fn program(helper: &str) -> Option<String> {
    let command = helper.lines().find_map(|line| line.strip_prefix(COMMAND))?;
    let mut program = String::new();
    let mut quote = None;
    let mut chars = command.trim().chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            (c, Some(open)) if c == open => quote = None,
            ('\'' | '"', None) => quote = Some(c),
            ('\\', None | Some('"')) => program.push(chars.next()?),
            (' ' | '\t', None) => break,
            _ => program.push(c),
        }
    }
    (quote.is_none() && !program.is_empty()).then_some(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_the_file_manager() {
        let rc = "WebBrowser=firefox\nFileManager=thunar\n\n";
        assert_eq!(choice(rc), Some("thunar"));
        let ours = with_choice(rc, Some(ID));
        assert_eq!(ours, "FileManager=wasabi\nWebBrowser=firefox\n\n");
        assert_eq!(with_choice(&ours, None), "WebBrowser=firefox\n\n");
        assert_eq!(choice("FileManager=\n"), None);
    }

    #[test]
    fn the_helper_remembers_what_it_replaces() {
        let path = "/home/u/Mes applis/l'$x `é`\\.AppImage";
        let text = helper(Path::new(path), Some("thunar")).unwrap();
        assert_eq!(program(&text).as_deref(), Some(path), "{text}");
        assert_eq!(former(&text), Some("thunar"));
        assert_eq!(former(&helper(Path::new("/w"), None).unwrap()), None);
        for refused in ["/a;b", "/100%", "/a\"b"] {
            assert!(helper(Path::new(refused), None).is_none());
        }
        // Ce qu'écrivent les paramètres de XFCE.
        let by_hand = |command| program(&format!("{COMMAND}{command}\n"));
        assert_eq!(
            by_hand("/w.AppImage \"%s\"").as_deref(),
            Some("/w.AppImage")
        );
        assert_eq!(by_hand("\"/a b\" %s").as_deref(), Some("/a b"));
        assert_eq!(by_hand("'/a"), None);
    }
}
