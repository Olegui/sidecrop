//! Modo residente (só no Windows): ícone na bandeja e os atalhos que abrem a seleção.

use std::error::Error;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, MSG,
    PostThreadMessageW, SM_CXSMICON, WM_APP,
};

use crate::idioma::{self, t};
use crate::{atualizacao, espera, opcoes, painel, preferencias, sinal};

/// Argumento do processo que fica em espera; só o residente usa.
pub const ESPERAR: &str = "--esperar";

static OPCOES_ABERTAS: AtomicBool = AtomicBool::new(false);
/// A janela de opções fechou, e o que foi salvo ainda não foi relido.
static OPCOES_FECHARAM: AtomicBool = AtomicBool::new(false);
/// A janela de opções ou o aviso de versão nova pediu a atualização.
static PEDIU_ATUALIZACAO: AtomicBool = AtomicBool::new(false);
/// Uma procura pedida no menu.
static PROCURANDO: AtomicBool = AtomicBool::new(false);
/// Baixando, ou esperando a hora de instalar.
static ATUALIZANDO: AtomicBool = AtomicBool::new(false);

pub fn executar() -> Result<(), Box<dyn Error>> {
    if ja_aberto() {
        return Ok(());
    }
    let teclas = GlobalHotKeyManager::new()?;
    let mut atalhos = preferencias::atalhos();
    let capturar = MenuItem::new("", true, None);
    let gravar = MenuItem::new("", true, None);
    let opcoes = MenuItem::new("", true, None);
    let sair = MenuItem::new("", true, None);
    let escrever = |atalhos: [HotKey; 2]| {
        let t = t();
        let com = |nome, a| format!("{nome} ({})", opcoes::escrever(a));
        capturar.set_text(com(t.capturar, atalhos[0]));
        gravar.set_text(com(t.gravar_tela, atalhos[1]));
        opcoes.set_text(t.opcoes);
        sair.set_text(t.sair);
    };
    escrever(atalhos);
    // Procura uma versão nova ou, se já há uma, atualiza.
    let atualizar = MenuItem::new("", true, None);
    escrever_atualizacao(&atualizar);
    let menu = Menu::with_items(&[&capturar, &gravar, &atualizar, &opcoes, &sair])?;
    let _bandeja = TrayIconBuilder::new()
        .with_tooltip("Sidecrop")
        .with_icon(icone()?)
        .with_menu(Box::new(menu))
        .build()?;

    let mut captura = preparar()?;
    registrar(&teclas, atalhos);
    atualizacao::vigiar(acordador());
    let mut msg = MSG::default();
    // SAFETY: `msg` é válido durante todo o laço e só é usado nesta thread.
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe { DispatchMessageW(&msg) };
        while let Ok(e) = GlobalHotKeyEvent::receiver().try_recv() {
            if e.state != HotKeyState::Pressed || sinal::existe(opcoes::ESCOLHENDO) {
                continue;
            }
            if e.id == atalhos[1].id() {
                abrir_video(&mut captura)?;
            } else {
                abrir(&mut captura, "")?;
            }
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == *sair.id() {
                return Ok(());
            } else if e.id == *opcoes.id() {
                abrir_opcoes()?;
            } else if e.id == *atualizar.id() {
                if atualizacao::nova().is_some() {
                    iniciar_atualizacao();
                } else {
                    procurar_atualizacao();
                }
            } else if e.id == *gravar.id() {
                abrir_video(&mut captura)?;
            } else {
                abrir(&mut captura, "")?;
            }
        }
        if OPCOES_FECHARAM.swap(false, Ordering::AcqRel) {
            let antes = (idioma::atual(), atalhos);
            idioma::iniciar();
            atalhos = preferencias::atalhos();
            escrever(atalhos);
            if idioma::atual() != antes.0 {
                // O processo em espera nasce com um idioma só; o antigo sai sozinho, sem perder um print aberto.
                captura = preparar()?;
            }
            if atalhos != antes.1 {
                for a in antes.1 {
                    // Falha se ele já não tinha sido registrado.
                    let _ = teclas.unregister(a);
                }
                registrar(&teclas, atalhos);
            }
        }
        if PEDIU_ATUALIZACAO.swap(false, Ordering::AcqRel) {
            iniciar_atualizacao();
        }
        escrever_atualizacao(&atualizar);
    }
    Ok(())
}

/// Sem um dos atalhos o resto funciona, e o menu da bandeja continua servindo.
fn registrar(teclas: &GlobalHotKeyManager, atalhos: [HotKey; 2]) {
    let recusados = atalhos.map(|a| teclas.register(a).is_err().then_some(a));
    for a in recusados.into_iter().flatten() {
        crate::erro(&t().erro_tecla.replace("{}", &opcoes::escrever(a)));
    }
}

fn escrever_atualizacao(item: &MenuItem) {
    let t = t();
    let ocupado = if ATUALIZANDO.load(Ordering::Acquire) {
        Some(t.atualizando)
    } else if PROCURANDO.load(Ordering::Acquire) {
        Some(t.procurando)
    } else {
        None
    };
    item.set_enabled(ocupado.is_none());
    item.set_text(match (ocupado, atualizacao::nova()) {
        (Some(texto), _) => texto.to_owned(),
        (None, Some(v)) => t.atualizar_para.replace("{}", &v.to_string()),
        (None, None) => t.procurar_atualizacoes.to_owned(),
    });
}

