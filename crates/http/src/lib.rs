//! HTTP client for Ferris IDEA.
//!
//! Implements `SPEC-0046`: request files (`.http`) with variables, environment files (`SPEC-0102`), and sending
//! requests over HTTP/1.1 with TLS from the system library (`native-tls`); cookies between requests
//! in memory and the response handlers of request files (v7 behaviours 13 and 14).

mod body;
mod client;
mod coding;
mod cookies;
mod env;
mod file;
mod highlight;
mod session;

pub use body::{MAX_BODY_FILE, MAX_HANDLER_FILE, body_files, finish_body, handler_script};
pub use client::{
    DEFAULT_TIMEOUT, ExchangeLimits, Exchanged, HttpError, MAX_REDIRECTS, Response, SendOptions,
    Target, exchange_at, fetch_small_text, parse_url, resolve_url, send, send_once, send_streaming,
    send_with, send_with_cookies,
};
pub use coding::{
    Decoded, MAX_DECODE_RATIO, MAX_DECODED_BODY, RATIO_FLOOR, limit_text as decode_limit,
};
pub use cookies::{CookieInfo, CookieJar, MAX_COOKIE_BYTES, MAX_COOKIES, MAX_COOKIES_PER_DOMAIN};
pub use env::{
    ENV_FILE, EnvironmentChoice, Environments, PRIVATE_ENV_FILE, SHARED, load_environments,
    mask_for_log,
};
pub use file::{
    Handler, MAX_RANDOM_LENGTH, RawRequest, RequestFile, RequestSettings, ResolvedRequest, parse,
    request_line_words, resolve, substitute, with_default_scheme,
};
pub use highlight::{Highlight, highlight, overlay};
pub use session::HttpSession;
