# Thème en relief « Chicago 95 » : disposition plus compacte, tout est
# décalé d'environ 8 points vers le bas.
ADDRESS_Y=97
go ~/Images
click 658 180; move 995 600
shot theme-chicago95
click 25 15; shot chicago95-menu; crop chicago95-menu 520 300
key Escape
click 335 55; click 395 165; move 995 600; key Escape; shot chicago95-defilement
click 335 55; click 395 119; move 995 600
key ctrl+shift+n; pause 1.5; shot chicago95-nouveau-dossier
# La boîte est une fenêtre à part : c'est elle qui a le clavier.
D=$(window "Nouveau dossier"); [ -n "$D" ] && xdotool windowfocus "$D"; key Escape
xdotool windowfocus "$W"; sleep 0.5
click 135 15; click 120 303; pause 2
shotwin chicago95-preferences "Préférences"
P=$(window "Préférences"); [ -n "$P" ] && { xdotool windowfocus "$P"; key Escape; }
xdotool windowfocus "$W"; sleep 0.5
go ~/Projets/outil-rust
click 372 55; pause 3; type "ls -l"; key Return; pause 1; shot chicago95-terminal
# Infobulle de Windows 98 (thème en relief), sur le bouton « Lancer ».
move 958 50; move 963 55; pause 2; shot chicago95-infobulle; crop chicago95-infobulle 460 110 540 20
