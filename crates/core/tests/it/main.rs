//! The integration tests of `ferris-idea-core` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.
//!
//! `run_quit.rs` stays a program of its own: it ends every run of its process and checks that
//! none is left, which would end the runs of the other tests here.
//!
//! `trust.rs` stays a program of its own: it switches safe mode on for the whole process
//! (`trust::enforce`), and the other tests here run outside it.

mod agent_watch;
mod attachments;
mod baseline;
mod costs;
mod deptree;
mod export;
mod findings;
mod history;
mod history_deleted;
mod ideaproject;
mod java;
mod java_build;
mod jvm_resolve;
mod knowledge;
mod lean;
mod memory;
mod node;
mod permissions;
mod plan_boards;
mod planning;
mod project;
mod python;
mod python_index;
mod python_launch;
mod quit_deadline;
mod ranks;
mod recent;
mod roadmap;
mod ruby;
mod run;
mod run_context;
mod run_eof;
mod run_http;
mod run_stop;
mod run_tasks;
mod scheduler;
mod scrumban;
mod search;
mod session_history;
mod shell_env;
mod stages;
mod task_graph;
mod task_runs;
mod tasks_across;
mod test_runners;
mod testreport;
mod ticket_messages;
mod ticket_team;
mod tickets;
mod todo;
mod watch;
