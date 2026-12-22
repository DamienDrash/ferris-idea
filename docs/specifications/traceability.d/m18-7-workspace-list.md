| SPEC-0386/AK-20 (rules: checks before a start) | `crates/operations/src/start_checks.rs` (`Checks::verdict`, `Refusal`) | `start_checks::tests::every_unknown_or_failed_check_refuses_in_order` |
| SPEC-0386/AK-24 (rules: requests that start) | `crates/operations/src/start_checks.rs` (`starts`) | `start_checks::tests::only_requests_that_run_something_start_a_workspace` |
| SPEC-0386/AK-28 (rules: running.json) | `crates/operations/src/running.rs` (`load`, `save`) | `running::tests::the_list_is_replaced_in_one_step_and_owner_only`, `running::tests::a_damaged_list_is_never_an_empty_one` |
