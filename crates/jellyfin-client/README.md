# jellyfin-client

Headless async Jellyfin HTTP client (Quick Connect, library browsing, PlaybackInfo, device profiles, session reporting). It has no OpenXR,
decoder or DeskQuest dependencies.

```toml
[dependencies]
jellyfin-client = "0.2"
```

Pairing, against Jellyfin 10.8 and later (the homelab server is 10.11):

1. `POST /QuickConnect/Initiate` returns a short code and a secret.
2. Poll `GET /QuickConnect/Connect?secret=...` until `Authenticated` is true.
3. `POST /Users/AuthenticateWithQuickConnect` with `{ "Secret": "..." }` returns
   the access token. The client saves it through a `TokenStore`.

`GET /Items` always sends `Fields=Video3DFormat,MediaStreams,Path` plus
`StartIndex` and `Limit`. Requests use
`Authorization: MediaBrowser Client="...", Device="...", DeviceId="...", Version="...", Token="..."`.
The token is omitted until pairing succeeds. Header values are percent-encoded.

`JellyfinClient::new` loads a saved session. `clear_session` drops it. Tests use
`MemoryTokenStore` and a mocked HTTP server. No live server and no real token
are required.

## TLS

HTTPS goes through rustls with the aws-lc-rs provider and post-quantum key exchange preferred
(X25519MLKEM768 first, X25519 as fallback). The client installs aws-lc-rs as the process default
provider the first time it builds an HTTP client, unless the application already installed one.
This crate no longer enables reqwest's bundled ring provider, so an application that builds its
own reqwest client (with reqwest's `*-no-provider` features) before any `JellyfinClient` must
install a rustls `CryptoProvider` itself first. Building needs a C compiler for aws-lc-sys.
