# Browser identity

Serve on a stable HTTPS origin (localhost for development). The account shell requires Web Locks, IndexedDB, structured cloning of CryptoKeys and WebCrypto. Denied persistence or private browsing can mean eviction on exit. A successful readback validates the current store only. Keep an independent recovery method.

`account/store.js` serializes changes across tabs. It stages an AES-GCM record with a fresh non-extractable wrapping key, waits for commit, reopens, decrypts and checks the public key before swapping the active record. Account ID, public key and slot are authenticated. The pending key and its metadata occupy a separate encrypted slot. A passkey lock replaces the automatic copy with a verified passkey wrap. Any same-origin script can ask the browser to decrypt an automatic copy or access an unlocked signer. Keep third-party scripts off the player origin.

Older `apakan.key.v1` keys migrate to encrypted storage before retiring the plaintext. Registration checks the existing account first. Retry uses that saved key even after a dropped response. Legacy `apakan.passkey.v1` and `apakan/keys` wrapped copies stay locked. Missing markers can be reconstructed from a single wrapped account. Conflicting records, corrupted ciphertext or storage failures stop setup. Keep site data, close older tabs and retry. Never clear storage to fix migration without an independent backup.

Roll out after closing earlier clients. A rollback must preserve the new storage reader and account shell. Old clients cannot read the encrypted records and could generate a different guest. Forgetting this browser clears the local identity database including pending claims and old wrapped copies. It neither revokes keys nor removes remote backups.
