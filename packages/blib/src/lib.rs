//! General-purpose libraries, each behind its own feature.
//!
//! Nothing is enabled by default. Every crate in the workspace has a feature and a module of
//! its name, and each of its features is forwarded with that name in front:
//!
//! ```toml
//! blib = { version = "0.1", features = ["fs", "http", "http-json", "time"] }
//! ```
//!
//! gives `blib::fs`, `blib::http` (with JSON) and `blib::time`, and builds only those crates
//! and what they need. Two features reach every crate that is enabled:
//!
//! * `simulator` - deterministic simulated backends, for testing
//! * `fail-on-warnings` - deny warnings
//!
//! The async runtime is [`unsync`], behind `async` and a backend such as `async-tokio`.
//!
//! A few crates need a backend and do not build until one is chosen: `age` (`age-native`,
//! `age-owned` or `simulator`), `pty` (`pty-native` or `simulator`), `rustls` (`rustls-native`
//! or `async-tokio`) and `tcp` (`tcp-tokio` or `simulator`).
//!
//! # Examples
//!
//! ```rust
//! # #[cfg(feature = "async")]
//! # async fn example() {
//! use blib::unsync::time::{sleep, Duration};
//!
//! // This code works with both Tokio and simulator runtimes
//! sleep(Duration::from_secs(1)).await;
//! # }
//! ```

#![cfg_attr(feature = "fail-on-warnings", deny(warnings))]
#![warn(clippy::all, clippy::pedantic, clippy::nursery, clippy::cargo)]
#![allow(clippy::multiple_crate_versions)]

mod crates;

#[allow(unused_imports)] // Empty without features.
pub use crates::*;

#[cfg(feature = "async")]
pub mod unsync {
    //! Async runtime abstractions and utilities.
    //!
    //! This module provides runtime-agnostic async primitives that work with both
    //! Tokio and the simulator runtime. The actual backend is selected via feature flags.
    //!
    //! # Feature Flags
    //!
    //! * `async-tokio` - Use Tokio as the backend
    //! * `simulator` - Use simulator runtime for testing

    // Re-export everything from blib_async
    pub use blib_async::*;

    // Override the select! macro to use the correct path for blib::unsync
    /// Waits on multiple concurrent branches, returning when the first completes.
    ///
    /// This macro provides a runtime-agnostic way to wait on multiple async operations.
    /// When using the Tokio runtime, this delegates to `tokio::select!`. When using the
    /// simulator runtime, this uses the simulator's implementation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # #[cfg(all(feature = "async-macros", feature = "async-tokio"))]
    /// # async fn example() {
    /// use blib::unsync::time::{sleep, Duration};
    ///
    /// blib::unsync::select! {
    ///     _ = sleep(Duration::from_secs(1)) => println!("Timer elapsed"),
    ///     _ = async { /* other operation */ } => println!("Other completed"),
    /// }
    /// # }
    /// ```
    #[cfg(feature = "async-macros")]
    #[macro_export]
    macro_rules! select {
        ($($tokens:tt)*) => {
            $crate::unsync_macros::select_internal! {
                @path = $crate::unsync;
                $($tokens)*
            }
        };
    }

    /// Re-exports [`select!`](crate::select) in the `blib::unsync` namespace.
    #[cfg(feature = "async-macros")]
    pub use select;

    // Override the join! macro to use the correct path for blib::unsync
    /// Waits for multiple concurrent futures, returning when all complete.
    ///
    /// This macro provides a runtime-agnostic way to execute multiple async operations
    /// concurrently and wait for all of them to complete. When using the Tokio runtime,
    /// this delegates to `tokio::join!`. When using the simulator runtime, this uses
    /// the simulator's implementation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # #[cfg(all(feature = "async-macros", feature = "async-tokio"))]
    /// # async fn example() {
    /// let (a, b) = blib::unsync::join!(
    ///     async { 1 },
    ///     async { 2 },
    /// );
    /// assert_eq!(a, 1);
    /// assert_eq!(b, 2);
    /// # }
    /// ```
    #[cfg(feature = "async-macros")]
    #[macro_export]
    macro_rules! join {
        ($($tokens:tt)*) => {
            $crate::unsync_macros::join_internal! {
                @path = $crate::unsync;
                $($tokens)*
            }
        };
    }

