use jellyfin_client::{
    Error, KeycloakOidcClient, MockOidcProvider, OidcConfig, OidcProvider, OidcTokenResponse,
};
use url::Url;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn test_keycloak_endpoint_construction() {
    let config = OidcConfig::new(
        Url::parse("https://auth.archerfamily.io/realms/archer").unwrap(),
        "quest-jellyfin-3d",
        Url::parse("quest-jellyfin-3d://oauth/callback").unwrap(),
    );
    let client = KeycloakOidcClient::new(config);

    assert_eq!(
        client.token_endpoint().unwrap().as_str(),
        "https://auth.archerfamily.io/realms/archer/protocol/openid-connect/token"
    );
    assert_eq!(
        client.userinfo_endpoint().unwrap().as_str(),
        "https://auth.archerfamily.io/realms/archer/protocol/openid-connect/userinfo"
    );
}

#[tokio::test]
async fn test_oidc_token_exchange_and_userinfo_flow() {
    let mock_server = MockServer::start().await;
    let issuer_url = Url::parse(&mock_server.uri()).unwrap();

    // Mock token exchange
    let token_json = serde_json::json!({
        "access_token": "mock-access-token-12345",
        "token_type": "Bearer",
        "id_token": "mock-id-token-xyz",
        "refresh_token": "mock-refresh-token-67890",
        "expires_in": 3600
    });
    Mock::given(method("POST"))
        .and(path("/protocol/openid-connect/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&token_json))
        .mount(&mock_server)
        .await;

    // Mock userinfo
    let userinfo_json = serde_json::json!({
        "sub": "user-guid-josh",
        "preferred_username": "josh",
        "email": "jarcher1200@gmail.com",
        "name": "Josh Archer"
    });
    Mock::given(method("GET"))
        .and(path("/protocol/openid-connect/userinfo"))
        .and(header("authorization", "Bearer mock-access-token-12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&userinfo_json))
        .mount(&mock_server)
        .await;

    let config = OidcConfig::new(
        issuer_url,
        "quest-jellyfin-3d",
        Url::parse("quest-jellyfin-3d://oauth/callback").unwrap(),
    );
    let client = KeycloakOidcClient::new(config);

    // 1. Code exchange
    let tokens = client
        .exchange_code("auth-code-test", Some("pkce-verifier-abc"))
        .await
        .expect("Token exchange succeeded");

    assert_eq!(tokens.access_token, "mock-access-token-12345");
    assert_eq!(
        tokens.refresh_token.as_deref(),
        Some("mock-refresh-token-67890")
    );

    // 2. User info fetch
    let user_info = client
        .fetch_user_info(&tokens.access_token)
        .await
        .expect("Userinfo fetch succeeded");

    assert_eq!(user_info.sub, "user-guid-josh");
    assert_eq!(user_info.preferred_username.as_deref(), Some("josh"));
    assert_eq!(user_info.email.as_deref(), Some("jarcher1200@gmail.com"));

    // 3. Refresh token
    let refreshed = client
        .refresh_access_token(&tokens.refresh_token.unwrap())
        .await
        .expect("Token refresh succeeded");
    assert_eq!(refreshed.access_token, "mock-access-token-12345");
}

#[test]
fn test_mock_oidc_provider() {
    let mock = MockOidcProvider::default();
    let auth_url = mock.authorization_url("state-test", None).unwrap();
    assert!(auth_url.as_str().contains("state=state-test"));
}

fn client_for(server: &MockServer) -> KeycloakOidcClient {
    let config = OidcConfig::new(
        Url::parse(&server.uri()).unwrap(),
        "quest-jellyfin-3d",
        Url::parse("quest-jellyfin-3d://oauth/callback").unwrap(),
    )
    .with_client_secret("client-secret-value");
    KeycloakOidcClient::try_new(config).unwrap()
}

#[tokio::test]
async fn token_endpoint_redirect_is_not_followed() {
    let server = MockServer::start().await;
    let elsewhere = format!("{}/elsewhere", server.uri());
    // 307 would resend the form body (code, verifier) and basic auth to the new location.
    Mock::given(method("POST"))
        .and(path("/protocol/openid-connect/token"))
        .respond_with(ResponseTemplate::new(307).insert_header("location", elsewhere.as_str()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/elsewhere"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let err = client_for(&server)
        .exchange_code("auth-code-test", Some("pkce-verifier-abc"))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Oidc(message) if message.contains("HTTP 307")),
        "{err:?}"
    );
}

#[tokio::test]
async fn provider_error_bodies_are_truncated() {
    let server = MockServer::start().await;
    let huge = "x".repeat(10_000);
    Mock::given(method("POST"))
        .and(path("/protocol/openid-connect/token"))
        .respond_with(ResponseTemplate::new(400).set_body_string(huge.as_str()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/protocol/openid-connect/userinfo"))
        .respond_with(ResponseTemplate::new(401).set_body_string(huge.as_str()))
        .mount(&server)
        .await;

    let client = client_for(&server);
    let errors = [
        client.exchange_code("code", None).await.unwrap_err(),
        client.refresh_access_token("refresh").await.unwrap_err(),
        client.fetch_user_info("access").await.unwrap_err(),
    ];
    for err in errors {
        let message = err.to_string();
        assert!(
            message.len() < 1_000,
            "untruncated: {} bytes",
            message.len()
        );
        assert!(message.ends_with("..."), "{message}");
    }
}

#[test]
fn debug_output_redacts_secrets_and_tokens() {
    let config = OidcConfig::new(
        Url::parse("https://auth.example.com/realms/test").unwrap(),
        "quest-jellyfin-3d",
        Url::parse("quest-jellyfin-3d://oauth/callback").unwrap(),
    )
    .with_client_secret("client-secret-value");
    let tokens = OidcTokenResponse {
        access_token: "access-token-value".into(),
        token_type: "Bearer".into(),
        id_token: Some("id-token-value".into()),
        refresh_token: Some("refresh-token-value".into()),
        expires_in: Some(3600),
    };
    let client = KeycloakOidcClient::new(config.clone());

    for debug in [
        format!("{config:?}"),
        format!("{tokens:?}"),
        format!("{client:?}"),
    ] {
        for secret in [
            "client-secret-value",
            "access-token-value",
            "id-token-value",
            "refresh-token-value",
        ] {
            assert!(!debug.contains(secret), "{secret} leaked in {debug}");
        }
    }
    assert!(format!("{config:?}").contains("quest-jellyfin-3d"));
    assert!(format!("{tokens:?}").contains("<redacted>"));

    let without_refresh = OidcTokenResponse {
        refresh_token: None,
        ..tokens
    };
    assert!(format!("{without_refresh:?}").contains("refresh_token: None"));
}
