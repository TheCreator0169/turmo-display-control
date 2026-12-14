fn main() {
    println!("cargo:rerun-if-changed=turmo.rc");
    println!("cargo:rerun-if-changed=../installer/turmo.ico");
    embed_resource::compile("turmo.rc", embed_resource::NONE).manifest_optional().unwrap();
}
