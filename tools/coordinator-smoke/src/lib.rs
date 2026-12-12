#![allow(dead_code, unused_imports)]
// Compile the production pure state machine and its own tests, without the GUI.
include!(concat!(env!("OUT_DIR"), "/coordinator.rs"));
