//! SPEC-0100 v4 AK-18: a port a process listens on counts as the agent listening. Its own test
//! binary: a process that another test of the same binary starts holds a copy of the listener from
//! its fork to its exec, so the port could still be taken after this test closed the listener.

use std::net::{TcpListener, TcpStream};

use ferris_idea_core::buildtasks::port_listening;

#[test]
fn a_taken_port_is_listening() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    // As with a debugger attached to the agent. The accepted connection keeps the local port in
    // use, so no other process that asks for a free IPv4 port gets it, and the connection itself
    // does not count as listening.
    let _debugger = TcpStream::connect(addr).expect("connect");
    let _agent = listener.accept().expect("accept");
    assert!(port_listening(addr.port()));
    drop(listener);
    assert!(!port_listening(addr.port()));
}
