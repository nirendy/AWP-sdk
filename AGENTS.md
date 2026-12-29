# AWP-sdk

Read the Project home at `work/projects/awp-sdk/workflows/main.md` for the language contract and engineering decisions.

Keep this repository code-only. Keep personal data and domain-specific user records outside the SDK. Use synthetic examples.

Run these checks before review.

```sh
.githooks/pre-commit
PATH="$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$PATH" cargo fmt --all -- --check
PATH="$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$PATH" cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
PATH="$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$PATH" cargo test --locked --workspace
```
