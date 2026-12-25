//! Abrir junto com o Windows, pela chave Run do usuário (não exige administrador).
// shortcut: não enxerga o bloqueio feito no Gerenciador de Tarefas; ler StartupApproved se isso confundir alguém.

use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const CHAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const NOME: &str = "Sidecrop";

/// Verdadeiro só se aponta para este executável: se ele mudou de pasta, precisa ser ligado de novo.
pub fn ligada(nome: &str) -> bool {
    let Ok(esperado) = comando() else {
        return false;
    };
    let mut lido = vec![0u16; esperado.len()];
    let mut bytes = (lido.len() * 2) as u32;
    // SAFETY: os textos terminam em zero e `bytes` é o tamanho real de `lido`.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            utf16(CHAVE).as_ptr(),
            utf16(nome).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            lido.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    // Um valor mais longo que o esperado devolve erro, e portanto também não é o nosso.
    r == ERROR_SUCCESS && lido == esperado
}

pub fn definir(nome: &str, ligar: bool) -> io::Result<()> {
    let (chave, nome) = (utf16(CHAVE), utf16(nome));
    let r: WIN32_ERROR = if ligar {
        let valor = comando()?;
        let bytes = (valor.len() * 2) as u32;
        // SAFETY: os textos terminam em zero e `bytes` é o tamanho real de `valor`.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                chave.as_ptr(),
                nome.as_ptr(),
                REG_SZ,
                valor.as_ptr().cast(),
                bytes,
            )
        }
    } else {
        // SAFETY: os textos terminam em zero.
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, chave.as_ptr(), nome.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            r => r,
        }
    };
    if r == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(r as i32))
    }
}

/// O caminho vai entre aspas porque pode ter espaços.
fn comando() -> io::Result<Vec<u16>> {
    Ok(utf16(&format!(
        "\"{}\"",
        std::env::current_exe()?.display()
    )))
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ligar_e_desligar_refletem_no_registro() {
        let nome = "SidecropTeste";
        definir(nome, true).unwrap();
        let depois_de_ligar = ligada(nome);
        definir(nome, false).unwrap();
        assert_eq!((depois_de_ligar, ligada(nome)), (true, false));
        definir(nome, false).unwrap(); // desligar de novo não é erro
    }
}
