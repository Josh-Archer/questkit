//! `/Users/{userId}/...` endpoints: library views, resume, favorites and single items.
use std::sync::Arc;

use jellyfin_client::{
    ClientIdentity, Error, JellyfinClient, MemoryTokenStore, StoredSession, TokenStore,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Needs percent-encoding in a path segment.
const USER_ID: &str = "user 1/x";
const ENCODED_USER_ID: &str = "user%201%2Fx";

fn identity() -> ClientIdentity {
    ClientIdentity::new("DeskQuest", "Quest 3", "device-1", "0.1.0").unwrap()
}

fn client_with_user(base_url: &str, user_id: &str) -> JellyfinClient {
    let store = Arc::new(MemoryTokenStore::new());
    store
        .save(&StoredSession {
            server_url: base_url.to_owned(),
            access_token: "token-abc".to_owned(),
            user_id: user_id.to_owned(),
            user_name: "josh".to_owned(),
            server_id: "server-1".to_owned(),
            device_id: "device-1".to_owned(),
        })
        .unwrap();
    JellyfinClient::new(base_url, identity(), store).unwrap()
}

fn page() -> serde_json::Value {
    json!({
        "Items": [{"Name": "Dome", "Id": "item-9", "Type": "Video"}],
        "StartIndex": 0,
        "TotalRecordCount": 1
    })
}

#[tokio::test]
async fn library_views_uses_the_encoded_user_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/Users/{ENCODED_USER_ID}/Views")))
        .respond_with(ResponseTemplate::new(200).set_body_json(page()))
        .expect(1)
        .mount(&server)
        .await;

    let views = client_with_user(&server.uri(), USER_ID)
        .library_views()
        .await
        .unwrap();
    assert_eq!(views.items[0].id, "item-9");
}

#[tokio::test]
async fn resume_items_uses_the_encoded_user_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/Users/{ENCODED_USER_ID}/Items/Resume")))
        .respond_with(ResponseTemplate::new(200).set_body_json(page()))
        .expect(1)
        .mount(&server)
        .await;

    let resume = client_with_user(&server.uri(), USER_ID)
        .resume_items()
        .await
        .unwrap();
    assert_eq!(resume.total_record_count, 1);
}

#[tokio::test]
async fn get_item_uses_the_encoded_user_and_item_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/Users/{ENCODED_USER_ID}/Items/item%209")))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"Name": "Dome", "Id": "item 9", "Type": "Video"})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let item = client_with_user(&server.uri(), USER_ID)
        .get_item("item 9")
        .await
        .unwrap();
    assert_eq!(item.id, "item 9");
}

#[tokio::test]
async fn set_favorite_posts_and_unset_favorite_deletes() {
    let server = MockServer::start().await;
    let favorite_path = format!("/Users/{ENCODED_USER_ID}/FavoriteItems/item%209");
    Mock::given(method("POST"))
        .and(path(favorite_path.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"IsFavorite": true})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(favorite_path.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"IsFavorite": false})))
        .expect(1)
        .mount(&server)
        .await;

    let client = client_with_user(&server.uri(), USER_ID);
    client.set_favorite("item 9", true).await.unwrap();
    client.set_favorite("item 9", false).await.unwrap();
}

#[tokio::test]
async fn user_endpoints_need_a_user_id_and_send_nothing_without_one() {
    let server = MockServer::start().await;
    let client = client_with_user(&server.uri(), "");

    let errors = [
        client.library_views().await.unwrap_err(),
        client.resume_items().await.unwrap_err(),
        client.set_favorite("item-9", true).await.unwrap_err(),
        client.get_item("item-9").await.unwrap_err(),
    ];
    for err in errors {
        assert!(matches!(err, Error::MissingField("User.Id")), "{err:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn user_endpoints_need_a_session() {
    let server = MockServer::start().await;
    let client =
        JellyfinClient::new(&server.uri(), identity(), Arc::new(MemoryTokenStore::new())).unwrap();

    assert!(matches!(
        client.library_views().await,
        Err(Error::NotSignedIn)
    ));
    assert!(matches!(
        client.resume_items().await,
        Err(Error::NotSignedIn)
    ));
    assert!(matches!(
        client.set_favorite("item-9", true).await,
        Err(Error::NotSignedIn)
    ));
    assert!(matches!(
        client.get_item("item-9").await,
        Err(Error::NotSignedIn)
    ));
}
