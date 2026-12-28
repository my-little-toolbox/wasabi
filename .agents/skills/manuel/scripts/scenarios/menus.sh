# Menus, complétion, favoris, aide.
go ~/Projets/outil-rust
# Menu des branches : clic sur l'état Git de la barre d'état.
click 40 638; move 120 612; pause 1; shot branches; crop branches 520 200 0 450
key Escape
click 500 55; shot makefile; crop makefile 1000 260
key Escape
for m in "25 fichier" "76 edition" "135 affichage" "194 aller-a" "243 favoris"; do
  set -- $m; click $1 15; shot menu-$2; crop menu-$2 520 330; key Escape
done
go ~/Documents
click 849 180; move 995 600; shot apercu-cracotte
key space; shot mode-apercu-cracotte
key Escape
go ~/Documents
rclick 563 180; shot clic-droit; crop clic-droit 860 530
move 604 265; pause 1.5; shot ouvrir-avec; crop ouvrir-avec 860 440
key Escape; key Escape
click 500 97; key ctrl+a; type "~/Images/"; shot autocompletion; crop autocompletion 1000 300
key Escape Escape; move 995 600
click 212 122; shot dossier-favoris; crop dossier-favoris 520 260
key Escape
# Par l'arborescence : xdotool perd parfois l'accent de « Vidéos ».
click 75 290; pause 1
key ctrl+d; shot nouveau-favori; crop nouveau-favori 1000 260
key Escape
# Aide (F1) : fenêtre à part, en (0, 0) sans gestionnaire de fenêtres ;
# livre « La fenêtre principale » ouvert.
key F1; pause 2; click 100 138; pause 1.5; shotwin aide "Aide"
