/*!
 * GitHub App authentication: signs a JWT as the app, exchanges it for a
 * short-lived installation token, and caches tokens until they near expiry.
 *
 * The flow is two steps. The app's private key signs a JWT that proves "I am
 * the app" for at most 10 minutes. That JWT is traded for an installation
 * token, which can read only the repositories the installing account granted
 * and expires after an hour. The installation token is what `git` uses.
 */

use std::collections::HashMap;
use std::sync::Mutex;

use chrono::{DateTime, TimeDelta, Utc};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};

use crate::domain::repository::normalize_repo_url;

/**
 * The JWT claims GitHub expects when an app authenticates as itself.
 */
#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    /** Issued-at, in seconds since the epoch. */
    iat: i64,
    /** Expiry; GitHub rejects a JWT that lives more than 10 minutes. */
    exp: i64,
    /** The app's client ID. */
    iss: String,
}

/**
 * GitHub's answer to `POST /app/installations/{id}/access_tokens`.
 */
#[derive(Deserialize)]
struct InstallationTokenResponse {
    token: String,
    expires_at: DateTime<Utc>,
}

/**
 * The one field tharhosting reads from `GET /repos/{owner}/{repo}/installation`.
 */
#[derive(Deserialize)]
struct Installation {
    id: u64,
}

/**
 * An installation token and the time GitHub stops accepting it.
 */
struct CachedToken {
    token: String,
    expires_at: DateTime<Utc>,
}

/**
 * A configured GitHub App: its identity, its signing key, and the
 * installation tokens it has already been issued.
 */
pub struct GithubApp {
    client_id: String,
    key: EncodingKey,
    http: reqwest::Client,
    /** Installation tokens, keyed by installation ID. */
    tokens: Mutex<HashMap<u64, CachedToken>>,
}

/**
 * Turns a reqwest error into the plain-string errors the deploy pipeline uses.
 */
fn api_err(e: reqwest::Error) -> String {
    format!("GitHub API: {e}")
}

impl GithubApp {
    /**
     * Builds the app from its client ID and the PEM private key from GitHub.
     *
     * # Errors
     *
     * Returns a message if the key is not a valid RSA PEM key.
     */
    pub fn new(client_id: String, pem: &[u8]) -> Result<Self, String> {
        // GitHub rejects API requests that carry no User-Agent.
        const USER_AGENT: &str = "tharhosting";

        let key = EncodingKey::from_rsa_pem(pem)
            .map_err(|e| format!("invalid GitHub App private key: {e}"))?;
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .map_err(api_err)?;
        Ok(GithubApp {
            client_id,
            key,
            http,
            tokens: Mutex::new(HashMap::new()),
        })
    }

    /**
     * Signs a short-lived JWT that authenticates as the app itself.
     *
     * `iat` is backdated to tolerate clock drift between this host and GitHub.
     */
    fn app_jwt(&self) -> Result<String, String> {
        const CLOCK_DRIFT_SECS: i64 = 60;
        const LIFETIME_SECS: i64 = 9 * 60;

        let now = Utc::now().timestamp();
        let claims = Claims {
            iat: now - CLOCK_DRIFT_SECS,
            exp: now + LIFETIME_SECS,
            iss: self.client_id.clone(),
        };
        jsonwebtoken::encode(&Header::new(Algorithm::RS256), &claims, &self.key)
            .map_err(|e| format!("cannot sign GitHub App JWT: {e}"))
    }

