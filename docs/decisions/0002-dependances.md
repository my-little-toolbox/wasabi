# 0002. Dépendances

## Décision

| Quoi | Comment | Quand |
|---|---|---|
| Failles connues, crates abandonnées ou retirées | `cargo deny check`, base RustSec | dépendances changées dans une pull request ; chaque lundi |
| Licences et provenance | la même commande | idem |
| Nouvelles versions | Dependabot, pull requests groupées vers `develop` | chaque semaine |

- Règles dans `deny.toml`, vérification dans `.github/workflows/dependencies.yml`.
  La vérification du lundi porte sur `master` et `develop`.
- **GitHub lit le calendrier et `.github/dependabot.yml` dans `master`
  seulement** : ils prennent effet à la première publication.
- Les pull requests de Dependabot n'ont pas d'étiquette : « Autres changements ».
- `winit` doit rester à la version d'eframe : il change à la main avec lui.
- Une alerte sans correctif va dans `ignore` de `deny.toml`, avec ce qu'elle
  risque et ce qu'on attend.

### Cracotte

Sa bibliothèque dessine les documents `.crac`. C'est une dépendance Git à un
**commit fixé** dans `Cargo.toml`, et non `path = "../cracotte"` : la CI, le
conteneur de l'AppImage et Dependabot n'ont pas le dépôt voisin, et une version
publiée doit pouvoir être recompilée à l'identique.

- Changer de commit : pousser Cracotte, mettre le nouveau `rev` dans `Cargo.toml`,
  puis `cargo check`.
- Essayer des changements locaux de Cracotte sans rien pousser :

  ```bash
  cargo run --config 'paths=["../cracotte"]'
  ```

  `Cargo.lock` ne change pas. Si Cracotte a de nouvelles dépendances, cargo le
  signale : il faut alors changer de commit.
