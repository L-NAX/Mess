{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    pkg-config wrapGAppsHook4
    cargo rustc cargo-tauri nodejs
    gcc rustfmt clippy rust-analyzer
    glib-networking
  ];
  buildInputs = with pkgs; [
    librsvg webkitgtk_4_1 gtk3 openssl
  ];
  RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
  shellHook = ''
    export XDG_DATA_DIRS="$GSETTINGS_SCHEMAS_PATH"
    export GIO_EXTRA_MODULES="${pkgs.glib-networking}/lib/gio/modules"
  '';
}
