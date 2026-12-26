fn main() {
    let build = std::env::var("ATHENA_BUILD_NUMBER").unwrap_or_else(|_| "0".into());
    println!("cargo:rustc-env=ATHENA_BUILD_NUMBER={build}");
    println!("cargo:rerun-if-env-changed=ATHENA_BUILD_NUMBER");
    tauri_build::build()
}
