# Contributing

## Project language

Code, comments, documentation and commit messages are **English**. Game texts are
always written in **German and English** (see [Languages](languages.md)). Every
module and every public item is documented.

The repository's `CLAUDE.md` holds the working rules for AI assistants, and
`PLAN.md` the next steps.

## Commands

```sh
cargo test -p lang -p sim -p mission -p cli -p bord -p sound   # no Bevy build, about a minute
cargo test -p game                                    # input, menu, terminal tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt
cargo run --release -p game             # the story
cargo run --release -p game -- free     # the free flight
```

The `bord` tests compile real player code and need
`rustup target add wasm32-unknown-unknown`. The model tests in `mission` need the
Git LFS files. In `lang`, `sound`, `sim`, `mission` and `bord` the lint `missing_docs` is
on, so `clippy` with `-D warnings` fails on an undocumented public item.

Test builds are optimised (`opt-level = 2`) because long orbits are integrated.

## Rules

- New logic goes into `sim`, `mission`, `bord` or `sound`, where it can be tested without
  Bevy. `game` only reads input and draws.
- Compute in `f64`; convert to `f32` only for finished values.
- **Never loosen a test limit to make a test pass.** Find the cause.
- Check physics and numerics independently after a review.
- Small, topic-wise commits.
- Keep this book up to date together with the change.
- Do not share one `target` directory between several working copies.

## Documentation

```sh
cargo install mdbook        # once
mdbook serve docs --open    # live preview
mdbook build docs           # HTML in docs/book (not committed)
cargo doc --no-deps         # API documentation from the source
```

Every push that changes the book publishes it on GitHub Pages
(`.github/workflows/docs.yml`): <https://feesmrt.github.io/flipburn/>.

The book is plain Markdown and also reads well on GitHub. This book was written
with mdBook 0.5.4.
