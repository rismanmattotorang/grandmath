//! Starts Lean's language server through the relay of `gm_lean`. Zed starts a server only
//! in a folder that the learner trusts, because a lakefile is a program.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, bail};
use async_trait::async_trait;
use gpui::AsyncApp;
use language::{
    LspAdapter, LspAdapterDelegate, LspInstaller, ManifestName, ManifestProvider, ManifestQuery,
    Toolchain,
};
use lsp::{LanguageServerBinary, LanguageServerName};
use util::rel_path::RelPath;

/// The app starts itself with this option to be the relay.
pub(crate) const OPTION: &str = "--lean-server";
pub(crate) const NAME: LanguageServerName = LanguageServerName::new_static("lean");

/// Runs the relay if the command line asks for it. `arguments` come after the program.
pub fn serve(mut arguments: impl Iterator<Item = std::ffi::OsString>) -> Option<io::Result<()>> {
    if arguments.next()? != OPTION {
        return None;
    }
    let lake = arguments.next().map(PathBuf::from);
    let home = std::env::home_dir().unwrap_or_default();
    Some(gm_lean::relay(
        io::stdin(),
        io::stdout(),
        lake.as_deref(),
        &home,
    ))
}

pub(super) struct LeanServer;

impl LspInstaller for LeanServer {
    type BinaryVersion = ();

    /// Always there: the relay itself says what is missing.
    async fn check_if_user_installed(
        &self,
        delegate: &Arc<dyn LspAdapterDelegate>,
        _: Option<Toolchain>,
        _: &AsyncApp,
    ) -> Option<LanguageServerBinary> {
        // A login shell can have a shorter search path than the app, and the other way round.
        let lake = delegate.which("lake".as_ref()).await.or_else(lake_on_path);
        let mut arguments = vec![OPTION.into()];
        arguments.extend(lake.map(PathBuf::into_os_string));
        Some(LanguageServerBinary {
            path: std::env::current_exe().ok()?,
            arguments,
            env: Some(delegate.shell_env().await),
        })
    }

    async fn fetch_latest_server_version(
        &self,
        _: &Arc<dyn LspAdapterDelegate>,
        _: bool,
        _: &mut AsyncApp,
    ) -> Result<()> {
        bail!("GrandMath does not install Lean")
    }

    fn fetch_server_binary(
        &self,
        (): (),
        _: PathBuf,
        _: &Arc<dyn LspAdapterDelegate>,
        _: AsyncApp,
    ) -> impl Future<Output = Result<LanguageServerBinary>> + use<> {
        std::future::ready(Err(anyhow::anyhow!("GrandMath does not install Lean")))
    }

    async fn cached_server_binary(
        &self,
        _: PathBuf,
        _: &dyn LspAdapterDelegate,
        _: AsyncApp,
    ) -> Option<LanguageServerBinary> {
        None
    }
}

#[async_trait(?Send)]
impl LspAdapter for LeanServer {
    fn name(&self) -> LanguageServerName {
        NAME
    }
}

/// The folder with the lakefile is where the server has to run (`GM-LEAN-2`).
pub(super) struct Lakefile;

impl Lakefile {
    pub const NAME: gpui::SharedString = gpui::SharedString::new_static("lakefile");
}

impl ManifestProvider for Lakefile {
    fn name(&self) -> ManifestName {
        Self::NAME.into()
    }

    fn search(&self, query: ManifestQuery) -> Option<Arc<RelPath>> {
        query.path.ancestors().take(query.depth).find_map(|folder| {
            let has = |name: &str| {
                RelPath::from_unix_str(name)
                    .is_ok_and(|name| query.delegate.exists(&folder.join(name), Some(false)))
            };
            (has("lakefile.toml") || has("lakefile.lean")).then(|| Arc::from(folder))
        })
    }
}

/// What keeps Lean from running for a file, if anything does.
pub(super) fn advice(file: &Path) -> Option<String> {
    let folder = file.parent()?;
    let home = std::env::home_dir().unwrap_or_default();
    gm_lean::readiness(folder, lake_on_path().as_deref(), &home).advice()
}

fn lake_on_path() -> Option<PathBuf> {
    let name = format!("lake{}", std::env::consts::EXE_SUFFIX);
    let listed = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&listed)
        .map(|folder| folder.join(&name))
        .find(|lake| lake.is_file())
}
