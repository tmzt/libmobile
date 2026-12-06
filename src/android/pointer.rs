//! The mouse pointer's shape (`bridge/PointerIconPlugin.kt`): what a mouse
//! or a keyboard cover's touchpad shows over the app.
//!
//! * [`set_pointer_icon`]: Rust -> Kotlin, `View.setPointerIcon` on the
//!   activity's decor view, on the UI thread.

use super::jni_util::with_app_class;
use android_activity::AndroidApp;
use jni::{jni_sig, jni_str};

const POINTER_CLASS: &str = "dev.highbay.libmobile.bridge.PointerIconPlugin";

/// A system pointer shape (`PointerIcon.TYPE_*`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum PointerIcon {
    /// `TYPE_ARROW`.
    #[default]
    Arrow,
    /// `TYPE_HAND`: over something that can be clicked.
    Hand,
    /// `TYPE_TEXT`: over text that can be edited or selected.
    Text,
    /// `TYPE_HORIZONTAL_DOUBLE_ARROW`.
    ResizeHorizontal,
    /// `TYPE_VERTICAL_DOUBLE_ARROW`.
    ResizeVertical,
}

impl PointerIcon {
    /// Its `PointerIcon.TYPE_*` value.
    pub fn code(self) -> i32 {
        match self {
            Self::Arrow => 1000,
            Self::Hand => 1002,
            Self::Text => 1008,
            Self::ResizeHorizontal => 1014,
            Self::ResizeVertical => 1015,
        }
    }
}

/// Shows `icon` while a mouse or touchpad pointer is over the app. Any
/// thread; applied on the UI thread. Failures are logged; there is no
/// result.
pub fn set_pointer_icon(app: &AndroidApp, icon: PointerIcon) {
    let result = with_app_class(app, POINTER_CLASS, |env, activity, class| {
        env.call_static_method(
            class,
            jni_str!("setPointerIcon"),
            jni_sig!("(Landroid/app/Activity;I)V"),
            &[activity.into(), icon.code().into()],
        )?;
        Ok(())
    });
    if let Err(err) = result {
        log::error!("libmobile: setting the pointer icon failed: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::PointerIcon;

    /// The values of Android's `PointerIcon.TYPE_*` constants.
    #[test]
    fn codes_are_androids() {
        assert_eq!(PointerIcon::default().code(), 1000);
        assert_eq!(PointerIcon::Hand.code(), 1002);
        assert_eq!(PointerIcon::Text.code(), 1008);
        assert_eq!(PointerIcon::ResizeHorizontal.code(), 1014);
        assert_eq!(PointerIcon::ResizeVertical.code(), 1015);
    }
}
