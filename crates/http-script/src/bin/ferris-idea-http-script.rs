//! The script process of this crate's tests (`SPEC-0046` v7 behaviour 13); the product starts the
//! same code as `ferris-idea http-script`.

fn main() -> std::process::ExitCode {
    ferris_idea_http_script::child_main()
}
