# blib

General-purpose Rust libraries: async, HTTP, databases, file systems, logging, UI, a web engine, simulation testing and more, in one repository.

blib is being assembled from [MoosicBox](https://github.com/MoosicBox/MoosicBox), [bmux](https://github.com/BSteffaniak/bmux), [bcode](https://github.com/BSteffaniak/bcode) and [sshenv](https://github.com/BSteffaniak/sshenv). Each crate came with its full history. Every imported commit names its original in a `Source-Commit` trailer.

## Until the move is finished

The crates are still developed in the repositories above. Change them there, not here: `sources.toml` maps every folder and crate name, and new commits are brought over with

```sh
cargo xtask sync    # replay new source commits, renamed, onto this branch
cargo xtask verify  # list files that differ from their source
```

## License

[MPL-2.0](LICENSE)