    /// Re-exports [`join!`](crate::join) in the `blib::unsync` namespace.
    #[cfg(feature = "async-macros")]
    pub use join;

    // Override the try_join! macro to use the correct path for blib::unsync
    /// Waits for multiple fallible concurrent futures, returning when all complete successfully.
    ///
    /// This macro provides a runtime-agnostic way to execute multiple async operations that
    /// return `Result` and wait for all of them to complete. If any operation fails, the error
    /// is returned immediately. When using the Tokio runtime, this delegates to `tokio::try_join!`.
    /// When using the simulator runtime, this uses the simulator's implementation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # #[cfg(all(feature = "async-macros", feature = "async-tokio"))]
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let (a, b) = blib::unsync::try_join!(
    ///     async { Ok::<_, std::io::Error>(1) },
    ///     async { Ok::<_, std::io::Error>(2) },
    /// )?;
    /// assert_eq!(a, 1);
    /// assert_eq!(b, 2);
    /// # Ok(())
    /// # }
    /// ```
    #[cfg(feature = "async-macros")]
    #[macro_export]
    macro_rules! try_join {
        ($($tokens:tt)*) => {
            $crate::unsync_macros::try_join_internal! {
                @path = $crate::unsync;
                $($tokens)*
            }
        };
    }

    /// Re-exports [`try_join!`](crate::try_join) in the `blib::unsync` namespace.
    #[cfg(feature = "async-macros")]
    pub use try_join;

    // Override the main! attribute macro to use the correct path for blib::unsync
    /// Attribute macro for async main functions.
    ///
    /// This macro provides a runtime-agnostic way to define async main functions.
    /// When using the Tokio runtime, this delegates to `#[tokio::main]`. When using the
    /// simulator runtime, this uses the simulator's implementation.
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// #[blib::unsync::main]
    /// async fn main() {
    ///     println!("Hello from async main!");
    /// }
    ///
    /// #[blib::unsync::main]
    /// async fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     // With Result return type
    ///     Ok(())
    /// }
    /// ```
    #[cfg(feature = "async-macros")]
    pub use crate::unsync_macros::unsync_main as main;

    // Re-export test attribute macro
    /// Attribute macro for asynchronous test functions.
    #[cfg(feature = "async-macros")]
    pub use crate::unsync_macros::unsync_test as test;
}

#[cfg(feature = "async-macros")]
pub mod unsync_macros {
    //! Internal macro support for async operations.
    //!
    //! This module contains the internal implementation details for the `select!`, `join!`,
    //! and `try_join!` macros. Users should use the macros from the `unsync` module instead
    //! of accessing this module directly.

    // Re-export everything from blib_async_macros
    pub use blib_async_macros::*;

    // For tokio runtime - re-export tokio::select! as select_internal
    /// Internal implementation macro for `select!` using Tokio runtime.
    ///
    /// This macro is an implementation detail and should not be used directly.
    /// Use [`blib::unsync::select!`](crate::unsync::select) instead.
    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    #[macro_export]
    macro_rules! select_internal {
        // Handle the @path parameter and ignore it for tokio
        (@path = $path:path; $($tokens:tt)*) => {
            $crate::unsync::tokio::select! { $($tokens)* }
        };
        // Fallback for direct calls without @path
        ($($tokens:tt)*) => {
            $crate::unsync::tokio::select! { $($tokens)* }
        };
    }

    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    pub use select_internal;

    // For tokio runtime - re-export tokio::join! as join_internal
    /// Internal implementation macro for `join!` using Tokio runtime.
    ///
    /// This macro is an implementation detail and should not be used directly.
    /// Use [`blib::unsync::join!`](crate::unsync::join) instead.
    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    #[macro_export]
    macro_rules! join_internal {
        // Handle the @path parameter and ignore it for tokio
        (@path = $path:path; $($tokens:tt)*) => {
            $crate::unsync::tokio::join! { $($tokens)* }
        };
        // Fallback for direct calls without @path
        ($($tokens:tt)*) => {
            $crate::unsync::tokio::join! { $($tokens)* }
        };
    }

    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    pub use join_internal;

