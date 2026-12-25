//! Certificates: a server's own, and what a client takes as proof.

use ow_port_net::CertificateHash;
use std::sync::Arc;
use wtransport::Identity;
use wtransport::tls::client::{ServerHashVerification, build_default_tls_config};
use wtransport::tls::rustls::crypto::aws_lc_rs::default_provider;
use wtransport::tls::rustls::pki_types::pem::PemObject;
use wtransport::tls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use wtransport::tls::rustls::{ClientConfig, RootCertStore, ServerConfig, version};
use wtransport::tls::{Certificate, Sha256Digest, WEBTRANSPORT_ALPN, build_native_cert_store};

/// How long a certificate made here is good for, in days. Browsers take one
/// by its hash alone only if that is no more than 14.
pub const MADE_FOR_DAYS: u32 = 13;

/// A certificate made for a server by itself, as PEM text.
pub struct MadeCertificate {
    /// The certificate, which anyone may see.
    pub certificate_pem: String,
    /// Its private key, which nobody else may.
    pub key_pem: String,
}

/// Makes a certificate for a server that has none from an authority, good
/// for [`MADE_FOR_DAYS`] from now under the given names. Nobody vouches for
/// it: clients must be given its hash, in the server's address.
pub fn make_certificate(names: &[&str]) -> Result<MadeCertificate, String> {
    let identity = Identity::self_signed_builder()
        .subject_alt_names(names)
        .from_now_utc()
        .validity_days(MADE_FOR_DAYS)
        .build()
        .map_err(|error| format!("cannot make a certificate for {names:?}: {error}"))?;
    let certificate_pem = identity
        .certificate_chain()
        .as_slice()
        .iter()
        .map(Certificate::to_pem)
        .collect();
    Ok(MadeCertificate {
        certificate_pem,
        key_pem: identity.private_key().to_secret_pem(),
    })
}

fn chain(certificate_pem: &str) -> Result<Vec<CertificateDer<'static>>, String> {
    let chain: Vec<_> = CertificateDer::pem_slice_iter(certificate_pem.as_bytes())
        .collect::<Result<_, _>>()
        .map_err(|error| format!("the certificate does not read: {error}"))?;
    if chain.is_empty() {
        return Err("the certificate file holds no certificate".to_owned());
    }
    Ok(chain)
}

/// The hash of the first certificate in some PEM text: the server's own.
pub fn certificate_hash(certificate_pem: &str) -> Result<CertificateHash, String> {
    let own = chain(certificate_pem)?.swap_remove(0);
    let own = Certificate::from_der(own.to_vec())
        .map_err(|error| format!("the certificate does not read: {error}"))?;
    Ok(CertificateHash(*own.hash().as_ref()))
}

pub(crate) fn server_tls(certificate_pem: &str, key_pem: &str) -> Result<ServerConfig, String> {
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes())
        .map_err(|error| format!("the certificate's key does not read: {error}"))?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_protocol_versions(&[&version::TLS13])
        .map_err(|error| error.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain(certificate_pem)?, key)
        .map_err(|error| format!("the certificate and key do not go together: {error}"))?;
    config.alpn_protocols = vec![WEBTRANSPORT_ALPN.to_vec()];
    Ok(config)
}

pub(crate) fn client_tls(expected: Option<CertificateHash>) -> Result<ClientConfig, String> {
    match expected {
        Some(hash) => Ok(build_default_tls_config(
            Arc::new(RootCertStore::empty()),
            Some(Arc::new(ServerHashVerification::new([Sha256Digest::new(
                hash.0,
            )]))),
        )),
        None => {
            let known = build_native_cert_store();
            if known.is_empty() {
                return Err(
                    "this machine has no certificate authorities to check the server by".to_owned(),
                );
            }
            Ok(build_default_tls_config(Arc::new(known), None))
        }
    }
}
