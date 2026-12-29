package dev.kenaz.phoenix

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.format.DateTimeFormatter

@Composable
internal fun DailyReview(agenda: Agenda, today: LocalDate, busy: Boolean, commit: Commit) {
    val context = LocalContext.current
    val starters = remember {
        context.assets.open("foundations.tsv").bufferedReader().useLines { foundations(it) }
    }
    val round = remember(agenda, today) { agenda.round(today, starters) }
    val card = round.next
    var revealed by remember(card, today) { mutableStateOf(false) }
    val p = PhoenixPalette
    Column(Modifier.fillMaxWidth().background(p.CardGlass, p.CardShape)
        .border(1.dp, p.LineStrong, p.CardShape).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("Daily review", color = p.Sky, fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f))
            Text("${round.completed.coerceAtMost(3)} / 3", color = p.TextSecondary)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            repeat(3) { index ->
                Spacer(Modifier.weight(1f).height(4.dp).background(
                    if (index < round.completed) p.Sky else p.Line, p.PillShape))
            }
        }
        if (card == null) {
            Text("Review complete", color = p.TextPrimary, fontSize = 21.sp)
            val date = round.earliest?.format(DateTimeFormatter.ofPattern("EEE, d MMM"))
            Text("Next round · $date", color = p.TextSecondary)
        } else {
            val fromClass = card.id.length == 32
            val source = if (fromClass) "Class topic" else "Warm-up"
            Text("$source  ·  ${card.course}", color = p.AmberCream, fontSize = 13.sp)
            Text(card.question, color = p.TextPrimary, fontSize = 20.sp, lineHeight = 26.sp)
            if (!revealed) {
                Text(if (fromClass) "Explain this in your own words and give an example."
                     else "Try it from memory first.", color = p.TextSecondary)
                Button(onClick = { revealed = true }, modifier = Modifier.fillMaxWidth()) {
                    Text(if (fromClass) "Check myself" else "Show answer")
                }
            } else {
                Text(card.answer, color = p.SkyIce, fontSize = 16.sp, lineHeight = 23.sp)
                fun rate(recalled: Boolean) {
                    commit("") { old ->
                        if (old.agenda.round(today, starters).next != card) old
                        else old.copy(agenda = old.agenda.rate(card.id, today, recalled))
                    }
                }
                val days = agenda.intervalAfter(card.id)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton({ rate(false) }, Modifier.weight(1f), enabled = !busy,
                        contentPadding = PaddingValues(8.dp)) { Text("Tomorrow") }
                    Button({ rate(true) }, Modifier.weight(1f), enabled = !busy,
                        contentPadding = PaddingValues(8.dp)) { Text("Got it · ${days}d") }
                }
            }
        }
        var adding by remember { mutableStateOf(false) }
        TextButton(onClick = { adding = true }, enabled = !busy) { Text("+ Add a class topic") }
        if (adding) TopicDialog(today, busy, commit) { adding = false }
    }
}

@Composable
private fun TopicDialog(today: LocalDate, busy: Boolean, commit: Commit, close: () -> Unit) {
    var title by remember { mutableStateOf("") }
    var course by remember { mutableStateOf<Course?>(null) }
    var choosing by remember { mutableStateOf(false) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text("What did you cover?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Box {
                    OutlinedButton(onClick = { choosing = true }) {
                        Text(course?.name ?: "Choose subject")
                    }
                    DropdownMenu(expanded = choosing, onDismissRequest = { choosing = false }) {
                        semester.forEach { item ->
                            DropdownMenuItem(text = { Text(item.name) }, onClick = {
                                course = item
                                choosing = false
                            })
                        }
                    }
                }
                OutlinedTextField(value = title, singleLine = true, onValueChange = {
                    if (it.length <= 80 && it.none(Char::isISOControl)) title = it
                }, label = { Text("Topic or question") })
                Text("Saves a confirmed topic for today. It takes priority in your next available review.")
            }
        },
        confirmButton = {
            TextButton(enabled = !busy && title.isNotBlank() && course != null, onClick = {
                val row = Entry(title.trim(), today.toString(), java.time.LocalTime.now().format(hm),
                    kind = "confirmed", subject = checkNotNull(course).code, done = true)
                commit("Topic saved") { old -> old.copy(agenda = old.agenda.schedule(row, 1)) }
                close()
            }) { Text("Save topic") }
        },
        dismissButton = { TextButton(onClick = close) { Text("Cancel") } }
    )
}
