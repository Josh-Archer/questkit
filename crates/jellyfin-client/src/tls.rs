//! TLS provider setup for the HTTP clients in this crate.
//!
//! reqwest is built on rustls without a bundled provider. Before the first client is built, this
//! installs aws-lc-rs as the process default, which offers the post-quantum hybrid key exchange
//! X25519MLKEM768 first and falls back to X25519. An application that already installed its own
//! provider keeps it.

use std::sync::Once;

fn install_crypto_provider() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

pub(crate) fn http_client_builder() -> reqwest::ClientBuilder {
    install_crypto_provider();
    reqwest::Client::builder()
}

pub(crate) fn http_client() -> reqwest::Client {
    install_crypto_provider();
    reqwest::Client::new()
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_provider_prefers_post_quantum_key_exchange() {
        let _builder = super::http_client_builder();
        let provider = rustls::crypto::CryptoProvider::get_default().expect("provider installed");
        let groups: Vec<_> = provider
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect();
        assert_eq!(groups.first(), Some(&rustls::NamedGroup::X25519MLKEM768));
        assert!(groups.contains(&rustls::NamedGroup::X25519));
    }
}
