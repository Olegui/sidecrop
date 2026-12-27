#!/usr/bin/env bash
# Gera o .deb e o .tar.gz em target/pacotes a partir de target/release/sidecrop.
set -euo pipefail
cd "$(dirname "$0")/.."
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
raiz=target/pacotes/deb
rm -rf target/pacotes
install -Dm755 target/release/sidecrop "$raiz/usr/bin/sidecrop"
install -Dm644 assets/logo.svg "$raiz/usr/share/icons/hicolor/scalable/apps/sidecrop.svg"
install -Dm644 assets/logo.png "$raiz/usr/share/icons/hicolor/512x512/apps/sidecrop.png"
install -Dm644 -t "$raiz/usr/share/doc/sidecrop" assets/*-LICENSE
install -Dm644 empacotar/sidecrop.desktop "$raiz/usr/share/applications/sidecrop.desktop"
tar -C "$raiz" --owner=0 --group=0 -czf target/pacotes/Sidecrop_Linux.tar.gz usr

# O dpkg-shlibdeps só vê o que é ligado direto; as outras são abertas com o programa rodando.
mkdir -p target/pacotes/debian "$raiz/DEBIAN"
touch target/pacotes/debian/control
ligadas=$(cd target/pacotes && dpkg-shlibdeps -O deb/usr/bin/sidecrop | sed 's/^shlibs:Depends=//')
abertas="libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libegl1"
cat > "$raiz/DEBIAN/control" <<FIM
Package: sidecrop
Version: $versao
Architecture: amd64
Maintainer: Assan Tech <https://assantech.com.br>
Homepage: https://github.com/Olegui/sidecrop
Section: graphics
Priority: optional
Installed-Size: $(du -sk "$raiz/usr" | cut -f1)
Depends: $ligadas, $abertas
Recommends: xdg-desktop-portal, mesa-vulkan-drivers
Description: Print de tela com marcações
 Seleciona uma área da tela, desenha por cima e copia ou salva em PNG, JPG ou WebP.
FIM
dpkg-deb --root-owner-group --build "$raiz" target/pacotes/Sidecrop_Linux.deb
