//! Which servers are believed to be who they say they are.

use std::sync::Arc;

use bloodlust_link::protocol::TroubleKind;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use rustls_platform_verifier::Verifier;
use tokio::sync::OnceCell;
use tokio::task::spawn_blocking;

use crate::trouble::{Result, trouble};

/// Whom to trust, found out when the first server has to prove who it is.
pub(crate) struct Trust {
    all: bool,
    config: OnceCell<Arc<ClientConfig>>,
}

impl Trust {
    /// The certificates the system trusts, or, with `all`, any.
    pub(crate) fn new(all: bool) -> Self {
        let config = OnceCell::new();
        Self { all, config }
    }

    /// A failure is not kept: the certificates may be installed by the next time.
    pub(crate) async fn config(&self) -> Result<&Arc<ClientConfig>> {
        let all = self.all;
        let load = || async {
            // Reads all the certificates of the system.
            let loaded = spawn_blocking(move || config(all)).await;
            loaded.unwrap_or_else(|error| Err(trouble(TroubleKind::NoTrust, error)))
        };
        self.config.get_or_try_init(load).await
    }
}

fn config(trust_all: bool) -> Result<Arc<ClientConfig>> {
    let provider = Arc::new(provider());
    let failed = |error: rustls::Error| trouble(TroubleKind::NoTrust, error);
    let verifier: Arc<dyn ServerCertVerifier> = if trust_all {
        Arc::new(Anyone(Arc::clone(&provider)))
    } else {
        Arc::new(Verifier::new(Arc::clone(&provider)).map_err(failed)?)
    };
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failed)?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// The cryptography that everything here uses.
#[expect(
    deprecated,
    reason = "it knows no keys that hold against quantum computers, and is a third of the size of the one that does"
)]
pub(crate) fn provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Takes every certificate, and still checks that the server holds its key.
#[derive(Debug)]
struct Anyone(Arc<CryptoProvider>);

impl ServerCertVerifier for Anyone {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            signed,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            signed,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}
