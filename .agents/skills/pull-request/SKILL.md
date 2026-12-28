---
name: pull-request
description: Méthode Git de Wasabi - master est la version publiée, develop la prochaine, et les deux ne changent que par pull request. Issue, branche depuis develop, commits, pull request et son étiquette (qui décide du prochain numéro et de la rubrique des nouveautés), CI, fusion, hooks locaux (.githooks). À lire avant tout changement qui sera committé, et pour « ouvre une issue », « fais une branche », « commite », « pousse », « ouvre la PR », « fusionne », « la CI est rouge ». Pour publier une version, skill release.
---

# D'un changement à develop

`master` = version publiée. `develop` = tout ce qui a été fait depuis. Jamais de
commit ni d'envoi direct : une branche depuis `develop`, puis une pull request vers
`develop`. Seules les branches `release/vX.Y.Z` vont sur `master` (skill
`release`). Décision 0001.

1. **Hooks**, une fois par clone : `git config core.hooksPath .githooks`. Ne jamais
   les contourner par `--no-verify`.
2. **Issue** pour chaque changement, même petit : `gh issue create`, en français,
   sans donnée personnelle. Un choix qui engage (comportement, format, outils,
   méthode) s'écrit dans `docs/decisions/`, dans la même pull request.
3. **Branche** `<type>/<issue>-<nom>` (`feat/12-onglets`, `fix/15-corbeille`,
   `docs/…`, `ci/…`) : `git fetch origin && git switch -c fix/15-corbeille --no-track origin/develop`.
   `release/` est réservé. Si l'utilisateur a des changements en cours, ne pas les
   emporter : `git worktree add` dans un autre dossier.
4. **Avant de pousser** : skill `verifier-livrer`. Ne pas toucher au numéro de
   version : `packaging/release.py` le fait.
5. **Pull request** : `gh pr create --base develop --label <étiquette>`, avec
   `Closes #15` dans son texte (ce mot anglais : GitHub et `release.py` le cherchent).
   - Son titre est la ligne des nouveautés : en français, pour l'utilisateur
     (« Ouvrir plusieurs dossiers en onglets »), pas pour le développeur.
   - Son étiquette :

     | Étiquette | Rubrique | Version |
     |---|---|---|
     | `enhancement` | Nouveautés | MINEUR |
     | `bug` | Corrections | CORRECTIF |
     | `documentation` | Documentation | CORRECTIF |
     | aucune | Autres changements | CORRECTIF |

6. **CI** : `flow` et `test` sont exigées. `dependencies.yml` s'ajoute quand
   `Cargo.toml`, `Cargo.lock` ou `deny.toml` changent (décision 0002). Corriger ce
   qui est rouge ; ne relancer une tâche que si la machine de GitHub est en cause.
7. **Fusion**, quand l'utilisateur la demande : `gh pr merge <n> --merge --delete-branch`.
   Toujours un commit de fusion, jamais *squash* ni *rebase* : `release.py`
   retrouve ainsi le contenu d'une version.
8. **Marquer les issues** closes par la pull request, une fois fusionnée :
   `gh issue edit <n> --add-label "pending release"`. Elles restent ouvertes
   jusqu'à la publication. Ce qui reste à faire :
   `gh issue list --search '-label:"pending release"'`.
