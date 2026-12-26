//! Atualização pelo próprio programa (só no Windows): procura o último release no GitHub, confere a
//! assinatura do instalador e o abre.

use std::error::Error;
use std::fmt;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    BCryptDestroyKey, BCryptHash, BCryptImportKeyPair, BCryptVerifySignature,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::preferencias;

const RELEASES: &str = "https://github.com/Olegui/sidecrop/releases";
/// O par da chave privada com que `gerar-instalador.ps1` assina.
const CHAVE: &[u8] = include_bytes!("../assets/chave-publica.bin");
/// No fim do instalador: 64 bytes de assinatura e esta marca.
const MARCA: &[u8] = b"SIDECROP";
const ASSINATURA: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Versao([u32; 3]);

impl Versao {
    /// Só aceita números, então pode ir para um endereço ou para a linha de comando.
    pub fn ler(texto: &str) -> Option<Self> {
        let partes: Vec<u32> = texto
            .split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<_>>()?;
        Some(Self(partes.try_into().ok()?))
    }
}

impl fmt::Display for Versao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

static NOVA: Mutex<Option<Versao>> = Mutex::new(None);

/// A versão mais nova que esta, se já foi encontrada.
pub fn nova() -> Option<Versao> {
    *NOVA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Procura ao abrir e uma vez por dia, enquanto a opção estiver ligada. Sem internet, tenta em uma hora.
pub fn vigiar(avisar: impl Fn() + Send + 'static) {
    const HORA: Duration = Duration::from_secs(60 * 60);
    std::thread::spawn(move || {
        let mut proxima = Instant::now();
        loop {
            // Não disputa a internet nem o disco com o que o Windows abre junto.
            std::thread::sleep(Duration::from_secs(60));
            if Instant::now() < proxima || !preferencias::ligada(preferencias::ATUALIZAR) {
                continue;
            }
            let achada = procurar();
            proxima = Instant::now() + if achada.is_ok() { 24 * HORA } else { HORA };
            if let Ok(Some(_)) = achada {
                avisar();
            }
        }
    });
}

/// Consulta o GitHub agora; o que achar também passa a valer em `nova`.
pub fn procurar() -> Result<Option<Versao>, Box<dyn Error>> {
    let v = publicada()?;
    let achada = Versao::ler(env!("CARGO_PKG_VERSION"))
        .is_some_and(|atual| v > atual)
        .then_some(v);
    *NOVA.lock().unwrap_or_else(|e| e.into_inner()) = achada;
    Ok(achada)
}

/// Baixa, confere e, quando `livre`, instala. O instalador encerra este processo e abre a versão nova.
pub fn instalar(versao: Versao, livre: impl Fn() -> bool) -> Result<(), Box<dyn Error>> {
    let endereco = format!("{RELEASES}/download/v{versao}/sidecrop-instalador.exe");
    let instalador = curl(&["-L", "--max-time", "900", &endereco])?;
    if !assinado(&instalador, versao) {
        return Err("O arquivo baixado não tem a assinatura do Sidecrop.".into());
    }
    let pasta = std::env::temp_dir().join(format!("sidecrop-{}", crate::segundos()));
    std::fs::create_dir_all(&pasta)?;
    let arquivo = pasta.join("sidecrop-instalador.exe");
    std::fs::write(&arquivo, instalador)?;
    while !livre() {
        std::thread::sleep(Duration::from_millis(500));
    }
    let fim = Command::new(&arquivo).args(["/S", "/ABRIR"]).status()?;
    Err(format!("O instalador terminou sem atualizar ({fim}).").into())
}

/// O GitHub redireciona "latest" para a página da última versão.
fn publicada() -> Result<Versao, Box<dyn Error>> {
    let latest = format!("{RELEASES}/latest");
    let saida = curl(&[
        "-o",
        "NUL",
        "-w",
        "%{redirect_url}",
        "--max-time",
        "30",
        &latest,
    ])?;
    let endereco = String::from_utf8(saida)?;
    endereco
        .rsplit_once("/tag/v")
        .and_then(|(_, v)| Versao::ler(v))
        .ok_or_else(|| "Resposta inesperada do GitHub.".into())
}

/// O curl que vem com o Windows, para não trazer uma biblioteca de rede.
fn curl(args: &[&str]) -> io::Result<Vec<u8>> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let saida = Command::new(PathBuf::from(windows).join(r"System32\curl.exe"))
        // O -q ignora o arquivo de configuração do usuário.
        .args(["-q", "-sSf", "--proto", "=https", "--connect-timeout", "15"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if saida.status.success() {
        Ok(saida.stdout)
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&saida.stderr).trim(),
        ))
    }
}

/// A assinatura cobre também a versão: um instalador antigo não passa por novo.
fn assinado(instalador: &[u8], versao: Versao) -> bool {
    let Some((resto, assinatura)) = instalador
        .strip_suffix(MARCA)
        .and_then(|r| r.split_at_checked(r.len().checked_sub(ASSINATURA)?))
    else {
        return false;
    };
    let mut mensagem = format!("Sidecrop {versao}\n").into_bytes();
    mensagem.extend_from_slice(resto);
    let mut resumo = [0u8; 32];
    let mut chave = null_mut();
    // SAFETY: todos os tamanhos são os dos próprios vetores, e a chave é liberada depois de usada.
    unsafe {
        if BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            mensagem.as_ptr(),
            mensagem.len() as u32,
            resumo.as_mut_ptr(),
            resumo.len() as u32,
        ) != 0
            || BCryptImportKeyPair(
                BCRYPT_ECDSA_P256_ALG_HANDLE,
                null_mut(),
                BCRYPT_ECCPUBLIC_BLOB,
                &mut chave,
                CHAVE.as_ptr(),
                CHAVE.len() as u32,
                0,
            ) != 0
        {
            return false;
        }
        let r = BCryptVerifySignature(
            chave,
            null(),
            resumo.as_ptr(),
            resumo.len() as u32,
            assinatura.as_ptr(),
            assinatura.len() as u32,
            0,
        );
        BCryptDestroyKey(chave);
        r == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "teste" assinado como versão 9.8.7 com a chave de verdade.
    const AMOSTRA: &[u8] = include_bytes!("../assets/teste-assinado.bin");

    #[test]
    fn so_aceita_o_arquivo_e_a_versao_que_foram_assinados() {
        let versao = Versao([9, 8, 7]);
        assert!(assinado(AMOSTRA, versao));
        assert!(!assinado(AMOSTRA, Versao([9, 8, 8])));
        for i in 0..AMOSTRA.len() {
            let mut mexido = AMOSTRA.to_vec();
            mexido[i] ^= 1;
            assert!(!assinado(&mexido, versao), "byte {i}");
        }
        assert!(!assinado(b"", versao));
        assert!(!assinado(MARCA, versao));
    }

    #[test]
    fn versoes_se_comparam_por_numero() {
        let v = |t| Versao::ler(t).unwrap();
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v("0.4.0").to_string(), "0.4.0");
        for ruim in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "1.2./S"] {
            assert_eq!(Versao::ler(ruim), None, "{ruim}");
        }
    }

    /// Usa a internet: `cargo test -- --ignored release`.
    #[test]
    #[ignore]
    fn release_publicado_e_encontrado_e_um_sem_assinatura_e_recusado() {
        let v = publicada().unwrap();
        println!("publicada: {v}");
        let erro = instalar(Versao([0, 3, 0]), || unreachable!()).unwrap_err();
        assert!(erro.to_string().contains("assinatura"), "{erro}");
    }
}
