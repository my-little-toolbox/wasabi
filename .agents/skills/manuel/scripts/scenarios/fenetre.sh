# Fenêtre principale, vues, menus, aperçus.
# Coordonnées valables pour la fenêtre de 1000 × 650 et la démo de demo.sh.
go ~/Images
click 658 180; move 995 600
shot fenetre-principale
click 335 55; shot menu-vue; crop menu-vue 520 230
click 395 165; move 995 600; key Escape; shot tres-grandes-icones
shot defilement
click 335 55; click 395 119; move 995 600
# Glisser-déposer : soleil.png au-dessus du dossier Vacances, puis Échap.
xdotool mousemove 658 285; sleep 0.3; xdotool mousedown 1; sleep 0.2
xdotool mousemove 610 235; sleep 0.2; xdotool mousemove 565 185; sleep 0.8
shot glisser-deposer; key Escape; xdotool mouseup 1; sleep 0.5
click 658 180; key space; shot mode-apercu-image
key Escape
go ~/Projets/outil-rust/src
click 468 180; move 995 600; shot apercu-texte
key space; shot mode-apercu-texte
key Escape
go ~/Projets/outil-rust
# Infobulle, sur le bouton « Lancer ».
move 958 50; move 963 55; pause 2; shot infobulle; crop infobulle 460 110 540 20
click 335 55; click 395 188; move 995 600
click 754 145; move 995 600; shot vue-details
