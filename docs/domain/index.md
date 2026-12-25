# Overview

`src/domain` holds the rules that would be true without a web server or a database. It does no input or output, so it's the easiest code to test.

| File | Contents |
|---|---|
| `app.rs` | `App`, `AppStatus`, and when an app may start or stop |
| `validation.rs` | What counts as a valid name, URL, branch, port and so on |
| `repository.rs` | Comparing repository URLs, and removing logins from them |

## Starting and stopping

![The life of an app](/app-states.svg)

| Action | Allowed when | Otherwise |
|---|---|---|
| Start | `stopped` or `failed`, and deployed successfully before | `409` |
| Stop | `running` | `409` |

A deploy that fails before the container is replaced isn't in the picture: the app goes [back to the status it had](/worker/failures-and-restarts).

The rules are methods on `App`, so `app.stop()?` either changes the status or says why it can't. No other code has to remember the rule.

## Validation

Some rules are stricter than they need to be, because the values end up in `git` and `docker` commands or in file paths:

- A repository URL must start with a known prefix, so git can't read it as an option.
- A branch can't start with `-` or contain `..`.
- A Dockerfile path can't start with `/` or contain `..`. At deploy time it must also resolve inside the checkout, which catches symlinks.

A failed check becomes a `400` with the reason.

## Repository URLs

`normalize_repo_url` turns every form of a GitHub address into the same text, so a webhook can be matched to an app:

```
https://github.com/You/Site.git   ->  github.com/you/site
git@github.com:you/site           ->  github.com/you/site
```
