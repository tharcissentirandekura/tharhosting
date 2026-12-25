/*!
 * Pure repository identity helpers.
 */

/**
 * Reduces a git URL to `host/username/repo` so that the https, ssh, scp-style
 * and `.git` forms of the same repository compare equal.
 *
 * Steps, in order:
 * 1. trim and lowercase
 * 2. drop the scheme (`https://`, `ssh://`, ...)
 * 3. drop a `user@` prefix (`git@github.com:...`)
 * 4. turn the scp-style `host:username/repo` into `host/username/repo`
 * 5. drop trailing `/` and `.git`
 *
 * # Examples
 *
 * `https://GitHub.com/me/blog.git`, `git@github.com:me/blog` and
 * `ssh://git@github.com/me/blog/` all become `github.com/me/blog`.
 */
pub fn normalize_repo_url(url: &str) -> String {
    const SCHEMES: [&str; 4] = ["https://", "http://", "ssh://", "git://"];

    let url = url.trim().to_ascii_lowercase();

    let without_scheme = SCHEMES
        .iter()
        .find_map(|scheme| url.strip_prefix(scheme))
        .unwrap_or(url.as_str());

    // `user@host` is dropped, but an `@` inside the path (after a '/') is kept.
    let without_user = match without_scheme.split_once('@') {
        Some((user, remaining_part)) if !user.contains('/') => remaining_part,
        _ => without_scheme,
    };

    let path = without_user.replacen(':', "/", 1);
    let path = path.trim_end_matches('/');

    path.strip_suffix(".git").unwrap_or(path).to_string()
}

/**
 * Removes the login part of `url` (`user:password@` or `token@`) everywhere it
 * appears in `text`, so the text is safe to log. Pass the URL as both
 * arguments to clean the URL itself.
 *
 * # Examples
 *
 * `https://token@github.com/me/blog` becomes `https://github.com/me/blog`.
 */
pub fn redact_credentials(text: &str, url: &str) -> String {
    let login = url
        .split_once("://")
        .and_then(|(_, rest)| rest.split('/').next())
        .and_then(|host| host.rsplit_once('@'))
        .map(|(login, _)| login);

    match login {
        Some(login) => text.replace(&format!("{login}@"), ""),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_urls_normalize_to_the_same_key() {
        let want = "github.com/thar/site";
        for u in [
            "https://github.com/Thar/site",
            "https://github.com/thar/site.git",
            "https://github.com/thar/site/",
            "git@github.com:thar/site.git",
            "ssh://git@github.com/thar/site.git",
        ] {
            assert_eq!(normalize_repo_url(u), want, "{u}");
        }
    }

    #[test]
    fn credentials_are_removed_from_text() {
        let url = "https://s3cret@github.com/thar/site";
        assert_eq!(redact_credentials(url, url), "https://github.com/thar/site");
        assert_eq!(
            redact_credentials("no Password for 'https://s3cret@github.com'", url),
            "no Password for 'https://github.com'"
        );

        let plain = "https://github.com/thar/site";
        assert_eq!(redact_credentials(plain, plain), plain);
    }
}
