fn main() {
    // Tauri embeds this folder at compile time. It only has content after `npm run build`, and the
    // Rust tests don't need it to.
    std::fs::create_dir_all("ui/dist").expect("create ui/dist");
    tauri_build::build()
}
