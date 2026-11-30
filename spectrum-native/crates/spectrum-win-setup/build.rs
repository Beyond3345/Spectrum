fn main() {
    println!("cargo:rerun-if-env-changed=SPECTRUM_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=setup.rc");
        println!("cargo:rerun-if-changed=setup.manifest");
        println!("cargo:rerun-if-changed=../../assets/icons/app/icon.ico");
        embed_resource::compile("setup.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap_or_else(|error| panic!("Cannot embed Spectrum setup icon: {error}"));
    }
}
