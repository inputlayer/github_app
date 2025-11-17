use crate::{GitHubAppConfig, GitHubError, GitHubTokenProvider};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct GitHubGitOps {
    config: GitHubAppConfig,
    token_provider: GitHubTokenProvider,
}

impl GitHubGitOps {
    pub fn new(config: GitHubAppConfig, token_provider: GitHubTokenProvider) -> Self {
        Self {
            config,
            token_provider,
        }
    }

    fn run_git_command(&self, args: &[&str], cwd: Option<&Path>) -> Result<String, GitHubError> {
        let mut cmd = Command::new("git");
        cmd.args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let output = cmd.output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(GitHubError::Git(format!(
                "Git command failed: git {}. Error: {}",
                args.join(" "),
                stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub async fn initialize(&self) -> Result<(), GitHubError> {
        if self.config.git_clone_path.exists() {
            return Ok(());
        }

        std::fs::create_dir_all(&self.config.git_clone_path)?;

        let token = self.token_provider.get_token().await?;
        let clone_url = format!(
            "https://x-access-token:{}@github.com/{}.git",
            token, self.config.repo
        );

        self.run_git_command(
            &["clone", "--branch", &self.config.branch, &clone_url, "."],
            Some(&self.config.git_clone_path),
        )?;

        Ok(())
    }

    pub async fn sync(&self) -> Result<(), GitHubError> {
        if !self.config.git_clone_path.exists() {
            return Err(GitHubError::Git(
                "Repository not initialized. Call initialize() first.".to_string(),
            ));
        }

        let token = self.token_provider.get_token().await?;
        let remote_url = format!(
            "https://x-access-token:{}@github.com/{}.git",
            token, self.config.repo
        );

        self.run_git_command(
            &["remote", "set-url", "origin", &remote_url],
            Some(&self.config.git_clone_path),
        )?;

        self.run_git_command(&["fetch", "origin"], Some(&self.config.git_clone_path))?;

        let remote_branch = format!("origin/{}", self.config.branch);
        self.run_git_command(
            &["reset", "--hard", &remote_branch],
            Some(&self.config.git_clone_path),
        )?;

        Ok(())
    }

    pub fn load_all_manifests<T: DeserializeOwned>(&self) -> Result<Vec<T>, GitHubError> {
        if !self.config.git_clone_path.exists() {
            return Err(GitHubError::Git(
                "Repository not initialized. Call initialize() first.".to_string(),
            ));
        }

        let pattern = self
            .config
            .git_clone_path
            .join(&self.config.manifest_glob)
            .to_string_lossy()
            .to_string();

        let mut manifests = Vec::new();

        for entry in glob::glob(&pattern)? {
            let path = entry?;
            let content = std::fs::read_to_string(&path)?;
            let manifest: T = serde_yaml::from_str(&content).map_err(|e| {
                GitHubError::Yaml(e)
            })?;
            manifests.push(manifest);
        }

        Ok(manifests)
    }

    pub fn repo_path(&self) -> &PathBuf {
        &self.config.git_clone_path
    }
}
