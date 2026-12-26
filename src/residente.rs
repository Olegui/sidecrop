//! Modo residente (só no Windows): ícone na bandeja e PrintScreen abrindo a seleção.

use std::error::Error;
use std::io::Write;
use std::process::{Child, Command, Stdio};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, Submenu},
};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, MSG, SM_CXSMICON,
};

use crate::idioma::{self, IDIOMAS, t};
use crate::{espera, inicializacao, painel};

/// Argumento do processo que fica em espera; só o residente usa.
pub const ESPERAR: &str = "--esperar";

pub fn executar() -> Result<(), Box<dyn Error>> {
    if ja_aberto() {
        return Ok(());
    }
    let teclas = GlobalHotKeyManager::new()?;
    teclas
        .register(HotKey::new(None, Code::PrintScreen))
        .map_err(|_| t().erro_tecla)?;
    let tecla_video = HotKey::new(Some(Modifiers::SHIFT), Code::PrintScreen);
    if teclas.register(tecla_video).is_err() {
        // O print funciona do mesmo jeito, e o vídeo continua no menu.
        crate::erro(t().erro_tecla_video);
    }

    let capturar = MenuItem::new(t().capturar, true, None);
    let gravar = MenuItem::new(t().gravar_tela, true, None);
    let iniciar = CheckMenuItem::new(
        t().abrir_com_windows,
        true,
        inicializacao::ligada(inicializacao::NOME),
        None,
    );
    let idiomas = Submenu::new(t().idioma, true);
    let opcoes: Vec<_> = IDIOMAS
        .iter()
        .enumerate()
        .map(|(i, l)| CheckMenuItem::new(l.nome, true, i == idioma::atual(), None))
        .collect();
    for o in &opcoes {
        idiomas.append(o)?;
    }
    let sair = MenuItem::new(t().sair, true, None);
    let _bandeja = TrayIconBuilder::new()
        .with_tooltip("Sidecrop")
        .with_icon(icone()?)
        .with_menu(Box::new(Menu::with_items(&[
            &capturar, &gravar, &iniciar, &idiomas, &sair,
        ])?))
        .build()?;

    let mut captura = preparar()?;
    let mut msg = MSG::default();
    // SAFETY: `msg` é válido durante todo o laço e só é usado nesta thread.
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe { DispatchMessageW(&msg) };
        while let Ok(e) = GlobalHotKeyEvent::receiver().try_recv() {
            if e.state == HotKeyState::Pressed {
                if e.id == tecla_video.id() {
                    abrir_video(&mut captura)?;
                } else {
                    abrir(&mut captura, "")?;
                }
            }
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == *sair.id() {
                return Ok(());
            }
            if e.id == *iniciar.id() {
                let ligar = !inicializacao::ligada(inicializacao::NOME);
                if let Err(e) = inicializacao::definir(inicializacao::NOME, ligar) {
                    crate::erro(&format!("{}\n{e}", t().erro_abrir_com_windows));
                }
                iniciar.set_checked(inicializacao::ligada(inicializacao::NOME));
                continue;
            }
            if let Some(i) = opcoes.iter().position(|o| e.id == *o.id()) {
                idioma::definir(i);
                for (j, o) in opcoes.iter().enumerate() {
                    o.set_checked(j == i);
                }
                capturar.set_text(t().capturar);
                gravar.set_text(t().gravar_tela);
                iniciar.set_text(t().abrir_com_windows);
                idiomas.set_text(t().idioma);
                sair.set_text(t().sair);
                // O processo em espera nasce com um idioma só; o antigo sai sozinho, sem perder um print aberto.
                captura = preparar()?;
                continue;
            }
            if e.id == *gravar.id() {
                abrir_video(&mut captura)?;
                continue;
            }
            abrir(&mut captura, "")?;
        }
    }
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
