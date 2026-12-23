fn main() {
    let commands = &[
        "initialized",
        "unlock",
        "lock",
        "touch",
        "report_list",
        "report_get",
        "report_save",
        "report_delete",
        "key_status",
        "key_set",
        "source_list",
        "search",
        "export",
        "open_url",
        "update_info",
        "update_automatic",
        "update_check",
        "update_install",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("Build Tauri permissions");
}
