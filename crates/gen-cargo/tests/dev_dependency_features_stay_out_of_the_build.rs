use std::fs;
use std::process::Command;

use gen_cargo::build_spec;
use tempfile::TempDir;

fn write(root: &std::path::Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn fixture() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        r#"[package]
name = "app"
version = "0.1.0"
edition = "2021"

[dependencies]
lib = { path = "lib", default-features = false, features = ["slim"] }

[dev-dependencies]
lib = { path = "lib" }
"#,
    );
    write(root, "src/lib.rs", "pub fn f() {}\n");
    write(
        root,
        "lib/Cargo.toml",
        r#"[package]
name = "lib"
version = "0.1.0"
edition = "2021"

[dependencies]
heavy = { path = "../heavy", optional = true }

[features]
default = ["full"]
full = ["slim", "dep:heavy"]
slim = []
"#,
    );
    write(root, "lib/src/lib.rs", "pub fn l() {}\n");
    write(
        root,
        "heavy/Cargo.toml",
        "[package]\nname = \"heavy\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(root, "heavy/src/lib.rs", "pub fn h() {}\n");
    let out = Command::new("cargo")
        .args(["generate-lockfile", "--offline"])
        .current_dir(root)
        .output()
        .expect("cargo generate-lockfile");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    dir
}

fn host_triple() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-unknown-linux-gnu"
    }
}

#[test]
fn a_feature_only_a_dev_dependency_asks_for_is_not_built() {
    let dir = fixture();
    for target in [host_triple(), ""] {
        let spec = build_spec::generate_for_target(dir.path(), target).expect("spec");
        let lib = spec
            .crates
            .values()
            .find(|c| c.name == "lib")
            .expect("lib is a normal dependency");
        assert_eq!(
            lib.features,
            vec!["slim".to_string()],
            "target {target:?}: lib builds with the features the build asks for, not the test's"
        );
        assert!(
            lib.runtime_dependencies.iter().all(|d| d.name != "heavy"),
            "target {target:?}: heavy is reached only through the dev-dependency's default features"
        );
        assert!(
            spec.crates.values().all(|c| c.name != "heavy"),
            "target {target:?}: heavy must not be in the build spec"
        );
    }
}

fn cross_fixture() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        r#"[package]
name = "app"
version = "0.1.0"
edition = "2021"

[build-dependencies]
tool = { path = "tool" }
"#,
    );
    write(root, "src/lib.rs", "pub fn f() {}\n");
    write(root, "build.rs", "fn main() {}\n");
    write(
        root,
        "tool/Cargo.toml",
        r#"[package]
name = "tool"
version = "0.1.0"
edition = "2021"

[target.'cfg(target_os = "linux")'.dependencies]
linuxonly = { path = "../linuxonly" }
"#,
    );
    write(root, "tool/src/lib.rs", "pub fn t() {}\n");
    write(
        root,
        "linuxonly/Cargo.toml",
        "[package]\nname = \"linuxonly\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(root, "linuxonly/src/lib.rs", "pub fn l() {}\n");
    let out = Command::new("cargo")
        .args(["generate-lockfile", "--offline"])
        .current_dir(root)
        .output()
        .expect("cargo generate-lockfile");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    dir
}

#[test]
fn a_linux_build_keeps_the_linux_dependencies_of_its_build_tools_wherever_gen_runs() {
    let dir = cross_fixture();
    for target in ["x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu"] {
        let spec = build_spec::generate_for_target(dir.path(), target).expect("spec");
        assert!(
            spec.crates.values().any(|c| c.name == "linuxonly"),
            "target {target}: a build tool's linux dependency must be in the spec"
        );
    }
}
