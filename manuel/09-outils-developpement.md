# 9. Outils de développement

[← Sommaire](README.md) · [← Précédent](08-terminal.md) · [Suivant →](10-git.md)

Selon le dossier affiché, des boutons s'ajoutent à la barre d'outils. Ils
travaillent avec le [terminal intégré](08-terminal.md) ou en arrière-plan.

Les commandes lancées en arrière-plan (`yarn`, `symfony`) reçoivent
l'environnement de votre shell, comme dans un terminal : Wasabi lance une
fois votre shell (`$SHELL`, en connexion et interactif) pour le lire. Un
`PATH` complété dans `~/.zshrc` ou `~/.bashrc` (nvm, `~/.symfony5/bin`…)
est donc pris en compte, même si Wasabi a été ouvert depuis le menu des
applications. Ce relevé sert jusqu'à la fermeture de Wasabi : après avoir
modifié ces fichiers, relancez-le.

Les intégrations « PHP / Symfony » et « Rust / Cargo » sont actives par
défaut et se désactivent dans *Préférences › Intégrations* (voir
[Préférences](11-preferences.md)). L'intégration « JavaScript / Yarn » est
**expérimentale** : désactivée par défaut, elle s'active au même endroit.

## Makefile

Quand le dossier affiché contient un `Makefile` (ou `makefile`,
`GNUmakefile`), un bouton **Makefile** s'ajoute à la barre d'outils. Un clic
déplie la liste des cibles, dans l'ordre du fichier :

![Cibles du Makefile](images/makefile.png)

Choisir une cible affiche le terminal (lancé au besoin) et y tape
`make <cible>` puis Entrée, dès que le shell attend une commande sur une ligne
vide. Si le terminal actif est occupé, un
[nouveau terminal](08-terminal.md#commandes-lancées-par-wasabi) s'ouvre pour
elle. Si le shell n'est pas dans le dossier du Makefile, la commande devient
`make -C '<dossier>' <cible>`. Le dossier est relu à la fin.

![Cible « test » lancée dans le terminal](images/makefile-cible.png)

Les cibles sont lues dans le texte du fichier, sans lancer `make` : seules
celles écrites telles quelles (`build:`, `test lint:`) apparaissent ; pas les
cibles calculées (`$(OBJS):`), les règles génériques (`%.o:`), les cibles
spéciales (`.PHONY:`) ni celles des fichiers inclus.

## Projets Rust : « Lancer »

À la racine d'un projet Rust (dossier qui contient un `Cargo.toml`), un
bouton **Lancer** (icône de lecture et petit crabe) s'ajoute tout au bout de
la barre d'outils. Un clic affiche le terminal et y tape `cargo run`, aux
mêmes conditions qu'une cible du Makefile (un nouveau terminal si l'actif est
occupé) (hors du dossier du projet :
`cargo run --manifest-path '<dossier>/Cargo.toml'`). Le programme s'arrête par
**Ctrl+C** dans le terminal.

![cargo run dans le terminal](images/cargo-run.png)

Le bouton n'apparaît ni dans les sous-dossiers du projet ni dans la corbeille.

## Projets PHP : serveur et proxy Symfony

À la racine d'un projet PHP (dossier qui contient un `composer.json`), deux
boutons s'ajoutent à droite de la barre d'outils : **Serveur** et **Proxy**,
pour la [CLI Symfony](https://symfony.com/download).

![Boutons Serveur et Proxy](images/symfony.png)

Chaque bouton montre un triangle vert (« lancer ») quand le démon est
arrêté, un carré rouge (« arrêter ») quand il tourne, avec un petit éléphant
bleu :

| Bouton | Lancer | Arrêter |
|---|---|---|
| Serveur | `symfony server:start --daemon --dir=<projet>` | `symfony server:stop` |
| Proxy | `symfony proxy:start` | `symfony proxy:stop` |

- Les commandes tournent en arrière-plan, sans le terminal ; le bouton est
  grisé jusqu'à leur résultat. Un échec (port occupé…) s'affiche avec le
  message de la CLI.
- L'état est relu après chaque commande, puis toutes les trois secondes : un
  serveur lancé ou arrêté ailleurs met le bouton à jour tout seul.
- Les démons survivent à la fermeture de Wasabi. Le serveur est propre au
  projet ; le proxy est commun à toute la session.
- Sans la commande `symfony`, les boutons restent grisés.
- Après un redémarrage, un fichier PID du proxy resté en place peut désigner
  un autre processus : Wasabi le supprime avant chaque appel au proxy s'il ne
  désigne pas un `symfony … proxy:start`, pour que `proxy:stop` ne tue pas ce
  processus.

## Projets JavaScript : compiler le front avec Yarn

> **Expérimental.** Cette intégration est désactivée par défaut : cochez
> *JavaScript / Yarn (expérimental)* dans *Préférences › Intégrations* pour
> l'utiliser.

À la racine d'un projet qui contient un `yarn.lock`, un bouton **Compiler**
s'ajoute à droite de la barre d'outils, avec un petit chat bleu qui joue
avec une pelote de laine. Il lance les scripts `build` et `watch` du projet
avec [Yarn](https://yarnpkg.com/).

> **Le `package.json` du projet doit définir les scripts `build` et
> `watch`** : Wasabi lance exactement `yarn build` et `yarn watch`. Un script
> absent fait échouer la commande (`Command "watch" not found`), et le
> message de Yarn s'affiche.

```json
{
    "scripts": {
        "build": "encore production",
        "watch": "encore dev --watch"
    }
}
```

![Bouton Compiler et sa liste](images/yarn.png)

Le bouton a trois visages :

| Icône | Libellé | Un clic… |
|---|---|---|
| marteau | **Compiler** | lance `yarn build` ; le bouton reste grisé jusqu'à la fin |
| infini (∞) | **Surveiller** | lance `yarn watch`, qui recompile à chaque modification |
| carré rouge | **Arrêter** | arrête `yarn watch` ; le bouton redevient **Surveiller** |

Par défaut, le bouton compile. La petite flèche à sa droite déplie une liste
pour changer de mode :

- **Surveiller (yarn watch)** passe en mode surveillance et lance aussitôt
  `yarn watch` : le bouton montre **Arrêter** tant qu'elle tourne, puis
  **Surveiller** une fois arrêtée.
- **Compiler (yarn build)** revient au mode par défaut : une surveillance en
  cours est d'abord arrêtée, puis `yarn build` est lancé.

Les commandes tournent en arrière-plan, sans le terminal, dans le dossier du
projet. Leur sortie n'est pas affichée : en cas d'échec, Wasabi montre ses
dernières lignes. À la fin d'une compilation, le dossier affiché est relu
s'il fait partie du projet.

- Arrêter, c'est terminer le processus : `yarn watch` et tout ce qu'il a lancé
  (node, webpack…) reçoivent le signal d'arrêt, puis sont tués s'ils
  traînent plus de trois secondes.
- Le mode et la surveillance sont propres à chaque projet : une surveillance
  continue quand on change de dossier, et le bouton la retrouve en revenant.
- Fermer Wasabi arrête les surveillances qu'il a lancées.
- Le bouton n'apparaît ni dans les sous-dossiers du projet ni dans la
  corbeille. Un projet Symfony avec un front (Webpack Encore) a à la fois
  les boutons **Serveur**, **Proxy** et **Compiler**.
