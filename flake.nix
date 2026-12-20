{
  description = "judith — chess move generation, notation and PGN reading, MIT-licensed";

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
        llvmBin = "${llvmTools}/lib/rustlib/${pkgs.stdenv.hostPlatform.rust.rustcTarget}/bin";
      in
      lib.mkRustProject {
        name = "judith";
        src = ./.;
        pname = "judith";
        version = "0.0.0";

        # The audit's measuring tools (`just audit`, docs/audit.md):
        # cargo-llvm-cov for coverage, reading profiles with `llvmTools`;
        # just for the recipes; ast-grep for structural search
        # (.claude/rules/code-search.md). cargo-deny and cargo-audit come
        # with rust-projects' cargo tools.
        extra = [
          pkgs.cargo-llvm-cov
          pkgs.just
          pkgs.ast-grep
        ];
        env = {
          LLVM_COV = "${llvmBin}/llvm-cov";
          LLVM_PROFDATA = "${llvmBin}/llvm-profdata";
        };
        # The commit-time gates of .githooks/pre-commit.
        hook = ''
          git config core.hooksPath .githooks
        '';
      }
    );
}
