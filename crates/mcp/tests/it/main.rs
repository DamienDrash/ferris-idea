//! The integration tests of `ferris-idea-mcp` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod agent_adapters;
mod agent_bench;
mod agent_compare;
mod agent_config;
mod agent_control;
mod agent_host;
mod agent_register;
mod agent_rights;
mod agent_session_env;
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
mod devcontainer;
#[cfg(unix)]
mod device_rights;
mod device_window;
mod effects;
mod emergency_stop;
mod git_undo;
mod http;
mod http_scripts;
mod hybrid_mode;
mod identity;
mod knowledge;
mod listen;
mod memory;
mod merge_queue;
mod model_servers;
mod models;
mod open_files;
mod own_ssh_hosts;
mod planning;
mod preview;
mod projects_overview;
mod protocol;
#[cfg(unix)]
mod remote_debug_start;
mod remote_delve;
mod room_comment;
mod room_history;
mod room_runs;
#[cfg(unix)]
mod safe_mode_debug;
mod safe_mode_git;
mod safe_mode_programs;
// Its stand-ins for the servers are shell scripts, which Windows never starts as programs.
#[cfg(unix)]
mod safe_mode_servers;
mod sandbox;
mod scheduler;
mod session_history;
mod skills;
mod store_change;
mod task_graph;
mod task_runs;
mod ticket_messages;
mod ticket_team;
mod tickets;
mod trackers;
mod trackers_gitlab;
mod trackers_jira;
mod trackers_linear;
mod ui_driver;
mod vault;
mod welcome;
mod window_vault;
mod workspace_net;
