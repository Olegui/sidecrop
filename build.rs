fn main() {
    println!("cargo:rerun-if-changed=assets/sidecrop.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/sidecrop.ico")
        .set("FileDescription", "Sidecrop")
        .set("ProductName", "Sidecrop")
        .compile()
        .expect("falha ao embutir o ícone; o Windows SDK está instalado?");
}
