package dev.ferrisidea.mobile

import android.content.pm.ApplicationInfo
import android.os.Bundle
import android.view.KeyEvent
import android.view.KeyboardShortcutGroup
import android.view.KeyboardShortcutInfo
import android.view.Menu
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.LaunchedEffect
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch

/** The Ferris IDEA Android app (ADR-0029, SPEC-0326). */
class MainActivity : ComponentActivity() {
    private val model: AppModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        // The system bars' icons follow the theme, their background is the app's.
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        // A release build keeps project files out of screenshots and the recent-apps preview.
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE == 0) {
            window.setFlags(
                WindowManager.LayoutParams.FLAG_SECURE,
                WindowManager.LayoutParams.FLAG_SECURE,
            )
        }
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    if (!model.back()) finish()
                }
            },
        )
        val selfTest = SelfTest.request(intent)
        setContent {
            FerrisTheme { App(model) }
            LaunchedEffect(Unit) {
                model.refreshHosts()
                if (selfTest != null) SelfTest.run(model, selfTest, this@MainActivity)
            }
        }
    }

    /** The system's list of shortcuts (Meta+/) says how Tab and Escape work in the code. */
    override fun onProvideKeyboardShortcuts(data: MutableList<KeyboardShortcutGroup>, menu: Menu?, deviceId: Int) {
        super.onProvideKeyboardShortcuts(data, menu, deviceId)
        data +=
            KeyboardShortcutGroup(
                "In the code",
                listOf(
                    KeyboardShortcutInfo("Indent", KeyEvent.KEYCODE_TAB, 0),
                    KeyboardShortcutInfo("Unindent", KeyEvent.KEYCODE_TAB, KeyEvent.META_SHIFT_ON),
                    KeyboardShortcutInfo("Leave the code; Tab then goes on", KeyEvent.KEYCODE_ESCAPE, 0),
                ),
            )
    }

    /** Off the screen the app may be suspended: the host gets what was typed before that. */
    override fun onStop() {
        super.onStop()
        for (send in model.handOver.values) model.viewModelScope.launch { send() }
    }

    /** Back in the foreground: resume where the app left off (SPEC-0326 v4 behaviour 26). */
    override fun onStart() {
        super.onStart()
        lifecycleScope.launch { model.reconnect() }
    }
}
