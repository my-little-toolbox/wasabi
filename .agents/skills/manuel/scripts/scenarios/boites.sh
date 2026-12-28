# Boîtes de dialogue (fenêtres à part, voir `ferme`), Propriétés, corbeille.
click 251 15; click 300 67; pause 1; shot a-propos; ferme "À propos"
go ~/Documents
key ctrl+shift+n; pause 1; shot nouveau-dossier; ferme "Nouveau dossier"
# Renommer en masse : la règle « Remplacer » a le clavier à l'ouverture.
go ~/Images/Vacances
key ctrl+a; key F2; pause 1; R=$(window "Renommer"); xdotool windowfocus "$R"
type "plage"; key Tab; type "Biarritz"; shot renommer-en-masse; ferme "Renommer"
go ~/Documents
click 563 180; key alt+Return; pause 2
P=$(window "Propri")
shotwin proprietes-general "Propri"
xdotool windowfocus "$P"; key ctrl+Tab; shotwin proprietes-droits "Propri"
ferme "Propri"
click 754 180; key shift+Delete; pause 1; shot confirmation-suppression; ferme "Supprim"
# Coller sur des noms déjà pris : deux homonymes dans Musique (xdotool
# perd les accents de la barre d'adresse).
printf 'autre\n' > "$HOME/Musique/rapport.txt"
printf 'autre\n' > "$HOME/Musique/notes.md"
key ctrl+a; key ctrl+c; go ~/Musique; key ctrl+v; pause 1.5
move 995 600; shot coller-conflit; ferme "Éléments"
click 194 15; click 207 147; pause 1; move 995 600
click 658 180; move 995 600; shot corbeille
rclick 658 180; shot corbeille-clic-droit
key Escape
