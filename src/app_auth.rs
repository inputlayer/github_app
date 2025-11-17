use crate::{GitHubAppConfig, GitHubError};
use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{encode, EncodingKey, Header, Algorithm};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Debug, Serialize)]
struct Claims {
    iat: i64,
    exp: i64,
    iss: String,
}

#[derive(Debug, Deserialize)]
struct AccessTokenResponse {
    token: String,
    expires_at: String,
}

struct CachedToken {
    token: String,
    expires_at: DateTime<Utc>,
}

pub struct GitHubTokenProvider {
    config: GitHubAppConfig,
    client: reqwest::Client,
    cached_token: Arc<Mutex<Option<CachedToken>>>,
}

impl GitHubTokenProvider {
    pub fn new(config: GitHubAppConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
            cached_token: Arc::new(Mutex::new(None)),
        }
    }

    fn create_jwt(&self) -> Result<String, GitHubError> {
        let now = Utc::now();
        let iat = now.timestamp();
        let exp = (now + Duration::minutes(10)).timestamp();

        let claims = Claims {
            iat,
            exp,
            iss: self.config.app_id.to_string(),
        };

        let key = EncodingKey::from_rsa_pem(self.config.private_key_pem.as_bytes())?;
        let token = encode(&Header::new(Algorithm::RS256), &claims, &key)?;
        Ok(token)
    }

    async fn fetch_installation_token(&self) -> Result<CachedToken, GitHubError> {
        let jwt = self.create_jwt()?;
        
        let url = format!(
            "https://api.github.com/app/installations/{}/access_tokens",
            self.config.installation_id
        );

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", jwt))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "github_app")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await?;
            return Err(GitHubError::Other(format!(
                "Failed to get installation token: {} - {}",
                status, body
            )));
        }

        let token_response: AccessTokenResponse = response.json().await?;
        let expires_at = DateTime::parse_from_rfc3339(&token_response.expires_at)
            .map_err(|e| GitHubError::Other(format!("Failed to parse expiry time: {}", e)))?
            .with_timezone(&Utc);

        Ok(CachedToken {
            token: token_response.token,
            expires_at,
        })
    }

    pub async fn get_token(&self) -> Result<String, GitHubError> {
        let mut cached = self.cached_token.lock().unwrap();
        
        let now = Utc::now();
        let should_refresh = match &*cached {
            None => true,
            Some(token) => {
                let buffer = Duration::minutes(5);
                token.expires_at - buffer < now
            }
        };

        if should_refresh {
            let new_token = self.fetch_installation_token().await?;
            let token_str = new_token.token.clone();
            *cached = Some(new_token);
            Ok(token_str)
        } else {
            Ok(cached.as_ref().unwrap().token.clone())
        }
    }
}
