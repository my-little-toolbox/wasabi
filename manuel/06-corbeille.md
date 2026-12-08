# 6. La corbeille

[← Sommaire](README.md) · [← Précédent](05-gerer-fichiers.md) · [Suivant →](07-favoris.md)

La **Corbeille** est une racine de l'arborescence, sous le dossier personnel ;
aussi : *Aller à › Corbeille*. C'est la corbeille du bureau (norme
freedesktop, `~/.local/share/Trash`) : les éléments mis à la corbeille par
d'autres applications y apparaissent aussi.

![La corbeille](images/corbeille.png)

Son contenu s'affiche comme un dossier ordinaire : vues, tri, miniatures,
aperçus, ouverture, navigation dans les dossiers jetés. La zone
d'informations montre l'**emplacement d'origine**, la **date de
suppression** et le nom d'origine s'il a changé.

![Menu contextuel dans la corbeille](images/corbeille-clic-droit.png)

| Commande | Où | Effet |
|---|---|---|
| **Restaurer** | Ctrl+R, clic droit, menu Fichier | remet chaque élément à son emplacement d'origine, sous son nom d'origine ; recrée le dossier d'origine s'il a disparu |
| **Supprimer définitivement** | Suppr ou Maj+Suppr, clic droit | supprime l'élément et sa fiche, après confirmation |
| **Vider la corbeille…** | Ctrl+Maj+Suppr, menu Fichier, clic droit sur « Corbeille » ou sur le fond | supprime tout, après confirmation (Entrée ne suffit pas) |

- La restauration ne remplace jamais rien : si un élément du même nom est
  revenu entre-temps à l'emplacement d'origine, la restauration de cet
  élément échoue avec un message.
- Restauration et vidage sont des [actions en arrière-plan](05-gerer-fichiers.md#actions-en-cours)
  (progression, annulation).
- On ne peut rien créer ni coller dans la corbeille, ni en couper ou en
  glisser des éléments au-dehors (utiliser *Restaurer*), ni y déposer
  ailleurs qu'à sa racine dans l'arborescence. Ces commandes sont grisées.
  *Copier* reste possible : la copie collée ailleurs laisse l'élément dans
  la corbeille.
- Seule la corbeille personnelle est affichée ; celles des autres disques
  (clé USB) ne le sont pas encore.
