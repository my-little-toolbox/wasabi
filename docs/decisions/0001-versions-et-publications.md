# 0001. Versions, publications et mise à jour

## Décision

L'organisation est celle de Kernal Studio, pour Linux seulement.

### Numéros

- Versionnage sémantique, `MAJEUR.MINEUR.CORRECTIF`, en `0.x` pour l'instant. Une
  version avec des nouveautés augmente MINEUR ; avec des corrections seulement,
  CORRECTIF.
- Le numéro est dans `Cargo.toml`. Dans `master`, c'est la version publiée ; dans
  `develop`, la plus petite qui puisse suivre. **Une pull request ne le change
  pas** : `packaging/release.py` s'en charge, avec `Cargo.lock`,
  `manuel/README.md` et le `.metainfo.xml`.
- Une version publiée est le commit de `master` étiqueté `vX.Y.Z`. L'étiquette est
  posée par le workflow, jamais à la main.
- Tout autre programme compilé montre `0.55.0-dev+314c2c0`. Dans le versionnage
  sémantique, `0.55.0-dev` vient avant `0.55.0` : la version publiée lui est donc
  proposée.

`build.rs` donne au programme son commit et s'il est la version publiée, d'après
Git. Dans le conteneur de l'AppImage, sans Git, `package.sh` les transmet par
`WASABI_COMMIT` et `WASABI_TAG`.

### Branches

- `master` est la version publiée, `develop` la prochaine. Les deux ne changent
  que par pull request : vers `develop` depuis toute branche, vers `master`
  depuis `release/vX.Y.Z` seulement (tâche `flow` de la CI). Une règle GitHub
  (« protected ») le garantit, `.githooks/` prévient plus tôt.
- Toujours un commit de fusion, ni *squash* ni *rebase* : les deux branches
  gardent une histoire commune, et `release.py` retrouve les pull requests d'une
  version par leur commit de fusion.

### Publier

1. `release.py prepare` crée `release/vX.Y.Z` depuis `develop` et sa pull request
   vers `master`. Le numéro vient des étiquettes des pull requests.
2. Sa fusion lance `.github/workflows/release.yml` : AppImage, puis étiquette et
   publication. Si l'AppImage échoue, rien n'est publié.
3. `release.py finish` ouvre la pull request qui ramène `master` dans `develop`.

Les nouveautés sont le texte de la publication GitHub : une ligne par pull
request, rangée par étiquette. Pas de fichier CHANGELOG, que chaque pull request
devrait modifier. Les pull requests de publication sont ouvertes avec le compte de
l'utilisateur : GitHub ne lance pas la CI sur celles qu'ouvre un workflow.

### Mise à jour depuis Wasabi

*? › À propos* (`src/update/`, `ui/about.rs`) :

- **Rien n'est demandé à GitHub sans un clic**, ou sans la case « Rechercher au
  démarrage », décochée par défaut (`check_updates`). Au démarrage, seule une
  version plus récente ouvre la boîte. La case est dans cette boîte et non dans
  les préférences : à côté de ce qu'elle concerne.
- **Seule une AppImage est remplacée** (`$APPIMAGE`, si le programme est bien dans
  `$APPDIR`). Compilé ou installé par `install.sh`, Wasabi donne seulement le lien.
- **Le paquet est reconnu à son nom**, `wasabi-X.Y.Z-linux-<arch>.AppImage` : le
  changer empêcherait les anciennes versions de se mettre à jour.
- **Il est vérifié** par la somme SHA-256 que publie GitHub, et pris en HTTPS dans
  ce dépôt seulement. Cela détecte un fichier abîmé, pas une version publiée par
  quelqu'un qui aurait pris le contrôle du dépôt : il faudrait une signature.
- **Il est préparé à côté du fichier**, dans `.wasabi-update-…`, puis renommé : un
  dossier interdit en écriture se voit avant le téléchargement, et tout échec
  laisse l'ancien fichier intact. Le nom et la place du fichier ne changent pas.
- **La relance est refusée** pendant une copie, ou si un programme tourne dans un
  terminal : il serait arrêté.

## Pas fait

Signature des paquets, AppImage aarch64, nouveautés affichées dans Wasabi.
