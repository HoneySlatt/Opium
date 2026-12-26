{
  # The development shell that agents, the owner and CI use alike: `nix develop`, then
  # `scripts/check.sh`. It provides every tool the checks use. `nix develop .#android` is the phone's
  # shell; `nix build` packages the desktop app.
  description = "Opium, a music player for Apple Music, SoundCloud and Navidrome";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # Rust with the Android targets, for the Android app's core.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      forAllSystems = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ];
      # The desktop's Rust, for its shell and its package alike. Named by its version, since nixpkgs
      # provides a new Rust some weeks before making it its default (CONTRIBUTING.md, "Environment").
      desktopRust = pkgs: pkgs.rustPackages_1_100;
      # Loaded at run time by winit and wgpu.
      runtimeLibs =
        pkgs: with pkgs; [
          wayland
          libxkbcommon
          vulkan-loader
          libGL
        ];
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (desktopRust pkgs) rustPlatform;
        in
        {
          default = rustPlatform.buildRustPackage {
            pname = "opium";
            version = "0.1.0";
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "app-desktop" ];
            # The tests are run from the dev shell; they need no system here.
            doCheck = false;
            nativeBuildInputs = with pkgs; [
              pkg-config
              rustPlatform.bindgenHook
              makeWrapper
              # BoringSSL, for SoundCloud's changes sent as Chrome does: its
              # build patches the sources with git.
              cmake
              git
              perl
            ];
            buildInputs = with pkgs; [
              ffmpeg
              libopus
              pipewire
            ];
            # AWS-LC and zstd built from the crates that carry them, as in the shell and in the
            # checks. By default nixpkgs makes such crates look for the system's libraries, which
            # this package does not provide.
            dontCargoUseSystemLibs = true;
            postInstall = ''
              install -Dm644 packaging/opium.desktop $out/share/applications/opium.desktop
              install -Dm644 packaging/opium.svg $out/share/icons/hicolor/scalable/apps/opium.svg
              wrapProgram $out/bin/opium \
                --prefix LD_LIBRARY_PATH : ${
                  pkgs.lib.makeLibraryPath (
                    runtimeLibs pkgs
                    ++ (with pkgs.xorg; [
                      libX11
                      libXcursor
                      libXi
                    ])
                  )
                }
            '';
            meta = {
              description = "Apple Music, SoundCloud, Navidrome and your own files in one desktop player";
              license = pkgs.lib.licenses.gpl3Plus;
              mainProgram = "opium";
              platforms = pkgs.lib.platforms.linux;
            };
          };
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          rust = desktopRust pkgs;
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rust.cargo
              rust.rustc
              rust.clippy
              rust.rustfmt
              # Reads the standard library's sources of the same Rust.
              (rust-analyzer.override { inherit (rust) rustPlatform; })
              # The links between the Markdown files, checked by scripts/check.sh.
              lychee
              # Start-up times, for the quality bar (docs/ROADMAP.md).
              hyperfine
              # scripts/check.sh lists the Markdown files with git; scripts/measure/ is Python.
              git
              python3
              # dbus-run-session: crates/desktop's tests of the one instance run on a bus of their own.
              dbus
              pkg-config
              pipewire
              rust.rustPlatform.bindgenHook
              # BoringSSL, for SoundCloud's changes sent as Chrome does.
              cmake
              perl
              # Links faster after each change (docs/measurements.md).
              mold
            ];
            # mold links what is built for Linux, in this shell only: a build outside it keeps
            # rustc's own linker, and so does the package. A `RUSTFLAGS` of one's own replaces it.
            CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
            # Animated cover art is decoded with FFmpeg's libraries; Opus
            # with libopus, which Symphonia has no decoder of.
            buildInputs = with pkgs; [ ffmpeg libopus ];
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
          };
        }
        // {
          # Fuzzing the parsers of untrusted data with `cargo fuzz`, which needs a nightly
          # toolchain (ADR-0064): `nix develop .#fuzz`, then `cargo fuzz run <target>` in a fuzz
          # crate, such as crates/cenc/fuzz.
          fuzz =
            let
              pkgs = import nixpkgs {
                inherit system;
                overlays = [ rust-overlay.overlays.default ];
              };
            in
            pkgs.mkShell {
              packages = [
                (pkgs.rust-bin.selectLatestNightlyWith (toolchain: toolchain.minimal))
                pkgs.cargo-fuzz
              ];
            };
        }
        // nixpkgs.lib.optionalAttrs (system == "x86_64-linux") {
          # The Android app: its Rust core for the phone, and Gradle.
          android =
            let
              pkgs = import nixpkgs {
                inherit system;
                overlays = [ rust-overlay.overlays.default ];
                # Google's SDK, under its own licence: accepted for this
                # shell only, as the project's owner agreed.
                config = {
                  allowUnfree = true;
                  android_sdk.accept_license = true;
                };
              };
              buildTools = "36.1.0";
              ndk = "30.0.16248370";
              sdk =
                (pkgs.androidenv.composeAndroidPackages {
                  platformVersions = [ "37.0" ];
                  buildToolsVersions = [ buildTools ];
                  includeNDK = true;
                  ndkVersions = [ ndk ];
                }).androidsdk;
              home = "${sdk}/libexec/android-sdk";
              rust = pkgs.rust-bin.stable.latest.default.override {
                targets = [
                  "aarch64-linux-android"
                  "x86_64-linux-android"
                ];
              };
            in
            pkgs.mkShell {
              packages = [
                rust
                pkgs.cargo-ndk
                pkgs.jdk17
                pkgs.gradle_9
                sdk
              ];
              # Also under the older names, which cargo-ndk (it warned of a CI runner's own NDK)
              # and Android's Gradle plugin compare with the newer ones: a machine's own SDK would
              # otherwise stay named beside this one.
              ANDROID_HOME = home;
              ANDROID_SDK_ROOT = home;
              ANDROID_NDK_HOME = "${home}/ndk/${ndk}";
              ANDROID_NDK_ROOT = "${home}/ndk/${ndk}";
              JAVA_HOME = pkgs.jdk17.home;
              # Gradle's own aapt2 is built for other Linuxes; the SDK's runs here.
              GRADLE_OPTS = "-Dorg.gradle.project.android.aapt2FromMavenOverride=${home}/build-tools/${buildTools}/aapt2";
            };
        }
      );
    };
}
