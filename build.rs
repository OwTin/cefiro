fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("cefiro.ico");
        res.set("ProductName", "Céfiro");
        res.set("FileDescription", "Céfiro — Navegador ligero en Rust");
        let _ = res.compile();
    }
}
