{
  rustPlatform,
  aws-lc,
  pkg-config,
}:
rustPlatform.buildRustPackage {
  pname = "athena";
  # This should be safe from IFD because we are pointing to a file in
  # this repository instead of a derivation
  version = (fromTOML (builtins.readFile ./../Cargo.toml)).package.version;

  src = ./..;

  nativeBuildInputs = [ pkg-config ];

  buildInputs = [ aws-lc ];

  cargoLock.lockFile = ./../Cargo.lock;
}
