# 0004. Licences dans l'AppImage

## Décision

Les licences des crates (MIT, BSD, Apache-2.0…) demandent que leur texte accompagne
le programme distribué. L'AppImage les contient, dans `usr/share/licenses` :

- `wasabi/RustCrates.txt` et `wasabi/RustStandardLibrary.html`, écrits à la
  construction par `packaging/notices.py`. Une crate dont le texte manque arrête la
  construction, et avant elle la CI. Les textes que des crates oublient de publier
  sont dans `packaging/notices/` ;
- un dossier par paquet d'AlmaLinux dont une bibliothèque de secours est tirée, et
  `appimage-runtime` pour le runtime statique (`packaging/linux/appimage/licenses/`).
  Une licence introuvable arrête aussi la construction.

`install.sh` installe un programme compilé sur place : rien n'est distribué, il ne
les copie pas.

Wasabi et Cracotte n'ont pas encore de licence.
