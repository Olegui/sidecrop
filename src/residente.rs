//! Modo residente (só no Windows): ícone na bandeja e PrintScreen abrindo a seleção.

use std::error::Error;
use std::process::{Child, Command};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};

use crate::inicializacao;

const LADO: u32 = 32;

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

    let mut captura = None;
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

/// Cada captura é um processo próprio; ignora o pedido se a anterior ainda está aberta.
fn abrir(captura: &mut Option<Child>) -> Result<(), Box<dyn Error>> {
    if let Some(anterior) = captura
        && anterior.try_wait()?.is_none()
    {
        return Ok(());
    }
    *captura = Some(
        Command::new(std::env::current_exe()?)
            .arg("--capturar")
            .spawn()?,
    );
    Ok(())
}

/// Quatro cantos de seleção em branco sobre fundo escuro, legível em barra clara ou escura.
fn icone() -> Result<Icon, tray_icon::BadIcon> {
    let pixels = (0..LADO * LADO).flat_map(|i| {
        let (x, y) = (i % LADO, i / LADO);
        let (dx, dy) = (x.min(LADO - 1 - x), y.min(LADO - 1 - y));
        let canto = (6..13).contains(&dx) && (6..13).contains(&dy) && (dx < 9 || dy < 9);
        let tom = if canto { 255 } else { 32 };
        [tom, tom, tom, 255]
    });
    Icon::from_rgba(pixels.collect(), LADO, LADO)
}
