use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "src/changelog/parse.rs"]
mod changelog;

fn main() {
    validate_changelog();
    stage_legal();
    stage_native_libraries();
    build_tauri();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && std::env::var_os("CARGO_FEATURE_LOCAL_INFERENCE").is_some()
    {
        link_clang_runtime();
    }
}

/// The app renders CHANGELOG.md in Settings and the release publishes it in
/// the update manifest, so a malformed changelog fails the build.
fn validate_changelog() {
    println!("cargo:rerun-if-changed=../CHANGELOG.md");
    let source = fs::read_to_string("../CHANGELOG.md").expect("could not read CHANGELOG.md");
    if let Err(error) = changelog::parse(&source) {
        panic!("CHANGELOG.md: {error}");
    }
}

fn link_clang_runtime() {
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");

    // llama.cpp's Metal availability checks need compiler-rt, which Rust's
    // -nodefaultlibs link does not include automatically.
    let output = std::process::Command::new("xcrun")
        .args(["clang", "--print-file-name=libclang_rt.osx.a"])
        .output()
        .expect("failed to locate the Xcode Clang runtime with xcrun");
    assert!(
        output.status.success(),
        "xcrun could not locate the Xcode Clang runtime: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = String::from_utf8(output.stdout).expect("Clang runtime path is not UTF-8");
    let path = std::path::Path::new(path.trim());
    assert!(
        path.is_file(),
        "Clang runtime not found: {}",
        path.display()
    );
    println!(
        "cargo:rustc-link-search=native={}",
        path.parent()
            .expect("Clang runtime has no parent")
            .display()
    );
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}

// Stages the legal folder that the app bundles. The English source license is
// kept only at the repository root as LICENSE.md, so it is copied in as
// SOURCE-LICENSE.md and links to it are rewritten for the bundle layout.
fn stage_legal() {
    let manifest =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest dir"));
    let source = manifest.join("legal");
    let license = manifest.join("../LICENSE.md");
    let notices = manifest.join("../THIRD_PARTY_NOTICES.txt");
    for path in [&source, &license, &notices] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let staged = manifest.join("gen/legal");
    let mut staging = Staging::new(&staged);
    stage_directory(&mut staging, &source, &staged, 0);
    let license = fs::read_to_string(&license).expect("failed to read LICENSE.md");
    staging.write(
        &staged.join("SOURCE-LICENSE.md"),
        license.replace("](src-tauri/legal/", "](").as_bytes(),
    );
    staging.copy(&notices, &staged.join("THIRD_PARTY_NOTICES.txt"));
    staging.finish();
    check_links(&staged);
}

fn stage_directory(staging: &mut Staging, from: &Path, to: &Path, depth: usize) {
    for entry in fs::read_dir(from).expect("failed to read the legal folder") {
        let path = entry.expect("failed to read a legal folder entry").path();
        let target = to.join(path.file_name().expect("legal entries have names"));
        if path.is_dir() {
            stage_directory(staging, &path, &target, depth + 1);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            // From legal/ the root license is ../../LICENSE.md; from legal/es/ it
            // is ../../../LICENSE.md. In the bundle it sits at legal/SOURCE-LICENSE.md.
            let text = fs::read_to_string(&path).expect("failed to read a legal document");
            let from = format!("]({}LICENSE.md", "../".repeat(depth + 2));
            let to = format!("]({}SOURCE-LICENSE.md", "../".repeat(depth));
            staging.write(&target, text.replace(&from, &to).as_bytes());
        } else {
            staging.copy(&path, &target);
        }
    }
}

/// Stages a folder that Tauri bundles. Tauri asks Cargo to rerun this script
/// when anything in the folder changes, so a file that is already current is
/// left untouched, and files no longer staged are removed at the end.
struct Staging {
    root: PathBuf,
    staged: HashSet<PathBuf>,
}

impl Staging {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            staged: HashSet::new(),
        }
    }

    fn write(&mut self, path: &Path, contents: &[u8]) {
        if fs::read(path).ok().as_deref() != Some(contents) {
            fs::create_dir_all(path.parent().expect("staged files have a folder"))
                .expect("failed to create a staged folder");
            fs::write(path, contents).expect("failed to write a staged file");
        }
        self.staged.insert(path.to_owned());
    }

    /// Copies unless the target has the source's size and is no older.
    fn copy(&mut self, from: &Path, to: &Path) {
        let source = fs::metadata(from).expect("failed to read a file to stage");
        let current = fs::metadata(to).is_ok_and(|target| {
            target.len() == source.len()
                && matches!(
                    (target.modified(), source.modified()),
                    (Ok(target), Ok(source)) if target >= source
                )
        });
        if !current {
            fs::create_dir_all(to.parent().expect("staged files have a folder"))
                .expect("failed to create a staged folder");
            fs::copy(from, to).expect("failed to stage a file");
        }
        self.staged.insert(to.to_owned());
    }

    fn finish(self) {
        fs::create_dir_all(&self.root).expect("failed to create a staged folder");
        self.prune(&self.root);
    }

    fn prune(&self, folder: &Path) {
        for entry in fs::read_dir(folder).expect("failed to read a staged folder") {
            let path = entry.expect("failed to read a staged entry").path();
            if path.is_dir() {
                self.prune(&path);
                if fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_none()) {
                    fs::remove_dir(&path).expect("failed to remove an empty staged folder");
                }
            } else if !self.staged.contains(&path) {
                fs::remove_file(&path).expect("failed to remove a stale staged file");
            }
        }
    }
}

