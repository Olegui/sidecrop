//! Modo residente (só no Windows): ícone na bandeja e PrintScreen abrindo a seleção.

use std::error::Error;
use std::io::Write;
use std::process::{Child, Command, Stdio};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, MSG, SM_CXSMICON,
};

use crate::inicializacao;

/// Argumento do processo que fica em espera; só o residente usa.
pub const ESPERAR: &str = "--esperar";

pub fn executar() -> Result<(), Box<dyn Error>> {
    let teclas = GlobalHotKeyManager::new()?;
    teclas.register(HotKey::new(None, Code::PrintScreen)).map_err(|e| {
        format!("Não foi possível usar a tecla PrintScreen. O Sidecrop já está aberto ou outro programa usa essa tecla.\n{e}")
    })?;

    let capturar = MenuItem::new("Capturar (PrintScreen)", true, None);
    let iniciar = CheckMenuItem::new(
        "Abrir com o Windows",
        true,
        inicializacao::ligada(inicializacao::NOME),
        None,
    );
    let sair = MenuItem::new("Sair", true, None);
    let _bandeja = TrayIconBuilder::new()
        .with_tooltip("Sidecrop")
        .with_icon(icone()?)
        .with_menu(Box::new(Menu::with_items(&[&capturar, &iniciar, &sair])?))
        .build()?;

    let mut captura = preparar()?;
    let mut msg = MSG::default();
    // SAFETY: `msg` é válido durante todo o laço e só é usado nesta thread.
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe { DispatchMessageW(&msg) };
        while let Ok(e) = GlobalHotKeyEvent::receiver().try_recv() {
            if e.state == HotKeyState::Pressed {
                abrir(&mut captura)?;
            }
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == *sair.id() {
                return Ok(());
            }
            if e.id == *iniciar.id() {
                let ligar = !inicializacao::ligada(inicializacao::NOME);
                if let Err(e) = inicializacao::definir(inicializacao::NOME, ligar) {
                    crate::erro(&format!(
                        "Não foi possível mudar a abertura com o Windows.\n{e}"
                    ));
                }
                iniciar.set_checked(inicializacao::ligada(inicializacao::NOME));
                continue;
            }
            abrir(&mut captura)?;
        }
    }
    Ok(())
}

/// Abre o processo que faz as capturas, já em espera (ver `espera`).
fn preparar() -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .arg(ESPERAR)
        .stdin(Stdio::piped())
        .spawn()
}

/// Pede uma captura; quem está em espera ignora o pedido se a anterior ainda está aberta.
fn abrir(captura: &mut Child) -> Result<(), Box<dyn Error>> {
    if captura.try_wait()?.is_some() {
        *captura = preparar()?;
    }
    // SAFETY: só autoriza o outro processo a vir para a frente; se falhar, ele abre sem o teclado.
    unsafe { AllowSetForegroundWindow(captura.id()) };
    if let Some(entrada) = &mut captura.stdin {
        entrada.write_all(b"\n")?;
    }
    Ok(())
}

/// O logo embutido no executável pelo build.rs, no tamanho que a bandeja usa.
fn icone() -> Result<Icon, tray_icon::BadIcon> {
    // SAFETY: só lê uma medida do sistema.
    let lado = unsafe { GetSystemMetrics(SM_CXSMICON) } as u32;
    Icon::from_resource(1, Some((lado, lado)))
}
