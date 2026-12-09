//! Branches locales d'un dépôt, pour le menu de la barre d'état : liste
//! (lecture), passage sur l'une (`git switch`) et suppression
//! (`git branch -D`), ces deux-là seulement à la demande de l'utilisateur.
//! Tout se fait hors du fil de l'interface.

use std::path::Path;

use super::command::Git;

/// Une branche locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Nom court (`main`, `fonction/menu`).
    pub name: String,
    /// La tête du dépôt est sur cette branche.
    pub current: bool,
    /// Des commits de la branche ne sont ni dans la branche courante, ni
    /// sur la branche distante qu'elle suit : la supprimer les perdrait
    /// (hors reflog).
    pub unmerged: bool,
}

/// Branches locales du dépôt qui contient `directory`, par ordre
/// alphabétique. `None` si `git` échoue.
pub fn list(directory: &Path) -> Option<Vec<Branch>> {
    let git = Git::in_directory(directory)?;
    let all = git.run([
        "for-each-ref",
        "--format=%(HEAD)%00%(refname)%00%(upstream)%00%(upstream:track)",
        "refs/heads/",
    ])?;
    // Échoue sans aucun commit (HEAD ne désigne rien) : rien n'est fusionné.
    let merged = git
        .run([
            "for-each-ref",
            "--merged=HEAD",
            "--format=%(refname)",
            "refs/heads/",
        ])
        .unwrap_or_default();
    Some(parse(&all, &merged))
}

fn parse(all: &[u8], merged: &[u8]) -> Vec<Branch> {
    let merged: Vec<&[u8]> = merged.split(|&b| b == b'\n').collect();
    all.split(|&b| b == b'\n')
        .filter_map(|line| {
            let mut fields = line.split(|&b| b == 0);
            let head = fields.next()?;
            let refname = fields.next()?;
            let upstream = fields.next().unwrap_or_default();
            let track = fields.next().unwrap_or_default();
            // Un nom qui n'est pas de l'UTF-8 ne pourrait pas être rendu à `git`.
            let name = std::str::from_utf8(refname.strip_prefix(b"refs/heads/")?).ok()?;
            let ahead = track.windows(5).any(|w| w == b"ahead");
            let pushed = !upstream.is_empty() && track != b"[gone]" && !ahead;
            Some(Branch {
                name: name.to_owned(),
                current: head == b"*",
                unmerged: !merged.contains(&refname) && !pushed,
            })
        })
        .collect()
}

/// Passe sur la branche `name` (`git switch`) : les fichiers du dossier
/// changent. Les modifications non commitées suivent, ou `git` refuse.
/// `Err` : le message de `git`.
pub fn switch(directory: &Path, name: &str) -> Result<(), String> {
    let git = open(directory, name)?;
    // `--no-guess` : jamais de branche créée d'après une branche distante.
    git.try_run(["switch", "--no-guess", name]).map(drop)
}

/// Supprime la branche locale `name`, même non fusionnée : l'interface a
/// prévenu l'utilisateur (`Branch::unmerged`). `git` refuse la branche
/// courante.
pub fn delete(directory: &Path, name: &str) -> Result<(), String> {
    let git = open(directory, name)?;
    git.try_run(["branch", "-D", "--", name]).map(drop)
}

/// Un nom venu de `list` ; refuse ce qui pourrait passer pour une option.
fn open(directory: &Path, name: &str) -> Result<Git, String> {
    if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
        return Err(format!("Nom de branche invalide : « {name} »"));
    }
    Git::in_directory(directory).ok_or_else(|| "Git n'a pas pu être lancé.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branches() {
        let all = b" \0refs/heads/fini\0refs/remotes/origin/fini\0\n\
*\0refs/heads/main\0refs/remotes/origin/main\0[ahead 2]\n\
 \0refs/heads/locale\0\0\n\
 \0refs/heads/poussee\0refs/remotes/origin/poussee\0[behind 1]\n\
 \0refs/heads/en-avance\0refs/remotes/origin/x\0[ahead 1, behind 3]\n\
 \0refs/heads/disparue\0refs/remotes/origin/d\0[gone]\n";
        let merged = b"refs/heads/fini\nrefs/heads/main\n";
        let branches = parse(all, merged);
        let names: Vec<_> = branches.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            ["fini", "main", "locale", "poussee", "en-avance", "disparue"]
        );
        let unmerged: Vec<_> = branches.iter().map(|b| b.unmerged).collect();
        assert_eq!(unmerged, [false, false, true, false, true, true]);
        assert!(branches[1].current);
        assert!(!branches[0].current);
    }

    #[test]
    fn refuses_names_that_look_like_options() {
        let here = Path::new("/");
        assert!(switch(here, "-f").is_err());
        assert!(delete(here, "").is_err());
        assert!(delete(here, "a\nb").is_err());
    }
}
