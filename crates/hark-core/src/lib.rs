//! Pure dictation logic for Hark: voice-activity chunking, vocabulary replacement, cleanup
//! prompting and guards, transcript segments and the dictation session state machine.
//!
//! Nothing here touches audio devices, files, clocks or the network, so every module is
//! unit-testable in isolation.

pub mod cleanup;
pub mod fillers;
pub mod locality;
pub mod segment;
pub mod session;
pub mod shortcut;
pub mod vad;
pub mod vocab;

pub use locality::Locality;
pub use segment::Segment;
