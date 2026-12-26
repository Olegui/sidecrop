//! Última cor e espessura usadas e idioma escolhido. É só conveniência: se falhar, vale o padrão.

use std::fs;
use std::path::PathBuf;

use crate::idioma;
use crate::marcas::{CORES, Estilo, TRACOS};

const ESTILO: &str = "estilo.txt";
/// O instalador também escreve este.
const IDIOMA: &str = "idioma.txt";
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

    #[test]
    fn arquivo_estragado_e_ignorado() {
        assert_eq!(["", "x y", "9 0", "0 9", "-1 0"].map(ler), [None; 5]);
    }
}
