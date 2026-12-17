{
  description = "SPECial specification standard and CLI";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          special = pkgs.rustPlatform.buildRustPackage {
            pname = "special";
            version = "0.2.0";
            src = pkgs.lib.cleanSource ./cli;
            cargoLock.lockFile = ./cli/Cargo.lock;
            nativeCheckInputs = [ pkgs.git ];
            meta = {
              description = "CLI for the SPECial 0.2 specification standard";
              homepage = "https://theoryzhenkov.github.io/SPECial/";
              license = pkgs.lib.licenses.mit;
              mainProgram = "special";
            };
          };
        in
        {
          inherit special;
          default = special;
        }
      );

      apps = forAllSystems (
        pkgs:
        let
          pkg = self.packages.${pkgs.stdenv.hostPlatform.system}.special;
          app = {
            type = "app";
            program = pkgs.lib.getExe pkg;
          };
        in
        {
          special = app;
          default = app;
        }
      );

      overlays.default = final: _prev: {
        special = self.packages.${final.stdenv.hostPlatform.system}.special;
      };

      checks = forAllSystems (
        pkgs:
        let
          special = self.packages.${pkgs.stdenv.hostPlatform.system}.special;
          repoSrc = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./special.conf.toml
              ./docs
              ./cli/tests
            ];
          };
        in
        {
          inherit special;
          spec-check = pkgs.runCommand "special-spec-check" { } ''
            cd ${repoSrc}
            ${pkgs.lib.getExe special} check --no-coverage --strict
            ${pkgs.lib.getExe special} check docs/L1-tooling docs/files/L3-files-hashing
            touch $out
          '';
        }
      );

      devShells = forAllSystems (
        pkgs:
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              clippy
              git
              rustc
              rustfmt
              uv
            ];
          };
        }
      );
    };
}
