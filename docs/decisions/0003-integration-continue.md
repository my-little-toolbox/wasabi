# 0003. Intégration continue

## Décision

`.github/workflows/ci.yml`, sur Ubuntu seulement, pour chaque pull request et sur
`develop` après chaque fusion :

- `flow` : seules les branches `release/vX.Y.Z` visent `master` ;
- `test` : formatage, licences des crates, clippy sans avertissement, tests.

Les deux sont exigées pour fusionner. L'AppImage se construit ailleurs (décision
0001), les dépendances se surveillent ailleurs (décision 0002).

**Seule `develop` enregistre le cache** de compilation : GitHub laisse une pull
request lire celui de sa branche de base, jamais celui d'une autre pull request. Un
cache par pull request remplirait les 10 Go du dépôt sans servir. Les pull requests
de publication visent `master` et compilent tout : elles sont rares.

L'interface n'est pas essayée par la CI : captures sous Xvfb à la main (skill
`test-visuel`).
