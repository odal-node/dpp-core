# Example plugins

Each folder is a complete plugin that shows one thing and can be copied. No host runs them in
earnest. They are built, tested and run with the other plugins, so they keep working.

| Example | Shows |
|---|---|
| [`example-furniture`](example-furniture) | A first plugin: who it is, what it refuses, and a rule of your own |

The folder of an example starts with `example-`, and so does its crate. A new one goes into
`members` in [`plugins/Cargo.toml`](../Cargo.toml), and gets a test in
[`plugins/conformance/tests/example_plugins.rs`](../conformance/tests/example_plugins.rs).
