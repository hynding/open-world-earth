//! What a WebSocket runs over: a plain connection or an encrypted one.

use ow_port_net::CertificateHash;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore,
    ServerConfig, ServerConnection, SignatureScheme, StreamOwned,
};
use std::io::{Read, Result as IoResult, Write};
use std::net::TcpStream;
use std::sync::Arc;

/// What a server encrypts its connections by.
pub(crate) type TlsServer = ServerConfig;

/// One connection, plain or encrypted.
pub(crate) enum Stream {
    Plain(TcpStream),
    Server(Box<StreamOwned<ServerConnection, TcpStream>>),
    Client(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    /// The server's side of a connection just taken. `None` if it cannot be
    /// encrypted.
    pub(crate) fn as_server(stream: TcpStream, tls: Option<&Arc<TlsServer>>) -> Option<Self> {
        match tls {
            None => Some(Self::Plain(stream)),
            Some(tls) => {
                let tls = ServerConnection::new(Arc::clone(tls)).ok()?;
                Some(Self::Server(Box::new(StreamOwned::new(tls, stream))))
            }
        }
    }

    /// The client's side of a connection to the machine called `host`.
    pub(crate) fn as_client(
        stream: TcpStream,
        tls: Option<Arc<ClientConfig>>,
        host: &str,
    ) -> Result<Self, String> {
        match tls {
            None => Ok(Self::Plain(stream)),
            Some(tls) => {
                let name = ServerName::try_from(host.to_owned())
                    .map_err(|error| format!("{host}: {error}"))?;
                let tls = ClientConnection::new(tls, name).map_err(|error| error.to_string())?;
                Ok(Self::Client(Box::new(StreamOwned::new(tls, stream))))
            }
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> IoResult<usize> {
        match self {
            Self::Plain(stream) => stream.read(buffer),
            Self::Server(stream) => stream.read(buffer),
            Self::Client(stream) => stream.read(buffer),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        match self {
            Self::Plain(stream) => stream.write(bytes),
            Self::Server(stream) => stream.write(bytes),
            Self::Client(stream) => stream.write(bytes),
        }
    }

    fn flush(&mut self) -> IoResult<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Server(stream) => stream.flush(),
            Self::Client(stream) => stream.flush(),
        }
    }
}

/// Reads a server's certificate and key.
pub(crate) fn server_tls(certificate_pem: &str, key_pem: &str) -> Result<Arc<TlsServer>, String> {
    let chain = CertificateDer::pem_slice_iter(certificate_pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("the certificate does not read: {error}"))?;
    if chain.is_empty() {
        return Err("the certificate file holds no certificate".to_owned());
    }
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes())
        .map_err(|error| format!("the certificate's key does not read: {error}"))?;
    ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|error| error.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map(Arc::new)
        .map_err(|error| format!("the certificate and key do not go together: {error}"))
}

/// What a client takes as proof: one certificate by its hash, or one that an
/// authority this machine knows vouches for.
pub(crate) fn client_tls(expected: Option<CertificateHash>) -> Result<Arc<ClientConfig>, String> {
    let provider = Arc::new(default_provider());
    let verifier: Arc<dyn ServerCertVerifier> = match expected {
        Some(hash) => Arc::new(ByHash {
            hash,
            provider: Arc::clone(&provider),
        }),
        None => {
            let mut known = RootCertStore::empty();
            known.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            WebPkiServerVerifier::builder_with_provider(Arc::new(known), Arc::clone(&provider))
                .build()
                .map_err(|error| {
                    format!("this machine's certificate authorities cannot be used: {error}")
                })?
        }
    };
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|error| error.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Takes the one certificate with a given hash. Whoever has it shows in the
/// handshake that they have its key too, so names and dates add nothing:
/// the address says exactly which server is meant.
#[derive(Debug)]
struct ByHash {
    hash: CertificateHash,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for ByHash {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let hash = TLS13_AES_128_GCM_SHA256
            .tls13()
            .map(|suite| suite.common.hash_provider.hash(end_entity.as_ref()));
        if hash.is_some_and(|hash| hash.as_ref() == self.hash.0) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(CertificateError::ApplicationVerificationFailure.into())
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            certificate,
            signed,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            certificate,
            signed,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
