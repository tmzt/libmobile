package dev.highbay.libmobile.bridge

import android.app.Activity
import android.view.PointerIcon

/**
 * The mouse pointer's shape over the app (`android::pointer` in Rust), for a
 * mouse or a keyboard cover's touchpad. Static: it keeps nothing, and there
 * is no lifecycle to follow.
 */
object PointerIconPlugin {
    /**
     * Called from Rust via JNI: static, `(Landroid/app/Activity;I)V`. `type`
     * is a `PointerIcon.TYPE_*` constant. Set on the decor view: the native
     * content view under the pointer has no icon of its own, so the decor
     * view's is the one Android resolves.
     */
    @JvmStatic
    fun setPointerIcon(activity: Activity, type: Int) {
        activity.runOnUiThread {
            activity.window?.decorView?.pointerIcon = PointerIcon.getSystemIcon(activity, type)
        }
    }
}
