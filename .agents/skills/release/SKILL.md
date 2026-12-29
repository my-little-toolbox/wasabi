---
name: release
description: Publier une version de Wasabi - packaging/release.py (numéro, metainfo, manuel, nouveautés, branche release/vX.Y.Z et sa pull request de develop vers master), workflow Release (AppImage, étiquette, publication GitHub) et retour à develop. Pour « publie une version », « prépare la release », « passe develop sur master », « quelles sont les nouveautés », « construis le paquet », « la release a échoué ».
---

# Publier une version

Décision 0001. Deux pull requests, le reste est automatique. Fusionner la première
**publie** la version : seulement quand l'utilisateur le dit pour cette version.

0. **Manuel** à jour, captures comprises (skill `manuel`).
1. **Regarder** : `python3 packaging/release.py prepare --dry-run` montre le numéro et
   les nouveautés, sans rien envoyer. Rubrique ou titre à revoir : corriger
   l'étiquette ou le titre de la pull request sur GitHub. Autre numéro :
   `prepare 1.0.0`.
2. **Préparer** : la même commande sans `--dry-run`. Si `develop` change avant la
   fusion, supprimer la branche et recommencer.
3. **Fusionner**, CI verte et avec l'accord de l'utilisateur :
   `gh pr merge <n> --merge --delete-branch`.
4. Le workflow `Release` construit l'AppImage, pose l'étiquette `vX.Y.Z` et publie :
   `gh run watch`, puis `gh release view vX.Y.Z`.
5. **Revenir à develop** : `python3 packaging/release.py finish` ouvre la pull request
   qui y ramène `master` ; la fusionner de même. `prepare` refuse de servir pour la
   version suivante tant que ce n'est pas fait.

`prepare` et `finish` travaillent dans une copie temporaire : la branche et les
changements de l'utilisateur ne bougent pas.

## En cas d'échec

- **L'AppImage échoue** : rien n'est publié. Si la machine de GitHub est en cause,
  `gh run rerun <id> --failed`. Sinon, corriger par une pull request vers `develop`,
  puis `prepare` de nouveau : le numéro est encore libre.
- **La version publiée est mauvaise** : `gh release edit` pour son texte. Ne jamais
  déplacer ni reprendre une étiquette publiée : publier un CORRECTIF.

## Essayer l'AppImage sans publier

Ici : `packaging/linux/appimage/package.sh` (Docker). Sur GitHub :
`gh workflow run release.yml --ref <branche>`, puis `gh run download <id>`. Le
programme montre `X.Y.Z-dev+commit`.
