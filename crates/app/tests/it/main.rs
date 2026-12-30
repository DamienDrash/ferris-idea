//! The integration tests of `ferris-idea` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod call_cli;
mod capabilities_cli;
#[cfg(target_os = "macos")]
mod claude_agent_asks;
mod cli_terminal;
mod cli_terminal_commands;
mod cli_verbs;
mod f083_handtests;
mod f084_handtests;
mod help_cli;
mod helper_processes;
mod hosted_server;
#[cfg(unix)]
mod leaving;
mod no_display;
mod open_file;
mod remote_backend;
mod remote_project;
#[cfg(target_os = "macos")]
mod sandboxed_start;
mod settings_by_agent;
mod shell_env;
mod start_link;
mod theme_reach;
mod ui_driver_background;
mod version_cli;
