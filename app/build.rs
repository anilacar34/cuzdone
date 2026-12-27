// Icon and details of the program on Windows
fn main() {
    println!("cargo:rerun-if-changed=../index.html");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("cuzdone.ico").set("ProductName", "Cuzdone").set("FileDescription", "Cuzdone");
        r.compile().unwrap();
    }
}
