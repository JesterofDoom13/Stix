# callPackage this. The source is just Cargo.toml, Cargo.lock and src/.
{
  lib,
  rustPlatform,
  pkg-config,
  openssl,
  makeWrapper,
  mpv,
  yt-dlp,
  deno,
  wl-clipboard,
}:

rustPlatform.buildRustPackage {
  pname = "lyre";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
    ];
  };
  cargoLock.lockFile = ./Cargo.lock;

  # TLS is OpenSSL (ytmapi-rs' native-tls feature), which nixpkgs builds
  # without any special handling.
  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = [ openssl ];

  # mpv plays and yt-dlp resolves YouTube. Recent yt-dlp wants a JavaScript
  # runtime for YouTube, and deno is the one it picks up on its own.
  # wl-clipboard is for `yy`.
  postInstall = ''
    wrapProgram $out/bin/lyre \
      --prefix PATH : ${
        lib.makeBinPath [
          mpv
          yt-dlp
          deno
          wl-clipboard
        ]
      }
  '';

  meta = {
    description = "YouTube Music in the terminal: vim keys, colours that follow a file";
    mainProgram = "lyre";
    platforms = lib.platforms.linux;
  };
}
