package com.yazri.focus.data.sync

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpHandler
import com.sun.net.httpserver.HttpServer
import com.yazri.focus.data.DesktopStorage
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject
import java.io.InputStreamReader
import java.net.Inet4Address
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.util.Locale
import java.util.UUID
import java.util.concurrent.Executors

class DesktopSyncServer(
    private val storage: DesktopStorage,
    requestedPort: Int = 54321
) {
    private var server: HttpServer? = null
    val port: Int = requestedPort
    val deviceId: String = UUID.randomUUID().toString()
    val deviceName: String = getHostDeviceName()
    val pairingToken: String = "%06d".format((100000..999999).random())

    private val pairedDevices = mutableSetOf<String>()

    private val _isServerRunning = MutableStateFlow(false)
    val isServerRunning: StateFlow<Boolean> = _isServerRunning.asStateFlow()

    private val _lastSyncTimestamp = MutableStateFlow<Long?>(storage.syncStateFlow.value.lastSyncTime)
    val lastSyncTimestamp: StateFlow<Long?> = _lastSyncTimestamp.asStateFlow()

    private val _connectedDeviceName = MutableStateFlow<String?>(storage.syncStateFlow.value.pairedDeviceName)
    val connectedDeviceName: StateFlow<String?> = _connectedDeviceName.asStateFlow()

    fun getLanIpAddress(): String {
        try {
            val interfaces = NetworkInterface.getNetworkInterfaces()
            while (interfaces.hasMoreElements()) {
                val iface = interfaces.nextElement()
                if (iface.isLoopback || !iface.isUp) continue
                val addresses = iface.inetAddresses
                while (addresses.hasMoreElements()) {
                    val addr = addresses.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        val host = addr.hostAddress
                        if (host.startsWith("192.168.") || host.startsWith("10.") || host.startsWith("172.")) {
                            return host
                        }
                    }
                }
            }
        } catch (_: Exception) {}
        return "127.0.0.1"
    }

    fun getPairingQrPayload(): String {
        val ip = getLanIpAddress()
        return "focus://pair?ip=$ip&port=$port&token=$pairingToken&name=$deviceName&id=$deviceId"
    }

    fun start() {
        if (_isServerRunning.value) return
        try {
            val s = HttpServer.create(InetSocketAddress(port), 0)
            s.executor = Executors.newFixedThreadPool(4)

            // 1. GET /api/sync/status
            s.createContext("/api/sync/status", HttpHandler { exchange ->
                if ("GET".equals(exchange.requestMethod, ignoreCase = true)) {
                    val resp = JSONObject()
                    resp.put("status", "online")
                    resp.put("deviceName", deviceName)
                    resp.put("deviceId", deviceId)
                    resp.put("port", port)
                    sendJsonResponse(exchange, 200, resp)
                } else {
                    sendJsonResponse(exchange, 405, JSONObject().put("error", "Method Not Allowed"))
                }
            })

            // 2. POST /api/sync/pair
            s.createContext("/api/sync/pair", HttpHandler { exchange ->
                if ("POST".equals(exchange.requestMethod, ignoreCase = true)) {
                    val body = readBodyString(exchange)
                    val json = JSONObject(body)
                    val token = json.optString("token")
                    val remoteDevId = json.optString("deviceId")
                    val remoteDevName = json.optString("deviceName", "Mobile Device")

                    if (token == pairingToken || pairedDevices.contains(remoteDevId) || storage.syncStateFlow.value.pairedDeviceId == remoteDevId) {
                        pairedDevices.add(remoteDevId)
                        val clientIp = exchange.remoteAddress?.address?.hostAddress
                        val now = System.currentTimeMillis()
                        _connectedDeviceName.value = remoteDevName
                        _lastSyncTimestamp.value = now
                        storage.saveSyncState(
                            com.yazri.focus.data.model.SyncStateItem(
                                pairedDeviceName = remoteDevName,
                                pairedDeviceId = remoteDevId,
                                pairedClientIp = clientIp,
                                lastSyncTime = now
                            )
                        )
                        val resp = JSONObject()
                        resp.put("paired", true)
                        resp.put("desktopId", deviceId)
                        resp.put("desktopName", deviceName)
                        sendJsonResponse(exchange, 200, resp)
                    } else {
                        sendJsonResponse(exchange, 401, JSONObject().put("error", "Invalid pairing token"))
                    }
                } else {
                    sendJsonResponse(exchange, 405, JSONObject().put("error", "Method Not Allowed"))
                }
            })

            // 3. POST /api/sync/exchange
            s.createContext("/api/sync/exchange", HttpHandler { exchange ->
                if ("POST".equals(exchange.requestMethod, ignoreCase = true)) {
                    try {
                        val body = readBodyString(exchange)
                        val incomingJson = JSONObject(body)
                        val incomingPacket = SyncPacket.fromJson(incomingJson)

                        _connectedDeviceName.value = incomingPacket.deviceName

                        // Execute merge with Desktop local storage
                        val localTasks = storage.tasksFlow.value
                        val localProjects = storage.projectsFlow.value
                        val localSessions = storage.sessionsFlow.value
                        val localSettings = storage.settingsFlow.value

                        val mergeResult = SyncMergeEngine.merge(
                            localTasks = localTasks,
                            localProjects = localProjects,
                            localSessions = localSessions,
                            localSettings = localSettings,
                            incoming = incomingPacket
                        )

                        // Commit merged state
                        storage.saveTasks(mergeResult.mergedTasks)
                        storage.saveProjects(mergeResult.mergedProjects)
                        storage.saveSessions(mergeResult.mergedSessions)
                        storage.saveSettings(mergeResult.mergedSettings)

                        val clientIp = exchange.remoteAddress?.address?.hostAddress
                        val now = System.currentTimeMillis()
                        _connectedDeviceName.value = incomingPacket.deviceName
                        _lastSyncTimestamp.value = now
                        storage.saveSyncState(
                            com.yazri.focus.data.model.SyncStateItem(
                                pairedDeviceName = incomingPacket.deviceName,
                                pairedDeviceId = incomingPacket.deviceId,
                                pairedClientIp = clientIp ?: storage.syncStateFlow.value.pairedClientIp,
                                lastSyncTime = now
                            )
                        )

                        // Prepare outgoing packet with identical merged state
                        val outgoingPacket = SyncPacket(
                            deviceId = deviceId,
                            deviceName = deviceName,
                            timestamp = System.currentTimeMillis(),
                            tasks = mergeResult.mergedTasks,
                            projects = mergeResult.mergedProjects,
                            sessions = mergeResult.mergedSessions,
                            settings = mergeResult.mergedSettings
                        )

                        sendJsonResponse(exchange, 200, outgoingPacket.toJson())
                    } catch (e: Exception) {
                        e.printStackTrace()
                        sendJsonResponse(exchange, 500, JSONObject().put("error", e.message))
                    }
                } else {
                    sendJsonResponse(exchange, 405, JSONObject().put("error", "Method Not Allowed"))
                }
            })

            s.start()
            server = s
            _isServerRunning.value = true
            println("DesktopSyncServer: running on http://${getLanIpAddress()}:$port")
        } catch (e: Exception) {
            System.err.println("DesktopSyncServer: Failed to start server: ${e.message}")
        }
    }

    fun stop() {
        try {
            server?.stop(0)
            server = null
            _isServerRunning.value = false
        } catch (_: Exception) {}
    }

    private fun readBodyString(exchange: HttpExchange): String {
        InputStreamReader(exchange.requestBody, Charsets.UTF_8).use { reader ->
            return reader.readText()
        }
    }

    private fun sendJsonResponse(exchange: HttpExchange, statusCode: Int, json: JSONObject) {
        val bytes = json.toString(2).toByteArray(Charsets.UTF_8)
        exchange.responseHeaders.set("Content-Type", "application/json; charset=utf-8")
        exchange.responseHeaders.set("Access-Control-Allow-Origin", "*")
        exchange.sendResponseHeaders(statusCode, bytes.size.toLong())
        exchange.responseBody.use { out ->
            out.write(bytes)
        }
    }

    private fun getHostDeviceName(): String {
        return try {
            val os = System.getProperty("os.name", "Desktop")
            val host = java.net.InetAddress.getLocalHost().hostName
            "$host ($os)"
        } catch (_: Exception) {
            "Focus Desktop"
        }
    }

    fun unpair() {
        pairedDevices.clear()
        storage.clearSyncState()
        _connectedDeviceName.value = null
        _lastSyncTimestamp.value = null
    }

    fun triggerSyncWithMobile(): Pair<Boolean, String> {
        val clientIp = storage.syncStateFlow.value.pairedClientIp ?: "127.0.0.1"
        return try {
            val url = java.net.URL("http://$clientIp:54322/api/sync/exchange")
            val conn = url.openConnection() as java.net.HttpURLConnection
            conn.connectTimeout = 3000
            conn.readTimeout = 4000
            conn.requestMethod = "POST"
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")

            val outgoing = SyncPacket(
                deviceId = deviceId,
                deviceName = deviceName,
                timestamp = System.currentTimeMillis(),
                tasks = storage.tasksFlow.value,
                projects = storage.projectsFlow.value,
                sessions = storage.sessionsFlow.value,
                settings = storage.settingsFlow.value
            )

            java.io.OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use {
                it.write(outgoing.toJson().toString())
            }

            if (conn.responseCode == 200) {
                val respText = java.io.InputStreamReader(conn.inputStream, Charsets.UTF_8).use { it.readText() }
                val incomingPacket = SyncPacket.fromJson(JSONObject(respText))
                val mergeResult = SyncMergeEngine.merge(
                    localTasks = storage.tasksFlow.value,
                    localProjects = storage.projectsFlow.value,
                    localSessions = storage.sessionsFlow.value,
                    localSettings = storage.settingsFlow.value,
                    incoming = incomingPacket
                )
                storage.saveTasks(mergeResult.mergedTasks)
                storage.saveProjects(mergeResult.mergedProjects)
                storage.saveSessions(mergeResult.mergedSessions)
                storage.saveSettings(mergeResult.mergedSettings)

                val now = System.currentTimeMillis()
                _lastSyncTimestamp.value = now
                storage.saveSyncState(
                    storage.syncStateFlow.value.copy(lastSyncTime = now)
                )
                Pair(true, "Synced with ${storage.syncStateFlow.value.pairedDeviceName ?: "Mobile"}!")
            } else {
                Pair(false, "Mobile response error (${conn.responseCode})")
            }
        } catch (_: Exception) {
            Pair(false, "Mobile is offline or backgrounded. Open Focus on phone to sync.")
        }
    }
}
