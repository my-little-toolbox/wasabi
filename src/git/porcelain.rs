//! Découpage de `git status --porcelain=v2 -z`, commun à l'état du dépôt et à
//! celui d'un fichier.

/// Un enregistrement de la sortie.
pub enum Record<'a> {
    /// `# branch.<clé> <valeur>`.
    Branch {
        key: &'a str,
        value: &'a str,
    },
    Change(Change<'a>),
}

/// Une ligne qui décrit un chemin.
pub struct Change<'a> {
    /// `1` (modifié), `2` (renommé ou copié), `u` (conflit), `?` (non suivi),
    /// `!` (ignoré).
    pub kind: u8,
    /// État dans l'index (X) et dans le dossier de travail (Y) ; `.` si
    /// inchangé. `(b'.', b'.')` pour `u`, `?` et `!`.
    pub index: u8,
    pub tree: u8,
    /// Depuis la racine du dépôt.
    pub path: &'a [u8],
    /// Ancien chemin d'un renommage.
    pub original: Option<&'a [u8]>,
}

impl Change<'_> {
    /// Rien ne reste hors de l'index.
    pub fn fully_staged(&self) -> bool {
        matches!(self.kind, b'1' | b'2') && self.tree == b'.'
    }
}

pub fn records(output: &[u8]) -> impl Iterator<Item = Record<'_>> {
    let mut parts = output.split(|&b| b == 0);
    std::iter::from_fn(move || {
        loop {
            let record = parts.next()?;
            if let Some(header) = record.strip_prefix(b"# branch.") {
                let Ok(header) = std::str::from_utf8(header) else {
                    continue;
                };
                if let Some((key, value)) = header.split_once(' ') {
                    return Some(Record::Branch { key, value });
                }
                continue;
            }
            // Nombre de champs qui précèdent le chemin, selon le type de ligne.
            let fields = match record.first() {
                Some(b'1') => 8,
                Some(b'2') => 9,
                Some(b'u') => 10,
                Some(b'?' | b'!') => 1,
                _ => continue,
            };
            let Some(path) = record.splitn(fields + 1, |&b| b == b' ').nth(fields) else {
                continue;
            };
            let (index, tree) = match record {
                [b'1' | b'2', b' ', x, y, ..] => (*x, *y),
                _ => (b'.', b'.'),
            };
            // L'ancien nom d'un renommage suit, dans son propre champ.
            let original = if record[0] == b'2' {
                parts.next()
            } else {
                None
            };
            return Some(Record::Change(Change {
                kind: record[0],
                index,
                tree,
                path,
                original,
            }));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_headers_and_changes() {
        let output = b"# branch.head main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 a a avec espace\0\
2 R. N... 100644 100644 100644 a a R100 neuf\0ancien\0\
u UU N... 100644 100644 100644 100644 a a a conflit\0? piege\0! ignore\0";
        let mut branch = Vec::new();
        let mut changes = Vec::new();
        for record in records(output) {
            match record {
                Record::Branch { key, value } => branch.push((key, value)),
                Record::Change(c) => changes.push(c),
            }
        }
        assert_eq!(branch, [("head", "main"), ("ab", "+2 -1")]);
        let paths: Vec<&[u8]> = changes.iter().map(|c| c.path).collect();
        assert_eq!(
            paths,
            [
                b"avec espace".as_slice(),
                b"neuf",
                b"conflit",
                b"piege",
                b"ignore"
            ]
        );
        assert_eq!(changes[1].original, Some(b"ancien".as_slice()));
        assert_eq!((changes[0].index, changes[0].tree), (b'.', b'M'));
        assert!(!changes[0].fully_staged() && changes[1].fully_staged());
        assert!(!changes[2].fully_staged());
    }
}
