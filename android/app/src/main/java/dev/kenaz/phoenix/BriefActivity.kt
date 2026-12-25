package dev.kenaz.phoenix

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity

// Preserves existing launcher/notification deep-links by opening the unified Cockpit briefing view.
class BriefActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        startActivity(
            Intent(this, MainActivity::class.java)
                .putExtra("phoenix_tab", "briefing")
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        )
        finish()
    }
}
