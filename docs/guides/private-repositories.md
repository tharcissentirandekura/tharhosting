# Private Repositories

tharhosting clones private GitHub repositories by logging in as a GitHub App. You choose which repositories the App can read, and its tokens expire after an hour.

## Set up the App

1. On GitHub, go to **Settings → Developer settings → GitHub Apps** and create an App. It needs one repository permission: **Contents**, read-only. You can turn its webhook off.
2. Generate a private key and save the `.pem` file on the server, where git ignores it, such as `.tharhosting/secrets/`.
3. Install the App on your account and select the repositories to deploy.
4. Tell tharhosting about it, then restart:

```bash
THARHOSTING_GITHUB_APP_ID=<client id>
THARHOSTING_GITHUB_APP_KEY_PATH=./.tharhosting/secrets/key.pem
```

The server log confirms it with `GitHub App … configured`.

## How a clone logs in

![How a private repository is cloned](/github-login.svg)

For each deploy, tharhosting asks GitHub whether the App is installed on the repository.

- **If it is**, the clone uses a short-lived token. The server log says `cloning github.com/… as the GitHub App`.
- **If it isn't**, the repository is cloned without logging in, which works for public ones.

The server's own git logins are never used. A deploy that works on your laptop because of your saved password would fail on a server that doesn't have it.

## When it fails

**"tharhosting can't access this repository"** usually means the App isn't installed on it. Add the repository under **Settings → Applications → Installed GitHub Apps → Configure**, then deploy again. You don't need to restart.

**"couldn't get a GitHub token"** means GitHub refused or couldn't be reached. Check the App's ID and key, and the server's connection.
