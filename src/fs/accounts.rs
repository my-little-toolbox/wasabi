//! Utilisateurs et groupes du système, lus dans `/etc/passwd` et
//! `/etc/group` (comptes locaux : un compte d'annuaire, LDAP par exemple,
//! garde son numéro). Lecture dans un fil d'arrière-plan.

use crate::model::properties::Account;

/// Comptes du système.
#[derive(Debug, Default)]
pub struct Accounts {
    pub users: Vec<Account>,
    pub groups: Vec<Account>,
}

impl Accounts {
    pub fn read() -> Self {
        let text = |path| std::fs::read_to_string(path).unwrap_or_default();
        Self {
            users: parse_accounts(&text("/etc/passwd")),
            groups: parse_accounts(&text("/etc/group")),
        }
    }

    pub fn user(&self, id: u32) -> Account {
        named(self.users.iter().find(|u| u.id == id), id)
    }

    pub fn group(&self, id: u32) -> Account {
        named(self.groups.iter().find(|g| g.id == id), id)
    }
}

fn named(found: Option<&Account>, id: u32) -> Account {
    found.cloned().unwrap_or_else(|| Account {
        id,
        name: id.to_string(),
    })
}

/// Lignes de `passwd` (`nom:x:uid:…`) ou de `group` (`nom:x:gid:…`),
/// triées par nom ; une ligne mal formée est ignorée.
fn parse_accounts(text: &str) -> Vec<Account> {
    let mut accounts: Vec<Account> = text.lines().filter_map(parse_account).collect();
    accounts.sort_by(|a, b| a.name.cmp(&b.name));
    accounts
}

/// Nom (1er champ) et numéro (3e champ) d'une ligne de `passwd` ou `group`.
fn parse_account(line: &str) -> Option<Account> {
    if line.starts_with('#') || line.starts_with('+') || line.starts_with('-') {
        return None;
    }
    let mut fields = line.split(':');
    let name = fields.next().filter(|n| !n.is_empty())?;
    let id = fields.nth(1)?.parse().ok()?;
    Some(Account {
        id,
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_users_and_groups() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
                      # commentaire\n\
                      alice:x:1000:1000:Alice,,,:/home/alice:/bin/zsh\n\
                      cassé\n\
                      +nis\n";
        let group = "root:x:0:\nwheel:x:10:alice,bob\nalice:x:1000:\n";
        let accounts = Accounts {
            users: parse_accounts(passwd),
            groups: parse_accounts(group),
        };
        assert_eq!(accounts.users.len(), 2);
        assert_eq!(accounts.user(1000).name, "alice");
        assert_eq!(accounts.user(4242).name, "4242");
        assert_eq!(accounts.group(10).name, "wheel");
        assert_eq!(accounts.group(7).name, "7");
    }
}
