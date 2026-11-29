// Embeds assets/icons/icon.ico into the .exe so Explorer, the taskbar and Startup
// shortcuts show the Shush logo. Failure here is non-fatal (you just get the
// default icon).
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/icon.ico");
        res.set("ProductName", "Shush");
        res.set("FileDescription", "Shush noise cancellation");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the exe icon: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
}
