# Overview

`src/tools` runs the programs tharhosting depends on. It uses the `git` and `docker` commands instead of libraries, so what it does is easy to repeat in a terminal.

| Type | What it does |
|---|---|
| [`GitClient`](/tools/git) | Gets an app's code |
| `GithubApp` | Gets the tokens that `GitClient` logs in with |
| [`DockerClient`](/tools/docker) | Builds images, and runs and removes containers |

`AppContext` creates one of each and shares it.

## The same shape

Both clients work the same way:

- One private `command()` starts every command, so shared safety settings can't be forgotten.
- Each has its own error type, `GitError` or `DockerError`.
- `hint()` on an error says what the user can do about it.

A failed deploy shows both parts:

```
port 10002 is already in use on the server. Stop whatever is using that port on the server, then deploy again.
```

## Adding an error

The tools report problems as text, so `from_output` in `error.rs` looks for known phrases. When you see the same `Other` error twice, give it a variant: add the message, the phrase, a hint if there's a useful one, and a line in the test.
