<img src="assets/logo.png" alt="" width="96">

# Sidecrop

Print de tela com marcações para Windows, macOS e Linux, e gravação de vídeo no Windows. As ferramentas não cobrem a área
selecionada: a barra fica do lado de fora. Só quando não há espaço, como em tela cheia, ela fica por
cima. Dá para arrastá-la para outro lugar, e ela nunca sai na imagem.

![Seleção de uma área da tela com um retângulo, uma seta e um texto em vermelho; a barra de ferramentas fica logo abaixo dela](docs/captura.png)

## Uso

No Windows, abra o programa uma vez: ele fica na bandeja e o PrintScreen abre a seleção em todos
os monitores. Para fechar, clique no ícone da bandeja e escolha "Sair".

<img src="docs/menu.png" alt="Menu da bandeja: Capturar, Gravar vídeo, Procurar atualizações, Opções e Sair" width="281">

### Opções (só no Windows)

"Opções", no menu da bandeja, troca os atalhos do print e do vídeo, liga e desliga o som dos vídeos, a
abertura com o Windows e a procura por atualizações, e muda o idioma. Para trocar um atalho, clique nele e aperte as teclas novas; Esc
desiste. Letras, números e teclas como Home precisam de Ctrl ou Alt.

<img src="docs/opcoes.png" alt="Janela de opções, com os atalhos, os interruptores e o idioma" width="480">

### Idiomas

Inglês, português, espanhol, francês, alemão, italiano, russo, chinês simplificado e japonês. O programa
segue o idioma do sistema; no Windows, dá para escolher outro no instalador ou em "Opções", no menu da
bandeja. Os textos ficam em `src/idioma.rs` (programa) e `instalador.nsi` (instalador).

No Linux e no macOS, cada execução abre a seleção (veja "Atalho de teclado").

### Recorte

| Ação | Como |
|------|------|
| Selecionar | arrastar, inclusive de um monitor para outro |
| Selecionar o monitor inteiro | Ctrl+A; de novo, todos os monitores |
| Ajustar | arrastar uma borda ou um canto |
| Mover | arrastar o meio, ou setas (1 pixel) |
| Redimensionar em 1 pixel | Shift + setas |
| Copiar | Enter ou Ctrl+C |
| Salvar em PNG, JPG ou WebP | Ctrl+S, e escolher o tipo ou a extensão |
| Fixar na tela | F (veja "Print fixado") |
| Cancelar | Esc (pede confirmação se houver marcações) |

### Marcações

| Ferramenta | Tecla | Detalhe |
|------------|-------|---------|
| Selecionar | V | clicar no miolo de uma forma também a seleciona |
| Retângulo | R | Shift faz um quadrado |
| Elipse | E | Shift faz um círculo |
| Linha | L | Shift trava em ângulos de 45° |
| Seta | S | a ponta fica onde o mouse é solto |
| Texto | T | clicar fora ou Esc conclui; clique duplo edita de novo |

Com qualquer ferramenta, clique em uma marcação para selecioná-la: arraste para mover, puxe os pontos
para redimensionar (no texto, muda o tamanho da letra) e use Delete para apagar.

Cores: 1 a 6. Espessura: G. Desfazer: Ctrl+Z. Refazer: Ctrl+Shift+Z ou Ctrl+Y.
A cor e a espessura valem também para a marcação selecionada, e são lembradas no próximo print.

No macOS, use Cmd no lugar de Ctrl.

### Print fixado

"Fixar" deixa a área selecionada, com as marcações, em uma janela sempre no topo, no mesmo lugar da tela. Serve
para consultar um print enquanto se digita em outro programa. Dá para ter vários ao mesmo tempo.

| Ação | Como |
|------|------|
| Mover | arrastar a imagem |
| Redimensionar | puxar qualquer borda ou canto; ou + e -. A proporção é mantida |
| Copiar | o botão que aparece com o mouse em cima, ou Ctrl+C |
| Salvar | o botão que aparece com o mouse em cima, ou Ctrl+S |
| Fechar | o X que aparece com o mouse em cima, ou Esc |

Os atalhos valem depois de clicar na janela.

### Vídeo (só no Windows)

Shift+PrintScreen, ou "Gravar vídeo" no menu da bandeja, abre a mesma seleção; Enter ou "Gravar" começa.
Durante a gravação ficam na tela um contorno e uma barra com o tempo, que não saem no vídeo. Para terminar,
clique em "Parar" ou aperte Shift+PrintScreen de novo. O arquivo vai para `Vídeos\Sidecrop`, em MP4 (H.264)
a 30 quadros por segundo, com o cursor do mouse e o som do computador (AAC). O PrintScreen continua funcionando.

![Área em gravação, com contorno vermelho e a barra com o tempo e o botão "Parar" logo abaixo](docs/gravacao.png)

