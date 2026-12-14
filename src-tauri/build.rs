fn main() {
    let commands = &[
        "initialized",
        "unlock",
        "action",
        "lock",
        "package_case",
        "export",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("Build Tauri permissions");
}
