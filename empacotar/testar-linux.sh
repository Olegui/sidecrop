#!/usr/bin/env bash
# Abre o programa instalado em uma tela virtual, seleciona uma área, copia e confere a imagem.
set -euxo pipefail
fotos=target/pacotes/fotos
mkdir -p "$fotos"
export DISPLAY=:99 LANG=pt_BR.UTF-8
unset WAYLAND_DISPLAY
Xvfb :99 -screen 0 1280x720x24 &
sleep 2
openbox &
sleep 1
xsetroot -solid '#336699'
sidecrop &
programa=$!
sleep 8
import -window root "$fotos/1-aberto.png"
xdotool mousemove 200 150 mousedown 1
for x in 300 400 500 600; do xdotool mousemove $x $((x / 2 + 150)); sleep 0.2; done
xdotool mouseup 1
sleep 1
import -window root "$fotos/2-selecao.png"
xdotool key Return
sleep 2
timeout 10 xclip -selection clipboard -t image/png -o > "$fotos/3-copiado.png"
[ "$(identify -format '%wx%h' "$fotos/3-copiado.png")" = 400x300 ]
[ "$(convert "$fotos/3-copiado.png" -format '%[hex:u.p{200,150}]' info: | cut -c1-6)" = 336699 ]
kill $programa || true
echo "Recorte certo."