A barra pode ser arrastada para qualquer monitor, e fica mais transparente depois de 2 segundos sem o mouse.

- O microfone não é gravado.
- A área mínima é de 160 × 100, e uma menor é ampliada. Se a seleção pega dois monitores, grava só a parte
  do que tem a maior área.
- Termine a gravação antes de atualizar ou remover o programa: o instalador fecha tudo, e o vídeo se perde.
- No Windows 10, o sistema desenha uma borda amarela no monitor gravado.

### Atualizações (só no Windows)

Ao abrir e uma vez por dia, o programa consulta no GitHub qual é a última versão; nada seu é enviado. Se houver
uma nova, "Atualizar para a ..." aparece no menu da bandeja e em "Opções". Ele baixa o instalador, confere a
assinatura, espera terminar um print ou vídeo em andamento, instala e abre de novo. Dá para desligar a procura
em "Opções"; "Procurar atualizações", no menu da bandeja, continua funcionando.

## Instalar no Windows

Baixe o `Sidecrop_Win.exe` da última versão em Releases e abra. Ele instala só para o seu usuário,
sem pedir administrador. Para atualizar, rode o instalador novo; para remover, use Configurações >
Aplicativos.

Para instalar a partir do código, com o [Rust](https://rustup.rs) instalado, rode na pasta do projeto:

    .\instalar.ps1

Ele compila, instala em `%LOCALAPPDATA%\Programs\Sidecrop`, cria o atalho no Menu Iniciar e abre o
programa. Para atualizar, rode de novo. Para remover, desligue "Abrir com o Windows", escolha "Sair" e
apague a pasta e o atalho.

## Instalar no Linux

Para Ubuntu 24.04, Debian 13 ou mais novos, baixe o `Sidecrop_Linux.deb` em Releases e rode na pasta dele:

    sudo apt install ./Sidecrop_Linux.deb

Para remover, `sudo apt remove sidecrop`. Nas outras distribuições, compile a partir do código (veja "Compilar").

## Instalar no macOS

Baixe o `Sidecrop_Mac.dmg` em Releases (macOS 11 ou mais novo, Intel ou Apple Silicon), abra e arraste o
Sidecrop para Aplicativos. Ele não tem certificado da Apple, então a primeira abertura é bloqueada: vá em Ajustes >
Privacidade e Segurança e clique em "Abrir Mesmo Assim". O primeiro print serve só para o
sistema pedir a permissão: aperte Esc, autorize o Sidecrop em Gravação de Tela, no mesmo lugar, e abra de novo.

No Linux e no macOS não há bandeja, opções, vídeo nem atualização automática: cada abertura faz um print. Para
atualizar, instale a versão nova por cima. Veja "Atalho de teclado" para abrir com uma tecla.

## Compilar

    cargo build --release

Para gerar o instalador dos releases, com o [NSIS](https://nsis.sourceforge.io) instalado:

    .\gerar-instalador.ps1

Ele também assina o instalador com a chave em `%USERPROFILE%\.sidecrop\assinatura.key`, que fica fora do
repositório. Sem ela, o arquivo sai sem assinatura, e quem já tem o programa não consegue atualizar para ele.

Os pacotes de Linux e macOS são gerados, testados e anexados pelo GitHub Actions quando um release é publicado
(`.github/workflows/pacotes.yml`).

O executável fica em `target/release/sidecrop`. No Linux são necessários os pacotes de
desenvolvimento listados no README do [xcap](https://github.com/nashaofu/xcap).

## Atalho de teclado

- **Windows:** PrintScreen, ou o que for escolhido em "Opções", enquanto o programa estiver na bandeja. Se a Ferramenta de Captura abrir no
  lugar, desligue o uso da tecla em Configurações > Acessibilidade > Teclado.
- **Linux:** configurações de teclado do GNOME, KDE etc. > atalho personalizado para o executável.
- **macOS:** app Atalhos > "Executar script de shell" > adicionar atalho de teclado.

No Windows, `sidecrop --capturar` abre a seleção uma única vez, sem ficar na bandeja.

## Limites

- No Linux, o processo continua aberto após copiar até outro programa copiar algo.
- No Windows, o processo que deixa o PrintScreen instantâneo ocupa cerca de 240 MB de memória em espera.
- Depois de mudar os monitores (ligar, desligar, trocar a resolução), os dois prints seguintes demoram
  cerca de 1 segundo.
- No macOS e no Linux, só foi testado em máquinas virtuais com um monitor; no Linux, só em X11, não em Wayland.

## Créditos

Criado por Assan Tech: [assantech.com.br](https://assantech.com.br).

Ícones da barra: [MingCute](https://www.mingcute.com), licença Apache 2.0 (`assets/mingcute-LICENSE`).
Fonte da interface: [Inter](https://rsms.me/inter/), licença SIL OFL 1.1 (`assets/inter-LICENSE`).
