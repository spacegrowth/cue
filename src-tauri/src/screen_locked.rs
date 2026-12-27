//! Whether this Mac's screen is locked (#2007), so a message in your Inbox that waits on you unlocking it goes by
//! itself (hub/inbox_screen.rs). Asked of macOS's own record of your login.

/// Whether the screen is locked now; None when it can't be told (no login on the screen, not a Mac).
pub(crate) fn now() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2_foundation::NSString;
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGSessionCopyCurrentDictionary() -> *mut AnyObject;
        }
        // SAFETY: "Copy": the dictionary is this caller's to release, and a CFDictionary is an NSDictionary; null when
        // no login has a screen.
        let of: Retained<AnyObject> = unsafe { Retained::from_raw(CGSessionCopyCurrentDictionary()) }?;
        let key = NSString::from_str("CGSSessionScreenIsLocked");
        // The key is there only while it's locked.
        // SAFETY: objectForKey: with a string key gives an object the dictionary holds, or nil; a kept value here is a
        // CFBoolean or CFNumber, both NSNumbers.
        unsafe {
            let v: Option<Retained<AnyObject>> = objc2::msg_send![&*of, objectForKey: &*key];
            Some(v.is_some_and(|v| objc2::msg_send![&*v, boolValue]))
        }
    }
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn asking_never_fails() {
        // Whatever the answer on the machine running this: it comes back.
        let _ = super::now();
    }
}
