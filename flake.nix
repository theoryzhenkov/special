{
  description = "SPECial specification standard and CLI";

  inputs = {
    theor-project = {
      url = "github:theoryzhenkov/repo.nix_project";
      # It puts this CLI in every dev shell. Here that is the checkout itself.
      inputs.special.follows = "";
    };
    # Declared so that a flake using this one can override it.
    nixpkgs.follows = "theor-project/nixpkgs";
  };

  outputs =
    { self, theor-project, ... }:
    theor-project.lib.mkProject {
      inherit self;
      families = [
        "rust"
        "python"
      ];

      perSystem =
        { pkgs, ... }:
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
          app = {
            type = "app";
            program = pkgs.lib.getExe special;
          };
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
          packages = {
            inherit special;
            default = special;
          };
          apps = {
            special = app;
            default = app;
          };
          checks = {
            inherit special;
            spec-check = pkgs.runCommand "special-spec-check" { } ''
              cd ${repoSrc}
              ${pkgs.lib.getExe special} check --no-coverage --strict
              ${pkgs.lib.getExe special} check docs/L1-tooling docs/files/L3-files-hashing
              touch $out
            '';
          };
        };

      flake.overlays.default = final: _prev: {
        special = self.packages.${final.stdenv.hostPlatform.system}.special;
      };
    };
}
