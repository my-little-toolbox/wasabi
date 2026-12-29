# Jeu de couleurs « xfce-plus » : choisi dans les préférences, puis le thème du
# bureau change pendant que Wasabi tourne.
T=$HOME/.themes/xfce-plus; mkdir -p "$T"
theme() {
  printf '[Control Panel\\Colors]\r\nButtonFace=%s\r\nButtonText=0 0 0\r\nButtonDkShadow=0 0 0\r\nWindow=255 255 255\r\nWindowText=0 0 0\r\nHilight=%s\r\nHilightText=%s\r\nInfoWindow=255 255 225\r\nInfoText=0 0 0\r\n' \
    "$1" "$2" "$3" > "$T/xfce-plus.theme"
}
theme "216 192 160" "128 0 0" "255 255 255"; pause 2
key ctrl+comma; pause 2
P=$(window "Préférences")
xdotool mousemove --window "$P" 60 70 click 1; pause 1
theme "168 200 168" "248 255 160" "0 0 0"; pause 2
shotwin preferences-xfce-plus "Préférences"
