use github_app::{GitHubAppConfig, WebhookVerifier, WebhookEvent};
use std::path::PathBuf;

#[test]
fn test_config_validation() {
    let valid_config = GitHubAppConfig::new(
        123,
        456,
        "-----BEGIN RSA PRIVATE KEY-----\ntest\n-----END RSA PRIVATE KEY-----".to_string(),
        "secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );
    
    assert!(valid_config.validate().is_ok());
    
    let invalid_config = GitHubAppConfig::new(
        0,
        456,
        "key".to_string(),
        "secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );
    
    assert!(invalid_config.validate().is_err());
}

#[test]
fn test_webhook_signature_verification() {
    let config = GitHubAppConfig::new(
        123,
        456,
        "key".to_string(),
        "test_secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );
    
    let verifier = WebhookVerifier::new(&config);
    
    let body = b"{\"ref\":\"refs/heads/main\"}";
    let valid_signature = "sha256=8c9b5f8f7f9d4e6c5d4b3a2f1e0d9c8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f3e2d1";
    
    let result = verifier.verify_signature(valid_signature, body);
    assert!(result.is_err());
    
    let invalid_signature = "sha256=invalid";
    let result = verifier.verify_signature(invalid_signature, body);
    assert!(result.is_err());
}

#[test]
fn test_push_event_parsing() {
    let config = GitHubAppConfig::new(
        123,
        456,
        "key".to_string(),
        "test_secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );
    
    let verifier = WebhookVerifier::new(&config);
    
    let body = br#"{
        "ref": "refs/heads/main",
        "repository": {
            "name": "test-repo",
            "full_name": "owner/test-repo"
        },
        "head_commit": {
            "id": "abc123"
        }
    }"#;
    
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    
    let mut mac = HmacSha256::new_from_slice(b"test_secret").unwrap();
    mac.update(body);
    let result = mac.finalize();
    let signature = format!("sha256={}", hex::encode(result.into_bytes()));
    
    let event = verifier.parse_event("push", &signature, body).unwrap();
    
    match event {
        WebhookEvent::Push(push_event) => {
            assert_eq!(push_event.git_ref, "refs/heads/main");
            assert_eq!(push_event.branch(), Some("main".to_string()));
            assert_eq!(push_event.commit_sha(), Some("abc123".to_string()));
            assert_eq!(push_event.repository.name, "test-repo");
        }
        _ => panic!("Expected Push event"),
    }
}

#[test]
fn test_ping_event_parsing() {
    let config = GitHubAppConfig::new(
        123,
        456,
        "key".to_string(),
        "test_secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );
    
    let verifier = WebhookVerifier::new(&config);
    
    let body = b"{}";
    
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    
    let mut mac = HmacSha256::new_from_slice(b"test_secret").unwrap();
    mac.update(body);
    let result = mac.finalize();
    let signature = format!("sha256={}", hex::encode(result.into_bytes()));
    
    let event = verifier.parse_event("ping", &signature, body).unwrap();
    
    match event {
        WebhookEvent::Ping => {},
        _ => panic!("Expected Ping event"),
    }
}

#[tokio::test]
async fn test_token_provider_concurrent_access() {
    use github_app::GitHubTokenProvider;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let config = GitHubAppConfig::new(
        123,
        456,
        "-----BEGIN RSA PRIVATE KEY-----\ntest\n-----END RSA PRIVATE KEY-----".to_string(),
        "secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );

    let provider = Arc::new(GitHubTokenProvider::new(config));
    let fetch_count = Arc::new(AtomicUsize::new(0));

    // Spawn 10 concurrent tasks trying to get token
    let mut handles = vec![];
    for _ in 0..10 {
        let provider_clone = Arc::clone(&provider);
        let count_clone = Arc::clone(&fetch_count);

        let handle = tokio::spawn(async move {
            // This will fail (no valid GitHub credentials)
            // but it tests that concurrent access doesn't panic or deadlock
            let result = provider_clone.get_token().await;

            // Count failed attempts (expected in test env)
            if result.is_err() {
                count_clone.fetch_add(1, Ordering::SeqCst);
            }
        });
        handles.push(handle);
    }

    // Wait for all tasks to complete
    for handle in handles {
        // Should not panic or timeout
        assert!(handle.await.is_ok(), "Task should complete without panicking");
    }

    // All 10 should have failed gracefully (no GitHub creds)
    assert_eq!(fetch_count.load(Ordering::SeqCst), 10);
}

#[tokio::test]
async fn test_token_provider_no_deadlock() {
    use github_app::GitHubTokenProvider;
    use std::sync::Arc;
    use tokio::time::{timeout, Duration};

    let config = GitHubAppConfig::new(
        123,
        456,
        "-----BEGIN RSA PRIVATE KEY-----\ntest\n-----END RSA PRIVATE KEY-----".to_string(),
        "secret".to_string(),
        "owner/repo".to_string(),
        "main".to_string(),
        PathBuf::from("/tmp/test"),
        "**/*.yaml".to_string(),
    );

    let provider = Arc::new(GitHubTokenProvider::new(config));

    // Spawn many concurrent requests
    let mut handles = vec![];
    for _ in 0..100 {
        let provider_clone = Arc::clone(&provider);
        handles.push(tokio::spawn(async move {
            let _ = provider_clone.get_token().await;
        }));
    }

    // All tasks should complete within 5 seconds (no deadlock)
    let join_all = async {
        for handle in handles {
            handle.await.unwrap();
        }
    };

    assert!(
        timeout(Duration::from_secs(5), join_all).await.is_ok(),
        "Token provider should not deadlock with concurrent access"
    );
}
