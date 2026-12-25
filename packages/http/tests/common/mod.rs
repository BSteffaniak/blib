//! What the loopback suites share: the runtime their sockets need.
//!
//! switchy's sockets (`net-switchy`) need switchy's native runtime, also in builds where the
//! simulator is the selected backend (as with `--all-features`), so the tests run there and
//! sleep on its timers ([`blib_async::net_runtime`]); Tokio's sockets (`net-tokio` alone)
//! run on the selected backend.

#![allow(dead_code)]

use std::future::Future;

// Only some suites sleep.
#[cfg(feature = "net-switchy")]
#[allow(unused_imports)]
pub use blib_async::net_runtime::time;
#[cfg(not(feature = "net-switchy"))]
#[allow(unused_imports)]
pub use blib_async::time;

/// Run `future` to completion on the runtime the client's sockets need.
pub fn block_on<F: Future>(future: F) -> F::Output {
    #[cfg(feature = "net-switchy")]
    use blib_async::net_runtime::runtime::Runtime;
    #[cfg(not(feature = "net-switchy"))]
    use blib_async::runtime::Runtime;

    let runtime = Runtime::new();
    let output = blib_async::GenericRuntime::block_on(&runtime, future);
    blib_async::GenericRuntime::wait(runtime).unwrap();
    output
}