// Fails the build when a bundled document links to a file the bundle lacks.
fn check_links(directory: &Path) {
    for entry in fs::read_dir(directory).expect("failed to read the staged legal folder") {
        let path = entry.expect("failed to read a staged legal entry").path();
        if path.is_dir() {
            check_links(&path);
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("failed to read a staged legal document");
        for link in text.split("](").skip(1) {
            let Some(end) = link.find(')') else { continue };
            let target = link[..end].split('#').next().unwrap_or_default();
            if target.is_empty() || target.contains(':') || target.starts_with('/') {
                continue;
            }
            let parent = path.parent().expect("staged documents have a folder");
            assert!(
                parent.join(target).exists(),
                "{} links to {target}, which is not in the bundled legal folder",
                path.display()
            );
        }
    }
}

// Windows builds link llama.cpp as DLLs and load its compute backends at
// runtime. Stages them for tauri.windows.conf.json: the libraries and the
// Microsoft C++ runtime they use go beside the program, and the backends into
// its backends folder. Shipping the runtime app-local means users need no
// Visual C++ Redistributable. Development builds load the backends from here.
fn stage_native_libraries() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let staged =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest dir"))
            .join("gen/native");
    let mut staging = Staging::new(&staged);
    println!("cargo:rerun-if-env-changed=DEP_LLAMA_BACKENDS_DIR");
    // Set by llama-cpp-sys-2 when local inference is on.
    let Some(backends) = env::var_os("DEP_LLAMA_BACKENDS_DIR").map(PathBuf::from) else {
        staging.finish();
        return;
    };
    let libraries = backends
        .parent()
        .expect("the backends folder has a parent")
        .join("bin");
    println!("cargo:rerun-if-changed={}", backends.display());
    println!("cargo:rerun-if-changed={}", libraries.display());
    copy_libraries(&mut staging, &libraries, &staged, |_| true);
    // Separate folders let the app load the CPU backend without Vulkan.
    let staged_backends = staged.join("backends");
    copy_libraries(
        &mut staging,
        &backends,
        &staged_backends.join("cpu"),
        |name| name.starts_with("ggml-cpu"),
    );
    copy_libraries(
        &mut staging,
        &backends,
        &staged_backends.join("vulkan"),
        |name| name == "ggml-vulkan.dll",
    );
    println!(
        "cargo:rustc-env=ISOBOARD_LLAMA_BACKENDS={}",
        staged_backends.display()
    );
    let runtime = msvc_runtime_folder();
    println!("cargo:rerun-if-changed={}", runtime.display());
    copy_libraries(&mut staging, &runtime, &staged, |name| {
        MSVC_RUNTIME.contains(&name)
    });
    staging.finish();
}

/// The Microsoft C++ runtime libraries that llama.cpp imports.
const MSVC_RUNTIME: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

/// Finds the redistributable runtime of the Visual Studio build tools that
/// compile llama.cpp: from a developer prompt's VCToolsRedistDir, or else
/// from the newest installation that vswhere reports.
fn msvc_runtime_folder() -> PathBuf {
    println!("cargo:rerun-if-env-changed=VCToolsRedistDir");
    let redist = env::var_os("VCToolsRedistDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let vswhere = PathBuf::from(
                env::var_os("ProgramFiles(x86)").expect("Windows sets ProgramFiles(x86)"),
            )
            .join("Microsoft Visual Studio/Installer/vswhere.exe");
            let output = std::process::Command::new(vswhere)
                .args(["-latest", "-products", "*", "-requires"])
                .arg("Microsoft.VisualStudio.Component.VC.Tools.x86.x64")
                .args(["-property", "installationPath"])
                .output()
                .expect("failed to run vswhere to find Visual Studio");
            let installation = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
            let version = fs::read_to_string(
                installation.join("VC/Auxiliary/Build/Microsoft.VCRedistVersion.default.txt"),
            )
            .expect("failed to read the Visual C++ redistributable version");
            installation.join("VC/Redist/MSVC").join(version.trim())
        });
    let architecture = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("aarch64") => "arm64",
        other => panic!("no Visual C++ runtime for architecture {other:?}"),
    };
    let folder = redist.join(architecture);
    fs::read_dir(&folder)
        .expect("failed to read the Visual C++ redistributable folder")
        .map(|entry| {
            entry
                .expect("failed to read a redistributable entry")
                .path()
        })
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("Microsoft.VC") && name.ends_with(".CRT"))
        })
        .unwrap_or_else(|| panic!("no C++ runtime folder in {}", folder.display()))
}

fn copy_libraries(staging: &mut Staging, from: &Path, to: &Path, include: impl Fn(&str) -> bool) {
    let mut copied = 0;
    for entry in fs::read_dir(from).expect("failed to read a native library folder") {
        let path = entry.expect("failed to read a native library entry").path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.to_ascii_lowercase().ends_with(".dll") && include(&name.to_ascii_lowercase()) {
            staging.copy(&path, &to.join(name));
            copied += 1;
        }
    }
    assert!(copied > 0, "no libraries to stage in {}", from.display());
}

/// Tauri embeds its Windows manifest only into the app binary. Test and
/// example executables then load Common Controls 5, which lacks the dialog
/// entry points that the dialog plugin links, and fail to start. Embedding
/// the manifest for every linked target keeps them all on Common Controls 6.
fn build_tauri() {
    let windows_msvc = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !windows_msvc {
        tauri_build::build();
        return;
    }
    let manifest =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest dir"))
            .join("windows-app-manifest.xml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()),
    )
    .expect("failed to run the Tauri build script");
}
