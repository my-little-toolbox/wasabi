//! Propriétés d'un élément (fenêtre « Propriétés ») : ce qui est lu sur le
//! disque, les droits Unix et ce que l'utilisateur demande de changer.
//! Lecture et écriture dans `fs/properties.rs`.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::fs::entry::FileEntry;

/// Un utilisateur ou un groupe : son numéro et son nom (le numéro, en
/// texte, s'il n'a pas de nom).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: u32,
    pub name: String,
}

/// Désigne un élément sur le disque : une modification ne s'applique qu'à
/// celui qui était affiché, pas à un autre mis à sa place entre-temps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    pub device: u64,
    pub inode: u64,
    /// Le numéro d'inode d'un élément supprimé peut resservir aussitôt :
    /// la date de création distingue les deux (`None` si le système de
    /// fichiers ne la retient pas).
    pub created: Option<SystemTime>,
}

/// À qui s'applique un droit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Owner,
    Group,
    Others,
}

impl Who {
    pub const ALL: [Self; 3] = [Self::Owner, Self::Group, Self::Others];

    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Propriétaire",
            Self::Group => "Groupe",
            Self::Others => "Autres",
        }
    }

    /// Décalage de ses trois bits dans le mode.
    fn shift(self) -> u32 {
        match self {
            Self::Owner => 6,
            Self::Group => 3,
            Self::Others => 0,
        }
    }
}

/// Un droit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Execute,
}

impl Access {
    pub const ALL: [Self; 3] = [Self::Read, Self::Write, Self::Execute];

    /// Libellé de la colonne ; pour un dossier, exécuter veut dire y entrer.
    pub fn label(self, folder: bool) -> &'static str {
        match self {
            Self::Read => "Lecture",
            Self::Write => "Écriture",
            Self::Execute if folder => "Accès",
            Self::Execute => "Exécution",
        }
    }

    fn bit(self) -> u32 {
        match self {
            Self::Read => 4,
            Self::Write => 2,
            Self::Execute => 1,
        }
    }
}

const SETUID: u32 = 0o4000;
const SETGID: u32 = 0o2000;
const STICKY: u32 = 0o1000;

/// Droits Unix : les neuf bits `rwxrwxrwx` et les trois bits spéciaux
/// (setuid, setgid, sticky), gardés tels quels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode(pub u32);

impl Mode {
    pub fn new(raw: u32) -> Self {
        Self(raw & 0o7777)
    }

    fn mask(who: Who, access: Access) -> u32 {
        access.bit() << who.shift()
    }

    pub fn allows(self, who: Who, access: Access) -> bool {
        self.0 & Self::mask(who, access) != 0
    }

    pub fn set(&mut self, who: Who, access: Access, allowed: bool) {
        let mask = Self::mask(who, access);
        if allowed {
            self.0 |= mask;
        } else {
            self.0 &= !mask;
        }
    }

    /// `0644`.
    pub fn octal(self) -> String {
        format!("{:04o}", self.0)
    }

    /// `rwxr-sr-t`, comme `ls -l`.
    pub fn symbolic(self) -> String {
        let mut text = String::with_capacity(9);
        for who in Who::ALL {
            text.push(if self.allows(who, Access::Read) {
                'r'
            } else {
                '-'
            });
            text.push(if self.allows(who, Access::Write) {
                'w'
            } else {
                '-'
            });
            let execute = self.allows(who, Access::Execute);
            let special = match who {
                Who::Owner => self.0 & SETUID != 0,
                Who::Group => self.0 & SETGID != 0,
                Who::Others => self.0 & STICKY != 0,
            };
            let letters = if who == Who::Others {
                ('t', 'T')
            } else {
                ('s', 'S')
            };
            text.push(match (execute, special) {
                (true, false) => 'x',
                (false, false) => '-',
                (true, true) => letters.0,
                (false, true) => letters.1,
            });
        }
        text
    }
}

/// Ce que la fenêtre « Propriétés » montre d'un élément.
#[derive(Debug, Clone)]
pub struct Properties {
    /// Icône et type (pour un lien, ceux de sa cible).
    pub entry: FileEntry,
    pub identity: Identity,
    /// L'élément lui-même est un lien symbolique.
    pub is_link: bool,
    /// Dossier (lien vers un dossier compris).
    pub is_folder: bool,
    /// Taille du fichier, en octets.
    pub size: u64,
    /// Nombre d'éléments d'un dossier, s'il a pu être lu.
    pub children: Option<usize>,
    pub modified: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub mode: Mode,
    pub owner: Account,
    pub group: Account,
    /// Propriétaires possibles (root seulement : tous les utilisateurs).
    pub owners: Vec<Account>,
    /// Groupes possibles : ceux de l'utilisateur (tous pour root).
    pub groups: Vec<Account>,
    /// Les droits peuvent changer (propriétaire ou root, hors lien et hors
    /// corbeille).
    pub can_change_mode: bool,
    /// Le groupe peut changer (mêmes conditions).
    pub can_change_group: bool,
    /// Le propriétaire peut changer (root seulement).
    pub can_change_owner: bool,
    /// L'élément est dans la corbeille : rien ne s'y modifie.
    pub in_trash: bool,
}

/// Une demande de modification : ce qui ne change pas est `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub identity: Identity,
    pub mode: Option<Mode>,
    pub owner: Option<u32>,
    pub group: Option<u32>,
}

impl Change {
    /// Ce qui diffère entre `properties` et les valeurs choisies, ou `None`
    /// si rien ne change.
    pub fn between(properties: &Properties, mode: Mode, owner: u32, group: u32) -> Option<Self> {
        let change = Self {
            identity: properties.identity,
            mode: (mode != properties.mode).then_some(mode),
            owner: (owner != properties.owner.id).then_some(owner),
            group: (group != properties.group.id).then_some(group),
        };
        let any = change.mode.is_some() || change.owner.is_some() || change.group.is_some();
        any.then_some(change)
    }
}

/// Propriétés lues pour la fenêtre : élément, résultat de la lecture, et
/// numéro de lecture (une relecture, après une modification, le change).
#[derive(Debug)]
pub struct Sheet {
    pub path: PathBuf,
    pub result: Result<Properties, String>,
    pub revision: u64,
    /// Une modification est en cours d'écriture.
    pub busy: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_sets_bits() {
        let mut mode = Mode::new(0o100644);
        assert_eq!(mode.0, 0o644);
        assert!(mode.allows(Who::Owner, Access::Write));
        assert!(!mode.allows(Who::Group, Access::Write));
        assert!(mode.allows(Who::Others, Access::Read));
        mode.set(Who::Group, Access::Write, true);
        mode.set(Who::Others, Access::Read, false);
        mode.set(Who::Owner, Access::Execute, true);
        assert_eq!(mode.octal(), "0760");
        assert_eq!(mode.symbolic(), "rwxrw----");
    }

    #[test]
    fn special_bits_are_kept_and_shown() {
        assert_eq!(Mode::new(0o4755).symbolic(), "rwsr-xr-x");
        assert_eq!(Mode::new(0o2644).symbolic(), "rw-r-Sr--");
        assert_eq!(Mode::new(0o1777).symbolic(), "rwxrwxrwt");
        assert_eq!(Mode::new(0o1770).symbolic(), "rwxrwx--T");
        let mut mode = Mode::new(0o4755);
        mode.set(Who::Others, Access::Execute, false);
        assert_eq!(mode.octal(), "4754");
    }
}
