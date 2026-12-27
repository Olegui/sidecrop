#!/usr/bin/env bash
# Instala pelo .dmg, abre o programa, seleciona uma área, copia e confere a imagem.
set -euxo pipefail
fotos=target/pacotes/fotos
mkdir -p "$fotos"
hdiutil attach -quiet -nobrowse -mountpoint /tmp/sidecrop target/pacotes/Sidecrop_Mac.dmg
cp -R /tmp/sidecrop/Sidecrop.app /Applications/
hdiutil detach -quiet /tmp/sidecrop
lipo -archs /Applications/Sidecrop.app/Contents/MacOS/sidecrop

# Como o usuário abre: o sistema pede a permissão de gravar a tela.
open /Applications/Sidecrop.app
sleep 8
screencapture -x "$fotos/1-pelo-finder.png"
pkill -x sidecrop || echo "Não estava aberto."
sleep 2

# Pelo terminal, que nesta máquina já tem a permissão.
/Applications/Sidecrop.app/Contents/MacOS/sidecrop &
programa=$!
sleep 8
osascript -e 'tell application "System Events" to set frontmost of process "sidecrop" to true'
sleep 1
cat > /tmp/arrastar.swift <<'FIM'
import CoreGraphics
import Foundation
func mandar(_ tipo: CGEventType, _ x: Double, _ y: Double) {
    CGEvent(mouseEventSource: nil, mouseType: tipo, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .left)!
        .post(tap: .cghidEventTap)
    usleep(150_000)
}
mandar(.mouseMoved, 200, 150)
mandar(.leftMouseDown, 200, 150)
for i in 1...4 { mandar(.leftMouseDragged, 200 + 100 * Double(i), 150 + 75 * Double(i)) }
mandar(.leftMouseUp, 600, 450)
FIM
swift /tmp/arrastar.swift
sleep 1
screencapture -x "$fotos/2-selecao.png"
osascript -e 'tell application "System Events" to key code 36'
sleep 3
screencapture -x "$fotos/3-depois.png"
osascript -e 'clipboard info' | tee /tmp/copiado
grep -q "PNGf\|TIFF" /tmp/copiado
osascript -e 'set f to open for access POSIX file "/tmp/copiado.png" with write permission' \
    -e 'write (the clipboard as «class PNGf») to f' -e 'close access f'
cp /tmp/copiado.png "$fotos/4-copiado.png"
sips -g pixelWidth -g pixelHeight /tmp/copiado.png
kill $programa 2>/dev/null || echo "Fechou sozinho depois de copiar."