    // For tokio runtime - re-export tokio::try_join! as try_join_internal
    /// Internal implementation macro for `try_join!` using Tokio runtime.
    ///
    /// This macro is an implementation detail and should not be used directly.
    /// Use [`blib::unsync::try_join!`](crate::unsync::try_join) instead.
    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    #[macro_export]
    macro_rules! try_join_internal {
        // Handle the @path parameter and ignore it for tokio
        (@path = $path:path; $($tokens:tt)*) => {
            $crate::unsync::tokio::try_join! { $($tokens)* }
        };
        // Fallback for direct calls without @path
        ($($tokens:tt)*) => {
            $crate::unsync::tokio::try_join! { $($tokens)* }
        };
    }

    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    pub use try_join_internal;

    // For simulator runtime - re-export the procedural macro
    #[cfg(feature = "simulator")]
    pub use blib_async_macros::select_internal;

    // For simulator runtime - re-export join/try_join procedural macros
    #[cfg(feature = "simulator")]
    pub use blib_async_macros::{join_internal, try_join_internal};

    // Default fallback - use simulator when no specific runtime is chosen
    // but async-macros is enabled (which brings in the dependency)
    #[cfg(all(
        feature = "async-macros",
        not(feature = "async-tokio"),
        not(feature = "simulator")
    ))]
    pub use blib_async_macros::select_internal;

    // Default fallback - use simulator join/try_join when no specific runtime is chosen
    #[cfg(all(
        feature = "async-macros",
        not(feature = "async-tokio"),
        not(feature = "simulator")
    ))]
    pub use blib_async_macros::{join_internal, try_join_internal};

    // For tokio runtime - re-export tokio::test as test_internal
    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    pub use crate::unsync::tokio::test as test_internal;

    // For simulator runtime - re-export the procedural macro
    #[cfg(feature = "simulator")]
    pub use blib_async_macros::test_internal;

    // Default fallback - use simulator when no specific runtime is chosen
    // but async-macros is enabled (which brings in the dependency)
    #[cfg(all(
        feature = "async-macros",
        not(feature = "async-tokio"),
        not(feature = "simulator")
    ))]
    pub use blib_async_macros::test_internal;

    // For tokio runtime - re-export tokio::main as main_internal
    /// Internal implementation macro for `main` using Tokio runtime.
    ///
    /// This macro is an implementation detail and should not be used directly.
    /// Use [`blib::unsync::main`](crate::unsync::main) instead.
    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    #[macro_export]
    macro_rules! main_internal {
        // Handle the @path parameter and ignore it for tokio
        (@path = $path:path; #[$($attr:tt)*] $($rest:tt)*) => {
            #[$crate::unsync::tokio::main]
            #[$($attr)*]
            $($rest)*
        };
        // Handle case without additional attributes
        (@path = $path:path; $($rest:tt)*) => {
            #[$crate::unsync::tokio::main]
            $($rest)*
        };
        // Fallback for direct calls without @path
        ($($tokens:tt)*) => {
            #[$crate::unsync::tokio::main]
            $($tokens)*
        };
    }

    #[cfg(all(feature = "async-tokio", not(feature = "simulator")))]
    pub use main_internal;

    // For simulator runtime - re-export the procedural macro
    #[cfg(feature = "simulator")]
    pub use blib_async_macros::main_internal;

    // Default fallback - use simulator when no specific runtime is chosen
    // but async-macros is enabled (which brings in the dependency)
    #[cfg(all(
        feature = "async-macros",
        not(feature = "async-tokio"),
        not(feature = "simulator")
    ))]
    pub use blib_async_macros::main_internal;
}

#[cfg(any(feature = "http", feature = "http-models"))]
pub mod http {
    //! HTTP client and model abstractions.
    //!
    //! This module provides HTTP functionality through two main components:
    //!
    //! * HTTP client abstractions (when `http` feature is enabled)
    //! * HTTP model types and conversions (when `http-models` feature is enabled)

    #[cfg(feature = "http")]
    pub use blib_http::*;
    #[cfg(feature = "http-models")]
    pub use blib_http_models as models;
}
