use crate::{GitHubAppConfig, GitHubError};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushEvent {
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub repository: Repository,
    pub head_commit: Option<Commit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub name: String,
    pub full_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Commit {
    pub id: String,
}

impl PushEvent {
    pub fn branch(&self) -> Option<String> {
        if let Some(branch) = self.git_ref.strip_prefix("refs/heads/") {
            Some(branch.to_string())
        } else {
            None
        }
    }

    pub fn commit_sha(&self) -> Option<String> {
        self.head_commit.as_ref().map(|c| c.id.clone())
    }
}

#[derive(Debug, Clone)]
pub enum WebhookEvent {
    Push(PushEvent),
    Ping,
    Unknown(String),
}

pub struct WebhookVerifier {
    secret: String,
}

impl WebhookVerifier {
    pub fn new(config: &GitHubAppConfig) -> Self {
        Self {
            secret: config.webhook_secret.clone(),
        }
    }

    pub fn verify_signature(&self, signature: &str, body: &[u8]) -> Result<(), GitHubError> {
        let signature = signature.strip_prefix("sha256=")
            .ok_or(GitHubError::InvalidSignature)?;

        let expected_signature = hex::decode(signature)
            .map_err(|_| GitHubError::InvalidSignature)?;

        let mut mac = HmacSha256::new_from_slice(self.secret.as_bytes())
            .map_err(|e| GitHubError::Other(format!("Failed to create HMAC: {}", e)))?;
        
        mac.update(body);
        
        mac.verify_slice(&expected_signature)
            .map_err(|_| GitHubError::InvalidSignature)?;

        Ok(())
    }

    pub fn parse_event(
        &self,
        event_type: &str,
        signature: &str,
        body: &[u8],
    ) -> Result<WebhookEvent, GitHubError> {
        self.verify_signature(signature, body)?;

        match event_type {
            "push" => {
                let push_event: PushEvent = serde_json::from_slice(body)?;
                Ok(WebhookEvent::Push(push_event))
            }
            "ping" => Ok(WebhookEvent::Ping),
            other => Ok(WebhookEvent::Unknown(other.to_string())),
        }
    }
}
