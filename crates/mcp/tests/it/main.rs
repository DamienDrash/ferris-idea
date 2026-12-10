//! The integration tests of `ferris-idea-mcp` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod agent_bench;
mod agent_config;
mod agent_control;
mod agent_host;
mod agent_watch;
mod agent_worktrees;
mod ai_inbox;
mod ai_sessions;
mod change_sets;
mod check_gates;
mod claude_link;
mod cockpit;
mod containers_g;
mod context_for;
mod effects;
mod http;
mod http_scripts;
mod listen;
mod memory;
mod model_servers;
mod models;
mod open_files;
mod own_ssh_hosts;
mod planning;
mod protocol;
#[cfg(unix)]
mod remote_delve;
mod room_comment;
mod room_history;
mod room_runs;
mod sandbox;
mod scheduler;
mod session_history;
mod task_graph;
mod ticket_messages;
mod ticket_team;
mod tickets;
mod ui_driver;
mod vault;
mod welcome;
