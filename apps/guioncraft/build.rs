//! Pone el icono de GuionCraft (icono/guion.ico) dentro del .exe en Windows, para que lo
//! muestren el Explorador y los accesos directos. Si no se puede (por ejemplo, falta el
//! compilador de recursos de Windows), solo avisa: el programa compila igual, sin ese icono.

fn main() {
    println!("cargo:rerun-if-changed=../../icono/guion.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut recurso = winresource::WindowsResource::new();
        recurso.set_icon("../../icono/guion.ico");
        if let Err(e) = recurso.compile() {
            println!("cargo:warning=No se pudo poner el icono dentro del .exe: {e}");
        }
    }
}
