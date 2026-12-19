fn main() {
    println!("cargo:rerun-if-changed=planner.rc");
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    embed_resource::compile("planner.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Phoenix planner resource");
}
