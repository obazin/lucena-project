{
  description = "lucena — chess move generation, notation and PGN reading, MIT-licensed";

  # The toolchain pin lives in rust-projects, not here. Do not add a
  # rust-toolchain.toml: the dev shell materializes the shared one at the
  # project root so rustup and Nix agree, and there is only ever one pin to
  # bump.
  inputs.rust-projects.url = "github:obazin/rust-projects";

  outputs =
    { rust-projects, ... }:
    rust-projects.forEachSystem (
      lib:
      let
        pkgs = lib.pkgs;

        # rustc's own LLVM tools, from the same pinned channel as the shell's
        # toolchain, for coverage: llvm-profdata must read the profile format
        # of rustc's LLVM. Built apart so the toolchain on PATH stays the one
        # rust-projects pins.
        pinnedChannel = (fromTOML (builtins.readFile lib.toolchainFile)).toolchain.channel;
        llvmTools = lib.mkToolchain {
          file = builtins.toFile "rust-toolchain.toml" ''
            [toolchain]
            channel = "${pinnedChannel}"
            components = ["llvm-tools"]
            profile = "minimal"
          '';
          sha256 = lib.toolchainSha256;
        };
        coverageTools = {
          LLVM_COV = "${llvmBin}/llvm-cov";
          LLVM_PROFDATA = "${llvmBin}/llvm-profdata";
        };
        llvmBin = "${llvmTools}/lib/rustlib/${pkgs.stdenv.hostPlatform.rust.rustcTarget}/bin";

        valgrind = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.valgrind ];

        # A nightly for cargo-fuzz, which needs the sanitizers and
        # coverage instrumentation of unstable rustc: pinned by date and by
        # the hash of its manifest, as the stable pin is, and used only by
        # the fuzz shell (`just fuzz`, fuzz/).
        nightly = lib.mkToolchain {
          file = builtins.toFile "rust-toolchain.toml" ''
            [toolchain]
            channel = "nightly-2026-12-20"
            components = ["rust-src"]
            profile = "minimal"
          '';
          sha256 = "sha256-5i4Gp6EhwyTr1kuisWlc7CIFOco9AANZZuGoO7f0SPw=";
        };

        project = lib.mkRustProject {
          name = "lucena-project";
          src = ./.;
          pname = "lucena";
          version = "0.1.2";

          # The audit's measuring tools (`just audit`, docs/audit.md):
          # cargo-llvm-cov for coverage, reading profiles with `llvmTools`;
          # just for the recipes; ast-grep for structural search
          # (.claude/rules/code-search.md). cargo-deny and cargo-audit come
          # with rust-projects' cargo tools. valgrind counts instructions for
          # `just performance`, where it exists.
          extra = [
            pkgs.cargo-llvm-cov
            pkgs.just
            pkgs.ast-grep
          ]
          ++ valgrind;
          env = coverageTools;
          # The commit-time gates of .githooks/pre-commit.
          hook = ''
            git config core.hooksPath .githooks
          '';
        };
      in
      project
      // {
        # The fuzz shell (`nix develop .#fuzz`): the nightly and cargo-fuzz,
        # for the targets of fuzz/; the stable pin stays the project's.
        devShells = project.devShells // {
          fuzz = pkgs.mkShell (
            {
              name = "lucena-fuzz";
              packages = [
                nightly
                pkgs.cargo-fuzz
                pkgs.just
              ];
            }
            # The system linker, as rust-projects links its packages: rust-lld
            # bypasses the cc wrapper that gives libFuzzer's libstdc++ its
            # rpath, and the targets would not start.
            // pkgs.lib.optionalAttrs (pkgs.stdenv.hostPlatform.system == "x86_64-linux") {
              RUSTFLAGS = "-C linker-features=-lld";
            }
          );

          # What the gates need and no more (.github/workflows/): the pinned
          # toolchain and the tools of `just check`, `just audit` and `just
          # performance`, all from the binary cache, without the editors' and
          # maintenance tools of the dev shell.
          ci = pkgs.mkShell (
            {
              name = "lucena-ci";
              packages = [
                (lib.mkToolchain { })
                pkgs.cargo-audit
                pkgs.cargo-deny
                pkgs.cargo-llvm-cov
                pkgs.just
              ]
              ++ valgrind;
            }
            // coverageTools
          );
        };
      }
    );
}
