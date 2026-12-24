// One authenticated HTTPS request per stream. The relay and media player never see the
// upstream credentials. The only direct network alternative is a verified HTTPS origin.
use super::Profile;
use anyhow::{Context, Result, bail, ensure};
use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, Request, Response, StatusCode, header},
};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use iroh::{Endpoint, EndpointAddr, defaults::prod::default_relay_map, endpoint::Connection};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    sync::Mutex,
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        self, DigitallySignedStruct, SignatureScheme,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        crypto,
        pki_types::{CertificateDer, ServerName, UnixTime},
    },
};
use url::Url;

// Use the same TLS provider as the existing iroh build.
#[allow(deprecated)]
fn provider() -> crypto::CryptoProvider {
    crypto::ring::default_provider()
}

#[derive(Debug)]
struct Pin(String);
impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if surco::hex(Sha256::digest(cert.as_ref())) != self.0 {
            return Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ));
        }
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        crypto::verify_tls12_signature(
            msg,
            cert,
            sig,
            &provider().signature_verification_algorithms,
        )
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        crypto::verify_tls13_signature(
            msg,
            cert,
            sig,
            &provider().signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

struct Tunnel {
    ep: Endpoint,
    address: EndpointAddr,
    token: String,
    connection: Mutex<Option<Connection>>,
}
pub(super) struct Transport {
    url: Url,
    tunnel: Option<Tunnel>,
    tls: TlsConnector,
    cookie: Option<HeaderValue>,
    pub(super) guest: bool,
    subsonic: Option<(String, String)>,
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|v| v.is_ascii_hexdigit())
}
pub(super) fn expand(code: &str) -> Result<String> {
    let Some(text) = code.strip_prefix("SURCO3:") else {
        return Ok(code.to_owned());
    };
    let mut spec = data_encoding::Specification::new();
    spec.symbols.push_str("0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    let raw = spec.encoding()?.decode(text.as_bytes())?;
    ensure!(raw.len() >= 63);
    let n = raw[0] as usize;
    let last = raw.len() - 56;
    let prefix = if n == 0 {
        ensure!(last == 7);
        format!(
            "surco-pc1|https://{}.{}.{}.{}:{}",
            raw[1],
            raw[2],
            raw[3],
            raw[4],
            u16::from_be_bytes([raw[5], raw[6]])
        )
    } else {
        ensure!(last == 1 + n + 56);
        format!(
            "surco-pc2|{}|{}|{}",
            surco::hex(&raw[1 + n..33 + n]),
            std::str::from_utf8(&raw[1..1 + n])?,
            surco::hex(&raw[33 + n..last])
        )
    };
    Ok(format!(
        "{prefix}|{}|{}",
        surco::hex(&raw[last..last + 32]),
        surco::hex(&raw[last + 32..])
    ))
}

impl Transport {
    pub(super) async fn open(profile: &Profile) -> Result<Self> {
        let (mut tunnel, mut pin) = (None, None);
        ensure!(profile.code.len() <= 1024);
        let expanded = expand(profile.code.trim())?;
        let parts: Vec<_> = expanded.split('|').collect();
        let (url, pass) = match parts.as_slice() {
            ["surco-pc2", id, relay, key, fingerprint, password] => {
                ensure!(hex(id, 64) && hex(key, 48) && hex(fingerprint, 64) && hex(password, 48));
                let relay = relay.parse()?;
                ensure!(default_relay_map().contains(&relay));
                let address = EndpointAddr::new(id.parse()?).with_relay_url(relay);
                let ep = Endpoint::builder(iroh::endpoint::presets::Minimal)
                    .relay_mode(iroh::RelayMode::Default)
                    .bind()
                    .await?;
                tunnel = Some(Tunnel {
                    ep,
                    address,
                    token: key.to_string(),
                    connection: Mutex::new(None),
                });
                pin = Some(fingerprint.to_string());
                ("https://127.0.0.1", *password)
            }
            ["surco-pc1", base, fingerprint, password] => {
                ensure!(hex(fingerprint, 64) && hex(password, 48));
                pin = Some(fingerprint.to_string());
                (*base, *password)
            }
            [""] if !profile.password.is_empty() => (profile.url.trim(), profile.password.as_str()),
            _ => bail!("Código incompleto"),
        };
        let url = Url::parse(url)?;
        ensure!(
            url.scheme() == "https"
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
        );
        let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(rustls::RootCertStore::from_iter(
                webpki_roots::TLS_SERVER_ROOTS.iter().cloned(),
            ))
            .with_no_client_auth();
        if let Some(value) = pin {
            tls.dangerous()
                .set_certificate_verifier(Arc::new(Pin(value)));
        }
        let mut client = Self {
            url,
            tls: TlsConnector::from(Arc::new(tls)),
            tunnel,
            cookie: None,
            guest: false,
            subsonic: None,
        };
        if profile.subsonic {
            ensure!(profile.code.is_empty());
            client.subsonic = Some((profile.user.clone(), pass.to_owned()));
        } else {
            let body = serde_json::json!({"password":pass}).to_string();
            let res = client.request("/api/login", Some(body), None).await?;
            ensure!(res.status().is_success());
            client.guest = res.headers().get("X-Surco-Guest").is_some_and(|v| v == "1");
            let cookie = res
                .headers()
                .get(header::SET_COOKIE)
                .context("Sesión")?
                .to_str()?
                .split(';')
                .next()
                .unwrap_or("");
            ensure!(
                cookie
                    .strip_prefix("__Host-surco=")
                    .is_some_and(|s| hex(s, 64))
            );
            let mut header = HeaderValue::from_str(cookie)?;
            header.set_sensitive(true);
            client.cookie = Some(header);
        }
        Ok(client)
    }
    pub(super) fn sonic(&self, method: &str, args: &[(&str, &str)]) -> Result<String> {
        let (user, secret) = self.subsonic.as_ref().context("Servidor")?;
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        form.extend_pairs([("v", "1.16.1"), ("c", "Surco"), ("f", "json")]);
        if user.is_empty() {
            form.append_pair("apiKey", secret);
        } else {
            let salt = super::random()?;
            let token = format!("{:x}", md5::compute(format!("{secret}{salt}")));
            form.extend_pairs([("u", user.as_str()), ("s", &salt), ("t", &token)]);
        }
        form.extend_pairs(args.iter().copied());
        Ok(format!("/rest/{method}.view?{}", form.finish()))
    }
    pub(super) async fn request(
        &self,
        path: &str,
        post: Option<String>,
        range: Option<HeaderValue>,
    ) -> Result<Response<Incoming>> {
        // An idling peer may have closed its QUIC session without us seeing
        // the close frame. Retry one read on a new connection in that case.
        let first = self.try_request(path, post.clone(), range.clone()).await;
        if first.is_err()
            && let Some(t) = &self.tunnel
            && path != "/api/login"
        {
            *t.connection.lock().await = None;
            return self.try_request(path, post, range).await;
        }
        first
    }

    async fn try_request(
        &self,
        path: &str,
        post: Option<String>,
        range: Option<HeaderValue>,
    ) -> Result<Response<Incoming>> {
        timeout(Duration::from_secs(24), async {
            let mut req = Request::builder()
                .uri(format!("{}{}", self.url.path().trim_end_matches('/'), path))
                .header(
                    header::HOST,
                    &self.url[url::Position::BeforeHost..url::Position::AfterPort],
                )
                .header(header::CONNECTION, "close")
                .header(header::ACCEPT_ENCODING, "identity");
            if let Some(cookie) = &self.cookie {
                req = req.header(header::COOKIE, cookie);
            }
            if let Some(range) = range {
                req = req.header(header::RANGE, range);
            }
            let request = if let Some(body) = post {
                req.method("POST")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body))?
            } else {
                req.body(Body::empty())?
            };
            self.execute_request(request).await
        })
        .await?
    }
    pub(super) async fn upload(&self, path: &std::path::Path) -> Result<StatusCode> {
        ensure!(self.guest);
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .context("Formato")?
            .to_ascii_lowercase();
        ensure!(matches!(
            ext.as_str(),
            "mp3" | "m4a" | "flac" | "wav" | "ogg" | "opus"
        ));
        let file = tokio::fs::File::open(path).await?;
        let info = file.metadata().await?;
        ensure!(info.is_file() && (256..=256 * 1024 * 1024).contains(&info.len()));
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let title: String = url::form_urlencoded::byte_serialize(name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        let request = Request::post(format!("/api/upload/{ext}"))
            .header(
                header::HOST,
                &self.url[url::Position::BeforeHost..url::Position::AfterPort],
            )
            .header(header::COOKIE, self.cookie.as_ref().context("Sesión")?)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, info.len())
            .header("X-Surco-Title", title)
            .header(header::CONNECTION, "close")
            .body(Body::from_stream(tokio_util::io::ReaderStream::new(file)))?;
        Ok(
            timeout(Duration::from_secs(600), self.execute_request(request))
                .await??
                .status(),
        )
    }
    async fn execute_request(&self, request: Request<Body>) -> Result<Response<Incoming>> {
        if let Some(t) = &self.tunnel {
            let mut lock = t.connection.lock().await;
            if lock.as_ref().is_none_or(|c| c.close_reason().is_some()) {
                *lock = Some(t.ep.connect(t.address.clone(), b"surco/phone/1").await?);
            }
            let conn = lock.as_ref().unwrap().clone();
            drop(lock);
            let (mut tx, rx) = conn.open_bi().await?;
            tx.write_all(t.token.as_bytes()).await?;
            self.send(tokio::io::join(rx, tx), request).await
        } else {
            let socket = TcpStream::connect((
                self.url.host_str().unwrap().trim_matches(['[', ']']),
                self.url.port_or_known_default().unwrap(),
            ))
            .await?;
            self.send(socket, request).await
        }
    }
    async fn send<T: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
        &self,
        io: T,
        request: Request<Body>,
    ) -> Result<Response<Incoming>> {
        let name = ServerName::try_from(
            self.url
                .host_str()
                .unwrap()
                .trim_matches(['[', ']'])
                .to_owned(),
        )?;
        let tls = self.tls.connect(name, io).await?;
        let (mut http, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(tls)).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(http.send_request(request).await?)
    }
    pub(super) async fn bytes(&self, path: &str, post: bool, limit: usize) -> Result<Vec<u8>> {
        let res = self
            .request(path, post.then(|| "{}".to_string()), None)
            .await?;
        ensure!(res.status().is_success());
        let read = |r: Response<Incoming>| {
            timeout(
                Duration::from_secs(30),
                to_bytes(Body::new(r.into_body()), limit),
            )
        };
        match read(res).await? {
            Ok(b) => Ok(b.to_vec()),
            Err(_) if limit == super::LIMIT => {
                let retry = self
                    .request(if post { "/api/library" } else { path }, None, None)
                    .await?;
                ensure!(retry.status().is_success());
                Ok(read(retry).await??.to_vec())
            }
            Err(e) => Err(e.into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_truncated_codes() {
        for s in ["SURCO3:", "SURCO3:ZZZZZZ", "SURCO3:0"] {
            assert!(expand(s).is_err())
        }
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use crate::receiver::{Source, audio};
    use axum::extract::{Path, State};
    #[tokio::test]
    #[ignore = "requires an HTTPS Subsonic test fixture on loopback"]
    async fn subsonic_catalog_cover_and_audio() -> Result<()> {
        let port = std::env::var("TEST_SONIC_PORT")?.parse::<u16>()?;
        let url = Url::parse(&format!("https://127.0.0.1:{port}/music"))?;
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pin(std::env::var("TEST_SONIC_PIN")?)))
            .with_no_client_auth();
        let transport = Transport {
            url,
            tunnel: None,
            tls: TlsConnector::from(Arc::new(tls)),
            cookie: None,
            guest: false,
            subsonic: Some(("demo".into(), "music".into())),
        };
        let src = Arc::new(Source {
            transport,
            base: "http://127.0.0.1/demo".into(),
            key: "local".into(),
            sonic: true,
            tracks: Default::default(),
        });
        let tracks = src.catalog(false).await?;
        assert_eq!(tracks.len(), 1);
        let id = tracks[0].path.file_name().unwrap().to_str().unwrap();
        let cover = src.art(id).await.unwrap();
        assert!(image::load_from_memory(&cover).is_ok());
        let res = audio(State(src), Path(id.into()), Default::default())
            .await
            .unwrap();
        assert!(to_bytes(res.into_body(), 8 * 1024 * 1024).await?.len() > 1000);
        Ok(())
    }
}
