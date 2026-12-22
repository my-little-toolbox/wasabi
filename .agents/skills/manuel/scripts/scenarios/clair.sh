# Thème clair : la plupart des captures du manuel.
# Coordonnées valables pour la fenêtre de 1000 × 650 et la démo de demo.sh.
go ~/Images
click 658 175; move 995 600
shot fenetre-principale
click 335 63; shot menu-vue; crop menu-vue 520 230
click 395 157; move 995 600; key Escape; shot tres-grandes-icones
click 335 63; click 395 111; move 995 600
# Glisser-déposer : soleil.png au-dessus du dossier Vacances, puis Échap.
xdotool mousemove 658 280; sleep 0.3; xdotool mousedown 1; sleep 0.2
xdotool mousemove 610 230; sleep 0.2; xdotool mousemove 565 180; sleep 0.8
shot glisser-deposer; key Escape; xdotool mouseup 1; sleep 0.5
click 658 175; key space; shot mode-apercu-image
key Escape
go ~/Projets/outil-rust/src
click 468 172; move 995 600; shot apercu-texte
key space; shot mode-apercu-texte
key Escape
go ~/Projets/outil-rust
click 335 63; click 395 180; move 995 600
click 754 135; move 995 600; shot vue-details
# Menu des branches : clic sur l'état Git de la barre d'état.
click 40 638; move 120 612; pause 1; shot branches; crop branches 520 200 0 450
click 700 400
click 500 50; shot makefile; crop makefile 1000 260
key Escape
click 335 63; click 395 111; move 995 600
for m in "25 fichier" "76 edition" "135 affichage" "194 aller-a" "243 favoris"; do
  set -- $m; click $1 13; shot menu-$2; crop menu-$2 520 300; key Escape
done
click 280 13; click 300 72; shot a-propos
key Escape
go ~/Documents
click 849 172; move 995 600; shot apercu-cracotte
key space; shot mode-apercu-cracotte
key Escape
go ~/Documents
rclick 563 172; shot clic-droit; crop clic-droit 860 530
move 604 257; pause 1.5; shot ouvrir-avec; crop ouvrir-avec 860 440
key Escape; key Escape
click 500 87; key ctrl+a; type "~/Images/"; shot autocompletion; crop autocompletion 1000 300
key Escape Escape; move 995 600
click 212 117; shot dossier-favoris; crop dossier-favoris 520 260
key Escape
go ~/Vidéos
key ctrl+d; shot nouveau-favori; crop nouveau-favori 1000 260
key Escape
go ~/Documents
key ctrl+shift+n; shot nouveau-dossier
key Escape
# Renommer en masse : la règle « Remplacer » a le clavier à l'ouverture.
go ~/Images/Vacances
key ctrl+a; key F2; type "plage"; key Tab; type "Biarritz"; shot renommer-en-masse
key Escape
go ~/Documents
# Propriétés (Alt+Entrée) : fenêtre à part, en (0, 0), qui garde le clavier.
click 563 172; key alt+Return; pause 2
P=$(window "Propri")
shotwin proprietes-general "Propri"
xdotool windowfocus "$P"; key ctrl+Tab; shotwin proprietes-droits "Propri"
xdotool windowfocus "$P"; key Escape; xdotool windowfocus "$W"; sleep 0.5
click 754 172; key shift+Delete; shot confirmation-suppression
key Escape
# Coller sur des noms déjà pris : deux homonymes dans Musique (xdotool
# perd les accents de la barre d'adresse).
printf 'autre\n' > "$HOME/Musique/rapport.txt"
printf 'autre\n' > "$HOME/Musique/notes.md"
key ctrl+a; key ctrl+c; go ~/Musique; key ctrl+v; pause 1.5
move 995 600; shot coller-conflit
key Escape; go ~/Documents
click 135 13; click 120 295; pause 2
P=$(window "Préférences")
shotwin preferences-theme "Préférences"
for t in affichage editeur git integrations; do
  xdotool windowfocus "$P"; key ctrl+Tab; shotwin preferences-$t "Préférences"
done
# Intégration Yarn (expérimentale, décochée par défaut) : cochée pour les
# captures du bouton.
xdotool mousemove --window "$P" 30 124 click 1; sleep 0.5
xdotool windowfocus "$P"; key Escape; xdotool windowfocus "$W"; sleep 0.5
go ~/Projets/site-symfony
shot symfony; crop symfony 1000 130
click 988 50; pause 1; shot yarn; crop yarn 1000 170; click 988 50; pause 1
go ~/Projets/outil-rust
click 372 50; pause 3; type "ls -l"; key Return; pause 1; shot terminal
key ctrl+shift+t; pause 1; shot terminal-plein-ecran; key ctrl+shift+t; pause 1
# Un deuxième terminal, puis fermé (Ctrl+Maj+W) : la suite reste dans le premier.
key ctrl+shift+Return; pause 3; type "git status -s"; key Return; pause 1; shot terminaux
key ctrl+shift+w; pause 1
click 956 50; pause 15; shot cargo-run
click 500 50; click 489 114; pause 12; shot makefile-cible
# Éditeur (nano) sur notes.md, dans le terminal en plein écran.
go ~/Documents
click 563 172; key ctrl+e; pause 3; shot editeur-terminal
key ctrl+x; pause 1; key ctrl+shift+t; pause 1
click 372 50; pause 1
click 194 13; click 207 139; pause 1; move 995 600
click 658 172; move 995 600; shot corbeille
rclick 658 172; shot corbeille-clic-droit
key Escape
# Aide (F1) : fenêtre à part, en (0, 0) sans gestionnaire de fenêtres ;
# livre « La fenêtre principale » ouvert.
key F1; pause 2; click 100 138; pause 1.5; shotwin aide "Aide"
