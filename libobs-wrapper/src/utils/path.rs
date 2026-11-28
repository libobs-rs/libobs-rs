use std::{
    env,
    path::{Path, PathBuf},
};

use super::ObsString;

/// Builds into an `ObsString` that represents a path used
/// by libobs.
///
/// Note that only this path only supports UTF-8 for the
/// entire absolute path because libobs only supports
/// UTF-8.
#[derive(Clone, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ObsPath {
    path: PathBuf,
}

impl ObsPath {
    /// Creates a new `ObsPath` strictly using the path
    /// `path_str` without any modifications.
    ///
    /// If you want to create a relative path, use
    /// `ObsPath::from_relative`.
    pub fn new(path_str: &str) -> Self {
        Self {
            path: Path::new(path_str).into(),
        }
    }

    /// Creates a new `ObsPath` with `path_str`
    /// appended to the directory the OBS runtime is expected in.
    ///
    /// This is the directory which the executable file is in. When the executable is a Cargo
    /// test binary (which Cargo places in `target/<profile>/deps` or, since Cargo 1.100, in
    /// `target/<profile>/build/<pkg>/<hash>/out`) and the runtime isn't next to it, the Cargo
    /// profile directory (`target/<profile>`) is used instead if it contains the runtime.
    ///
    /// If you want to create an absolute path, use
    /// `ObsPath::new`.
    pub fn from_relative(path_str: &str) -> Self {
        let obs_path = Self {
            path: runtime_base_dir(),
        };

        let path_str = path_str.trim_matches('/');

        obs_path.push(path_str)
    }

    /// Modifies the path to point to the path
    /// `path_str` appended to the current path which
    /// `ObsPath` is pointing to.
    pub fn push(mut self, value: &str) -> Self {
        let split = value.split(['/', '\\'].as_ref());

        for item in split {
            if !item.is_empty() {
                self.path.push(item);
            }
        }

        self
    }

    /// Modifies the path to point to its current
    /// parent. This is analogous to `Obs::push(".")`.
    pub fn pop(mut self) -> Self {
        self.path.pop();
        self
    }

    /// Consumes the `ObsPath` to create a new
    /// immutable ObsString that encodes a UTF-8
    /// C-type string which describes the path that
    /// the `ObsPath` is pointing to.
    ///
    /// Note that this function is lossy in that
    /// any non-Unicode data is completely removed
    /// from the string. This is because libobs
    /// does not support non-Unicode characters in
    /// its path.
    pub fn build(self) -> ObsString {
        let mut bytes = self.path.display().to_string().replace("\\", "/");

        if self.path.is_dir() {
            bytes += "/";
        }
        let obs_string = ObsString::from(bytes.as_str());

        drop(self);
        obs_string
    }
}

impl From<ObsPath> for ObsString {
    fn from(val: ObsPath) -> Self {
        val.build()
    }
}

impl From<ObsPath> for PathBuf {
    fn from(val: ObsPath) -> Self {
        val.path
    }
}

/// The directory containing the current executable.
pub(crate) fn executable_dir() -> PathBuf {
    match env::current_exe() {
        Ok(mut path) => {
            path.pop();
            path
        }
        Err(err) => {
            log::warn!("Could not resolve current executable for relative OBS path: {err}");
            env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    }
}

/// If `exe_dir` is a directory Cargo places test binaries in, returns the Cargo profile
/// directory (`target/<profile>`), which is where `cargo obs-build` installs the runtime.
///
/// Recognizes `target/<profile>/deps` (legacy layout) and
/// `target/<profile>/build/<pkg>/<hash>/out` (Cargo's build-dir layout, default since 1.100).
pub(crate) fn cargo_profile_dir(exe_dir: &Path) -> Option<PathBuf> {
    let name = exe_dir.file_name()?;
    if name == "deps" {
        return exe_dir.parent().map(Path::to_path_buf);
    }

    if name != "out" {
        return None;
    }

    let build_dir = exe_dir.parent()?.parent()?.parent()?;
    if build_dir.file_name()? != "build" {
        return None;
    }

    build_dir.parent().map(Path::to_path_buf)
}

/// The directory exe-relative OBS runtime paths are resolved against.
pub(crate) fn runtime_base_dir() -> PathBuf {
    resolve_runtime_base_dir(&executable_dir())
}

const RUNTIME_MARKER: &str = "data/libobs";

pub(crate) fn resolve_runtime_base_dir(exe_dir: &Path) -> PathBuf {
    if exe_dir.join(RUNTIME_MARKER).is_dir() {
        return exe_dir.to_path_buf();
    }

    match cargo_profile_dir(exe_dir) {
        Some(profile_dir) if profile_dir.join(RUNTIME_MARKER).is_dir() => profile_dir,
        _ => exe_dir.to_path_buf(),
    }
}

/// OBS spawns helper executables (e.g. `obs-ffmpeg-mux`) from the directory of the *current
/// executable*. When the executable is a Cargo test binary that lives in its own hashed
/// directory, link the helpers from the Cargo profile directory next to it.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn provide_runtime_helpers_next_to_executable() {
    #[cfg(windows)]
    const HELPERS: &[&str] = &["obs-ffmpeg-mux.exe", "obs-nvenc-test.exe"];
    #[cfg(target_os = "macos")]
    const HELPERS: &[&str] = &["obs-ffmpeg-mux"];

    let exe_dir = executable_dir();
    let Some(profile_dir) = cargo_profile_dir(&exe_dir) else {
        return;
    };

    for helper in HELPERS {
        let destination = exe_dir.join(helper);
        let source = profile_dir.join(helper);
        if destination.exists() || !source.is_file() {
            continue;
        }

        #[cfg(windows)]
        let result = std::fs::hard_link(&source, &destination)
            .or_else(|_| std::fs::copy(&source, &destination).map(|_| ()));
        #[cfg(target_os = "macos")]
        let result = std::os::unix::fs::symlink(&source, &destination);

        match result {
            Ok(()) => log::debug!(
                "[libobs-wrapper]: Linked OBS helper '{}' next to the executable",
                source.display()
            ),
            Err(error) => log::warn!(
                "[libobs-wrapper]: Failed to provide OBS helper '{}' at '{}': {error}",
                source.display(),
                destination.display()
            ),
        }
    }
}
