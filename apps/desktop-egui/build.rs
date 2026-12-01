fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // winresource invokes LLVM windres for gnullvm. LLVM windres currently
    // emits an x86_64 resource object even for aarch64 targets, which makes
    // the final link fail with a machine-type mismatch. Native MSVC ARM64
    // builds still get the icon.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo:warning=skipping Windows icon resource for aarch64 gnullvm");
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("../../assets/icon.ico");
    resource
        .compile()
        .expect("failed to compile Windows icon resource");
}
