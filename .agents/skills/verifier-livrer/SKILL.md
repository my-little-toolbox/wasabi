---
name: verifier-livrer
description: Contrôles à passer avant de pousser un changement de Wasabi.
---

# Vérifier et livrer

1. Version : ne pas y toucher, `packaging/release.py` la change à la publication
   (skill `release`).
2. README à jour (fonctionnalités, architecture, limites), `AGENTS.md`
   (architecture, règles), `docs/decisions/` (choix qui engage) et **manuel**
   (`manuel/`, skill `manuel`) : chapitres concernés, captures refaites pour
   tout changement visible. Le manuel est mis à jour en même temps que le code,
   jamais « plus tard ».
3. Contrôles :

   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

   Dépendances changées : aussi `cargo deny check` et
   `python3 packaging/notices.py target/notices` (décisions 0002 et 0004).

4. Toute nouveauté visible : skill `test-visuel`, avec `chicago-95`, `dusk-blue` et
   `underwater`.
5. `cargo build --locked` : `Cargo.lock` doit être à jour. Pas de zip :
   l'utilisateur travaille dans le dépôt.
6. Commit, pull request : skill `pull-request`.
7. Réponse en français, courte : ce qui a changé, comment l'essayer, ce qui a été
   vérifié **et ce qui ne l'a pas été**.

Pour un changement visuel, fournir une capture (celle du manuel convient).

## Liens du manuel

```bash
python3 - <<'EOF'
import re, os, unicodedata
os.chdir("manuel")
def slug(t):
    t = re.sub(r"[`*_]", "", t.strip().lower())
    return re.sub(r"[^\w\- ]", "", t).replace(" ", "-")
anchors = {f: {slug(l.lstrip("#")) for l in open(f) if l.startswith("#")}
           for f in os.listdir(".") if f.endswith(".md")}
for f in anchors:
    for target in re.findall(r"\]\(([^)\s]+)\)", open(f).read()):
        if target.startswith("http"): continue
        path, _, anchor = target.partition("#")
        path = path or f
        if not os.path.exists(path): print(f, "→ manquant :", target)
        elif anchor and path in anchors and anchor not in anchors[path]:
            print(f, "→ ancre inconnue :", target)
EOF
```
