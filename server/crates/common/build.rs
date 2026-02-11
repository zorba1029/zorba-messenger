use std::path::PathBuf;

fn main() {
    let proto_dir = PathBuf::from("../../../proto/messenger/v1");

    // Check if proto directory exists yet (Task #2 may be in progress)
    if !proto_dir.exists() {
        println!("cargo:warning=Proto directory not found yet, skipping protobuf compilation");
        println!("cargo:warning=This is expected if proto-engineer hasn't completed Task #2");
        return;
    }

    // Find all .proto files in the directory
    let proto_files: Vec<PathBuf> = std::fs::read_dir(&proto_dir)
        .expect("Failed to read proto directory")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension()? == "proto" {
                Some(path)
            } else {
                None
            }
        })
        .collect();

    if proto_files.is_empty() {
        println!(
            "cargo:warning=No .proto files found in {}",
            proto_dir.display()
        );
        return;
    }

    // Compile all proto files
    prost_build::Config::new()
        .compile_protos(&proto_files, &[PathBuf::from("../../../proto")])
        .expect("Failed to compile protobuf files");

    // Re-run if any proto file changes
    for proto_file in &proto_files {
        println!("cargo:rerun-if-changed={}", proto_file.display());
    }
    println!("cargo:rerun-if-changed={}", proto_dir.display());
}
