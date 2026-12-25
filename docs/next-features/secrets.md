# E. Env vars are stored in plaintext

[← back to Next Features](./)

**Concept:** secrets-at-rest vs. secrets-in-transit. Docker run logs
already mask values (`***`), but `apps.env` is persisted as a plain JSON
column in SQLite (`db/repo/apps.rs`) with no encryption — anyone who reads
`data/tharhosting.db` reads every app's secrets.

**AWS equivalent:** Secrets Manager / Key Management Service (KMS) envelope
encryption — the data key encrypts the secret, a master key (that never leaves KMS) encrypts the
data key. Worth understanding envelope encryption specifically; it's a
common AWS Solutions Architect (SA) interview topic.

## How to build it

- [ ] At minimum, document in the README that `data/tharhosting.db`
      contains secrets in plaintext
- [ ] If going further: encrypt the `env` column value with a key derived
      from `THARHOSTING_TOKEN` (or a new `THARHOSTING_SECRET_KEY`), decrypt
      only when building the `docker run` command
- [ ] Lowest priority of this list; hardening, not a functionality gap

## Proposed design (to review)

### What are we protecting against?

![Where a secret value can be read](/secrets-exposure.svg)

Encryption at rest helps when someone gets the **file** without the **key**: a lost
backup, a copied database, a disk that's thrown away. It doesn't help against
someone who controls the running server, because tharhosting itself has to be able to
read the values.

So the cheapest improvement comes first, and it isn't encryption: **stop returning the
values from the API**. Today anyone with the token gets every secret of every app.

### Step 1: hide the values

`GET /api/apps` returns the names, with `***` as the value.

This needs a change to `PATCH`. Today `env` replaces the whole map, so a client reads
it, changes one value and sends it all back. If it can only read `***`, it would
overwrite every secret with `***`. Instead, `PATCH` should merge: names that are sent
are changed, `null` removes one, and the rest stay.

### Step 2: encrypt the column

**A change from the list above:** I'd use a new `THARHOSTING_SECRET_KEY`, not the API
token. A token should be easy to change after a leak. If it were also the key,
changing it would make every secret unreadable.

- **The key** is 32 random bytes, from `openssl rand -hex 32`.
- **The method** is AES-256-GCM, which also notices if the data was changed.
- **A new random nonce for every write.** Using one twice with the same key breaks the
  protection.
- **The app's id is included in the check**, so an encrypted value copied to another app
  can't be read there.

The `env` column must contain valid JSON, which the database checks. The encrypted
form can be JSON too, so no table change is needed:

```json
{ "v": 1, "nonce": "…", "data": "…" }
```

`v` tells old and new forms apart, and leaves room for a different method later.

Reading and writing go through `AppRepo`, so that's the only place that encrypts. The
rest of the code keeps working with a normal `App`.

### Step 3: envelope encryption

![Envelope encryption](/secrets-envelope.svg)

Each app gets its own data key, and the master key only locks data keys.

| | One key (step 2) | Envelope (step 3) |
|---|---|---|
| Changing the master key | Encrypt every value again | Lock a few small keys again |
| How much data one key protects | Everything | One app |
| Where the master key can live | On this server | In a separate service that never gives it out |

The last row is why AWS works this way. With Key Management Service (KMS), the master
key never leaves AWS. You send it a locked data key and get it back unlocked, and
every request can be refused or logged. With the key on the same server, step 3 is
mostly worth it for learning.

### Turning it on for existing data

1. At startup, encrypt every row that's still plain.
2. Run `VACUUM`. SQLite otherwise keeps old values in unused parts of the file.
3. Delete or protect old backups. They still have the plain values.
4. If a backup ever left your control, change the secrets themselves. Encryption
   can't take back what's already out.

### What can go wrong

| Problem | What should happen |
|---|---|
| The key is missing, but the data is encrypted | The server refuses to start, with a clear message |
| The key is wrong | The same. Check it at startup, not on the first deploy |
| The key is lost | The values are gone and have to be entered again. **Keep a copy of the key, but not next to the database backups** |

### Tests

- What's written can be read back, and the file doesn't contain the value
- A wrong key and changed data both give an error
- Plain rows are encrypted at startup, and starting twice changes nothing
- `PATCH` with one name leaves the others alone

### Your decisions

- [ ] **Step 1 first.** It changes the API, so it's easier now than when other tools
      depend on it.
- [ ] **A separate key**, not the token.
- [ ] **A new crate** for the encryption, such as `aes-gcm`. Never write this part
      yourself.
- [ ] **Step 3 only for learning**, or if the key moves to another machine.
