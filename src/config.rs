use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct GitHubAppConfig {
    pub app_id: u64,
    pub installation_id: u64,
    pub private_key_pem: String,
    pub webhook_secret: String,
    pub repo: String,
    pub branch: String,
    pub git_clone_path: PathBuf,
    pub manifest_glob: String,
}

impl GitHubAppConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_id: u64,
        installation_id: u64,
        private_key_pem: String,
        webhook_secret: String,
        repo: String,
        branch: String,
        git_clone_path: PathBuf,
        manifest_glob: String,
    ) -> Self {
        Self {
            app_id,
            installation_id,
            private_key_pem,
            webhook_secret,
            repo,
            branch,
            git_clone_path,
            manifest_glob,
        }
    }

    pub fn validate(&self) -> Result<(), crate::error::GitHubError> {
        if self.app_id == 0 {
            return Err(crate::error::GitHubError::Config(
                "app_id cannot be 0".to_string(),
            ));
        }
        if self.installation_id == 0 {
            return Err(crate::error::GitHubError::Config(
                "installation_id cannot be 0".to_string(),
            ));
        }
        if self.private_key_pem.is_empty() {
            return Err(crate::error::GitHubError::Config(
                "private_key_pem cannot be empty".to_string(),
            ));
        }
        if self.webhook_secret.is_empty() {
            return Err(crate::error::GitHubError::Config(
                "webhook_secret cannot be empty".to_string(),
            ));
        }
        if self.repo.is_empty() {
            return Err(crate::error::GitHubError::Config(
                "repo cannot be empty".to_string(),
            ));
        }
        if self.branch.is_empty() {
            return Err(crate::error::GitHubError::Config(
                "branch cannot be empty".to_string(),
            ));
        }
        if self.manifest_glob.is_empty() {
            return Err(crate::error::GitHubError::Config(
                "manifest_glob cannot be empty".to_string(),
            ));
        }
        Ok(())
    }
}
