use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let out_dir = Path::new(&out_dir);

    generate_doc_tests(out_dir);
}

/// Generates `doc_test!` macro invocations in `out_dir` for each command AsciiDoc file under `doc/`.
fn generate_doc_tests(out_dir: &Path) {
    let doc_dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("doc");
    println!("cargo:rerun-if-changed={}", doc_dir.display());

    let mut entries: Vec<_> = fs::read_dir(&doc_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|ext| ext == "adoc")
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s == "bite" || s.starts_with("bite-"))
        })
        .collect();
    entries.sort();

    let mut tests = String::new();
    for path in entries {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let fn_name = stem.replace(['-', '.'], "_");
        writeln!(tests, "doc_test!({fn_name}, {stem:?});").unwrap();
    }

    fs::write(out_dir.join("doc_tests.rs"), tests).unwrap();
}