/// Pedida no menu, vale mesmo com a procura automática desligada e sempre responde.
fn procurar_atualizacao() {
    if PROCURANDO.swap(true, Ordering::AcqRel) {
        return;
    }
    let acordar = acordador();
    acordar();
    std::thread::spawn(move || {
        let achada = atualizacao::procurar();
        PROCURANDO.store(false, Ordering::Release);
        acordar();
        let t = t();
        let mensagem = |nivel, texto: &str| {
            rfd::MessageDialog::new()
                .set_level(nivel)
                .set_title("Sidecrop")
                .set_description(texto)
        };
        match achada {
            Ok(Some(v)) => {
                let texto = t.pergunta_atualizar.replace("{}", &v.to_string());
                let resposta = mensagem(rfd::MessageLevel::Info, &texto)
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if resposta == rfd::MessageDialogResult::Yes {
                    PEDIU_ATUALIZACAO.store(true, Ordering::Release);
                    acordar();
                }
            }
            Ok(None) => {
                let texto = t.ja_atualizado.replace("{}", env!("CARGO_PKG_VERSION"));
                mensagem(rfd::MessageLevel::Info, &texto).show();
            }
            Err(e) => crate::erro(&format!("{}\n{e}", t.erro_procurar)),
        }
    });
}

/// Baixa e instala em segundo plano, sem interromper um print, um vídeo ou as opções abertas.
fn iniciar_atualizacao() {
    let Some(versao) = atualizacao::nova() else {
        return;
    };
    if ATUALIZANDO.swap(true, Ordering::AcqRel) {
        return;
    }
    let acordar = acordador();
    acordar();
    std::thread::spawn(move || {
        let livre = || {
            !OPCOES_ABERTAS.load(Ordering::Acquire)
                && !sinal::existe(painel::EVENTO)
                && !sinal::existe(espera::OCUPADA)
        };
        // Se der certo, o instalador encerra este processo antes de voltar.
        if let Err(e) = atualizacao::instalar(versao, livre) {
            crate::erro(&format!("{}\n{e}", t().erro_atualizar));
        }
        ATUALIZANDO.store(false, Ordering::Release);
        acordar();
    });
}

/// Para outra thread acordar o laço de mensagens. Se um menu aberto engolir o aviso, o próximo evento da
/// bandeja faz o mesmo.
fn acordador() -> impl Fn() + Send + 'static {
    // SAFETY: só lê o número desta thread, que é a principal e vive tanto quanto o processo.
    let thread = unsafe { GetCurrentThreadId() };
    move || {
        // SAFETY: a mensagem não leva ponteiros.
        unsafe { PostThreadMessageW(thread, WM_APP, 0, 0) };
    }
}

fn abrir_opcoes() -> std::io::Result<()> {
    if OPCOES_ABERTAS.swap(true, Ordering::AcqRel) {
        opcoes::mostrar();
        return Ok(());
    }
    let mut janela = Command::new(std::env::current_exe()?)
        .arg(crate::OPCOES)
        .args(atualizacao::nova().map(|v| v.to_string()))
        .spawn()?;
    // SAFETY: só autoriza o outro processo a vir para a frente.
    unsafe { AllowSetForegroundWindow(janela.id()) };
    let acordar = acordador();
    std::thread::spawn(move || {
        let fim = janela.wait();
        OPCOES_ABERTAS.store(false, Ordering::Release);
        OPCOES_FECHARAM.store(true, Ordering::Release);
        if fim.is_ok_and(|f| f.code() == Some(opcoes::PEDIU_ATUALIZACAO)) {
            PEDIU_ATUALIZACAO.store(true, Ordering::Release);
        }
        acordar();
    });
    Ok(())
}

/// Se outro Sidecrop já está na bandeja. O mutex fica aberto de propósito: o Windows o fecha com o processo.
fn ja_aberto() -> bool {
    // SAFETY: o nome é uma string UTF-16 estática terminada em zero, e o erro é lido logo em seguida.
    let erro = unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            windows_sys::core::w!("Sidecrop.residente"),
        );
        GetLastError()
    };
    // Acesso negado: o que está aberto roda como administrador.
    matches!(erro, ERROR_ALREADY_EXISTS | ERROR_ACCESS_DENIED)
}

/// Abre o processo que faz as capturas, já em espera (ver `espera`).
fn preparar() -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .arg(ESPERAR)
        .stdin(Stdio::piped())
        .spawn()
}

/// O mesmo atalho começa e termina uma gravação.
fn abrir_video(captura: &mut Child) -> Result<(), Box<dyn Error>> {
    if painel::parar() {
        return Ok(());
    }
    abrir(captura, espera::VIDEO)
}

/// Pede uma captura; quem está em espera ignora o pedido se a anterior ainda está aberta.
fn abrir(captura: &mut Child, pedido: &str) -> Result<(), Box<dyn Error>> {
    if captura.try_wait()?.is_some() {
        *captura = preparar()?;
    }
    // SAFETY: só autoriza o outro processo a vir para a frente; se falhar, ele abre sem o teclado.
    unsafe { AllowSetForegroundWindow(captura.id()) };
    if let Some(entrada) = &mut captura.stdin {
        writeln!(entrada, "{pedido}")?;
    }
    Ok(())
}

/// O logo embutido no executável pelo build.rs, no tamanho que a bandeja usa.
fn icone() -> Result<Icon, tray_icon::BadIcon> {
    // SAFETY: só lê uma medida do sistema.
    let lado = unsafe { GetSystemMetrics(SM_CXSMICON) } as u32;
    Icon::from_resource(1, Some((lado, lado)))
}
