#![forbid(unsafe_code)]
fn main() {
    #[cfg(windows)]
    {
        let icon = "../../scripts/launcher/DotaStreamKit.ico";
        println!("cargo:rerun-if-changed={icon}");
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", "DotaStreamKit")
            .set("FileDescription", "DotaStreamKit Launcher")
            .compile()
            .expect("embed Windows launcher icon");
    }
}
