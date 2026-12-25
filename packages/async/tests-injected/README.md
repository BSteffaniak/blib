# blib_async_injected_tests

Tests of `blib_async`'s injected backend (an executor installed at run time, for images with
no runtime of their own), and of `blib_connect` (Noise upgrade, multiplexed sessions and links)
on it. It enables only `blib_async/injected`, so its tests run on the small thread-pool executor
in `src/lib.rs`, never on Tokio, the native runtime or the simulator.

```sh
cargo test -p blib_async_injected_tests
```

Built together with packages that enable `blib_async/simulator` or `blib_async/tokio` (a
whole-workspace build), the injected backend is not selected and the tests fail, so such a build
never reports them passed without running them. Set `SWITCHY_INJECTED_TESTS_ALLOW_SKIP` to have
them skip instead. The package is not a default workspace member, so a plain `cargo test` at the
workspace root leaves it out.
