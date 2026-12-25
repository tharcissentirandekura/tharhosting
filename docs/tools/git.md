# Git and GitHub

## GitClient

`fetch(repo_url, branch, dest)` is the only thing other code can call. It gets a token if there is one, clones the latest commit, and returns its SHA.

Every git command runs with:

| Setting | Why |
|---|---|
| `-c credential.helper=` | Ignores logins saved on the server |
| `GIT_TERMINAL_PROMPT=0` | Fails instead of waiting for a password |
| `LC_ALL=C` | Keeps error messages in English, so they can be recognized |

Git's own output goes to the server log. The deploy log gets the result.

## GithubApp

![How a private repository is cloned](/github-login.svg)

Logging in takes two steps:

1. Sign a short-lived token with the App's private key, to prove who we are.
2. Exchange it for an installation token, which can read only the repositories the App was given and lasts an hour.

Installation tokens are kept in memory and renewed when they have less than five minutes left. There is only one `GithubApp`, so there is only one cache.

**Why two steps?** The private key can do everything the App can, and it never expires. It stays on the server and only signs short messages. What travels with the clone is a token that can read a few repositories and soon stops working. If it leaks, the damage is small.

On AWS, taking on a role with the Security Token Service (STS) follows the same idea: a lasting identity is exchanged for short-lived credentials.

## Keeping tokens private

- The token reaches git through environment variables, so it isn't in the list of running processes, the logs or the checkout.
- It's only sent to `github.com`.
- If a repository URL contains a login, it's removed before anything is logged.

## Errors

| Error | Meaning |
|---|---|
| `AccessDenied` | The repository is private or doesn't exist. GitHub doesn't say which |
| `BranchNotFound` | The app's branch isn't in the repository |
| `Network` | The git server's name couldn't be found |
| `Token` | GitHub didn't issue a token |
| `Io` | `git` couldn't be started |
| `Other` | Anything else, with git's own output |
