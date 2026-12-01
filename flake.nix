{
  description = "VS Code, rebuilt in Rust. No AI. No Account.";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      version = "1.148.0-insider";
      releases = {
        aarch64-linux = {
          arch = "arm64";
          hash = "sha256:8bdbed53d4f51e3b5d5c77f02dd1425a2ba6ea965cc0eb96ad20893507a0981b";
        };
        x86_64-linux = {
          arch = "x64";
          hash = "sha256:c1787fb34bd8caedbef3b175df33bf610ec0781bd9a03075892222cb1eeaed60";
        };
      };
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs (builtins.attrNames releases) (
          system: f nixpkgs.legacyPackages.${system} releases.${system}
        );
    in
    {
      packages = forAllSystems (
        pkgs: release: {
          default = pkgs.stdenv.mkDerivation {
            pname = "vsrustium";
            inherit version;

            src = pkgs.fetchurl {
              url = "https://github.com/rokartur/vsrustium/releases/download/v${version}/VSRustium-${version}-linux-${release.arch}.tar.gz";
              inherit (release) hash;
            };

            nativeBuildInputs = [
              pkgs.autoPatchelfHook
              pkgs.jq
              pkgs.wrapGAppsHook3
            ];

            buildInputs = [
              pkgs.cairo
              pkgs.glib
              pkgs.glib-networking
              pkgs.gtk3
              pkgs.libx11
              pkgs.libxcb
              pkgs.libxkbcommon
              pkgs.openssl
              pkgs.sqlite
              pkgs.stdenv.cc.cc.lib
              pkgs.webkitgtk_4_1
            ];

            runtimeDependencies = [
              pkgs.vulkan-loader
              pkgs.wayland
            ];

            dontStrip = true;
            dontWrapGApps = true;

            postPatch = ''
              jq 'del(.updateUrl)' resources/app/product.json > product.json.new
              mv product.json.new resources/app/product.json
            '';

            installPhase = ''
              runHook preInstall
              mkdir --parents $out/bin $out/lib
              cp --recursive . $out/lib/vsrustium
              ln --symbolic $out/lib/vsrustium/bin/vsrustium $out/bin/vsrustium
              install -D --mode=644 com.rokartur.vsrustium.desktop --target-directory=$out/share/applications
              install -D --mode=644 vsrustium.png --target-directory=$out/share/icons/hicolor/512x512/apps
              runHook postInstall
            '';

            postFixup = ''
              wrapGApp $out/lib/vsrustium/vsrustium --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.curl ]}
            '';

            meta = {
              description = "VS Code, rebuilt in Rust";
              homepage = "https://github.com/rokartur/vsrustium";
              license = pkgs.lib.licenses.mit;
              mainProgram = "vsrustium";
              platforms = builtins.attrNames releases;
              sourceProvenance = [ pkgs.lib.sourceTypes.binaryNativeCode ];
            };
          };
        }
      );
    };
}
