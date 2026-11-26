use anyhow::{anyhow, Result};
use rustic_backend::BackendOptions;
use rustic_core::{
    CredentialOptions, IndexedFullStatus, Repository, RepositoryOptions,
};

use crate::Cli;

/// Shared application state: an indexed repository.
/// `Repository<IndexedFullStatus>` is not `Clone` or `Send` on its own,
/// so callers wrap this in `Arc<Mutex<AppState>>`.
pub type AppState = Repository<IndexedFullStatus>;

/// Open and fully index the repository described by `args`.
pub fn open_repo(args: &Cli) -> Result<AppState> {
    let mut backend_opts = BackendOptions::default();
    backend_opts.repository = Some(args.repository.clone());
    backend_opts.repo_hot = args.repository_hot.clone();

    // Build CredentialOptions from the CLI args
    let mut cred_opts = CredentialOptions::default();
    cred_opts.password = args.password.clone();
    cred_opts.password_file = args.password_file.as_deref().map(std::path::PathBuf::from);
    cred_opts.password_command = args
        .password_command
        .as_deref()
        .map(|s| s.parse())
        .transpose()?;

    let credentials = cred_opts.credentials()?.ok_or_else(|| {
        anyhow!(
            "No credentials provided. Use --password, --password-file, or --password-command."
        )
    })?;

    let repo_opts = RepositoryOptions::default();
    let backends = backend_opts.to_backends()?;

    let repo = Repository::new(&repo_opts, &backends)?
        .open(&credentials)?
        .to_indexed()?;

    Ok(repo)
}
