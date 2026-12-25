//! Última cor e espessura usadas. É só conveniência: se falhar, vale o padrão.

use std::fs;
use std::path::PathBuf;

use crate::marcas::{CORES, Estilo, TRACOS};

const PADRAO: Estilo = Estilo { cor: 0, traco: 1 };

fn arquivo() -> Option<PathBuf> {
    let var = |nome| {
        std::env::var_os(nome)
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
    base.map(|b| b.join("sidecrop").join("estilo.txt"))
}

pub fn carregar() -> Estilo {
    arquivo()
        .and_then(|a| fs::read_to_string(a).ok())
        .and_then(|t| ler(&t))
        .unwrap_or(PADRAO)
}

pub fn guardar(estilo: Estilo) {
    if let Some(a) = arquivo()
        && let Some(pasta) = a.parent()
        && fs::create_dir_all(pasta).is_ok()
    {
        let _ = fs::write(&a, format!("{} {}", estilo.cor, estilo.traco));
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
