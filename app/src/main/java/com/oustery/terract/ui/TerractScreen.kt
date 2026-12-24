package com.oustery.terract.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.oustery.terract.bridge.NativeBridge
import com.oustery.terract.data.ServerConfig
import com.oustery.terract.service.TerractService
import com.oustery.terract.util.NetworkUtil
import kotlinx.coroutines.delay

/**
 * Main (and only) screen of the app: server status, connection info,
 * ports, start/stop control and a live view of the device clipboard.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TerractScreen() {
    val context = LocalContext.current
    val config = remember { ServerConfig(context) }

    var running by remember { mutableStateOf(runCatching { NativeBridge.nativeIsRunning() }.getOrDefault(false)) }
    var httpPortText by remember { mutableStateOf(config.httpPort.toString()) }
    var ftpPortText by remember { mutableStateOf(config.ftpPort.toString()) }
    var token by remember { mutableStateOf(config.token) }
    var url by remember { mutableStateOf(config.httpUrl()) }
    var ip by remember { mutableStateOf(NetworkUtil.primaryIpv4().orEmpty()) }
    var clipboard by remember { mutableStateOf("") }
    var portError by remember { mutableStateOf<String?>(null) }
    var tokenVisible by remember { mutableStateOf(false) }
    var toast by remember { mutableStateOf<String?>(null) }

    // Poll the Rust core and the network a couple of times per second so the
    // UI reacts to starts/stops (including the "stop" coming from the web UI).
    LaunchedEffect(Unit) {
        while (true) {
            val nativeRunning = runCatching { NativeBridge.nativeIsRunning() }.getOrDefault(false)
            running = nativeRunning || TerractService.isRunning
            val cfg = ServerConfig(context)
            ip = NetworkUtil.primaryIpv4().orEmpty()
            url = "http://${ip.ifEmpty { "127.0.0.1" }}:${cfg.httpPort}"
            token = cfg.token
            if (running) {
                clipboard = readClipboard(context)
            } else {
                // Show a failed start (e.g. port busy) instead of leaving the
                // user with a silent "stopped" state.
                val startError = TerractService.lastStartError
                if (startError.isNotEmpty()) {
                    TerractService.lastStartError = ""
                    toast = "Start failed: $startError"
                }
            }
            delay(2500)
        }
    }

    fun showToast(message: String) {
        toast = message
    }

    fun startServers() {
        val http = httpPortText.toIntOrNull()
        val ftp = ftpPortText.toIntOrNull()
        if (http == null || ftp == null || http !in 1024..65535 || ftp !in 1024..65535) {
            portError = "Ports must be numbers between 1024 and 65535"
            return
        }
        if (http == ftp) {
            portError = "HTTP and FTP ports must be different"
            return
        }
        portError = null
        config.httpPort = http
        config.ftpPort = ftp
        context.startForegroundService(Intent(context, TerractService::class.java))
    }

    fun stopServers() {
        context.startService(
            Intent(context, TerractService::class.java).setAction(TerractService.ACTION_STOP)
        )
    }

    fun copyToClipboard(label: String, value: String) {
        if (value.isEmpty()) return
        val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        manager.setPrimaryClip(ClipData.newPlainText(label, value))
        showToast("Copied $label")
    }

    Box(Modifier.fillMaxSize()) {
        Scaffold(
            topBar = {
                TopAppBar(
                    title = { Text("Terract") },
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent)
                )
            }
        ) { padding ->
            Column(
                modifier = Modifier
                    .padding(padding)
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Spacer(Modifier.height(4.dp))

                StatusCard(running)

                ConnectionCard(
                    url = url,
                    ip = ip,
                    token = token,
                    tokenVisible = tokenVisible,
                    running = running,
                    onToggleToken = { tokenVisible = !tokenVisible },
                    onCopyUrl = { copyToClipboard("URL", url) },
                    onCopyToken = { copyToClipboard("token", token) }
                )

                PortsCard(
                    http = httpPortText,
                    ftp = ftpPortText,
                    error = portError,
                    running = running,
                    onHttpChange = { httpPortText = it.filter { c -> c.isDigit() }.take(5) },
                    onFtpChange = { ftpPortText = it.filter { c -> c.isDigit() }.take(5) }
                )

                if (running) {
                    Button(
                        onClick = { stopServers() },
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 54.dp),
                        shape = MaterialTheme.shapes.large,
                        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error)
                    ) {
                        Text("Stop servers")
                    }
                } else {
                    Button(
                        onClick = { startServers() },
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 54.dp),
                        shape = MaterialTheme.shapes.large
                    ) {
                        Text("Start servers")
                    }
                }

                ClipboardCard(
                    clipboard = clipboard,
                    enabled = running,
                    onRefresh = { clipboard = readClipboard(context) }
                )

                HelpCard(ftpPort = ftpPortText.ifEmpty { "2121" })

                Spacer(Modifier.height(28.dp))
            }
        }

        val message = toast
        if (message != null) {
            LaunchedEffect(message) {
                delay(2200)
                toast = null
            }
            Box(
                Modifier
                    .fillMaxSize()
                    .padding(bottom = 32.dp),
                contentAlignment = Alignment.BottomCenter
            ) {
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = MaterialTheme.colorScheme.surfaceVariant,
                    contentColor = MaterialTheme.colorScheme.onSurfaceVariant
                ) {
                    Text(
                        message,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                        style = MaterialTheme.typography.bodyMedium
                    )
                }
            }
        }
    }
}

@Composable
private fun StatusCard(running: Boolean) {
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant)
    ) {
        Row(
            Modifier
                .padding(16.dp)
                .fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Box(
                Modifier
                    .size(12.dp)
                    .clip(CircleShape)
                    .background(
                        if (running) MaterialTheme.colorScheme.primary
                        else MaterialTheme.colorScheme.outline
                    )
            )
            Column(Modifier.weight(1f)) {
                Text(
                    if (running) "Servers running" else "Servers stopped",
                    style = MaterialTheme.typography.titleMedium
                )
                Text(
                    if (running) "Sharing this device's files over HTTP and FTP"
                    else "Start the servers to share files with your computer",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

@Composable
private fun ConnectionCard(
    url: String,
    ip: String,
    token: String,
    tokenVisible: Boolean,
    running: Boolean,
    onToggleToken: () -> Unit,
    onCopyUrl: () -> Unit,
    onCopyToken: () -> Unit
) {
    Card(shape = MaterialTheme.shapes.large) {
        Column(
            Modifier
                .padding(16.dp)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                "Connect from your computer",
                style = MaterialTheme.typography.titleMedium
            )
            LabeledRow("Web interface", url.ifEmpty { "— stop/start to refresh —" }, onCopy = onCopyUrl)
            LabeledRow("Device IP", ip.ifEmpty { "— no network —" })
            LabeledRow(
                label = "Access token",
                value = if (token.isEmpty()) "—"
                else if (tokenVisible) token
                else "••••${token.takeLast(4)}",
                onCopy = onCopyToken,
                onValueClick = onToggleToken,
                clickable = running && token.isNotEmpty()
            )
            if (!running) {
                Text(
                    "Start the servers to open the web interface and FTP access.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

@Composable
private fun LabeledRow(
    label: String,
    value: String,
    onCopy: (() -> Unit)? = null,
    onValueClick: (() -> Unit)? = null,
    clickable: Boolean = false
) {
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                label,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Text(
                value,
                style = MaterialTheme.typography.bodyLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = if (clickable && onValueClick != null) {
                    Modifier
                        .padding(top = 2.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .padding(vertical = 2.dp, horizontal = 4.dp)
                        .clickable(onClick = onValueClick)
                } else {
                    Modifier.padding(top = 2.dp)
                }
            )
        }
        if (onCopy != null) {
            TextButton(
                onClick = onCopy,
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp)
            ) {
                Text("Copy", style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

@Composable
private fun PortsCard(
    http: String,
    ftp: String,
    error: String?,
    running: Boolean,
    onHttpChange: (String) -> Unit,
    onFtpChange: (String) -> Unit
) {
    Card(shape = MaterialTheme.shapes.large) {
        Column(
            Modifier
                .padding(16.dp)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text("Server ports", style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(
                    value = http,
                    onValueChange = onHttpChange,
                    label = { Text("HTTP") },
                    enabled = !running,
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f)
                )
                OutlinedTextField(
                    value = ftp,
                    onValueChange = onFtpChange,
                    label = { Text("FTP") },
                    enabled = !running,
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f)
                )
            }
            if (error != null) {
                Text(
                    error,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall
                )
            } else if (running) {
                Text(
                    "Stop the servers to change the ports.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodySmall
                )
            }
        }
    }
}

@Composable
private fun ClipboardCard(clipboard: String, enabled: Boolean, onRefresh: () -> Unit) {
    Card(shape = MaterialTheme.shapes.large) {
        Column(
            Modifier
                .padding(16.dp)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "Device clipboard",
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f)
                )
                if (enabled) {
                    IconButton(onClick = onRefresh, modifier = Modifier.size(32.dp)) {
                        Icon(
                            Icons.Filled.Refresh,
                            contentDescription = "Refresh clipboard",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }
            }
            if (clipboard.isEmpty()) {
                Text(
                    "Empty — or unavailable while the app is in the background.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodySmall
                )
            } else {
                Text(
                    clipboard.take(300) + if (clipboard.length > 300) "…" else "",
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun HelpCard(ftpPort: String) {
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.4f)
        )
    ) {
        Column(
            Modifier
                .padding(16.dp)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Text("How to connect", style = MaterialTheme.typography.titleMedium)
            Text(
                "1. Open the web interface URL in your computer's browser and paste the access token.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Text(
                "2. Or use any FTP client: host — this device's IP, port $ftpPort, user — anything, password — the access token.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Text(
                "3. Both devices must be on the same Wi-Fi network (or your computer must be connected to this device's hotspot).",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

private fun readClipboard(context: Context): String {
    val manager = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        ?: return ""
    return try {
        manager.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
    } catch (e: Exception) {
        ""
    }
}
