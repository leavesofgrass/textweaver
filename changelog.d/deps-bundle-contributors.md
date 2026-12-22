### For contributors
- **One place names the TLS provider.** `textweaver_mqtt::crypto_provider()` hands rustls the *ring* provider for the live documents client, the broker and the tests' servers. rustls 0.23.48 marked that provider deprecated; the call is allowed there only, with the reason beside it.
- **34 dependency updates.** Among them ureq 3.5.2, rustls 0.23.49, arboard 3.7.0 and tokio 1.54.2. The catalog network code passes ureq's two new per-read and per-write timeouts through unchanged.
