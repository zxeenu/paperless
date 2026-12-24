use std::fmt::Write;
use std::{env, fs, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
    println!("cargo::rerun-if-changed=resources/legal");
    legal_documents();
}

/// Compiles in every file under `resources/legal/<kind>/`, as `(kind, file name, text)`, for
/// `legal::LegalLibrary` to read: the binary is deployed without the repository.
fn legal_documents() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("resources/legal");
    let mut files = Vec::new();
    for kind in fs::read_dir(&root).into_iter().flatten().flatten() {
        if !kind.path().is_dir() {
            continue;
        }
        for file in fs::read_dir(kind.path()).unwrap().flatten() {
            files.push((
                kind.file_name().into_string().unwrap(),
                file.file_name().into_string().unwrap(),
                file.path(),
            ));
        }
    }
    files.sort();

    let mut code = String::from("&[\n");
    for (kind, name, path) in files {
        writeln!(
            code,
            "    ({kind:?}, {name:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    code.push(']');
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("legal_documents.rs"),
        code,
    )
    .unwrap();
}
