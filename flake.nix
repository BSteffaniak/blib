{
  description = "General-purpose Rust libraries";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        rust = pkgs.rust-bin.stable.latest.default.override {
          extensions = [
            "rust-src"
            "rust-analyzer"
          ];
        };
        linux = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux (
          with pkgs;
          [
            alsa-lib
            cairo
            gdk-pixbuf
            glib
            libGL
            libx11
            libxcb
            libxcursor
            libxext
            libxfixes
            libxft
            libxi
            libxinerama
            libxkbcommon
            libxrandr
            libxrender
            pango
            vulkan-loader
            wayland
            wayland-protocols
          ]
        );
      in
      {
        devShells.default = pkgs.mkShell {
          nativeBuildInputs = with pkgs; [
            rust
            clang
            cmake
            git-lfs
            nodejs
            pkg-config
            taplo
          ];
          buildInputs =
            (with pkgs; [
              fontconfig
              freetype
              duckdb
              openssl
              vips
              zlib
            ])
            ++ linux;
          LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath linux;
        };
      }
    );
}
