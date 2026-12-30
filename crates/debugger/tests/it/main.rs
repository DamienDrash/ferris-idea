//! The integration tests of `ferris-idea-debugger` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

#[cfg(unix)]
#[path = "../planted/mod.rs"]
mod planted;

mod attach;
mod breakpoint_binding;
mod breakpoint_rules;
mod client_conditions;
mod condition_errors;
mod delve;
mod java_output_after_exit;
mod java_special;
mod jsdebug;
mod jvm_values;
mod kotlin;
mod kotlin_class_sources;
mod lifetime;
mod lldb;
mod method_exit;
mod native_memory;
#[cfg(unix)]
mod programs;
mod python_more;
mod python_step_return;