    /**
     * Starts a request to the GitHub REST API with the headers it expects.
     */
    fn api(&self, method: Method, path: &str) -> RequestBuilder {
        const API_ROOT: &str = "https://api.github.com";
        const API_VERSION: &str = "2022-11-28";

        self.http
            .request(method, format!("{API_ROOT}{path}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", API_VERSION)
    }

    /**
     * Finds the installation of this app that covers `owner/repo`.
     *
     * Returns `None` if the app is not installed there, which is normal for
     * public repos that can be cloned anonymously.
     */
    async fn installation_for(&self, owner: &str, repo: &str) -> Result<Option<u64>, String> {
        let res = self
            .api(Method::GET, &format!("/repos/{owner}/{repo}/installation"))
            .bearer_auth(self.app_jwt()?)
            .send()
            .await
            .map_err(api_err)?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let inst: Installation = res
            .error_for_status()
            .map_err(api_err)?
            .json()
            .await
            .map_err(api_err)?;
        Ok(Some(inst.id))
    }

    /**
     * Returns an installation token, reusing a cached one until it is close to
     * expiring so that a long clone never starts with a token about to die.
     *
     * The lock is never held across an `.await`, which is why a std `Mutex`
     * is fine here.
     */
    async fn installation_token(&self, installation_id: u64) -> Result<String, String> {
        const REFRESH_MARGIN: TimeDelta = TimeDelta::minutes(5);

        if let Some(cached) = self.tokens.lock().unwrap().get(&installation_id)
            && cached.expires_at - Utc::now() > REFRESH_MARGIN
        {
            return Ok(cached.token.clone());
        }

        let res: InstallationTokenResponse = self
            .api(
                Method::POST,
                &format!("/app/installations/{installation_id}/access_tokens"),
            )
            .bearer_auth(self.app_jwt()?)
            .send()
            .await
            .map_err(api_err)?
            .error_for_status()
            .map_err(api_err)?
            .json()
            .await
            .map_err(api_err)?;

        self.tokens.lock().unwrap().insert(
            installation_id,
            CachedToken {
                token: res.token.clone(),
                expires_at: res.expires_at,
            },
        );
        Ok(res.token)
    }

    /**
     * Returns a token that can clone `repo_url`, or `None` if the repo is not
     * on github.com or the app is not installed on it.
     *
     * # Errors
     *
     * Returns a message if GitHub's API fails or rejects the app's JWT.
     */
    pub async fn token_for_repo(&self, repo_url: &str) -> Result<Option<String>, String> {
        const GITHUB_HOST: &str = "github.com";

        // normalize_repo_url gives "github.com/owner/repo" for every URL form.
        let key = normalize_repo_url(repo_url);
        let Some((GITHUB_HOST, path)) = key.split_once('/') else {
            return Ok(None);
        };
        let Some((owner, repo)) = path.split_once('/') else {
            return Ok(None);
        };
        match self.installation_for(owner, repo).await? {
            Some(id) => self.installation_token(id).await.map(Some),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{DecodingKey, Validation};

    #[test]
    fn app_jwt_is_signed_and_short_lived() {
        const MAX_LIFETIME_SECS: i64 = 10 * 60;

        let dir = tempfile::tempdir().unwrap();
        let key_path = dir.path().join("key.pem");
        let pub_path = dir.path().join("pub.pem");
        let gen_key = std::process::Command::new("openssl")
            .args(["genrsa", "-traditional", "-out"])
            .arg(&key_path)
            .arg("2048")
            .status();
        if !matches!(gen_key, Ok(s) if s.success()) {
            eprintln!("openssl unavailable; skipping");
            return;
        }
        std::process::Command::new("openssl")
            .args(["rsa", "-pubout", "-in"])
            .arg(&key_path)
            .arg("-out")
            .arg(&pub_path)
            .status()
            .unwrap();

        let app = GithubApp::new("Iv-test".into(), &std::fs::read(&key_path).unwrap()).unwrap();
        let jwt = app.app_jwt().unwrap();

        let public = DecodingKey::from_rsa_pem(&std::fs::read(&pub_path).unwrap()).unwrap();
        let claims =
            jsonwebtoken::decode::<Claims>(&jwt, &public, &Validation::new(Algorithm::RS256))
                .unwrap()
                .claims;
        assert_eq!(claims.iss, "Iv-test");
        assert!(claims.exp - claims.iat <= MAX_LIFETIME_SECS);
    }
}
