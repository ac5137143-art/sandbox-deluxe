package dev.sandbox

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/**
 * MainActivity: Compose UI хост.
 * Горячий путь — в Rust (engine-core). Kotlin только рисует панель.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                SandboxScreen()
            }
        }
    }
}

@Composable
fun SandboxScreen() {
    var selectedMaterial by remember { mutableStateOf(1.toByte()) } // Sand

    Column(modifier = Modifier.fillMaxSize()) {
        AndroidView(
            factory = { context -> EngineView(context) },
            update = { view -> view.currentMaterial = selectedMaterial },
            modifier = Modifier.weight(1f)
        )

        MaterialPalette(
            selected = selectedMaterial,
            onSelect = { selectedMaterial = it }
        )
    }
}

private data class MaterialEntry(val id: Byte, val name: String)

private val MATERIALS = listOf(
    MaterialEntry(1, "Песок"),
    MaterialEntry(2, "Вода"),
    MaterialEntry(3, "Лава"),
    MaterialEntry(4, "Огонь"),
    MaterialEntry(7, "Кислота"),
    MaterialEntry(8, "Металл"),
    MaterialEntry(9, "Камень"),
    MaterialEntry(10, "Дерево"),
    MaterialEntry(11, "Лёд"),
    MaterialEntry(12, "Масло"),
    MaterialEntry(13, "Стена"),
    MaterialEntry(0, "Ластик"),
)

@Composable
fun MaterialPalette(selected: Byte, onSelect: (Byte) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(8.dp)
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        MATERIALS.forEach { entry ->
            FilterChip(
                selected = selected == entry.id,
                onClick = { onSelect(entry.id) },
                label = {
                    Text(
                        text = entry.name,
                        style = MaterialTheme.typography.labelSmall
                    )
                },
                colors = FilterChipDefaults.filterChipColors(
                    selectedContainerColor = MaterialTheme.colorScheme.secondaryContainer
                )
            )
        }
    }
}
