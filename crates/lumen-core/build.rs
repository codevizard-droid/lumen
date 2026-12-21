fn main() {
    // Recompile the embedded SQLx migrations whenever the folder changes.
    println!("cargo:rerun-if-changed=migrations");
}
