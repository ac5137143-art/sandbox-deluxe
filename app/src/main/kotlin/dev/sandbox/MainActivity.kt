package dev.sandbox

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/**
 * MainActivity: Compose UI хост.
 *
 * Горячий путь — в Rust (engine-core).
 * Kotlin только: UI панели, выбор материала, вызов JNI.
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
        // Игровое поле
        AndroidView(
            factory = { context ->
                EngineView(context).apply {
                    currentMaterial = selectedMaterial
                }
            },
            modifier = Modifier.weight(1f)
        )

        // Панель материалов
        MaterialPalette(
            selected = selectedMaterial,
            onSelect = { selectedMaterial = it }
        )
    }
}

@Composable
fun MaterialPalette(selected: Byte, onSelect: (Byte) -> Unit) {
    val materials = listOf(
        Triple(1.toByte(), "Песок", MaterialTheme.colorScheme.tertiary),
        Triple(2.toByte(), "Вода", MaterialTheme.colorScheme.primary),
        Triple(3.toByte(), "Лава", MaterialTheme.colorScheme.error),
        Triple(4.toByte(), "Огонь", MaterialTheme.colorScheme.error),
        Triple(7.toByte(), "Кислота", MaterialTheme.colorScheme.tertiary),
        Triple(8.toByte(), "Металл", MaterialTheme.colorScheme.surfaceVariant),
        Triple(9.toByte(), "Камень", MaterialTheme.colorScheme.surfaceVariant),
        Triple(10.toByte(), "Дерево", MaterialTheme.colorScheme.tertiary),
        Triple(11.toByte(), "Лёд", MaterialTheme.colorScheme.primary),
        Triple(12.toByte(), "Масло", MaterialTheme.colorScheme.surfaceVariant),
        Triple(13.toByte(), "Стена", MaterialTheme.colorScheme.surface),
        Triple(0.toByte(), "Ластик", MaterialTheme.colorScheme.surface),
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(8.dp)
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        materials.forEach { (mat, name, color) ->
            FilterChip(
                selected = selected == mat,
                onClick = { onSelect(mat) },
                label = { Text(name, style = MaterialTheme.typography.labelSmall) },
                colors = FilterChipDefaults.filterChipColors(
                    selectedContainerColor = color
                )
            )
        }
    }
}
