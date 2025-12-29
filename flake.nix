{
  description = "wwhisper - Wayland friendly AI speech-to-text";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            rustc
            cargo
            rust-analyzer
            clippy
            rustfmt

            whisper-cpp
            dotool
            
            # Systray dependencies
            pkg-config
            dbus
          ];

          shellHook = ''
            echo "wwhisper dev environment loaded"
            echo "whisper-stream: $(which whisper-stream)"
          '';
        };
      }
    );
}