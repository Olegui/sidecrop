//! Gravação de uma área da tela em MP4, só com o que o Windows já traz: a captura entrega os quadros na
//! placa de vídeo, e o codificador H.264 os lê de lá.

use std::error::Error;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::som::{Amostra, Som, TAXA};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

use windows::core::{HSTRING, Interface, factory};

pub type Resultado<T> = Result<T, Box<dyn Error + Send + Sync>>;

const QUADROS: u64 = 30;
/// Maior lado que os codificadores H.264 das placas de vídeo aceitam.
const LADO_MAX: u32 = 4096;
/// Abaixo disto eles recusam o vídeo.
const MINIMO: [i32; 2] = [160, 100];

/// Grava `[x, y, largura, altura]`, em pixels da área de trabalho já passada por `ajustar`, até `parar`.
/// `comecou` recebe a hora do primeiro quadro.
pub fn gravar(
    area: [i32; 4],
    caminho: &Path,
    parar: &AtomicBool,
    comecou: &OnceLock<Instant>,
    com_som: bool,
) -> Resultado<()> {
    // SAFETY: inicia o COM e o Media Foundation desta thread; valem até o processo acabar.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
    }
    let placa = Placa::nova()?;
    let captura = Captura::nova(&placa, area)?;
    // Sem o som, ainda vale ter o vídeo.
    let mut som = com_som.then(Som::novo).and_then(Result::ok);
    // Alguns codificadores de placa recusam certos tamanhos; o do próprio Windows aceita.
    let arquivo = Arquivo::novo(&placa, captura.tamanho, caminho, true, com_som)
        .or_else(|_| Arquivo::novo(&placa, captura.tamanho, caminho, false, com_som))?;

    let limite = Instant::now() + Duration::from_secs(3);
    while !captura.atualizar(&placa)? {
        if Instant::now() > limite {
            return Err("O Windows não entregou a imagem da tela.".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // Ritmo fixo: sem mudança na tela o Windows não manda quadro, e o último se repete.
    let inicio = *comecou.get_or_init(Instant::now);
    if let Some(s) = &mut som {
        s.comecar();
    }
    let mut n = 0;
    let gravado = loop {
        if parar.load(Ordering::Relaxed) {
            break arquivo.escrever_som(&mut som, true);
        }
        let quadro = captura
            .atualizar(&placa)
            .and_then(|_| arquivo.escrever(&placa, &captura.atual, n))
            .and_then(|_| arquivo.escrever_som(&mut som, false));
        if let Err(e) = quadro {
            break Err(e);
        }
        // Se atrasou, pula quadros em vez de desacelerar o vídeo.
        n = (n + 1).max((inicio.elapsed().as_secs_f64() * QUADROS as f64) as u64);
        let proximo = inicio + Duration::from_secs_f64(n as f64 / QUADROS as f64);
        std::thread::sleep(proximo.saturating_duration_since(Instant::now()));
    };
    // Mesmo com erro no meio (disco cheio, por exemplo), fecha o arquivo para salvar o que já foi gravado.
    // SAFETY: o escritor é válido e não é usado depois.
    let fechado = unsafe { arquivo.escritor.Finalize() };
    gravado?;
    Ok(fechado?)
}

/// O monitor mais próximo do ponto e o lugar dele: `[x, y, largura, altura]`.
pub fn monitor_em([x, y]: [i32; 2]) -> windows::core::Result<(HMONITOR, [i32; 4])> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` traz o próprio tamanho.
    let monitor = unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(m, &mut info).ok()?;
        m
    };
    let r = info.rcMonitor;
    Ok((monitor, [r.left, r.top, r.right - r.left, r.bottom - r.top]))
}

/// Deixa a área com um tamanho que o codificador aceita, par e não pequeno demais, dentro de `tela`.
pub fn ajustar(area: [i32; 4], tela: [i32; 4]) -> [i32; 4] {
    let lado = |i: usize| (area[i + 2].max(MINIMO[i]).min(tela[i + 2])) & !1;
    let (largura, altura) = (lado(0), lado(1));
    let canto = |i: usize, l: i32| area[i].min(tela[i] + tela[i + 2] - l).max(tela[i]);
    [canto(0, largura), canto(1, altura), largura, altura]
}

struct Placa {
    dispositivo: ID3D11Device,
    contexto: ID3D11DeviceContext,
}

impl Placa {
    fn nova() -> Resultado<Self> {
        let (mut dispositivo, mut contexto) = (None, None);
        // SAFETY: os ponteiros de saída são variáveis locais.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dispositivo),
                None,
                Some(&mut contexto),
            )?;
        }
        let dispositivo: ID3D11Device = dispositivo.ok_or("Sem placa de vídeo.")?;
        // O codificador usa o dispositivo em outras threads.
        // SAFETY: só liga a trava interna do dispositivo.
        let _ = unsafe {
            dispositivo
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true)
        };
        Ok(Self {
            dispositivo,
            contexto: contexto.ok_or("Sem placa de vídeo.")?,
        })
    }

    /// Copia a área de `origem` que começa em `canto` para o canto de `destino`.
    fn copiar(
        &self,
        origem: &ID3D11Texture2D,
        [x, y]: [u32; 2],
        [largura, altura]: [u32; 2],
        destino: &ID3D11Texture2D,
        parte: u32,
    ) {
        let caixa = D3D11_BOX {
            left: x,
            top: y,
            front: 0,
            right: x + largura,
            bottom: y + altura,
            back: 1,
        };
        // SAFETY: as texturas são deste dispositivo, e o Direct3D corta o que passar da borda.
        unsafe {
            self.contexto
                .CopySubresourceRegion(destino, parte, 0, 0, 0, origem, 0, Some(&caixa));
        }
    }
}

/// O cursor do mouse entra na imagem.
struct Captura {
    quadros: Direct3D11CaptureFramePool,
    sessao: windows::Graphics::Capture::GraphicsCaptureSession,
    /// Canto da área dentro do monitor.
    canto: [u32; 2],
    tamanho: [u32; 2],
    /// A última imagem da área.
    atual: ID3D11Texture2D,
}

impl Captura {
    fn nova(placa: &Placa, [x, y, largura, altura]: [i32; 4]) -> Resultado<Self> {
        let tamanho = [largura, altura].map(|l| l as u32);
        let (monitor, tela) = monitor_em([x, y])?;
        let canto = [x - tela[0], y - tela[1]].map(|c| c as u32);
        // SAFETY: só converte o dispositivo e o monitor para os tipos do WinRT.
        let (item, dispositivo) = unsafe {
            let fabrica = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let dxgi: IDXGIDevice = placa.dispositivo.cast()?;
            (
                fabrica.CreateForMonitor::<GraphicsCaptureItem>(monitor)?,
                CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast::<IDirect3DDevice>()?,
            )
        };
        let quadros = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &dispositivo,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            item.Size()?,
        )?;
        let sessao = quadros.CreateCaptureSession(&item)?;
        // Só existe no Windows 11; no 10 fica a borda amarela do sistema.
        let _ = sessao.SetIsBorderRequired(false);
        let formato = D3D11_TEXTURE2D_DESC {
            Width: tamanho[0],
            Height: tamanho[1],
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let mut atual = None;
        // SAFETY: `formato` e `atual` vivem até o fim da chamada.
        unsafe {
            placa
                .dispositivo
                .CreateTexture2D(&formato, None, Some(&mut atual))?;
        }
        sessao.StartCapture()?;
        Ok(Self {
            quadros,
            sessao,
            canto,
            tamanho,
            atual: atual.ok_or("Sem memória de vídeo.")?,
        })
    }

    /// Guarda em `atual` o quadro mais novo; devolve se havia algum.
    fn atualizar(&self, placa: &Placa) -> Resultado<bool> {
        let mut novo = None;
        while let Ok(q) = self.quadros.TryGetNextFrame() {
            novo = Some(q);
        }
        let Some(q) = novo else { return Ok(false) };
        let acesso: IDirect3DDxgiInterfaceAccess = q.Surface()?.cast()?;
        // SAFETY: a superfície do quadro é uma textura deste dispositivo.
        let textura: ID3D11Texture2D = unsafe { acesso.GetInterface()? };
        placa.copiar(&textura, self.canto, self.tamanho, &self.atual, 0);
        q.Close()?;
        Ok(true)
    }
}

impl Drop for Captura {
    fn drop(&mut self) {
        let _ = self.sessao.Close();
        let _ = self.quadros.Close();
    }
}

struct Arquivo {
    escritor: IMFSinkWriter,
    trilha: u32,
    trilha_do_som: Option<u32>,
    /// Texturas emprestadas ao codificador, que as devolve quando termina.
    amostras: IMFVideoSampleAllocatorEx,
    tamanho: [u32; 2],
}

impl Arquivo {
    fn novo(
        placa: &Placa,
        tamanho: [u32; 2],
        caminho: &Path,
        pela_placa: bool,
        com_som: bool,
    ) -> Resultado<Self> {
        let saida = reduzir(tamanho);
        let taxa = (u64::from(saida[0]) * u64::from(saida[1]) * QUADROS * 12 / 100)
            .clamp(2_000_000, 50_000_000) as u32;
        // SAFETY: os ponteiros de saída são locais, e o Media Foundation já foi iniciado nesta thread.
        unsafe {
            let (mut ficha, mut gerente) = (0, None);
            MFCreateDXGIDeviceManager(&mut ficha, &mut gerente)?;
            let gerente: IMFDXGIDeviceManager = gerente.ok_or("Sem Direct3D.")?;
            gerente.ResetDevice(&placa.dispositivo, ficha)?;

            let opcoes = atributos()?;
            opcoes.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &gerente)?;
            opcoes.SetUINT32(
                &MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
                u32::from(pela_placa),
            )?;
            let escritor = MFCreateSinkWriterFromURL(&HSTRING::from(caminho), None, &opcoes)?;

            let h264 = formato(&MFVideoFormat_H264, saida)?;
            h264.SetUINT32(&MF_MT_AVG_BITRATE, taxa)?;
            h264.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            // Sem isto cada programa adivinha a conversão de cor.
            h264.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            h264.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            h264.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            h264.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            let trilha = escritor.AddStream(&h264)?;
            // O RGB32 criaria texturas sem alfa, e a cópia para elas falha calada: o vídeo sai preto.
            let bruto = formato(&MFVideoFormat_ARGB32, tamanho)?;
            escritor.SetInputMediaType(trilha, &bruto, None)?;

            let trilha_do_som = if com_som {
                let aac = formato_do_som(&MFAudioFormat_AAC, 24_000)?;
                let trilha = escritor.AddStream(&aac)?;
                let bruto = formato_do_som(&MFAudioFormat_PCM, TAXA * 4)?;
                bruto.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                escritor.SetInputMediaType(trilha, &bruto, None)?;
                Some(trilha)
            } else {
                None
            };

            let mut p = std::ptr::null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut p)?;
            let amostras = IMFVideoSampleAllocatorEx::from_raw(p);
            amostras.SetDirectXManager(&gerente)?;
            let uso = atributos()?;
            uso.SetUINT32(
                &MF_SA_D3D11_BINDFLAGS,
                (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            )?;
            amostras.InitializeSampleAllocatorEx(3, 12, &uso, &bruto)?;
            escritor.BeginWriting()?;
            Ok(Self {
                escritor,
                trilha,
                trilha_do_som,
                amostras,
                tamanho,
            })
        }
    }

    /// Com `tudo`, vai até o instante atual; é para o fim do vídeo.
    fn escrever_som(&self, som: &mut Option<Som>, tudo: bool) -> Resultado<()> {
        let (Some(som), Some(trilha)) = (som, self.trilha_do_som) else {
            return Ok(());
        };
        let tempo = |n: u64| (n * 10_000_000 / u64::from(TAXA)) as i64;
        let de = som.entregues;
        let dados = som.ler(tudo);
        if dados.is_empty() {
            return Ok(());
        }
        let bytes = size_of_val(dados.as_slice());
        // SAFETY: a memória recebe exatamente os `bytes` com que foi criada, entre travar e destravar.
        unsafe {
            let memoria = MFCreateMemoryBuffer(bytes as u32)?;
            let mut p = std::ptr::null_mut();
            memoria.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(dados.as_ptr(), p.cast::<Amostra>(), dados.len());
            memoria.Unlock()?;
            memoria.SetCurrentLength(bytes as u32)?;
            let amostra = MFCreateSample()?;
            amostra.AddBuffer(&memoria)?;
            amostra.SetSampleTime(tempo(de))?;
            amostra.SetSampleDuration(tempo(som.entregues) - tempo(de))?;
            Ok(self.escritor.WriteSample(trilha, &amostra)?)
        }
    }

    /// `n` é a posição do quadro no vídeo.
    fn escrever(&self, placa: &Placa, imagem: &ID3D11Texture2D, n: u64) -> Resultado<()> {
        let tempo = |n: u64| (n * 10_000_000 / QUADROS) as i64;
        // SAFETY: a amostra vem do alocador, sempre com uma textura deste dispositivo.
        unsafe {
            let amostra = match self.amostras.AllocateSample() {
                Ok(a) => a,
                // O codificador está atrasado: este quadro fica de fora.
                Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            let memoria = amostra.GetBufferByIndex(0)?;
            let dxgi: IMFDXGIBuffer = memoria.cast()?;
            let mut p = std::ptr::null_mut();
            dxgi.GetResource(&ID3D11Texture2D::IID, &mut p)?;
            let textura = ID3D11Texture2D::from_raw(p);
            placa.copiar(
                imagem,
                [0, 0],
                self.tamanho,
                &textura,
                dxgi.GetSubresourceIndex()?,
            );
            memoria.SetCurrentLength(memoria.GetMaxLength()?)?;
            amostra.SetSampleTime(tempo(n))?;
            amostra.SetSampleDuration(tempo(n + 1) - tempo(n))?;
            Ok(self.escritor.WriteSample(self.trilha, &amostra)?)
        }
    }
}

/// O maior tamanho par, na mesma proporção, que cabe em `LADO_MAX`.
fn reduzir(tamanho: [u32; 2]) -> [u32; 2] {
    let maior = tamanho[0].max(tamanho[1]);
    if maior <= LADO_MAX {
        return tamanho;
    }
    tamanho.map(|l| ((u64::from(l) * u64::from(LADO_MAX) / u64::from(maior)) as u32 & !1).max(2))
}

fn atributos() -> windows::core::Result<IMFAttributes> {
    let mut a = None;
    // SAFETY: `a` é local.
    unsafe { MFCreateAttributes(&mut a, 4)? };
    a.ok_or_else(windows::core::Error::empty)
}

fn formato(tipo: &windows::core::GUID, [l, a]: [u32; 2]) -> windows::core::Result<IMFMediaType> {
    let par = |x: u32, y: u32| u64::from(x) << 32 | u64::from(y);
    // SAFETY: só preenche o tipo recém-criado.
    unsafe {
        let f = MFCreateMediaType()?;
        f.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        f.SetGUID(&MF_MT_SUBTYPE, tipo)?;
        f.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        f.SetUINT64(&MF_MT_FRAME_SIZE, par(l, a))?;
        f.SetUINT64(&MF_MT_FRAME_RATE, par(QUADROS as u32, 1))?;
        f.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1))?;
        Ok(f)
    }
}

fn formato_do_som(
    tipo: &windows::core::GUID,
    bytes_por_segundo: u32,
) -> windows::core::Result<IMFMediaType> {
    // SAFETY: só preenche o tipo recém-criado.
    unsafe {
        let f = MFCreateMediaType()?;
        f.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        f.SetGUID(&MF_MT_SUBTYPE, tipo)?;
        f.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        f.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, TAXA)?;
        f.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        f.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_por_segundo)?;
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_grande_demais_encolhe_na_mesma_proporcao() {
        assert_eq!(reduzir([3840, 2160]), [3840, 2160]);
        assert_eq!(reduzir([5120, 1440]), [4096, 1152]);
        assert_eq!(reduzir([1440, 5121]), [1150, 4096]);
    }

    #[test]
    fn area_vira_par_com_minimo_e_dentro_do_monitor() {
        let tela = [-1920, 0, 1920, 1080];
        assert_eq!(ajustar([-1900, 11, 801, 601], tela), [-1900, 11, 800, 600]);
        assert_eq!(ajustar([-20, 1070, 5, 5], tela), [-160, 980, 160, 100]);
        assert_eq!(ajustar(tela, tela), tela);
    }

    /// Grava a tela de verdade: `SIDECROP_AREA="x y l a s"` e `cargo test -- --ignored grava`.
    #[test]
    #[ignore]
    fn grava_a_tela() {
        let v: Vec<i32> = std::env::var("SIDECROP_AREA")
            .unwrap()
            .split(' ')
            .map(|n| n.parse().unwrap())
            .collect();
        let parar = AtomicBool::new(false);
        let destino = std::path::PathBuf::from(std::env::var("SIDECROP_VIDEO").unwrap());
        std::thread::scope(|s| {
            let g = s.spawn(|| {
                gravar(
                    [v[0], v[1], v[2], v[3]],
                    &destino,
                    &parar,
                    &OnceLock::new(),
                    true,
                )
            });
            std::thread::sleep(Duration::from_secs(v[4] as u64));
            parar.store(true, Ordering::Relaxed);
            g.join().unwrap().unwrap();
        });
    }
}
