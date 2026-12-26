//! Última cor e espessura usadas e o que foi escolhido em Opções. Se a leitura falhar, vale o padrão.

use std::fs;
use std::path::PathBuf;

#[cfg(windows)]
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

use crate::idioma;
use crate::marcas::{CORES, Estilo, TRACOS};

const ESTILO: &str = "estilo.txt";
/// O instalador também escreve este.
const IDIOMA: &str = "idioma.txt";
#[cfg(windows)]
const ATALHOS: &str = "atalhos.txt";
/// Se os vídeos levam o som do computador.
#[cfg(windows)]
pub const SOM: &str = "som.txt";
/// Se o programa procura versões novas.
#[cfg(windows)]
pub const ATUALIZAR: &str = "atualizar.txt";
const PADRAO: Estilo = Estilo { cor: 0, traco: 1 };

fn arquivo(nome: &str) -> Option<PathBuf> {
    let var = |v| {
        std::env::var_os(v)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.map(|b| b.join("sidecrop").join(nome))
}

pub fn carregar() -> Estilo {
    abrir(ESTILO).and_then(|t| ler(&t)).unwrap_or(PADRAO)
}

pub fn guardar(estilo: Estilo) {
    gravar(ESTILO, &format!("{} {}", estilo.cor, estilo.traco));
}

/// Posição em `IDIOMAS`, se o usuário ou o instalador escolheu um.
pub fn idioma() -> Option<usize> {
    idioma::achar(&abrir(IDIOMA)?)
}

#[cfg(windows)]
pub fn guardar_idioma(codigo: &str) {
    gravar(IDIOMA, codigo);
}

/// O do print e o do vídeo.
#[cfg(windows)]
pub fn atalhos() -> [HotKey; 2] {
    ler_atalhos(&abrir(ATALHOS).unwrap_or_default())
}

#[cfg(windows)]
pub fn guardar_atalhos([print, video]: [HotKey; 2]) {
    gravar(ATALHOS, &format!("{print}\n{video}\n"));
}

/// `SOM` ou `ATUALIZAR`; ligada enquanto ninguém a desliga.
#[cfg(windows)]
pub fn ligada(opcao: &str) -> bool {
    abrir(opcao).is_none_or(|t| t.trim() != "0")
}

#[cfg(windows)]
pub fn ligar(opcao: &str, sim: bool) {
    gravar(opcao, if sim { "1" } else { "0" });
}

#[cfg(windows)]
fn ler_atalhos(texto: &str) -> [HotKey; 2] {
    let mut linhas = texto.lines();
    [None, Some(Modifiers::SHIFT)].map(|m| {
        linhas
            .next()
            .and_then(|l| l.parse().ok())
            .unwrap_or(HotKey::new(m, Code::PrintScreen))
    })
}

fn abrir(nome: &str) -> Option<String> {
    fs::read_to_string(arquivo(nome)?).ok()
}

fn gravar(nome: &str, texto: &str) {
    if let Some(a) = arquivo(nome)
        && let Some(pasta) = a.parent()
        && fs::create_dir_all(pasta).is_ok()
    {
        let _ = fs::write(&a, texto);
    }
}

fn ler(texto: &str) -> Option<Estilo> {
    let (cor, traco) = texto.trim().split_once(' ')?;
    let (cor, traco) = (cor.parse().ok()?, traco.parse().ok()?);
    (cor < CORES.len() && traco < TRACOS.len()).then_some(Estilo { cor, traco })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_que_foi_guardado() {
        assert_eq!(ler("3 2\n"), Some(Estilo { cor: 3, traco: 2 }));
    }

    #[cfg(windows)]
    #[test]
    fn atalhos_voltam_iguais_e_os_ilegiveis_viram_o_padrao() {
        let padrao = ler_atalhos("");
        assert_eq!(
            padrao.map(|a| a.to_string()),
            ["PrintScreen", "shift+PrintScreen"]
        );
        let outro = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyG);
        assert_eq!(ler_atalhos(&format!("{outro}\nF9\n"))[0], outro);
        assert_eq!(ler_atalhos("???\nshift+PrintScreen"), padrao);
    }

    #[test]
    fn arquivo_estragado_e_ignorado() {
        assert_eq!(["", "x y", "9 0", "0 9", "-1 0"].map(ler), [None; 5]);
    }
}
