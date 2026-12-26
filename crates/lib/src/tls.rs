//! TLS backend selection and HTTP client builder configuration.

use std::fmt;

use reqwest::ClientBuilder;

#[cfg(not(any(feature = "rustls", feature = "native-tls")))]
compile_error!("Enable at least one TLS backend feature: `rustls` or `native-tls`.");

/// Supported TLS backends configured at compile time via Cargo features.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TlsBackend {
    /// Pure-Rust TLS implementation via `rustls`.
    Rustls,
    /// Platform-native TLS implementation (OpenSSL, SChannel, or Security.framework).
    NativeTls,
}

/// The active TLS backend selected for this build.
///
/// Prioritizes [`TlsBackend::Rustls`] when both `rustls` and `native-tls` are enabled.
pub const ACTIVE_TLS: TlsBackend = if cfg!(feature = "rustls") {
    TlsBackend::Rustls
} else {
    TlsBackend::NativeTls
};

impl TlsBackend {
    /// Returns the static kebab-case name of this TLS backend.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rustls => "rustls",
            Self::NativeTls => "native-tls",
        }
    }
}

impl fmt::Display for TlsBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Creates a [`reqwest::ClientBuilder`] pre-configured with [`ACTIVE_TLS`].
pub fn client_builder() -> ClientBuilder {
    let builder = ClientBuilder::new();

    #[cfg(feature = "rustls")]
    return builder.tls_backend_rustls();

    #[cfg(all(feature = "native-tls", not(feature = "rustls")))]
    return builder.tls_backend_native();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_backend_display() {
        assert_eq!(TlsBackend::Rustls.to_string(), "rustls");
        assert_eq!(TlsBackend::NativeTls.to_string(), "native-tls");
    }
}
