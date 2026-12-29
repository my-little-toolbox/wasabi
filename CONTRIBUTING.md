# Contribuer

Les [issues](https://github.com/my-little-toolbox/wasabi/issues) sont bienvenues :
défauts, idées, erreurs du manuel. Pour un défaut, indiquer la version (*? › À
propos*), la distribution, le bureau, les étapes, ce qui se passe et ce qui était
attendu.

## Compiler

Prérequis et installation : [README](README.md#lancer).

```bash
cargo run
```

## Branches

`master` est la version publiée, `develop` la prochaine. Le travail se fait dans
une branche créée depuis `develop`, et y revient par une pull request. Pour que Git
refuse les commits et envois directs sur ces deux branches, une fois par clone :

```bash
git config core.hooksPath .githooks
```

Versions et publication :
[décision 0001](docs/decisions/0001-versions-et-publications.md).

## Vérifier

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo test
```

Après un changement de dépendances, aussi `cargo deny check`
([cargo-deny](https://github.com/EmbarkStudios/cargo-deny)).

## Se repérer

- [README](README.md) : fonctionnalités et architecture ;
- [docs/decisions/](docs/decisions/README.md) : les choix et leurs raisons ;
- [manuel/](manuel/README.md) : le manuel, tenu à jour avec le code ;
- [AGENTS.md](AGENTS.md) et `.agents/skills/` : règles et procédures, écrites pour
  l'assistant qui travaille sur le projet.
