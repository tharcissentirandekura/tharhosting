# Overview

`src/storage` decides where files go. Everything is in one folder, set by `THARHOSTING_DATA`. These docs use `.tharhosting`. If the variable isn't set, the folder is `data`.

```
.tharhosting/
├── tharhosting.db          the database
├── checkouts/<app id>/     the code of the last deploy
└── logs/<deployment id>.log
```

Other code asks for things by app or deployment id, and never builds a path itself.

![Who uses the data folder](/data-folder.svg)

## Checkouts

Each app has one checkout, replaced on every deploy. Once the image is built it isn't needed any more, so you can delete the folder when nothing is deploying.

## Logs

Each deployment has one log. tharhosting and Docker both append to it, so their lines stay in order. Reading starts from an offset, so following a long log stays cheap.

Logs are deleted with their app. Nothing else removes them, so they grow over time.

## Backups

Back up `tharhosting.db`, and `logs/` if you want the history. Stop the server first, or use `sqlite3 .tharhosting/tharhosting.db ".backup backup.db"`, because recent changes can still be in a separate `-wal` file.

The database contains your apps' environment values as plain text, so protect the backup too.
