// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;

pub enum Action {
    None,
    Changed,
    Run(String),
}

/// Answers the computer, and returns when to look again (ms). While `busy`, requests are refused
/// at once, so that none runs later than the tool that sent it.
pub fn poll(_busy: bool) -> (Action, u64) {
    // Script transfers are handled by the kernel's vendor USB command (SEND_SCRIPT). Keeping the
    // app-side poll as a cheap no-op avoids a second, competing serial protocol and lets the app
    // refresh its list when it is relaunched after a transfer.
    (Action::None, 250)
}
