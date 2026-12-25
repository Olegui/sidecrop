# Sidecrop

Print de tela com marcações para Windows, macOS e Linux. Nenhuma ferramenta cobre a área
selecionada: a barra fica sempre do lado de fora e, se não houver espaço, não aparece.

## Uso

No Windows, abra o programa uma vez: ele fica na bandeja e o PrintScreen abre a seleção em todos
os monitores. Para fechar, clique no ícone da bandeja e escolha "Sair".
No mesmo menu, "Abrir com o Windows" liga e desliga a abertura automática.

No Linux e no macOS, cada execução abre a seleção (veja "Atalho de teclado").

### Recorte

| Ação | Como |
|------|------|
| Selecionar | arrastar |
| Ajustar | arrastar uma borda ou um canto |
| Mover | arrastar o meio, ou setas (1 pixel) |
| Redimensionar em 1 pixel | Shift + setas |
| Copiar | Enter ou Ctrl+C |
| Salvar em PNG | Ctrl+S |
| Cancelar | Esc (pede confirmação se houver marcações) |

### Marcações

| Ferramenta | Tecla | Detalhe |
|------------|-------|---------|
| Selecionar | V | mover, puxar os pontos, Delete apaga |
| Retângulo | R | Shift faz um quadrado |
| Elipse | E | Shift faz um círculo |
| Linha | L | Shift trava em ângulos de 45° |
| Seta | S | a ponta fica onde o mouse é solto |
| Texto | T | clicar fora ou Esc conclui; clicar em um texto pronto o edita |

Cores: 1 a 6. Espessura: G. Desfazer: Ctrl+Z. Refazer: Ctrl+Shift+Z ou Ctrl+Y.
A cor e a espessura valem também para a marcação selecionada, e são lembradas no próximo print.

No macOS, use Cmd no lugar de Ctrl.

## Instalar no Windows

Com o [Rust](https://rustup.rs) instalado, rode na pasta do projeto:

    .\instalar.ps1

Ele compila, instala em `%LOCALAPPDATA%\Programs\Sidecrop`, cria o atalho no Menu Iniciar e abre o
programa. Para atualizar, rode de novo. Para remover, desligue "Abrir com o Windows", escolha "Sair" e
apague a pasta e o atalho.

## Compilar

    cargo build --release

O executável fica em `target/release/sidecrop`. No Linux são necessários os pacotes de
desenvolvimento listados no README do [xcap](https://github.com/nashaofu/xcap).
No macOS, autorize o programa em Ajustes > Privacidade e Segurança > Gravação de Tela.

## Atalho de teclado

- **Windows:** PrintScreen, enquanto o programa estiver na bandeja. Se a Ferramenta de Captura abrir no
  lugar, desligue o uso da tecla em Configurações > Acessibilidade > Teclado.
- **Linux:** configurações de teclado do GNOME, KDE etc. > atalho personalizado para o executável.
- **macOS:** app Atalhos > "Executar script de shell" > adicionar atalho de teclado.

No Windows, `sidecrop --capturar` abre a seleção uma única vez, sem ficar na bandeja.

## Limites

- A seleção não atravessa de um monitor para outro.
- No Linux, o processo continua aberto após copiar até outro programa copiar algo.
- macOS e Linux ainda não foram testados.
