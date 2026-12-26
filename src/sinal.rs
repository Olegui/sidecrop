//! Avisos entre os processos do Sidecrop: um evento do Windows com nome, que existe enquanto algo acontece.

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE,
};
use windows_sys::core::PCWSTR;

pub struct Sinal(HANDLE);

// SAFETY: um identificador de evento vale em qualquer thread do processo.
unsafe impl Send for Sinal {}

impl Sinal {
    /// `nome` é uma string estática, feita com `w!`.
    pub fn novo(nome: PCWSTR) -> Self {
        // SAFETY: o nome termina em zero.
        Self(unsafe { CreateEventW(std::ptr::null(), 1, 0, nome) })
    }
}

impl Drop for Sinal {
    fn drop(&mut self) {
        // SAFETY: o evento foi criado em `novo` e só é fechado aqui.
        unsafe { CloseHandle(self.0) };
    }
}

pub fn existe(nome: PCWSTR) -> bool {
    // SAFETY: o nome termina em zero, e o identificador é fechado logo em seguida.
    unsafe {
        let e = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, nome);
        !e.is_null() && CloseHandle(e) != 0
    }
}
