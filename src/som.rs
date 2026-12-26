//! O som que o computador está tocando, para entrar no vídeo.

use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::core::Result;

pub const TAXA: u32 = 48_000;
/// Esquerda e direita.
pub type Amostra = [i16; 2];

/// Os relógios do som e do vídeo não andam iguais: acima disto (5 ms), acerta uma amostra por bloco.
const FOLGA: i64 = TAXA as i64 / 200;
/// Acima disto (20 ms) é uma pausa de verdade, e vira silêncio.
const LIMITE: i64 = TAXA as i64 / 50;
/// Quanto esperar (200 ms) por um som atrasado antes de dar o trecho por silencioso.
const ESPERA: i64 = 2_000_000;

pub struct Som {
    aparelhos: IMMDeviceEnumerator,
    /// O aparelho em uso; sem nenhum, o vídeo segue em silêncio.
    aparelho: Option<Aparelho>,
    conferido: Instant,
    /// Quando o vídeo começou, no relógio de `agora`.
    inicio: i64,
    /// Quantas amostras já foram entregues.
    pub entregues: u64,
}

struct Aparelho {
    nome: String,
    cliente: IAudioClient,
    leitor: IAudioCaptureClient,
}

impl Som {
    pub fn novo() -> Result<Self> {
        // SAFETY: o COM já foi iniciado nesta thread.
        let aparelhos = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let mut som = Self {
            aparelhos,
            aparelho: None,
            conferido: Instant::now(),
            inicio: agora(),
            entregues: 0,
        };
        som.conferir();
        Ok(som)
    }

    /// O vídeo começa agora; o que tocou antes fica de fora.
    pub fn comecar(&mut self) {
        self.inicio = agora();
    }

    /// O som novo, sem buracos desde a última chamada. Com `tudo`, vai até o instante atual.
    pub fn ler(&mut self, tudo: bool) -> Vec<Amostra> {
        let mut saida = Vec::new();
        if let Some(a) = &self.aparelho
            && a.ler(self.inicio, self.entregues, &mut saida).is_err()
        {
            // Desconectado, por exemplo; `conferir` acha outro.
            self.aparelho = None;
        }
        if self.conferido.elapsed() > Duration::from_secs(1) {
            self.conferir();
        }
        // Sem nada tocando o Windows não manda nem silêncio.
        let ate = posicao(agora() - if tudo { 0 } else { ESPERA }, self.inicio);
        let falta = ate - self.entregues as i64 - saida.len() as i64;
        silencio(&mut saida, falta);
        self.entregues += saida.len() as u64;
        saida
    }

    /// Acompanha a saída de som padrão, que pode mudar durante a gravação.
    fn conferir(&mut self) {
        self.conferido = Instant::now();
        // SAFETY: os objetos são desta thread, e o nome é liberado depois de copiado.
        let padrao = unsafe {
            self.aparelhos
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .and_then(|a| {
                    let p = a.GetId()?;
                    let nome = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0.cast()));
                    Ok((a, nome))
                })
        };
        let Ok((aparelho, nome)) = padrao else {
            self.aparelho = None;
            return;
        };
        if self.aparelho.as_ref().is_none_or(|a| a.nome != nome) {
            self.aparelho = Aparelho::abrir(&aparelho, nome).ok();
        }
    }
}

impl Aparelho {
    fn abrir(aparelho: &IMMDevice, nome: String) -> Result<Self> {
        let formato = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: TAXA,
            nAvgBytesPerSec: TAXA * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        // SAFETY: `formato` vive até o fim da chamada que o lê.
        unsafe {
            let cliente: IAudioClient = aparelho.Activate(CLSCTX_ALL, None)?;
            cliente.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                10_000_000,
                0,
                &formato,
                None,
            )?;
            let leitor = cliente.GetService()?;
            cliente.Start()?;
            Ok(Self {
                nome,
                cliente,
                leitor,
            })
        }
    }

    fn ler(&self, inicio: i64, entregues: u64, saida: &mut Vec<Amostra>) -> Result<()> {
        // SAFETY: cada bloco tem `n` amostras no formato pedido em `abrir`, e só é lido antes de devolvido.
        unsafe {
            while self.leitor.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut avisos, mut hora) = (std::ptr::null_mut(), 0, 0, 0);
                self.leitor
                    .GetBuffer(&mut p, &mut n, &mut avisos, None, Some(&mut hora))?;
                let mudo = avisos & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let bloco = if mudo {
                    vec![[0; 2]; n as usize]
                } else {
                    std::slice::from_raw_parts(p.cast::<Amostra>(), n as usize).to_vec()
                };
                self.leitor.ReleaseBuffer(n)?;
                let proxima = entregues as i64 + saida.len() as i64;
                let sem_hora = avisos & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0;
                let atraso = if sem_hora {
                    0
                } else {
                    posicao(hora as i64, inicio) - proxima
                };
                juntar(saida, atraso, &bloco);
            }
        }
        Ok(())
    }
}

impl Drop for Aparelho {
    fn drop(&mut self) {
        // SAFETY: o cliente ainda existe.
        let _ = unsafe { self.cliente.Stop() };
    }
}

/// Põe o bloco no lugar; `atraso` é quantas amostras depois do fim de `saida` ele deveria começar.
fn juntar(saida: &mut Vec<Amostra>, atraso: i64, bloco: &[Amostra]) {
    let mut pular = 0;
    if atraso > LIMITE {
        silencio(saida, atraso);
    } else if atraso > FOLGA {
        saida.extend(bloco.first());
    } else if atraso < -LIMITE {
        pular = -atraso as usize;
    } else if atraso < -FOLGA {
        pular = 1;
    }
    saida.extend(bloco.iter().skip(pular));
}

/// No máximo um segundo por vez: se o computador dormiu, o resto vem nas próximas chamadas.
fn silencio(saida: &mut Vec<Amostra>, n: i64) {
    let n = n.clamp(0, i64::from(TAXA)) as usize;
    saida.extend(std::iter::repeat_n([0; 2], n));
}

fn posicao(hora: i64, inicio: i64) -> i64 {
    (hora - inicio) * i64::from(TAXA) / 10_000_000
}

/// O relógio que marca os blocos de som, em unidades de 100 ns.
fn agora() -> i64 {
    let (mut conta, mut por_segundo) = (0, 1);
    // SAFETY: os ponteiros são locais; no Windows atual estas chamadas não falham.
    unsafe {
        let _ = QueryPerformanceCounter(&mut conta);
        let _ = QueryPerformanceFrequency(&mut por_segundo);
    }
    (i128::from(conta) * 10_000_000 / i128::from(por_segundo)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocos_entram_no_lugar_sem_buraco_nem_repeticao() {
        let bloco = [[7, 7]; 480];
        let com = |atraso| {
            let mut s = vec![[1, 1]; 10];
            juntar(&mut s, atraso, &bloco);
            s
        };
        assert_eq!(com(0).len(), 490);
        // Pausa: silêncio até a hora do bloco.
        let pausa = com(4800);
        assert_eq!(
            (pausa.len(), pausa[10], pausa[4810]),
            (5290, [0, 0], [7, 7])
        );
        // Relógios se afastando: uma amostra por vez.
        assert_eq!([com(300).len(), com(-300).len()], [491, 489]);
        // Som de antes do começo do vídeo, ou de um trecho já dado por silencioso.
        assert_eq!(com(-5000).len(), 10);
    }
}
