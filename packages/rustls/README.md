# Switchy Rustls

Async TLS streams: a `rustls` connection driven over any `blib_async` byte
stream (`AsyncRead + AsyncWrite`).

`connect` performs a client handshake, `accept` a server handshake; both return
a `TlsStream` that is itself `AsyncRead + AsyncWrite`. Certificate verification
is whatever the supplied `rustls` configuration says; this crate adds no policy.

## Installation

```toml
[dependencies]
blib_rustls = "0.5.0"
```
