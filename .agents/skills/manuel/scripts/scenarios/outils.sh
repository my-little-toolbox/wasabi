# Préférences, intégrations, terminal, éditeur.
key ctrl+comma; pause 2
P=$(window "Préférences")
shotwin preferences-couleurs "Préférences"
for t in affichage editeur git integrations systeme; do
  xdotool windowfocus "$P"; key ctrl+Tab; shotwin preferences-$t "Préférences"
done
# Intégration Yarn (expérimentale, décochée par défaut) : cochée pour les
# captures du bouton.
xdotool windowfocus "$P"; key ctrl+shift+Tab
xdotool mousemove --window "$P" 24 121 click 1; sleep 0.5
ferme "Préférences"
go ~/Projets/site-symfony
shot symfony; crop symfony 1000 140
click 988 55; pause 1; shot yarn; crop yarn 1000 180; key Escape; pause 1
go ~/Projets/outil-rust
click 372 55; pause 3; type "ls -l"; key Return; pause 1; shot terminal
key ctrl+shift+t; pause 1; shot terminal-plein-ecran; key ctrl+shift+t; pause 1
# Un deuxième terminal, puis fermé (Ctrl+Maj+W) : la suite reste dans le premier.
key ctrl+shift+Return; pause 3; type "git status -s"; key Return; pause 1; shot terminaux
key ctrl+shift+w; pause 1
click 956 55; pause 15; shot cargo-run
click 500 55; click 489 122; pause 12; shot makefile-cible
# Éditeur (nano) sur notes.md, dans le terminal en plein écran.
go ~/Documents
click 563 180; key ctrl+e; pause 3; shot editeur-terminal
