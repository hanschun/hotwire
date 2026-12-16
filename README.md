# Hotwire

An original top-down open-city driving sandbox on the Exact game engine ([expo/exact](https://github.com/expo/exact)). Desktop (wasd/arrows, E, Space) and phone (touch stick and tap zones).

## Set up the engine

Hotwire builds against an Exact checkout through an untracked `engine` link. The commit is pinned in `Cargo.toml` under `[package.metadata.exact-game]`.

```sh
git clone git@github.com:expo/exact.git ~/Source/exact-engine
git -C ~/Source/exact-engine checkout "$(grep -o '[0-9a-f]\{40\}' Cargo.toml | head -1)"
./game engine --at ~/Source/exact-engine
./game test && ./game prove
cargo run          # desktop window
```

Move the pin with `./game engine <commit>`. See `AGENTS.md` for commands.
